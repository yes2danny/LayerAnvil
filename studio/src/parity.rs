//! Public synthetic projects and STL hashes captured from the previous
//! 08O Windows portable build. No printer profiles, drafts or device IDs.
use super::*;
use flate2::read::GzDecoder;
use std::io::{Cursor, Read};
use zip::ZipArchive;

// In JSON, e.g. 4 and 4.0 specify the same distance. Normalize representation
// only. Every numeric value must still be equal, without a tolerance.
fn numbers(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(numbers),
        Value::Object(m) => m.values_mut().for_each(numbers),
        Value::Number(n)
            if n.is_f64()
                && n.as_f64()
                    .is_some_and(|x| x.fract() == 0. && x.abs() < 9e15) =>
        {
            *v = json!(n.as_f64().unwrap() as i64);
        }
        _ => {}
    }
}
fn fixtures() -> Result<Value> {
    let data = include_bytes!("../tests/08o.json.gz");
    Ok(serde_json::from_reader(GzDecoder::new(&data[..]))?)
}

#[test]
#[cfg_attr(
    not(all(windows, target_arch = "x86_64")),
    ignore = "Exact binary golden files were generated on Windows x64"
)]
fn printed_geometry_08o() -> Result<()> {
    let cases = fixtures()?;
    let mut count = 0;
    for (name, test) in cases.as_object().unwrap() {
        let (report, archive) = command(&test["project"], test["format"].as_str().unwrap())
            .with_context(|| name.to_owned())?;
        let mut contents = ZipArchive::new(Cursor::new(archive))?;
        let expected = test["stls"].as_object().unwrap();
        assert_eq!(
            contents
                .file_names()
                .filter(|name| name.ends_with(".stl"))
                .count(),
            expected.len(),
            "{name}"
        );
        for (file, expected) in expected {
            let mut bytes = vec![];
            contents.by_name(file)?.read_to_end(&mut bytes)?;
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                expected.as_str().unwrap(),
                "{name}/{file}"
            );
            assert!(
                mesh::check(&mesh::read(&bytes)?)?.3,
                "{name}/{file} must have consistent winding and positive, closed volume"
            );
            count += 1;
        }
        let mut checks: Value = serde_json::from_reader(contents.by_name("checks.json")?)?;
        let mut reference = test["checks"].clone();
        numbers(&mut checks);
        numbers(&mut reference);
        assert_eq!(checks, reference, "{name} print measurements");
        if let Some(ids) = test.get("ids") {
            let regions = report["precision"]["regions"].as_array().unwrap();
            let after: Vec<_> = regions
                .iter()
                .map(|v| json!([v["id"], v["color"]]))
                .collect();
            assert_eq!(&json!(after), ids, "{name} recolorable detail");
        }
    }
    assert_eq!(count, 100);
    Ok(())
}

#[test]
fn archive_has_tree_and_horn_rules() -> Result<()> {
    let p = &fixtures()?["creature"]["project"];
    let (report, bytes) = command(p, "plate")?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut xml = String::new();
    archive
        .by_name("Metadata/model_settings.config")?
        .read_to_string(&mut xml)?;
    let doc = roxmltree::Document::parse(&xml)?;
    let value = |key| {
        doc.descendants()
            .find(|n| n.attribute("key") == Some(key))
            .and_then(|n| n.attribute("value"))
    };
    assert_eq!(value("support_type"), Some("tree(auto)"));
    for key in [
        "support_remove_small_overhang",
        "support_critical_regions_only",
        "support_on_build_plate_only",
        "bridge_no_support",
    ] {
        assert_eq!(value(key), Some("0"));
    }
    assert_eq!(value("wall_generator"), Some("classic"));
    assert_eq!(report["supports"]["faces"], 7266);
    Ok(())
}

#[test]
fn all_products_export_from_one_source() -> Result<()> {
    let p = &fixtures()?["badge"]["project"];
    let (_, bytes) = command(p, "collection")?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let reports: Value = serde_json::from_reader(archive.by_name("collection.json")?)?;
    assert_eq!(reports.as_object().unwrap().len(), 8);
    for (kind, v) in reports.as_object().unwrap() {
        assert_eq!(v["issue"], "", "{kind} {v}");
        archive.by_name(&format!("{kind}/{kind}.stl"))?;
        archive.by_name(&format!("{kind}/{kind}.3mf"))?;
    }
    Ok(())
}

#[test]
fn invalid_mesh_cannot_be_exported() -> Result<()> {
    let mut p = fixtures()?["Star"]["project"]["settings"]["source"].clone();
    let items = p["settings"]["items"].as_array_mut().unwrap();
    let mut duplicate = items[0].clone();
    duplicate["pos"][0] = json!(100.);
    items.push(duplicate);
    let m = build(&p)?;
    assert_ne!(m.report["issue"], "");
    for format in ["plate", "bundle", "stl"] {
        assert!(export(&p, &m, format).is_err())
    }
    Ok(())
}
