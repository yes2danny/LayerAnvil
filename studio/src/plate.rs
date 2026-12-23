use crate::{catalog, mesh, xml, zip_files, Part};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt::Write;
const XML: &str = "<?xml version='1.0' encoding='utf-8'?>\n";
const CORE: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
const ID: &str = "1 0 0 0 1 0 0 0 1";
const PLACE: &str = "1 0 0 0 1 0 0 0 1 128 128 0";
type Files = BTreeMap<String, Vec<u8>>;

fn escape(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn rel(id: &str, target: &str) -> Vec<u8> {
    format!(r#"{XML}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="{id}" Target="/{target}" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel" /></Relationships>"#).into_bytes()
}
fn headers(config: bool) -> Files {
    let extra = if config {
        r#"<Default Extension="config" ContentType="application/octet-stream" />"#
    } else {
        ""
    };
    let types = format!(
        r#"{XML}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml" /><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml" />{extra}</Types>"#
    );
    Files::from([
        ("[Content_Types].xml".into(), types.into_bytes()),
        ("_rels/.rels".into(), rel("rel0", "3D/3dmodel.model")),
    ])
}
fn meta(dst: &mut String, key: &str, value: &str) {
    write!(
        dst,
        r#"<metadata key="{}" value="{}" />"#,
        escape(key),
        escape(value)
    )
    .unwrap()
}
fn geometry(out: &mut String, p: &Part) -> Result<()> {
    let (v, f) = p.mesh.packed();
    ensure!(
        !v.is_empty()
            && !f.is_empty()
            && p.mesh
                .faces
                .iter()
                .flatten()
                .all(|&i| (i as usize) < p.mesh.vertices.len()),
        "Invalid 3MF part"
    );
    out.push_str(&xml::encode(&v, &f));
    Ok(())
}
pub fn plate(parts: &[Part]) -> Result<Vec<u8>> {
    make(parts, false, &Value::Null)
}

pub fn make(parts: &[Part], layered: bool, settings: &Value) -> Result<Vec<u8>> {
    ensure!(
        !parts.is_empty() && (settings.is_null() || (parts.len() == 1 && !layered)),
        "Invalid plate layout"
    );
    let mut files = headers(!settings.is_null());
    let mut model = format!(r#"{XML}<model unit="millimeter" xmlns="{CORE}"><resources>"#);
    let mut build = String::new();
    let spacing = parts
        .iter()
        .map(|p| p.mesh.size()[0] + 10.)
        .fold(76., f64::max);
    let parent = parts.len() + 1;
    let materials = parent + 1;
    if layered {
        write!(model, r#"<basematerials id="{materials}">"#)?;
        for p in parts {
            write!(
                model,
                r#"<base name="{}" displaycolor="{}" />"#,
                escape(&p.name),
                escape(&p.color.to_uppercase())
            )?;
        }
        model.push_str("</basematerials>");
    }
    for (i, part) in parts.iter().enumerate() {
        let id = i + 1;
        write!(
            model,
            r#"<object id="{id}" type="model" name="{}""#,
            escape(&part.name)
        )?;
        if layered {
            write!(model, r#" pid="{materials}" pindex="{i}""#)?;
        } else {
            let x = 128. + spacing * (id as f64 - parent as f64 / 2.);
            write!(
                build,
                r#"<item objectid="{id}" transform="{ID} {x:?} 128 0" />"#
            )?;
        }
        model.push('>');
        geometry(&mut model, part)?;
        model.push_str("</object>");
    }
    if layered {
        write!(
            model,
            r#"<object id="{parent}" type="model" name="LayerAnvil"><components>"#
        )?;
        for i in 1..parent {
            write!(model, r#"<component objectid="{i}" />"#)?;
        }
        model.push_str("</components></object>");
        write!(build, r#"<item objectid="{parent}" transform="{PLACE}" />"#)?;
    }
    write!(model, "</resources><build>{build}</build></model>")?;
    files.insert("3D/3dmodel.model".into(), model.into_bytes());
    if let Some(settings) = settings.as_object() {
        let mut cfg = format!(r#"{XML}<config><object id="1">"#);
        meta(&mut cfg, "name", &parts[0].name);
        // Match the established Bambu object field order in saved plates.
        let fields = [
            "enable_support",
            "support_type",
            "support_remove_small_overhang",
            "support_critical_regions_only",
            "support_on_build_plate_only",
            "bridge_no_support",
            "tree_support_branch_diameter",
            "support_interface_spacing",
            "support_threshold_angle",
            "wall_generator",
        ];
        ensure!(
            settings.keys().all(|k| fields.contains(&k.as_str())),
            "Unknown object setting"
        );
        for k in fields {
            if let Some(v) = settings.get(k) {
                meta(&mut cfg, k, v.as_str().context("Invalid object settings")?);
            }
        }
        cfg.push_str("</object></config>");
        files.insert("Metadata/model_settings.config".into(), cfg.into_bytes());
    }
    zip_files(&files)
}
pub fn layers(parts: &[Part], expected: f64) -> Result<(Vec<Part>, Files)> {
    let mut total = 0.;
    let mut files = Files::new();
    let mut result = vec![];
    for (i, p) in parts.iter().enumerate() {
        let color = &p.color;
        ensure!(
            color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid filament color"
        );
        let name = format!("{:02}-{}", i + 1, &color[1..]);
        let bytes = mesh::write(&p.mesh)?;
        let m = mesh::read(&bytes)?;
        let (_, _, v, ok) = mesh::check(&m)?;
        ensure!(ok, "Check layer {name}. Simplify its color regions.");
        total += v;
        files.insert(format!("colors/{name}.stl"), bytes);
        result.push(Part {
            name,
            color: color.clone(),
            mesh: m,
        });
    }
    ensure!(
        !parts.is_empty() && (total - expected).abs() <= 0.03 + 1e-5 * expected,
        "Colors do not fill the model"
    );
    Ok((result, files))
}
pub fn ams(p: &Value, parts: &[Part], report: &Value) -> Result<Vec<u8>> {
    let mut colors = vec![];
    for part in parts {
        let c = part.color.to_uppercase();
        if !colors.contains(&c) {
            colors.push(c)
        }
    }
    ensure!(
        (1..=5).contains(&colors.len()),
        "Choose up to five colors, including the backing"
    );
    let dual = colors.len() == 5;
    let count = if dual { 5 } else { 4 };
    ensure!(
        (0..2).all(|i| report["dimensions"][i].as_f64().is_some_and(|v| v <= 150.)),
        "Reduce to 150 mm for tower clearance"
    );
    let mut cfg = catalog::read(
        if dual {
            "ams-profile-5.json"
        } else {
            "ams-profile.json"
        },
        8_000_000,
    )
    .context("Choose a local Bambu Studio PLA profile")?;
    ensure!(
        cfg["filament_colour"].as_array().map(Vec::len) == Some(count)
            && cfg["filament_type"] == json!(vec!["PLA"; count])
            && cfg["printable_area"] == json!(["0x0", "256x0", "256x256", "0x256"]),
        "Use a {count}-PLA profile with a 256 mm square plate"
    );
    let mut map = vec!["1"; 4];
    if dual {
        ensure!(
            cfg["printer_model"] == "Bambu Lab X2D"
                && cfg["nozzle_diameter"] == json!(["0.4", "0.4"])
                && cfg["filament_settings_id"].as_array().map(Vec::len) == Some(5),
            "Use an X2D profile with five PLA slots and two 0.4 mm nozzles"
        );
        map.push("2");
        cfg["filament_map_mode"] = json!("Manual");
        cfg["filament_map"] = json!(map);
        cfg["filament_nozzle_map"] = json!(map);
        cfg["filament_volume_map"] = json!(vec!["0"; count]);
    }
    if p["fineWalls"] == true && p["inlay"] == true {
        cfg["wall_generator"] = json!("arachne");
        for (k, max) in [
            ("gap_infill_speed", 50),
            ("top_surface_speed", 40),
            ("outer_wall_speed", 45),
        ] {
            if let Some(arr) = cfg[k].as_array_mut() {
                for x in arr {
                    if x.as_f64()
                        .or_else(|| x.as_str()?.parse().ok())
                        .context("Invalid speed")?
                        > max as f64
                    {
                        *x = json!(max.to_string());
                    }
                }
            }
        }
    }
    for (i, c) in colors.iter().enumerate() {
        cfg["filament_colour"][i] = json!(c);
    }
    cfg["filament_multi_colour"] = cfg["filament_colour"].clone();
    let name = format!(
        "LayerAnvil {}",
        p["product"].as_str().context("Missing product")?
    );
    let mut main = format!(
        r#"{XML}<model unit="millimeter" xmlns="{CORE}" requiredextensions="p" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06"><metadata name="Application">BambuStudio-02.09.02.65</metadata><metadata name="BambuStudio:3mfVersion">1</metadata><metadata name="Title">{}</metadata><resources><object id="1" type="model"><components>"#,
        escape(&name)
    );
    let mut geo = format!(r#"{XML}<model unit="millimeter" xmlns="{CORE}"><resources>"#);
    let mut opts = format!(r#"{XML}<config><object id="1">"#);
    meta(&mut opts, "name", &name);
    meta(&mut opts, "extruder", "1");
    let target = "3D/Objects/print.model";
    for (i, part) in parts.iter().enumerate() {
        let id = i + 2;
        let c = part.color.to_uppercase();
        write!(geo, r#"<object id="{id}" type="model">"#)?;
        geometry(&mut geo, part)?;
        geo.push_str("</object>");
        write!(
            main,
            r#"<component objectid="{id}" transform="{ID} 0 0 0" p:path="/{target}" />"#
        )?;
        write!(opts, r#"<part id="{id}" subtype="normal_part">"#)?;
        let title = if i == 0 {
            "Backing".to_owned()
        } else {
            format!("Detail {i}")
        };
        meta(&mut opts, "name", &format!("{title} {c}"));
        let slot = colors
            .iter()
            .position(|x| *x == c)
            .context("Missing filament")?
            + 1;
        meta(&mut opts, "extruder", &slot.to_string());
        meta(&mut opts, "matrix", "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1");
        write!(
            opts,
            r#"<mesh_stat face_count="{}" edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0" /></part>"#,
            part.mesh.faces.len()
        )?;
    }
    write!(
        main,
        r#"</components></object></resources><build><item objectid="1" printable="1" transform="{PLACE}" /></build></model>"#
    )?;
    geo.push_str("</resources><build /></model>");
    opts.push_str("</object><plate>");
    for (k, v) in [
        ("plater_id", "1"),
        ("plater_name", name.as_str()),
        ("locked", "false"),
        ("filament_map_mode", "Manual"),
        ("filament_maps", &map.join(" ")),
        ("filament_volume_maps", &vec!["0"; count].join(" ")),
    ] {
        meta(&mut opts, k, v);
    }
    opts.push_str("<model_instance>");
    for (k, v) in [
        ("object_id", "1"),
        ("instance_id", "0"),
        ("identify_id", "1"),
    ] {
        meta(&mut opts, k, v);
    }
    write!(
        opts,
        r#"</model_instance></plate><assemble><assemble_item object_id="1" instance_id="0" offset="0 0 0" transform="{PLACE}" /></assemble></config>"#
    )?;
    let mut files = headers(true);
    files.insert("3D/3dmodel.model".into(), main.into_bytes());
    files.insert(target.into(), geo.into_bytes());
    files.insert("3D/_rels/3dmodel.model.rels".into(), rel("rel-1", target));
    files.insert("Metadata/model_settings.config".into(), opts.into_bytes());
    files.insert(
        "Metadata/project_settings.config".into(),
        serde_json::to_vec_pretty(&cfg)?,
    );
    zip_files(&files)
}
