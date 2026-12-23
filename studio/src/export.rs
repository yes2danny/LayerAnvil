use crate::{build, plate, zip_files, Model, Part};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt::Write;

fn guide(title: &str, report: &Value) -> String {
    let code = report["code"].as_str().unwrap_or("");
    let mut text=format!("LayerAnvil / {title} / {code}\n\nThe main STL and {title}.3mf contain the same solid in millimetres for a single filament. No printer or filament profile is included.\n");
    text.push_str(match title{
        "figure"=>"Print upright. Check base contact and add supports for overhangs. Colors are for preview.",
        "standee"=>"Print upright on the foot with supports for the lower edges and floating details. Colors are for preview.",
        "cutter"=>"Print wide flange down. Use for crafts such as modeling clay.",
        "stamp"=>"Print flat back down. The stamping face is already mirrored.",
        "keychain" if report["kind"]=="keychain"=>"Print flat with the text facing up. Try a filament swap above the base for raised letters. Test the fit of the ring.",
        "keychain"=>"Print flat back down. Test the split ring and check the joint.",
        "necklace"=>"Print flat back down. Test both holes before fitting jump rings.",
        "magnet"=>"Pocket faces the bed. Check bridging and test fit the magnet before securing it.",
        "badge"=>"Print flat back down. Attach your own pin or adhesive to the back.",
        "creature"=>"Print upright on the plinth. Check the paws, nose, cheeks and ears. Use tree supports where needed.",
        "builder"=>"Check bed contact, overhangs, supports and clearances before printing.",
        _=>"Print flat back down. Fine details depend on the image sampling grid and nozzle width."
    });
    if let Some(desc) = report["supports"]["description"].as_str() {
        write!(text,"\nOpen {title}.3mf in Bambu Studio to request automatic tree supports. {desc} Slice upright. Check the support paths under projecting details in Preview. For STL or slicers that ignore object settings, enable supports manually. Remove supports carefully after printing.").unwrap();
        if report["supports"]["settings"]["wall_generator"] == "classic" {
            text.push_str(" Use Classic walls to keep the horn tip layers continuous.");
        }
    }
    if let Some(steps) = report["steps"].as_array().filter(|a| !a.is_empty()) {
        text.push_str("\n\nFor multicolor, open layered.3mf as one assembly or import colors/*.stl together as parts of one object. Keep their coordinates.\n");
        if report["inlay"] == true {
            text.push_str("The main STL contains only the fused outline.\n");
            if steps.iter().any(|s| s["internal"] == true) {
                text.push_str(
                    "Keep the hidden 0.4 mm undercoat in place. It uses the lightest face color.\n",
                );
            }
            let mut unique = vec![];
            for s in steps {
                let color = s["color"].as_str().unwrap_or("").to_uppercase();
                if !unique.contains(&color) {
                    writeln!(text, "Filament {}  {color}", unique.len() + 1).unwrap();
                    unique.push(color);
                }
            }
        } else {
            text.push_str("For manual swaps, change filament before each band. Layer numbers assume 0.20 mm layers including the first.\n");
            for (i, s) in steps.iter().enumerate() {
                let z = s["from_mm"].as_f64().unwrap_or(0.);
                let end = s["to_mm"].as_f64().unwrap_or(0.);
                let step = z * 5.;
                let layer = if (step - step.round()).abs() < 1e-4 {
                    format!("layer {}", step.round() as u32 + 1)
                } else {
                    "align layers in slicer".into()
                };
                writeln!(
                    text,
                    "{:02}  {}  {z:.2} to {end:.2} mm   {layer}",
                    i + 1,
                    s["color"].as_str().unwrap_or("")
                )
                .unwrap();
            }
        }
    }
    text.push_str("\n\nOpen design.forge.json to edit. It includes sampled artwork and imported models. Check before sharing. Physical fit, durability and print quality require testing.\n");
    text
}
fn collection(project: &Value) -> Result<Vec<u8>> {
    ensure!(project["kind"] == "product", "Choose a source first.");
    let mut files = BTreeMap::new();
    let mut report = json!({});
    for name in [
        "keychain", "badge", "magnet", "necklace", "stamp", "cutter", "standee", "figure",
    ] {
        let mut doc = project.clone();
        doc["settings"]["product"] = json!(name);
        match build(&doc).and_then(|m| bundle(&doc, &m)) {
            Ok(items) => {
                report[name] = serde_json::from_slice(&items["checks.json"])?;
                for (path, data) in items {
                    files.insert(format!("{name}/{path}"), data);
                }
            }
            Err(e) => report[name] = json!({"skipped":e.to_string()}),
        }
    }
    ensure!(
        !files.is_empty(),
        "No product passed print checks. {report}"
    );
    files.insert(
        "collection.json".into(),
        serde_json::to_vec_pretty(&report)?,
    );
    zip_files(&files)
}
fn ready(model: &Model) -> Result<()> {
    let issue = model.report["issue"].as_str().unwrap_or("");
    ensure!(issue.is_empty(), "{issue}");
    Ok(())
}
fn main_part(m: &Model) -> Result<Part> {
    ensure!(
        !m.checked_stl.is_empty(),
        "The model needs a print check first"
    );
    let name = m.report["product"]
        .as_str()
        .or(m.report["kind"].as_str())
        .context("Missing model type")?;
    Ok(Part {
        name: name.into(),
        mesh: m.mesh.clone(),
        color: String::new(),
    })
}
fn bundle(project: &Value, m: &Model) -> Result<BTreeMap<String, Vec<u8>>> {
    ready(m)?;
    let stl = m.checked_stl.clone();
    let part = main_part(m)?;
    let title = part.name.clone();
    let plate = plate::make(&[part], false, &m.report["supports"]["settings"])?;
    let mut report = m.report.clone();
    for key in ["precision", "supports", "volume_mm3"] {
        report.as_object_mut().unwrap().remove(key);
    }
    let mut files = BTreeMap::from([
        (format!("{title}.stl"), stl),
        (format!("{title}.3mf"), plate),
        (
            "design.forge.json".into(),
            crate::recipe(project)?.into_bytes(),
        ),
        ("checks.json".into(), serde_json::to_vec_pretty(&report)?),
        ("PRINT.txt".into(), guide(&title, &m.report).into_bytes()),
        ("LICENSE".into(), include_bytes!("../../LICENSE").to_vec()),
        (
            "LICENSES/CC-BY-NC-SA-4.0.txt".into(),
            include_bytes!("../../LICENSES/CC-BY-NC-SA-4.0.txt").to_vec(),
        ),
    ]);
    if !m.parts.is_empty() {
        let (parts, extra) = plate::layers(
            &m.parts,
            m.report["volume_mm3"].as_f64().context("Missing volume")?,
        )?;
        files.extend(extra);
        files.insert(
            "layered.3mf".into(),
            plate::make(&parts, true, &Value::Null)?,
        );
    }
    Ok(files)
}
pub fn export(project: &Value, m: &Model, format: &str) -> Result<Vec<u8>> {
    if format == "collection" {
        return collection(project);
    }
    ready(m)?;
    if !m.files.is_empty() {
        let path = match format {
            "kit" | "bundle" | "cut-export" => return zip_files(&m.files),
            "fit" => "01-fit.3mf",
            "box" | "plate" => "02-orbit.3mf",
            "card" => "SPOILER.html",
            other => other,
        };
        return m.files.get(path).cloned().context("Unknown kit file");
    }
    match format {
        "stl" => {
            ensure!(!m.checked_stl.is_empty(), "Missing checked STL");
            Ok(m.checked_stl.clone())
        }
        "bundle" => zip_files(&bundle(project, m)?),
        "plate" | "ams" if format == "ams" || m.report["inlay"] == true => {
            let (parts, _) = plate::layers(
                &m.parts,
                m.report["volume_mm3"].as_f64().context("Missing volume")?,
            )?;
            if format == "ams" {
                plate::ams(&project["settings"], &parts, &m.report)
            } else {
                plate::make(&parts, true, &Value::Null)
            }
        }
        "plate" => plate::make(&[main_part(m)?], false, &m.report["supports"]["settings"]),
        _ => bail!("Unknown export format"),
    }
}
