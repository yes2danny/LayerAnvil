//! Millimetre project geometry. Original IDs map boolean face runs to the
//! ordered editor objects. Inlays also keep closed, non-overlapping materials.
use crate::{Mesh, Model, Part};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use manifold3d::{CrossSection as C, JoinType, Manifold as M};
use serde_json::{json, Value};

mod figures;
mod flat;
mod lettering;
mod precision;
mod products;
mod sculpt;
mod shapes;
#[cfg(test)]
mod tests;
mod tracing;

pub use lettering::engrave;
use lettering::text_profile;
use shapes::assemble;

const CREAM: &str = "#ffeba9";
const DARK: &str = "#243344";
type Path = Vec<[f64; 2]>;
type Profiles = Vec<(C, String)>;

fn num(v: &Value, low: f64, high: f64, label: &str) -> Result<f64> {
    v.as_f64()
        .filter(|n| (low..=high).contains(n))
        .with_context(|| format!("{label} must be between {low} and {high}."))
}
fn integer(v: &Value, low: usize, high: usize, label: &str) -> Result<usize> {
    v.as_u64()
        .filter(|n| (low as u64..=high as u64).contains(n))
        .map(|v| v as usize)
        .with_context(|| format!("{label} must be an integer between {low} and {high}."))
}
fn flag(v: &Value, key: &str, default: bool) -> Result<bool> {
    match v.get(key) {
        None => Ok(default),
        Some(n) => n
            .as_bool()
            .with_context(|| format!("Invalid {key} setting.")),
    }
}
fn color(value: &Value) -> Result<&str> {
    value
        .as_str()
        .filter(|v| {
            v.len() == 7
                && v.starts_with('#')
                && v.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        })
        .context("Use a six-digit hex color.")
}
fn rgb(hex: &str) -> [u8; 3] {
    // Only called with a validated project color or a built-in palette entry.
    [1, 3, 5].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("validated hex"))
}
fn brightness(hex: &str) -> u16 {
    rgb(hex).into_iter().map(u16::from).sum()
}
fn bytes(v: &Value, limit: usize) -> Result<Vec<u8>> {
    let data = v
        .as_str()
        .filter(|s| s.len() <= limit)
        .context("Invalid or oversized encoded data.")?;
    STANDARD.decode(data).context("Invalid encoded data.")
}
fn round(v: f64, scale: f64) -> f64 {
    (v * scale).round_ties_even() / scale
}
trait ProfileGeometry {
    fn grow(&self, d: f64, quality: i32) -> C;
    fn retain_area(&self, min: f64) -> C;
    fn band(&self, bottom: f64, height: f64) -> M;
}
impl ProfileGeometry for C {
    fn grow(&self, d: f64, quality: i32) -> C {
        self.offset(d, JoinType::Round, 2., quality)
    }
    fn retain_area(&self, min: f64) -> C {
        let paths: Vec<_> = self
            .decompose()
            .into_iter()
            .filter(|r| r.area() > min)
            .flat_map(|r| r.to_polygons())
            .collect();
        C::from_polygons(&paths)
    }
    fn band(&self, bottom: f64, height: f64) -> M {
        self.extrude(height).translate(0., 0., bottom)
    }
}
fn rounded(w: f64, h: f64, r: f64) -> C {
    C::square(w - 2. * r, h - 2. * r, true).grow(r, 64)
}

struct Assembly {
    solid: M,
    paint: Vec<(u32, String)>,
    items: Value,
    layers: Vec<(M, Value)>,
    precision: Value,
    contours: bool,
    painted: bool,
}
impl Assembly {
    fn new() -> Self {
        Self {
            solid: M::empty(),
            paint: vec![],
            items: Value::Null,
            layers: vec![],
            precision: Value::Null,
            contours: false,
            painted: false,
        }
    }
    fn add(&mut self, part: M, paint: &str, cut: bool) -> Result<()> {
        ensure!(
            !part.is_empty() && part.status().is_ok(),
            "An operation produced invalid geometry."
        );
        ensure!(
            !cut || !self.solid.is_empty(),
            "Start with a solid, then cut a hole."
        );
        let block = part.as_original(-1);
        self.paint.push((block.original_id() as u32, paint.into()));
        self.solid = if cut {
            self.solid.difference(&block)
        } else {
            self.solid.union(&block)
        };
        Ok(())
    }
    fn lookup(&self, id: u32) -> Option<(usize, &str)> {
        self.paint
            .iter()
            .enumerate()
            .find_map(|(i, (pid, color))| (*pid == id).then_some((i, color.as_str())))
    }
}

fn project_assembly(project: &Value) -> Result<Assembly> {
    let p = &project["settings"];
    ensure!(
        project["version"] == 1 && p.is_object(),
        "Choose a LayerAnvil design file."
    );
    match project["kind"].as_str() {
        Some("builder") => assemble(&p["items"]),
        Some("creature") => figures::creature(p),
        Some("keychain") => flat::keychain(p),
        Some("relief") => flat::height_map(p),
        Some("product") => products::product(p),
        _ => bail!("Choose a LayerAnvil design file."),
    }
}

/// Most project meshes come from STL or sampled artwork. Match the original
/// single-precision mesh boundary before Manifold evaluates booleans in f64.
pub fn mesh_to_solid(mesh: &Mesh) -> Result<M> {
    ensure!(
        !mesh.faces.is_empty()
            && mesh
                .vertices
                .iter()
                .flatten()
                .all(|x| (*x as f32).is_finite())
            && mesh
                .faces
                .iter()
                .flatten()
                .all(|&i| (i as usize) < mesh.vertices.len()),
        "Invalid indexed mesh."
    );
    let xyz: Vec<_> = mesh.vertices.iter().flatten().map(|&x| x as f32).collect();
    M::from_mesh_f32(&xyz, 3, mesh.faces.as_flattened())
        .context("The mesh must be closed and consistently wound.")
}

pub fn solid_to_mesh(solid: &M) -> Result<Mesh> {
    solid.status().context("Invalid solid.")?;
    ensure!(!solid.is_empty(), "The solid is empty.");
    let raw = solid.to_meshgl();
    Ok(unpack(&raw, &raw.vert_properties(), &raw.tri_verts()))
}

fn unpack(raw: &manifold3d::MeshGL, properties: &[f32], triangles: &[u32]) -> Mesh {
    let mut vertices: Vec<_> = properties
        .chunks_exact(raw.num_prop())
        .map(|v| [v[0] as f64, v[1] as f64, v[2] as f64])
        .collect();
    let mut faces: Vec<[u32; 3]> = triangles
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    // RGB seams split property vertices. Collapse only the explicit welds
    // supplied by Manifold, leaving corner order and coincident shells alone.
    let from = raw.merge_from_vert();
    if !from.is_empty() {
        let mut map: Vec<_> = (0..vertices.len() as u32).collect();
        for (i, j) in from.into_iter().zip(raw.merge_to_vert()) {
            map[i as usize] = j;
        }
        let mut new_index = vec![u32::MAX; vertices.len()];
        let mut kept = Vec::new();
        for i in faces.iter_mut().flatten() {
            let old = map[*i as usize] as usize;
            if new_index[old] == u32::MAX {
                new_index[old] = kept.len() as u32;
                kept.push(vertices[old]);
            }
            *i = new_index[old];
        }
        vertices = kept;
    }
    Mesh { vertices, faces }
}

pub fn build(project: &Value) -> Result<Model> {
    finish(project, project_assembly(project)?)
}

/// Cuts are specified in project coordinates, before centering on the bed.
pub fn source(project: &Value) -> Result<M> {
    let solid = project_assembly(project)?.solid;
    ensure!(
        solid.status().is_ok() && !solid.is_empty(),
        "No solid left. Adjust the size or position of the cut."
    );
    Ok(solid)
}

fn finish(project: &Value, assembly: Assembly) -> Result<Model> {
    let mut result = Model::default();
    let solid = &assembly.solid;
    ensure!(
        solid.status().is_ok() && !solid.is_empty(),
        "No solid left. Adjust the size or position of the cut."
    );
    ensure!(
        solid.num_tri() <= 250000,
        "Simplify the design to stay under 250,000 faces."
    );
    let bounds = solid.bounding_box().context("Missing solid bounds.")?;
    let [x, y, _] = bounds.center();
    let z = bounds.min()[2];
    let raw = solid.translate(-x, -y, -z).to_meshgl();
    let properties = raw.vert_properties();
    let triangles = raw.tri_verts();
    result.mesh = unpack(&raw, &properties, &triangles);
    let runs = raw.run_index();
    for (i, pid) in raw.run_original_id().into_iter().enumerate() {
        let (index, paint) = assembly
            .lookup(pid)
            .map(|(index, paint)| (index as i32, paint))
            .unwrap_or((-1, "#658f9a"));
        let end = runs[i + 1] as usize;
        result.colors.push((end / 3, paint.to_owned(), index));
        if assembly.painted {
            ensure!(raw.num_prop() >= 9, "Missing figure color attributes.");
            let fallback = rgb(paint);
            for &idx in &triangles[runs[i] as usize..end] {
                let offset = idx as usize * raw.num_prop() + 6;
                let channels = &properties[offset..offset + 3];
                if channels[0] < 0.5 {
                    result.surface.extend(fallback);
                } else {
                    result
                        .surface
                        .extend(channels.iter().map(|&v| (v - 1.).round_ties_even() as u8));
                }
            }
        }
    }
    let p = &project["settings"];
    let mut report = json!({"kind":project["kind"],"shells":solid.decompose().len(),"volume_mm3":solid.volume()});
    if project["kind"] == "product" {
        report["product"] = p["product"].clone();
        report["steps"] = Value::Array(
            assembly
                .layers
                .iter()
                .map(|(_, step)| step.clone())
                .collect(),
        );
    }
    if project["kind"] == "keychain" {
        report["hole_mm"] = p["hole"].clone();
    }
    if !assembly.items.is_null() {
        result.shapes = Some(assembly.items);
    }
    let inlay = !assembly.precision.is_null();
    if inlay {
        report["inlay"] = json!(true);
        report["contours"] = json!(assembly.contours);
        report["precision"] = assembly.precision;
    }
    let mut materials_volume = 0.;
    for (i, (part, step)) in assembly.layers.into_iter().enumerate() {
        materials_volume += part.volume();
        let tint = color(&step["color"])?;
        result.parts.push(Part {
            name: format!("{:02}-{}", i + 1, &tint[1..]),
            color: tint.to_owned(),
            mesh: solid_to_mesh(&part.translate(-x, -y, -z))?,
        });
    }
    ensure!(
        !inlay || (materials_volume - solid.volume()).abs() <= 0.03 + solid.volume().abs() * 1e-5,
        "Color regions do not fill the face. Adjust the outline."
    );
    result.report = report;
    Ok(result)
}
