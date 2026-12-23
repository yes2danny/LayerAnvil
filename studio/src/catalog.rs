//! Match portable installations by resolving the library beside the executable.
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::PathBuf,
};
fn root() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("LAYERANVIL_LIBRARY").filter(|s| !s.is_empty()) {
        return Ok(path.into());
    }
    Ok(std::env::current_exe()?
        .parent()
        .context("Missing installation folder")?
        .join("library"))
}
fn text(name: &str, limit: u64) -> Result<String> {
    let path = root()?.join(name);
    let m = path.symlink_metadata()?;
    ensure!(
        m.is_file() && m.len() <= limit,
        "Choose a regular local file within the size limit"
    );
    Ok(fs::read_to_string(path)?
        .trim_start_matches('\u{feff}')
        .to_owned())
}
pub fn read(name: &str, limit: u64) -> Result<Value> {
    Ok(serde_json::from_str(&text(name, limit)?)?)
}
pub fn library(request: &Value) -> Result<Value> {
    let base: Value = serde_json::from_str(include_str!("presets.json"))?;
    let stock = ["Sprout", "Pebble", "Echo", "Star"];
    let root = root()?;
    let mut custom = BTreeMap::new();
    if root.is_dir() {
        for e in fs::read_dir(&root)?.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_file())
                || !e.metadata().is_ok_and(|t| t.len() <= 11_500_000)
            {
                continue;
            }
            if let Ok(file) = e.file_name().into_string() {
                if let Some(label) = file
                    .strip_suffix(".forge.json")
                    .filter(|n| !n.is_empty() && !stock.contains(n))
                {
                    custom.insert(label.to_string(), file);
                }
            }
        }
    }
    if request["previews"] == true {
        let mut out = json!({});
        if let Some(index) = read("previews.json", 8_000_000)
            .unwrap_or_default()
            .as_object()
        {
            for (k, v) in index {
                if custom.contains_key(k)
                    && v.as_str()
                        .is_some_and(|s| s.starts_with("iVBOR") && s.len() <= 100000)
                {
                    out[k] = v.clone();
                }
            }
        }
        return Ok(out);
    }
    if let Some(name) = request["name"].as_str() {
        if stock.contains(&name) {
            return Ok(base["stock"][name].clone());
        }
        let p = read(
            custom.get(name).context("Unknown library source")?,
            11_500_000,
        )?;
        ensure!(
            p["kind"] == "art"
                || (p["version"] == 1 && (p["kind"] == "creature" || p["kind"] == "builder")),
            "Choose a saved figure, image or shape project"
        );
        return Ok(p);
    }
    let mut names: Vec<_> = custom.keys().map(String::as_str).chain(stock).collect();
    if let Ok(fav) = text("first.txt", 199) {
        if let Some(i) = names.iter().position(|n| *n == fav.trim()) {
            names[..=i].rotate_right(1);
        }
    }
    let index = read("catalog.json", 500_000).unwrap_or_default();
    let mut seen = BTreeSet::new();
    let mut items = vec![];
    for e in index["items"].as_array().into_iter().flatten() {
        if let (Some(name), Some(num)) = (e["name"].as_str(), e["number"].as_u64()) {
            if custom.contains_key(name) && (1..=9999).contains(&num) && seen.insert(num) {
                let aliases: Vec<_> = e["aliases"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                items.push(json!({"name":name,"number":num,"aliases":aliases,"kind":e["kind"]}));
            }
        }
    }
    Ok(
        json!({"names":names,"items":items,"title":index["title"].as_str().unwrap_or("Local library"),"defaults":base["defaults"],"ams":root.join("ams-profile.json").is_file(),"amsFive":root.join("ams-profile-5.json").is_file()}),
    )
}
pub fn remember(name: &str, source: &Value) -> Result<()> {
    let name = name.trim();
    ensure!(
        regex::Regex::new(r"^\w[\w -]{0,39}$")?.is_match(name)
            && !regex::Regex::new(r"(?i)^(CON|AUX|PRN|NUL|COM[0-9]|LPT[0-9])$")?.is_match(name),
        "Use up to 40 letters, digits, spaces, underscores or hyphens"
    );
    let index = library(&json!({}))?;
    ensure!(
        !index["names"].as_array().unwrap().iter().any(|n| n
            .as_str()
            .is_some_and(|s| s.to_lowercase() == name.to_lowercase())),
        "That name is already taken"
    );
    let data = serde_json::to_vec(source)?;
    ensure!(data.len() <= 11_500_000, "Source exceeds 11.5 MB");
    if source["kind"] == "builder" && source["version"] == 1 {
        crate::geometry::source(source)?;
    } else {
        ensure!(source["kind"] == "art", "Choose an image or model");
        let mut s = index["defaults"].clone();
        s["source"] = source.clone();
        crate::geometry::source(&json!({"kind":"product","version":1,"settings":s}))?;
    }
    let dir = root()?;
    fs::create_dir_all(&dir)?;
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    file.write_all(&data)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(dir.join(format!("{name}.forge.json")))?;
    Ok(())
}
