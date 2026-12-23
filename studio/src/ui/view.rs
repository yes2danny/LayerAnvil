//! Orthographic CPU renderer. The displayed pixels and the selection buffer
//! come from the same depth test. No GPU-specific mesh or shader requirements.
use super::theme::*;
use crate::{Mesh, Model};
use eframe::egui::*;
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub tick: f32,
    pub lift: f32,
    pub ghost: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub az: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub pan: Vec2,
    pub mono: bool,
    pub overhang: bool,
    pub wire: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            az: 0.32,
            tilt: 0.46,
            zoom: 1.,
            pan: Vec2::ZERO,
            mono: false,
            overhang: false,
            wire: false,
        }
    }
}

#[derive(PartialEq)]
struct Key {
    stamp: u64,
    camera: Camera,
    size: [usize; 2],
    selected: i32,
    pose: Option<Pose>,
}

#[derive(Default)]
pub struct Viewer {
    pub camera: Camera,
    key: Option<Key>,
    mask: Option<(u64, Vec<bool>)>,
    texture: Option<TextureHandle>,
    pick: Vec<i32>,
    pub dimensions: [f64; 3],
    center: [f32; 3],
    pub timing_ms: f64,
    pub reset: bool,
    pub locked_top: bool,
}

pub fn bounds(mesh: &Mesh) -> ([f64; 3], [f32; 3]) {
    if mesh.vertices.is_empty() {
        return ([0.; 3], [0.; 3]);
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for v in &mesh.vertices {
        for i in 0..3 {
            lo[i] = lo[i].min(v[i]);
            hi[i] = hi[i].max(v[i]);
        }
    }
    (
        std::array::from_fn(|i| hi[i] - lo[i]),
        std::array::from_fn(|i| ((hi[i] + lo[i]) * 0.5) as f32),
    )
}

impl Viewer {
    pub fn refresh(&mut self, model: &Model) {
        self.key = None;
        self.mask = None;
        (self.dimensions, self.center) = bounds(&model.mesh);
        if self.reset {
            self.fit(false);
            self.reset = false;
        }
    }
    pub fn fit(&mut self, top: bool) {
        let [x, y, z] = self.dimensions;
        self.camera.pan = Vec2::ZERO;
        self.camera.zoom = 1.;
        self.camera.az = if top { 0. } else { 0.21 };
        self.camera.tilt = if top {
            FRAC_PI_2
        } else if z < x.max(y) * 0.34 {
            1.06
        } else {
            0.38
        };
    }
    pub fn magnify(&mut self, factor: f32) {
        let prev = self.camera.zoom;
        self.camera.zoom = (self.camera.zoom * factor).clamp(0.18, 12.);
        self.camera.pan *= self.camera.zoom / prev;
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        model: &Model,
        stamp: u64,
        selected: i32,
        pose: Option<Pose>,
    ) -> Option<i32> {
        let size = ui.available_size().max(vec2(1., 1.));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if response.double_clicked() {
            self.fit(self.locked_top);
        }
        if response.dragged() {
            let delta = response.drag_delta();
            if self.locked_top
                || response.dragged_by(PointerButton::Secondary)
                || response.dragged_by(PointerButton::Middle)
                || ui.input(|i| i.modifiers.shift)
            {
                self.camera.pan += delta;
            } else {
                self.camera.az = (self.camera.az - delta.x * 0.009) % (2. * PI);
                self.camera.tilt =
                    (self.camera.tilt + delta.y * 0.009).clamp(-FRAC_PI_2, FRAC_PI_2);
            }
        }
        if response.hovered() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            if scroll.abs() > 0.01 || pinch != 1. {
                let offset = response.hover_pos().unwrap_or(rect.center()) - rect.center();
                self.camera.pan -= offset;
                self.magnify((scroll * 0.0025).exp() * pinch);
                self.camera.pan += offset;
            }
        }
        let budget: f32 = if response.dragged() {
            420_000.
        } else {
            1_650_000.
        };
        let scale = (budget / (size.x * size.y))
            .sqrt()
            .min(if response.dragged() {
                1.0
            } else {
                ui.ctx().pixels_per_point().max(1.25)
            });
        let [w, h] = [
            (size.x * scale).round().max(1.) as usize,
            (size.y * scale).round().max(1.) as usize,
        ];
        let key = Key {
            stamp,
            camera: self.camera,
            size: [w, h],
            selected,
            pose,
        };
        if self.key.as_ref() != Some(&key) {
            let start = std::time::Instant::now();
            if self.camera.overhang && self.mask.as_ref().map(|m| m.0) != Some(stamp) {
                self.mask = Some((stamp, crate::supports::mask(&model.mesh)));
            }
            let mut target = Target::new(w, h, scale);
            let [width, height, depth] = self.dimensions.map(|x| x as f32);
            let h_mm = model.report["height_mm"].as_f64().unwrap_or(depth as f64) as f32;
            let d_mm = model.report["diameter_mm"]
                .as_f64()
                .unwrap_or(height as f64) as f32;
            let assembled = pose.is_some() && model.parts.len() >= 2;
            let (span, up, center) = if assembled {
                let elevation = pose.unwrap().lift;
                (d_mm, h_mm + elevation, [0., 0., (h_mm + elevation) * 0.5])
            } else {
                (width.max(height), depth, self.center)
            };
            let cam = self.camera;
            let extent = (cam.tilt.sin().abs() * span + cam.tilt.cos().abs() * up).max(0.01);
            let relief = if model.report["kind"] == "relief" && cam.az != 0. {
                0.88
            } else {
                1.
            };
            let px = (0.80 * w as f32 / span.max(0.01)).min(0.82 * h as f32 / extent)
                * cam.zoom
                * relief;
            let origin = [
                w as f32 * 0.5 + cam.pan.x * scale,
                h as f32 * 0.5 + cam.pan.y * scale,
            ];
            let (st, ct) = cam.tilt.sin_cos();
            if st > 0.01 {
                target.shadow(
                    origin[0],
                    origin[1] + (up * 0.5 * ct) * px,
                    span * px * 0.55,
                    (span.min(height) * st * 0.36 + 1.) * px,
                );
            }
            let mask = if cam.overhang {
                self.mask.as_ref().map(|m| m.1.as_slice())
            } else {
                None
            };
            let spin = pose.map_or(0., |p| p.tick * PI / 10.);
            let orbit = pose.is_some_and(|p| p.ghost);
            let inlay = model.report["inlay"] == true && !model.parts.is_empty() && !cam.overhang;
            for pass in 0..if assembled {
                2
            } else if inlay {
                model.parts.len()
            } else {
                1
            } {
                let lid = assembled && pass == 1;
                let flip = if lid { -1. } else { 1. };
                let angle = cam.az + if orbit { spin } else { 0. } - if lid { spin } else { 0. };
                let (sa, ca) = angle.sin_cos();
                let mesh = if assembled || inlay {
                    &model.parts[pass].mesh
                } else {
                    &model.mesh
                };
                let projected: Vec<[f32; 3]> = mesh
                    .vertices
                    .iter()
                    .map(|p| {
                        let x = p[0] as f32 - center[0];
                        let y = p[1] as f32 * flip - center[1];
                        let z = if lid {
                            center[2] - p[2] as f32
                        } else {
                            p[2] as f32 - center[2]
                        };
                        let u = x * ca + y * sa;
                        let v = x * sa - y * ca;
                        [
                            origin[0] + px * u,
                            origin[1] + px * (st * v - ct * z),
                            px * (ct * v + st * z),
                        ]
                    })
                    .collect();
                let mut group = 0;
                let colors = &model.colors;
                let mut tint = if assembled || inlay {
                    rgb(&model.parts[pass].color)
                } else {
                    [34, 141, 147]
                };
                let mut owner = -1;
                if orbit && lid {
                    target.ghost = target.pixels.clone();
                }
                for (i, idx) in mesh.faces.iter().enumerate() {
                    let [a, b, c] = idx.map(|j| j as usize);
                    if a >= projected.len() || b >= projected.len() || c >= projected.len() {
                        continue;
                    }
                    if !assembled
                        && !inlay
                        && (i == 0 || colors.get(group).is_some_and(|g| i >= g.0))
                    {
                        while colors.get(group).is_some_and(|g| i >= g.0) {
                            group += 1;
                        }
                        if let Some((_, hex, id)) = colors.get(group) {
                            tint = rgb(hex);
                            owner = *id;
                        }
                    }
                    let pin = orbit && lid && {
                        let [x, y, z] = mesh.vertices[a];
                        x * x + y * y < ((d_mm as f64 * 0.5 - 3.5).powi(2)) && z > h_mm as f64 - 16.
                    };
                    let paint = if pin {
                        [250, 70, 30]
                    } else if cam.overhang {
                        if mask.is_some_and(|m| m.get(i) == Some(&true)) {
                            [255, 123, 31]
                        } else {
                            [187, 205, 209]
                        }
                    } else if cam.mono {
                        [197, 212, 218]
                    } else {
                        tint
                    };
                    let corners = if !assembled && !cam.mono && !cam.overhang {
                        model.surface.get(i * 9..i * 9 + 9)
                    } else {
                        None
                    };
                    target.triangle(
                        [projected[a], projected[b], projected[c]],
                        paint,
                        owner,
                        owner >= 0 && selected == owner,
                        cam.wire,
                        corners,
                        orbit && lid && !pin,
                    );
                }
            }
            self.pick = target.pick;
            let image = ColorImage {
                size: [w, h],
                pixels: target.pixels,
            };
            if let Some(tex) = self.texture.as_mut() {
                tex.set(image, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "LayerAnvil mesh",
                    image,
                    TextureOptions::LINEAR,
                ));
            }
            self.key = Some(key);
            self.timing_ms = start.elapsed().as_secs_f64() * 1000.0;
        }
        if let Some(tex) = &self.texture {
            ui.painter().image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                WHITE,
            );
        }
        if let Some(p) = response
            .interact_pointer_pos()
            .filter(|_| response.clicked())
        {
            let point = (p - rect.min) * scale;
            return self
                .pick
                .get(point.y as usize * w + point.x as usize)
                .copied()
                .filter(|i| *i >= 0);
        }
        response.on_hover_cursor(CursorIcon::Grab);
        None
    }
}

struct Target {
    width: usize,
    height: usize,
    pixels: Vec<Color32>,
    ghost: Vec<Color32>,
    depth: Vec<f32>,
    pick: Vec<i32>,
}
impl Target {
    fn new(width: usize, height: usize, scale: f32) -> Self {
        let length = width * height;
        let mut pixels = vec![BG; length];
        let grid = (22. * scale).round().max(5.) as usize;
        for y in 0..height {
            let dy = (y as f32 / height as f32 - 0.5) * 2.;
            for x in 0..width {
                let dx = (x as f32 / width as f32 - 0.5) * 2.;
                let d = 1. - (dx * dx + dy * dy).min(1.);
                let fade = (d * 12.) as u8;
                let shade = if x % grid == grid / 2 && y % grid == grid / 2 {
                    23
                } else {
                    0
                };
                pixels[y * width + x] =
                    Color32::from_rgb(232 + fade - shade, 239 + fade - shade, 236 + fade - shade);
            }
        }
        Self {
            width,
            height,
            pixels,
            ghost: Vec::new(),
            depth: vec![f32::NEG_INFINITY; length],
            pick: vec![-1; length],
        }
    }
    fn shadow(&mut self, x: f32, y: f32, rx: f32, ry: f32) {
        for j in ((y - ry) as usize)..((y + ry) as usize).min(self.height) {
            let yy = ((j as f32 - y) / ry).powi(2);
            for i in ((x - rx) as usize)..((x + rx) as usize).min(self.width) {
                let light = 1. - yy - ((i as f32 - x) / rx).powi(2);
                if light > 0. {
                    let p = &mut self.pixels[j * self.width + i];
                    let s = (light * light * 42.) as u8;
                    *p = Color32::from_rgb(p.r() - s, p.g() - s, p.b() - s);
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn triangle(
        &mut self,
        [v0, v1, v2]: [[f32; 3]; 3],
        paint: [u8; 3],
        owner: i32,
        highlight: bool,
        wire: bool,
        corners: Option<&[u8]>,
        ghost: bool,
    ) {
        let [x, y, z] = v0;
        let [a, b, c] = [v1[0] - x, v1[1] - y, v1[2] - z];
        let [d, e, f] = [v2[0] - x, v2[1] - y, v2[2] - z];
        let area = a * e - b * d;
        if !area.is_finite() || area >= -0.00001 {
            return;
        }
        let lx = x.min(v1[0]).min(v2[0]).floor() as usize;
        let hx = (x.max(v1[0]).max(v2[0]).ceil() as usize).min(self.width);
        let ly = y.min(v1[1]).min(v2[1]).floor() as usize;
        let hy = (y.max(v1[1]).max(v2[1]).ceil() as usize).min(self.height);
        if lx >= hx || ly >= hy {
            return;
        }
        let (nx, ny, nz) = (c * e - b * f, a * f - c * d, -area);
        let len = (nx * nx + ny * ny + nz * nz).sqrt().max(0.00001);
        let lum = ((-nx * 0.42 - ny * 0.68 + nz * 0.60) / len).max(0.);
        let diffuse = 0.59 + 0.52 * lum + 0.05 * nz / len;
        let specular = ((-nx * 0.25 - ny * 0.36 + nz * 0.90) / len)
            .max(0.)
            .powi(24)
            * 15.
            + if highlight { 17. } else { 0. };
        let shade = |v: f32| (v * diffuse + specular) as u8;
        let flat = paint.map(|v| shade(v as f32));
        let inv = 1. / area;
        for py in ly..hy {
            let sy = py as f32 + 0.5 - y;
            for px in lx..hx {
                let sx = px as f32 + 0.5 - x;
                let u = (sx * e - sy * d) * inv;
                let v = (sy * a - sx * b) * inv;
                let t = 1. - u - v;
                if t < -0.00001 || u < -0.00001 || v < -0.00001 {
                    continue;
                }
                let index = py * self.width + px;
                let depth = z + u * c + v * f;
                if depth < self.depth[index] {
                    continue;
                }
                self.depth[index] = depth;
                self.pick[index] = owner;
                let mut pixel = if let Some(colors) = corners {
                    std::array::from_fn(|i| {
                        shade(
                            colors[i] as f32 * t
                                + colors[i + 3] as f32 * u
                                + colors[i + 6] as f32 * v,
                        )
                    })
                } else {
                    flat
                };
                if wire && t.min(u).min(v) < 0.028 {
                    pixel = pixel.map(|v| v / 2);
                }
                if ghost {
                    let base = self.ghost[index].to_array();
                    pixel =
                        std::array::from_fn(|i| ((pixel[i] as u16 + base[i] as u16 * 4) / 5) as u8);
                }
                self.pixels[index] = Color32::from_rgb(pixel[0], pixel[1], pixel[2]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closest_triangle_wins_regardless_of_order() {
        let mut image = Target::new(32, 32, 1.);
        for (id, z) in [(1, 1.), (3, 3.), (2, 2.)] {
            image.triangle(
                [[1., 1., z], [1., 31., z], [31., 1., z]],
                [145, 120, 110],
                id,
                false,
                false,
                None,
                false,
            );
        }
        assert_eq!(image.pick[8 * 32 + 8], 3);
        assert_eq!(image.pick[31 * 32 + 31], -1);
    }
}
