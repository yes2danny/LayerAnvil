//! Orbit v1 project, deterministic maze, printable fit check and puzzle kit.
mod cad;
mod maze;
mod shuffle;
mod spoiler;

use std::collections::BTreeMap;

use anyhow::{ensure, Context, Result};
use manifold3d::Manifold;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{geometry::solid_to_mesh, mesh, Model, Part};
use cad::Design;
pub use maze::{action, extend, finish, hint, move_count, step, Cell, Edge};
use maze::{runs, Maze};

// The alphabetical field order and trailing LF participate in the project ID.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Project {
    #[serde(default = "default_diameter")]
    diameter: u32,
    #[serde(default = "default_finish")]
    finish: String,
    gap: f64,
    #[serde(default)]
    initials: String,
    level: String,
    route: Option<Vec<Cell>>,
    seed: u32,
    #[serde(default = "default_version")]
    version: u32,
}

fn default_diameter() -> u32 {
    66
}
fn default_finish() -> String {
    "orbit".into()
}
fn default_version() -> u32 {
    1
}

impl Project {
    fn parse(input: &Value) -> Result<(Self, Maze)> {
        ensure!(input.is_object(), "Choose a LayerAnvil project JSON file.");
        let p = Self::deserialize(input).context("Choose a LayerAnvil project JSON file.")?;
        ensure!(p.version == 1, "Unsupported project version.");
        ensure!(
            p.seed <= 999_999_999,
            "Choose a seed between 0 and 999999999."
        );
        ensure!(
            (0.25..=0.55).contains(&p.gap),
            "Use a radial gap of 0.25–0.55 mm."
        );
        ensure!(
            matches!(p.diameter, 54 | 66 | 84)
                && matches!(p.finish.as_str(), "orbit" | "plain" | "solar"),
            "Unsupported size or finish."
        );
        ensure!(
            p.initials.len() <= 3
                && p.initials
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()),
            "Use up to three letters A–Z or digits."
        );
        let maze = Maze::generate(p.seed, &p.level, p.route.as_deref())?;
        Ok((p, maze))
    }

    fn json_and_code(&self) -> Result<(Vec<u8>, String)> {
        let mut data = serde_json::to_vec_pretty(self)?;
        data.push(b'\n');
        let code = format!("{:X}", Sha256::digest(&data))[..8].to_owned();
        Ok((data, code))
    }
}

fn rounded(x: f64) -> f64 {
    (x * 100.).round_ties_even() / 100.
}

struct Plate {
    parts: Vec<Part>,
    files: BTreeMap<String, Vec<u8>>,
    report: Value,
}

fn make_plate(name: &str, d: &Design<'_>) -> Result<Plate> {
    let (core, lid) = rayon::join(|| d.core(), || d.printable_lid());
    let mut report = d.verify(&core)?;
    let mut files = BTreeMap::new();
    let mut parts = Vec::with_capacity(2);
    for (key, color, solid) in [("core", "#277F7A", core), ("lid", "#D88548", lid?)] {
        let part = format!("{name}-{key}");
        let mesh = validate_solid(&solid).with_context(|| format!("Checking {part}"))?;
        let bytes = mesh::write(&mesh)?;
        let readback = mesh::read(&bytes)?;
        let (_, _, volume, valid) = mesh::check(&readback)?;
        ensure!(
            valid && (volume - solid.volume()).abs() <= 0.05,
            "STL validation failed on {part}"
        );
        report[key] = json!({"triangles":readback.faces.len(),"solid_cm3":rounded(volume/1000.)});
        files.insert(format!("{part}.stl"), bytes);
        parts.push(Part {
            name: part,
            color: color.to_owned(),
            mesh,
        });
    }
    files.insert(format!("{name}.3mf"), crate::plate(&parts)?);
    Ok(Plate {
        parts,
        files,
        report,
    })
}

fn validate_solid(solid: &Manifold) -> Result<crate::Mesh> {
    solid.status()?;
    ensure!(
        solid.decompose().len() == 1,
        "Expected one valid solid per part."
    );
    let mesh = solid_to_mesh(solid)?;
    ensure!(
        mesh::check(&mesh)?.3 && mesh.bounds()[0][2].abs() <= 1e-8,
        "Invalid solid or build orientation."
    );
    Ok(mesh)
}

/// Keep the native part coordinates for game play and exports. Only the
/// combined preview gets the plate's side-by-side spacing, centered on zero.
fn arrange(model: &mut Model, diameter: u32) {
    let spacing = (diameter as f64 + 10.).max(76.);
    for (i, p) in model.parts.iter().enumerate() {
        let offset = model.mesh.vertices.len() as u32;
        let x = spacing * (i as f64 - 0.5);
        model
            .mesh
            .vertices
            .extend(p.mesh.vertices.iter().map(|&[u, v, z]| [u + x, v, z]));
        model
            .mesh
            .faces
            .extend(p.mesh.faces.iter().map(|f| f.map(|n| n + offset)));
        model
            .colors
            .push((model.mesh.faces.len(), p.color.clone(), -1));
    }
}

pub fn build(project: &Value) -> Result<Model> {
    let (p, maze) = Project::parse(project)?;
    let (data, code) = p.json_and_code()?;
    let design = Design::new(&maze, &p);
    let (fit, puzzle) = rayon::join(
        || make_plate("01-fit", &Design::new(&Maze::coupon(), &p)),
        || make_plate("02-orbit", &design),
    );
    let (fit, puzzle) = (fit?, puzzle?);
    let moves = runs(&maze.path);
    let drops: usize = moves.iter().filter(|s| s.1 < 0).map(|s| s.2).sum();
    let mut report = json!({
        "seed":p.seed,"level":p.level,"radial_clearance_mm":p.gap,"code":code,
        "diameter_mm":p.diameter,"custom_route":p.route.is_some(),
        "grid_steps":maze.path.len()-1,"drops":drops,"dead_ends":maze.dead_ends(),
        "height_mm":rounded(design.top),"cavity_diameter_mm":2.*design.bore,
        "cavity_depth_mm":rounded(design.height-2.6),"moves":moves.len(),
        "plates":{"01-fit":fit.report,"02-orbit":puzzle.report}
    });
    let mut files = fit.files;
    files.extend(puzzle.files);
    files.insert("design.orbit.json".into(), data);
    files.insert("checks.json".into(), serde_json::to_vec_pretty(&report)?);
    files.insert(
        "SPOILER.html".into(),
        spoiler::card(&p, &maze, &code).into_bytes(),
    );
    files.insert(
        "SPOILER.txt".into(),
        spoiler::guide(&p, &maze, &code).into_bytes(),
    );
    files.insert("LICENSE".into(), include_bytes!("../../LICENSE").to_vec());
    files.insert(
        "PRINT.md".into(),
        include_bytes!("../../docs/PRINT.md").to_vec(),
    );
    files.insert(
        "CC-BY-NC-SA-4.0.txt".into(),
        include_bytes!("../../LICENSES/CC-BY-NC-SA-4.0.txt").to_vec(),
    );
    report["rows"] = json!(maze.rows);
    report["path"] = json!(maze.path);
    report["edges"] = json!(maze.edges);
    report["project"] = json!(p);
    let mut model = Model {
        files,
        parts: puzzle.parts,
        report,
        ..Model::default()
    };
    arrange(&mut model, p.diameter);
    Ok(model)
}

#[cfg(test)]
mod tests;
