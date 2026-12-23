//! Read only bounded Bambu settings. Never decompress model geometry, toolpaths,
//! thumbnails or profiles outside the two allowed archive members.
use anyhow::{bail, ensure, Context, Result};
use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use zip::{CompressionMethod, ZipArchive};

const MAX_PROJECT: u64 = 64 * 1024 * 1024;
const MAX_METADATA: u64 = 1024 * 1024;
const PROJECT: &str = "Metadata/project_settings.config";
const OBJECTS: &str = "Metadata/model_settings.config";

pub(super) const FIELDS: [(&str, &str); 16] = [
    ("printer_settings_id", "Source printer"),
    ("nozzle_diameter", "Nozzle (mm)"),
    ("curr_bed_type", "Build plate"),
    ("filament_type", "Filaments"),
    ("layer_height", "Layer height (mm)"),
    ("wall_loops", "Walls"),
    ("sparse_infill_density", "Infill"),
    ("enable_support", "Supports"),
    ("support_type", "Support style"),
    ("support_remove_small_overhang", "Skip small overhangs"),
    ("support_critical_regions_only", "Critical regions only"),
    ("support_on_build_plate_only", "Build plate only"),
    ("bridge_no_support", "Skip bridges"),
    ("tree_support_branch_diameter", "Branch diameter (mm)"),
    ("support_interface_spacing", "Contact spacing (mm)"),
    ("support_threshold_angle", "Threshold angle (degrees)"),
];

pub(super) fn flag(key: &str) -> bool {
    matches!(
        key,
        "enable_support"
            | "support_remove_small_overhang"
            | "support_critical_regions_only"
            | "support_on_build_plate_only"
            | "bridge_no_support"
    )
}

pub(super) fn warning(key: &str, value: &str) -> bool {
    flag(key) && value == if key == "enable_support" { "0" } else { "1" }
}

fn value(key: &str, v: &Value) -> Option<String> {
    let raw = match v {
        Value::String(s) => s.to_owned(),
        Value::Bool(_) | Value::Number(_) => v.to_string(),
        _ => return None,
    };
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if flag(key) {
        if s == "1" || s.eq_ignore_ascii_case("true") {
            return Some("1".into());
        }
        if s == "0" || s.eq_ignore_ascii_case("false") {
            return Some("0".into());
        }
    }
    Some(s.chars().take(100).collect())
}

fn display(key: &str, v: &Value) -> Option<String> {
    let Some(items) = v.as_array() else {
        return value(key, v);
    };
    let mut parts: Vec<_> = items
        .iter()
        .take(32)
        .map(|x| value(key, x).unwrap_or_else(|| "?".into()))
        .collect();
    if parts.len() < items.len() {
        parts.push(format!("(+{} more)", items.len() - parts.len()));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

// serde_json normally resolves duplicate keys to the last value. Detect
// conflicts before displaying a nozzle, filament or support setting.
struct Unique(Value);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct ReadValue;
        impl<'de> Visitor<'de> for ReadValue {
            type Value = Unique;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("Bambu project settings")
            }
            fn visit_bool<E>(self, v: bool) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_str<E>(self, v: &str) -> Result<Unique, E> {
                Ok(Unique(v.into()))
            }
            fn visit_unit<E>(self) -> Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Unique, A::Error> {
                let mut arr = vec![];
                while let Some(Unique(v)) = seq.next_element()? {
                    arr.push(v);
                }
                Ok(Unique(Value::Array(arr)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Unique, A::Error> {
                let mut result = serde_json::Map::new();
                while let Some((key, Unique(v))) = map.next_entry::<String, Unique>()? {
                    if result.insert(key, v).is_some() {
                        return Err(de::Error::custom(
                            "Duplicate field in project settings. Check the file in the slicer.",
                        ));
                    }
                }
                Ok(Unique(result.into()))
            }
        }
        d.deserialize_any(ReadValue)
    }
}

fn object_values(source: &str) -> Result<Vec<Value>> {
    ensure!(
        !source.contains("<!DOCTYPE") && !source.contains('\0'),
        "Unsupported XML in object settings."
    );
    let doc = roxmltree::Document::parse(source).context("Could not read 3MF object settings.")?;
    let mut rows = Vec::new();
    let mut collect =
        |node: roxmltree::Node<'_, '_>, obj: &str, part: Option<String>| -> Result<()> {
            let mut values = json!({});
            for attr in node.children().filter(|n| n.has_tag_name("metadata")) {
                let Some(k) = attr.attribute("key") else {
                    continue;
                };
                if !FIELDS[7..].iter().any(|&(key, _)| key == k) {
                    continue;
                }
                let v = attr
                    .attribute("value")
                    .and_then(|s| value(k, &json!(s)))
                    .context("Missing or conflicting object support settings.")?;
                ensure!(
                    values[k].is_null() || values[k] == v,
                    "Missing or conflicting object support settings."
                );
                values[k] = v.into();
            }
            if values != json!({}) {
                ensure!(
                    rows.len() < 100,
                    "More than 100 support overrides. Review this project in the slicer."
                );
                let mut row = json!({"object":obj,"values":values});
                if let Some(id) = part {
                    row["part"] = id.into();
                }
                rows.push(row);
            }
            Ok(())
        };
    fn id(node: roxmltree::Node<'_, '_>, index: usize) -> String {
        node.attribute("id")
            .map(|s| s.chars().take(24).collect())
            .unwrap_or_else(|| (index + 1).to_string())
    }
    for (i, obj) in doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("object"))
        .enumerate()
    {
        let object_id = id(obj, i);
        collect(obj, &object_id, None)?;
        for (j, part) in obj
            .children()
            .filter(|n| n.has_tag_name("part"))
            .enumerate()
        {
            collect(part, &object_id, Some(id(part, j)))?;
        }
    }
    Ok(rows)
}

fn settings<R: Read + Seek>(zip: &mut ZipArchive<R>, index: usize) -> Result<String> {
    let entry = zip
        .by_index(index)
        .context("Could not read these 3MF project settings.")?;
    ensure!(
        entry.size() <= MAX_METADATA
            && entry.compressed_size() <= MAX_METADATA
            && !entry.encrypted()
            && matches!(
                entry.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            ),
        "Unsupported or oversized project settings."
    );
    let mut bytes = vec![];
    entry
        .take(MAX_METADATA + 1)
        .read_to_end(&mut bytes)
        .context("Could not read these 3MF project settings.")?;
    ensure!(
        bytes.len() as u64 <= MAX_METADATA,
        "Unsupported or oversized project settings."
    );
    Ok(std::str::from_utf8(&bytes)?
        .trim_start_matches('\u{feff}')
        .to_owned())
}

// zip 2 indexes records by filename, collapsing exact duplicates. Check the
// record count against the original directory without opening any geometry.
fn check_record_count(reader: &mut (impl Read + Seek), start: u64, count: usize) -> Result<()> {
    reader.seek(SeekFrom::Start(start))?;
    for _ in 0..count {
        let mut header = [0u8; 46];
        reader.read_exact(&mut header)?;
        ensure!(
            header[..4] == *b"PK\x01\x02",
            "Invalid 3MF central directory."
        );
        let len = |pos: usize| i64::from(u16::from_le_bytes([header[pos], header[pos + 1]]));
        reader.seek(SeekFrom::Current(len(28) + len(30) + len(32)))?;
    }
    let mut tag = [0u8; 4];
    reader.read_exact(&mut tag)?;
    ensure!(
        tag != *b"PK\x01\x02",
        "Expected exactly one copy of each project settings file."
    );
    Ok(())
}

pub(super) fn review(reader: &mut (impl Read + Seek)) -> Result<Value> {
    ensure!(
        (1..=MAX_PROJECT).contains(&reader.seek(SeekFrom::End(0))?),
        "Choose a 3MF up to 64 MiB."
    );
    let mut archive =
        ZipArchive::new(&mut *reader).context("Could not read these 3MF project settings.")?;
    let (mut model, mut project, mut objects) = (false, None, None);
    for (i, name) in archive.file_names().enumerate() {
        let name = name.to_ascii_lowercase();
        if name.ends_with(".gcode") || name.ends_with(".bgcode") {
            bail!("Already sliced. Choose the original project 3MF.");
        }
        model |= name.starts_with("3d/") && name.ends_with(".model");
        let slot = if name.eq_ignore_ascii_case(PROJECT) {
            &mut project
        } else if name.eq_ignore_ascii_case(OBJECTS) {
            &mut objects
        } else {
            continue;
        };
        ensure!(
            slot.replace(i).is_none(),
            "Expected exactly one copy of each project settings file."
        );
    }
    ensure!(model, "This archive has no 3MF model.");
    let overrides = if let Some(i) = objects {
        object_values(&settings(&mut archive, i)?)?
    } else {
        vec![]
    };
    ensure!(
        project.is_some() || !overrides.is_empty(),
        "No Bambu settings found. Choose a print profile 3MF."
    );
    let profile = if let Some(i) = project {
        serde_json::from_str::<Unique>(&settings(&mut archive, i)?)?.0
    } else {
        json!({})
    };
    ensure!(profile.is_object(), "Expected Bambu project settings.");
    let (start, count) = (archive.central_directory_start(), archive.len());
    drop(archive);
    check_record_count(reader, start, count)?;
    let mut result = json!({"objects":overrides});
    for (key, _) in FIELDS {
        result[key] = json!(display(key, &profile[key]));
    }
    Ok(result)
}
