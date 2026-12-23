#![forbid(unsafe_code)]
#![cfg_attr(
    all(windows, not(debug_assertions), feature = "desktop"),
    windows_subsystem = "windows"
)]

mod archive;
mod catalog;
mod cuts;
mod deflate;
#[cfg(feature = "desktop")]
mod discover;
mod export;
mod geometry;
mod mesh;
mod orbit;
mod parallel;
mod plate;
mod recovery;
mod stl;
mod supports;
mod trace;
mod types;
#[cfg(feature = "desktop")]
mod ui;
mod xml;

use anyhow::{bail, ensure, Context, Result};
pub use archive::zip_files;
pub use cuts::cut;
pub use export::export;
pub use plate::plate;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, time::Instant};
pub use types::*;
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn round(v: f64, scale: f64) -> f64 {
    (v * scale).round_ties_even() / scale
}

// Stable ASCII spelling protects existing project codes, including non-ASCII names.
fn recipe(project: &Value) -> Result<String> {
    use std::fmt::Write;
    let raw = serde_json::to_string(project)?;
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if c < '\u{007f}' {
            out.push(c)
        } else {
            for u in c.encode_utf16(&mut [0; 2]) {
                write!(out, "\\u{u:04x}")?;
            }
        }
    }
    Ok(out)
}
pub fn build(project: &Value) -> Result<Model> {
    if project.get("kind").is_none() {
        return orbit::build(project);
    }
    let mut model = geometry::build(project)?;
    let key = recipe(project)?;
    let report = &mut model.report;
    let data = mesh::write(&model.mesh)?;
    let actual = mesh::read(&data)?;
    let (closed, _, v, ok) = mesh::check(&actual)?;
    let volume = report["volume_mm3"]
        .as_f64()
        .context("Missing CAD volume")?;
    let dimensions = actual.size();
    let issue = if report["shells"] != 1 {
        format!(
            "{} separate shells. Overlap the solids or open enclosed cavities before exporting.",
            report["shells"]
        )
    } else if !ok || (v - volume).abs() > 0.01 + 1e-5 * volume {
        "Mesh check failed. Offset touching faces slightly and try again.".into()
    } else if dimensions.iter().any(|&d| d > 220.) {
        "Reduce the largest dimension to 220 mm for the standard plate.".into()
    } else if dimensions.iter().any(|&d| d < 0.4) {
        "Increase thickness to at least 0.4 mm.".into()
    } else {
        String::new()
    };
    report["code"] = json!(format!("{:X}", Sha256::digest(key.as_bytes()))[..8]);
    report["dimensions"] = json!(dimensions.map(|v| round(v, 100.)));
    report["solid_cm3"] = json!(round(v / 1000., 100.));
    report["triangles"] = json!(actual.faces.len());
    report["watertight"] = json!(closed);
    report["issue"] = json!(issue);
    if supports::enabled(project) && issue.is_empty() {
        report["supports"] = supports::survey(project, &actual);
    }
    // Face order stays intact, so picks, surface RGB and masks refer to the exported triangles.
    model.mesh = actual;
    model.checked_stl = data;
    Ok(model)
}

fn load(path: &Path) -> Result<Value> {
    ensure!(
        fs::metadata(path)?.len() <= 12_000_000,
        "Project exceeds 12 MB"
    );
    Ok(serde_json::from_str(
        fs::read_to_string(path)?.trim_start_matches('\u{feff}'),
    )?)
}
fn command(project: &Value, format: &str) -> Result<(Value, Vec<u8>)> {
    let m = if let Some(original) = project
        .get("project")
        .filter(|_| project.get("mode").is_some())
    {
        let axis = match project["axis"].as_str() {
            Some("x") => 0,
            Some("y") => 1,
            Some("z") => 2,
            Some("auto") => 3,
            _ => bail!("Invalid cut axis"),
        };
        let d = match project.get("distance") {
            Some(v) => v
                .as_f64()
                .filter(|x| *x > 0.)
                .context("Invalid cut position")?,
            None => 0.,
        };
        cut(
            original,
            &build(original)?,
            project["mode"].as_str().context("Invalid cut mode")?,
            axis,
            d,
            project["view"].as_str().unwrap_or("cut"),
        )?
    } else {
        build(project)?
    };
    let bytes = if format == "report" {
        serde_json::to_vec_pretty(&m.report)?
    } else {
        export(project, &m, format)?
    };
    Ok((m.report, bytes))
}
fn run() -> Result<()> {
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(parallel::limit(None))
        .build_global();
    let mut args = env::args().skip(1);
    let (mut project, mut format, mut out, mut rounds) = (None, None, None, 0usize);
    let mut companion = false;
    while let Some(a) = args.next() {
        let mut param = || {
            args.next()
                .with_context(|| format!("Missing argument for {a}"))
        };
        match a.as_str() {
            "--version" => {
                println!("LayerAnvil {VERSION} • build 08P");
                return Ok(());
            }
            "--help" => {
                println!("LayerAnvil {VERSION} • build 08P\n--project FILE [--format report|stl|plate|ams|bundle|collection|kit|box|fit|card --out FILE] [--benchmark N]\n--discover [--companion] | --stop-companion");
                return Ok(());
            }
            "--project" => project = Some(load(Path::new(&param()?))?),
            "--discover" => project = Some(json!({"kind":"discover"})),
            "--companion" => companion = true,
            #[cfg(feature = "desktop")]
            "--stop-companion" => return discover::stop(),
            "--screenshot" => env::set_var("LAYERANVIL_SCREENSHOT", param()?),
            "--format" => format = Some(param()?),
            "--out" => out = Some(param()?),
            "--benchmark" => {
                rounds = param()?.parse()?;
                ensure!((1..=1000).contains(&rounds), "Choose 1 to 1000 rounds");
            }
            _ if a.ends_with(".json") => project = Some(load(Path::new(&a))?),
            _ => bail!("Unknown option {a}"),
        }
    }
    if format.is_some() || rounds > 0 {
        let p = project.context("Choose a project file")?;
        let fmt = format.as_deref().unwrap_or("plate");
        let (report, bytes) = command(&p, fmt)?;
        let mut times = vec![];
        for _ in 0..rounds {
            let start = Instant::now();
            let (_, product) = command(&p, fmt)?;
            times.push(start.elapsed().as_secs_f64() * 1000.);
            ensure!(bytes == product, "Output changed between repeated exports");
        }
        if let Some(path) = out {
            fs::write(path, &bytes)?;
        } else {
            ensure!(
                fmt == "report" || rounds > 0,
                "Choose a destination with --out"
            );
        }
        if rounds > 0 {
            println!(
                "{}",
                json!({"ms":times,"threads":parallel::limit(None),"format":fmt,"bytes":bytes.len(),"report":report})
            );
        } else if fmt == "report" {
            println!("{report}");
        }
        return Ok(());
    }
    ensure!(out.is_none(), "Choose an output format");
    #[cfg(feature = "desktop")]
    {
        let _guard = companion.then(discover::companion).and_then(|r| r.ok());
        ui::run(project)
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = companion;
        bail!("Use --project and --format for a headless build")
    }
}
fn main() {
    if let Err(err) = run() {
        eprintln!("{err:#}");
        #[cfg(feature = "desktop")]
        if std::env::args().len() == 1 {
            rfd::MessageDialog::new()
                .set_title("LayerAnvil")
                .set_description(format!("{err:#}"))
                .show();
        }
        std::process::exit(1)
    }
}

#[cfg(test)]
mod parity;
