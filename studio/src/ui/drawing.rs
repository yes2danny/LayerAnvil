//! A small pixel canvas for artwork and relief. The project stores the same
//! sampled RGBA / grayscale data as the image importer.
use super::*;
use image::{DynamicImage, Rgba, RgbaImage};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Brush,
    Erase,
    Fill,
    Sample,
}
pub(super) struct Canvas {
    previous: Page,
    image: RgbaImage,
    relief: bool,
    color: [u8; 3],
    brush: i32,
    tool: Tool,
    undo: VecDeque<RgbaImage>,
    redo: Vec<RgbaImage>,
    last: Option<[i32; 2]>,
    texture: Option<TextureHandle>,
    dirty: bool,
    name: String,
}
impl Canvas {
    fn new(previous: Page, relief: bool) -> Self {
        Self {
            previous,
            relief,
            image: RgbaImage::new(256, 256),
            color: [6, 111, 112],
            brush: 8,
            tool: Tool::Brush,
            undo: Default::default(),
            redo: vec![],
            last: None,
            texture: None,
            dirty: true,
            name: "Drawing".into(),
        }
    }
    fn checkpoint(&mut self) {
        self.redo.clear();
        self.undo.push_back(self.image.clone());
        if self.undo.len() > 40 {
            self.undo.pop_front();
        }
    }
    fn paint(&mut self, [x, y]: [i32; 2], color: Rgba<u8>) {
        let r = self.brush;
        for j in (y - r).max(0)..=(y + r).min(255) {
            for i in (x - r).max(0)..=(x + r).min(255) {
                if (x - i).pow(2) + (y - j).pow(2) <= r * r {
                    self.image.put_pixel(i as u32, j as u32, color);
                }
            }
        }
    }
    fn input(&mut self, xy: [i32; 2]) {
        let [x, y] = xy;
        let old = *self.image.get_pixel(x as u32, y as u32);
        let [r, g, b] = self.color;
        let target = if self.tool == Tool::Erase {
            Rgba([0; 4])
        } else {
            Rgba([r, g, b, 255])
        };
        if self.tool == Tool::Sample {
            self.color = [old[0], old[1], old[2]];
            return;
        }
        if self.last.is_none() {
            self.checkpoint();
        }
        if self.tool == Tool::Fill {
            if old == target || self.last.is_some() {
                return;
            }
            let mut queue = vec![(x, y)];
            while let Some((i, j)) = queue.pop() {
                if !(0..256).contains(&i) || !(0..256).contains(&j) {
                    continue;
                }
                let p = self.image.get_pixel_mut(i as u32, j as u32);
                if *p != old {
                    continue;
                }
                *p = target;
                queue.extend([(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)]);
            }
        } else {
            let [a, b] = self.last.unwrap_or(xy);
            let n = (x - a).abs().max((y - b).abs()).max(1);
            for i in 1..=n {
                self.paint([a + (x - a) * i / n, b + (y - b) * i / n], target);
            }
        }
        self.last = Some(xy);
        self.dirty = true;
    }
    fn canvas(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        let side = (area.width().min(area.height()) - 32.).max(32.);
        let rect = Rect::from_center_size(area.center(), Vec2::splat(side));
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        if response.is_pointer_button_down_on() {
            if let Some(p) = response
                .interact_pointer_pos()
                .filter(|p| rect.contains(*p))
            {
                let q = (p - rect.min) * (256. / side);
                self.input([(q.x as i32).clamp(0, 255), (q.y as i32).clamp(0, 255)]);
            }
        } else {
            self.last = None;
        }
        if self.dirty {
            let img = ColorImage::from_rgba_unmultiplied([256, 256], self.image.as_raw());
            if let Some(tex) = self.texture.as_mut() {
                tex.set(img, TextureOptions::NEAREST);
            } else {
                self.texture = Some(
                    ui.ctx()
                        .load_texture("Drawing", img, TextureOptions::NEAREST),
                );
            }
            self.dirty = false;
        }
        let painter = ui.painter();
        painter.rect_filled(rect, 0, WHITE);
        if !self.relief {
            let pitch = side / 32.;
            for y in 0..32 {
                for x in 0..32 {
                    if (x + y) % 2 == 0 {
                        painter.rect_filled(
                            Rect::from_min_size(
                                rect.min + vec2(x as f32, y as f32) * pitch,
                                Vec2::splat(pitch),
                            ),
                            0,
                            BG,
                        );
                    }
                }
            }
        }
        if let Some(img) = &self.texture {
            painter.image(
                img.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                WHITE,
            );
        }
        painter.rect_stroke(rect, 0, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
        if let Some(pos) = response.hover_pos() {
            painter.circle_stroke(
                pos,
                self.brush as f32 * side / 256.,
                Stroke::new(1_f32, INK),
            );
        }
        response.on_hover_cursor(CursorIcon::Crosshair);
    }
}
impl Studio {
    pub(super) fn open_drawing(&mut self, relief: bool) {
        self.draw = Some(Canvas::new(self.page, relief));
        self.page = Page::Draw;
    }
    pub(super) fn drawing(&mut self, ctx: &Context) {
        let Some(mut d) = self.draw.take() else {
            self.page = Page::Home;
            return;
        };
        let (mut cancel, mut use_it) = (false, false);
        SidePanel::right("draw").exact_width(304.).frame(Frame::new().fill(WHITE).inner_margin(18)).show(ctx,|ui|{
            ui.heading(if d.relief{"Draw a relief"}else{"Draw artwork"});
            ui.text_edit_singleline(&mut d.name);
            ui.horizontal_wrapped(|ui|{
                for (tool,label) in [(Tool::Brush,"Brush"),(Tool::Erase,"Erase"),(Tool::Fill,"Fill"),(Tool::Sample,"Pick")]{
                    if tab(ui,d.tool==tool,label).clicked(){d.tool=tool;}
                }
            });
            ui.add(Slider::new(&mut d.brush,1..=36).text("Radius"));
            ui.horizontal(|ui|{
                ui.color_edit_button_srgb(&mut d.color);
                ui.monospace(hex(d.color));
            });
            ui.horizontal_wrapped(|ui|{
                for swatch in [INK,TEAL,ACCENT,Color32::from_rgb(253,232,165),Color32::from_rgb(190,81,73),WHITE,Color32::GRAY,Color32::BLACK]{
                    if ui.add_sized([24.,26.],Button::new("").fill(swatch)).clicked(){
                        d.color=[swatch.r(),swatch.g(),swatch.b()];d.tool=Tool::Brush;
                    }
                }
            });
            ui.horizontal_wrapped(|ui|{
                let undo=ctx.input(|i|i.modifiers.command && i.key_pressed(Key::Z))&&!ctx.wants_keyboard_input();
                if ui.add_enabled(!d.undo.is_empty(),Button::new("Undo")).clicked()||undo{
                    if let Some(img)=d.undo.pop_back(){d.redo.push(std::mem::replace(&mut d.image,img));d.dirty=true;}
                }
                if ui.add_enabled(!d.redo.is_empty(),Button::new("Redo")).clicked(){
                    if let Some(img)=d.redo.pop(){d.undo.push_back(std::mem::replace(&mut d.image,img));d.dirty=true;}
                }
                if ui.button("Clear").clicked(){d.checkpoint();d.image=RgbaImage::new(256,256);d.dirty=true;}
            });
            tip(ui,if d.relief{"Dark strokes rise by default. The relief uses a 160-pixel height map."}else{"Use bold shapes and a connected silhouette. Checkers mark transparent pixels."});
            ui.add_space(12.);
            use_it=ui.add(primary(if d.relief{"Apply relief"}else{"Generate print"})).clicked();
            cancel=ui.button("Cancel").clicked();
        });
        CentralPanel::default().show(ctx, |ui| d.canvas(ui));
        if cancel {
            self.page = d.previous;
            return;
        }
        if use_it {
            if d.image.pixels().all(|p| p[3] == 0) {
                self.error("Draw something before applying.");
            } else {
                let pic = DynamicImage::ImageRgba8(d.image.clone());
                if d.relief {
                    project::set_relief(&mut self.doc, &pic);
                    self.page = Page::Editor;
                    return;
                } else {
                    let source = project::art(&pic);
                    let current = if d.previous == Page::Editor {
                        &self.doc
                    } else {
                        &Value::Null
                    };
                    match project::product(&self.library, current, d.name.trim(), source) {
                        Ok(mut doc) => {
                            doc["settings"]["background"] = json!("alpha");
                            doc["settings"]["inlay"] = json!(true);
                            self.open(doc);
                            self.ready_for_edits = true;
                            return;
                        }
                        Err(e) => self.error(e),
                    }
                }
            }
        }
        self.draw = Some(d);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stroke_covers_fast_drag_and_eraser_restores_alpha() {
        let mut c = Canvas::new(Page::Home, false);
        c.brush = 2;
        c.input([2, 2]);
        c.input([245, 245]);
        c.last = None;
        assert_eq!(c.image.get_pixel(120, 120)[3], 255);
        c.tool = Tool::Erase;
        c.input([120, 120]);
        assert_eq!(c.image.get_pixel(120, 120)[3], 0);
        assert_eq!(c.undo.len(), 2);
    }
}
