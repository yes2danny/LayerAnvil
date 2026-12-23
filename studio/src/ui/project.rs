use anyhow::{anyhow, bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{imageops::FilterType, DynamicImage, ImageDecoder, RgbaImage};
use regex::Regex;
use serde_json::{json, Value};
use std::path::Path;

pub const PRODUCTS: [(&str, &str); 8] = [
    ("keychain", "Keychain"),
    ("magnet", "Magnet"),
    ("badge", "Badge"),
    ("necklace", "Necklace"),
    ("stamp", "Stamp"),
    ("cutter", "Clay cutter"),
    ("standee", "Standee"),
    ("figure", "Figure"),
];
pub const PALETTE: [&str; 5] = ["#228d93", "#fa9753", "#535884", "#9ec85c", "#d57566"];

pub fn title(doc: &Value) -> String {
    match kind(doc) {
        "product" => format!(
            "{} · {}",
            doc["name"].as_str().unwrap_or("Artwork"),
            PRODUCTS
                .iter()
                .find(|(k, _)| doc["settings"]["product"] == *k)
                .map_or("Product", |v| v.1)
        ),
        "orbit" => "Orbit puzzles".into(),
        "creature" => "Creature studio".into(),
        "builder" => "Shape editor".into(),
        "keychain" => format!(
            "{} · Keychain",
            doc["settings"]["text"].as_str().unwrap_or("Name")
        ),
        "relief" => "Image relief".into(),
        _ => "Design studio".into(),
    }
}
pub fn kind(doc: &Value) -> &str {
    doc["kind"].as_str().unwrap_or_else(|| {
        if doc.get("level").is_some() {
            "orbit"
        } else {
            ""
        }
    })
}
pub fn shape(
    name: &str,
    which: &str,
    size: [f64; 3],
    pos: [f64; 3],
    cut: bool,
    paint: &str,
) -> Value {
    json!({"name":name,"shape":which,"size":size,"pos":pos,"rotation":[0,0,0],"color":paint,"cut":cut})
}
pub fn builder(items: Value) -> Value {
    json!({"kind":"builder","version":1,"settings":{"items":items}})
}
pub fn preset(tool: &str) -> Value {
    match tool {
        "keychain" => serde_json::from_str(include_str!("../../../examples/Nova.forge.json"))
            .expect("bundled Nova"),
        "creature" => serde_json::from_str(include_str!("../../../examples/Sprout.forge.json"))
            .expect("bundled Sprout"),
        "orbit" => serde_json::from_str(include_str!("../../../examples/Orbit/design.orbit.json"))
            .expect("bundled Orbit"),
        "builder" => {
            let mut items = vec![shape(
                "Foot",
                "cylinder",
                [75., 68., 5.],
                [0., 0., 2.5],
                false,
                "#303f59",
            )];
            for (i, (x, y, h)) in [(0., 13., 55.), (-15., -12., 36.), (15., -12., 25.)]
                .into_iter()
                .enumerate()
            {
                let paint = PALETTE[i];
                items.push(shape(
                    &format!("Cup {}", i + 1),
                    "cylinder",
                    [30.8, 30.8, h],
                    [x, y, h / 2. + 3.],
                    false,
                    paint,
                ));
                items.push(shape(
                    &format!("Pocket {}", i + 1),
                    "cylinder",
                    [25., 25., h],
                    [x, y, h / 2. + 6.],
                    true,
                    paint,
                ));
            }
            builder(json!(items))
        }
        "relief" => {
            let mut doc = json!({"version":1,"kind":"relief","settings":{"height":4,"thickness":2.4,"span":76,"tone":"smooth","threshold":50,"invert":false,"color":"#375d89"}});
            let mut sample = RgbaImage::new(400, 286);
            for (x, y, p) in sample.enumerate_pixels_mut() {
                let (x, y) = (x as i32, y as i32);
                let mut tone = if (x - 284).pow(2) + (y - 90).pow(2) < 58 * 58 {
                    153
                } else {
                    255
                };
                if (12..388).contains(&x) && y <= 274 {
                    for (level, points) in [
                        (
                            136,
                            &[
                                (12, 183),
                                (95, 93),
                                (144, 137),
                                (207, 50),
                                (331, 182),
                                (388, 138),
                            ][..],
                        ),
                        (
                            85,
                            &[(12, 148), (88, 197), (187, 134), (288, 170), (388, 120)][..],
                        ),
                        (
                            17,
                            &[(12, 236), (90, 195), (170, 228), (310, 173), (388, 232)][..],
                        ),
                    ] {
                        if points.windows(2).any(|a| {
                            let [(x1, y1), (x2, y2)] = [a[0], a[1]];
                            x >= x1 && x <= x2 && (y - y1) * (x2 - x1) >= (y2 - y1) * (x - x1)
                        }) {
                            tone = level;
                        }
                    }
                }
                *p = image::Rgba([tone, tone, tone, 255]);
            }
            set_relief(&mut doc, &DynamicImage::ImageRgba8(sample));
            doc
        }
        _ => builder(json!([])),
    }
}

pub fn set_relief(doc: &mut Value, img: &DynamicImage) {
    // Composite transparency onto white before filtering. Hidden RGB in
    // transparent pixels must not turn into dark ridges on a lithophane.
    let pixels = image::GrayImage::from_fn(img.width(), img.height(), |x, y| {
        use image::GenericImageView;
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let value = 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
        image::Luma([(255. - (255. - value) * f64::from(a) / 255.).round() as u8])
    });
    let pic = DynamicImage::ImageLuma8(pixels)
        .resize(160, 160, FilterType::Lanczos3)
        .into_luma8();
    let pixels = pic.as_raw();
    let s = &mut doc["settings"];
    s["cols"] = json!(pic.width());
    s["rows"] = json!(pic.height());
    s["pixels"] = json!(STANDARD.encode(pixels));
}
pub fn art(img: &DynamicImage) -> Value {
    // Nearest sampling preserves hard palette edges in the color editor.
    let scale = 256.0 / f64::from(img.width().max(img.height()));
    let span = |n| (f64::from(n) * scale).round().max(8.) as u32;
    let pic = img
        .resize_exact(span(img.width()), span(img.height()), FilterType::Nearest)
        .to_rgba8();
    json!({"kind":"art","cols":pic.width(),"rows":pic.height(),"rgba":STANDARD.encode(pic.as_raw())})
}
pub fn image(bytes: &[u8]) -> Result<DynamicImage> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut decoder = reader.into_decoder()?;
    let (w, h) = decoder.dimensions();
    ensure!(
        w.min(h) > 0 && u64::from(w) * u64::from(h) <= 48_000_000,
        "Choose an image up to 48 megapixels."
    );
    let orientation = decoder.orientation()?;
    let mut pixels = DynamicImage::from_decoder(decoder)?;
    pixels.apply_orientation(orientation);
    Ok(pixels)
}
pub fn stl(bytes: &[u8], name: &str) -> Result<(Value, bool)> {
    ensure!(bytes.len() <= 8 * 1024 * 1024, "Choose an STL up to 8 MiB.");
    let mut size: [f64; 3] = serde_json::from_value(crate::mesh::inspect(bytes)?)?;
    let max = size.into_iter().fold(0., f64::max);
    let factor = (200. / max).min(1.);
    for d in &mut size {
        *d = (*d * factor).max(0.2);
    }
    let mut part = shape(
        &name.chars().take(48).collect::<String>(),
        "stl",
        size,
        [0., 0., size[2] / 2.],
        false,
        PALETTE[0],
    );
    part["data"] = json!(STANDARD.encode(bytes));
    Ok((part, factor < 1.))
}
pub fn source(doc: &Value) -> Result<Value> {
    match kind(doc) {
        "art" | "builder" => Ok(doc.clone()),
        "creature" => {
            let model = crate::build(doc)?;
            let mut out = builder(model.shapes.context("Missing creature shapes.")?);
            out["settings"]["adaptiveSupports"] = json!(doc["settings"]["treeSupports"] != false);
            out["settings"]["classicWalls"] = json!(doc["settings"]["accessory"] == "horn");
            Ok(out)
        }
        "product" => Ok(doc["settings"]["source"].clone()),
        _ => bail!("Choose artwork, a creature or a shape project for the generator."),
    }
}
pub fn product(library: &Value, current: &Value, name: &str, source: Value) -> Result<Value> {
    let mut p = library["defaults"].clone();
    ensure!(
        p.is_object(),
        "The local generator settings are unavailable."
    );
    if kind(current) == "product" {
        if let Some(settings) = current["settings"].as_object() {
            p.as_object_mut().unwrap().extend(settings.clone());
        }
    }
    for key in ["inlay", "balance", "undercoat", "fineWalls"] {
        p[key] = json!(source[key] == true);
    }
    for key in [
        "angle",
        "tilt",
        "paints",
        "border",
        "softEdges",
        "background",
    ] {
        p[key] = library["defaults"][key].clone();
    }
    p["regionPaints"] = json!({});
    p["useSurface"] = json!(true);
    p["useContours"] = json!(true);
    p["source"] = source;
    Ok(json!({"version":1,"kind":"product","name":name,"settings":p}))
}
pub fn from_name(library: &Value, current: &Value, name: &str) -> Result<Value> {
    let input = crate::catalog::library(&json!({"name":name}))?;
    product(library, current, name, source(&input)?)
}
pub fn parse_json(bytes: &[u8], name: &str, library: &Value) -> Result<Value> {
    let mut doc: Value =
        serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes))
            .context("Choose a valid LayerAnvil JSON project.")?;
    if kind(&doc) == "art" {
        return product(library, &Value::Null, name, doc);
    }
    if kind(&doc) == "orbit" {
        ensure!(
            bytes.len() <= 8192 && doc["seed"].is_number(),
            "Choose a saved Orbit project."
        );
        let mut defaults = preset("orbit");
        defaults
            .as_object_mut()
            .unwrap()
            .extend(doc.as_object().context("Missing Orbit settings.")?.clone());
        return Ok(defaults);
    }
    ensure!(
        doc["version"] == 1
            && doc["settings"].is_object()
            && matches!(
                kind(&doc),
                "builder" | "creature" | "product" | "keychain" | "relief"
            ),
        "Choose a version 1 .forge.json project."
    );
    if kind(&doc) == "product" {
        let mut p = library["defaults"].clone();
        if let Some(defaults) = p.as_object_mut() {
            defaults.extend(doc["settings"].as_object().unwrap().clone());
            doc["settings"] = p;
        }
    }
    if kind(&doc) == "builder" {
        ensure!(
            doc["settings"]["items"]
                .as_array()
                .is_some_and(|a| a.len() <= 64 && a.iter().all(|s| s.is_object())),
            "Choose a shape project with up to 64 objects."
        );
    }
    Ok(doc)
}
pub fn save(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let parent = path.parent().context("Choose a destination.")?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(data)?;
    staged.flush()?;
    staged.persist(path)?;
    Ok(())
}

pub fn clean(input: &str) -> String {
    let s = input
        .to_lowercase()
        .replace(['\'', '’'], "")
        .replace('♀', " female ")
        .replace('♂', " male ");
    let mut out = String::new();
    let mut iter = s.chars().peekable();
    while let Some(c) = iter.next() {
        let c = match c {
            'á' | 'ä' | 'à' | 'â' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'û' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            _ => c,
        };
        if c.is_alphanumeric() || (c == '.' && iter.peek().is_some_and(char::is_ascii_digit)) {
            out.push(c)
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

pub fn prompt(input: &str, current: &Value, library: &Value) -> Result<Value> {
    let label = Regex::new(r#"["“]([^"”]+)["”]"#)?;
    let mut patch = json!({});
    if let Some(c) = label.captures(input) {
        let text = c[1].to_uppercase();
        ensure!(
            text.chars().count() <= 14
                && text.chars().all(|c| c.is_ascii_alphanumeric() || c == ' '),
            "Use up to 14 letters A–Z, numbers or spaces for the name."
        );
        patch["label"] = json!(text);
    }
    let mut raw = label.replace(input, " ").replace('×', "x");
    let mut name = None;
    let entries = library["items"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let number = Regex::new(r"(?i)#\s*(\d{1,4})\b|(?:^|\s)(\d{3,4})\b")?;
    if let Some(cap) = number.captures(&raw) {
        let full = cap.get(0).unwrap();
        let rest = raw[full.end()..].trim_start().to_lowercase();
        if cap.get(1).is_some()
            || (!entries.is_empty()
                && ![".", "mm", "color", "colour"]
                    .iter()
                    .any(|s| rest.starts_with(s)))
        {
            let id = cap
                .get(1)
                .or_else(|| cap.get(2))
                .unwrap()
                .as_str()
                .parse::<u64>()?;
            name = Some(
                entries
                    .iter()
                    .find(|e| e["number"] == id)
                    .and_then(|e| e["name"].as_str())
                    .ok_or_else(|| anyhow!("No library entry for #{id}."))?
                    .to_string(),
            );
            raw.replace_range(full.range(), " ");
        }
    }
    let mut line = format!(" {} ", clean(&raw));
    let names = library["names"]
        .as_array()
        .context("The library could not be opened.")?;
    let active = if kind(current) == "product" {
        current["name"].as_str()
    } else {
        None
    };
    if name.is_none() {
        let mut choices = Vec::new();
        for n in names.iter().filter_map(Value::as_str).chain(active) {
            choices.push((clean(n), n));
            if let Some(aliases) = entries
                .iter()
                .find(|e| e["name"] == n)
                .and_then(|e| e["aliases"].as_array())
            {
                for alias in aliases.iter().filter_map(Value::as_str) {
                    choices.push((clean(alias), n));
                }
            }
        }
        choices.sort_by_key(|e| std::cmp::Reverse(e.0.len()));
        for (term, n) in choices {
            let pattern = format!(" {term} ");
            if !term.is_empty() && line.contains(&pattern) {
                name = Some(n.to_owned());
                line = line.replacen(&pattern, " ", 1);
                break;
            }
        }
    }
    for (k, rx) in [
        ("inlay", r"\b(flat|ams|inlay)\b"),
        ("balance", r"\bbalanced\b"),
        ("undercoat", r"\bundercoat\b"),
    ] {
        let re = Regex::new(rx)?;
        if re.is_match(&line) {
            patch[k] = json!(true);
            if k == "undercoat" {
                patch["inlay"] = json!(true);
            }
            line = re.replace_all(&line, " ").into_owned();
        }
    }
    let pocket = Regex::new(r"(\d+(?:\.\d+)?)\s*(?:mm)?\s*x\s*(\d+(?:\.\d+)?)\s*mm\s*magnet\b")?;
    if let Some(c) = pocket.captures(&line) {
        patch["magnet"] = json!(c[1].parse::<f64>()?);
        patch["depth"] = json!(c[2].parse::<f64>()?);
        line = pocket.replace(&line, "magnet").into_owned();
    }
    for (key, rx) in [
        (
            "hole",
            r"(\d+(?:\.\d+)?)\s*(?:mm\s*)?(?:diameter )?(?:hole|loop)\b",
        ),
        ("colors", r"(\d+)\s*(?:colors?|colours?)\b"),
        (
            "thickness",
            r"(\d+(?:\.\d+)?)\s*mm\s*(?:thick|backing|base)\b",
        ),
        ("size", r"(\d+(?:\.\d+)?)\s*mm\b"),
    ] {
        let re = Regex::new(rx)?;
        if let Some(c) = re.captures(&line) {
            patch[key] = if key == "colors" {
                json!(c[1].parse::<u32>()?)
            } else {
                json!(c[1].parse::<f64>()?)
            };
            line = re.replace(&line, " ").into_owned();
        }
    }
    for (rx, repl) in [
        (r"key (?:chain|ring)|keyring|charm", "keychain"),
        (r"figurine|statue|miniature|3d model", "figure"),
        ("pendant", "necklace"),
        ("clay cutter", "cutter"),
    ] {
        line = Regex::new(rx)?.replace_all(&line, repl).into_owned();
    }
    for (product, _) in PRODUCTS {
        if line.split_whitespace().any(|word| word == product) {
            patch["product"] = json!(product);
            line = line.replacen(product, " ", 1);
            break;
        }
    }
    let noise="please make me a an with and of i want the generate create print my as wide tall high named label name saying says on it for pokemon 3d";
    let unknown = line
        .split_whitespace()
        .filter(|w| !noise.split_whitespace().any(|n| n == *w))
        .collect::<Vec<_>>()
        .join(" ");
    ensure!(
        unknown.is_empty()
            && (name.is_some()
                || patch["product"].is_string()
                || patch["label"].is_string()
                || active.is_some()),
        "No match for “{}”. Choose a library design or import an image or model.",
        if unknown.is_empty() { input } else { &unknown }
    );
    let mut doc = if active.is_some() && (name.is_none() || active == name.as_deref()) {
        current.clone()
    } else {
        let target = name
            .as_deref()
            .or_else(|| names.first().and_then(Value::as_str))
            .context("Add a design to the library first.")?;
        from_name(library, current, target)?
    };
    if patch["colors"].is_number() {
        patch["useContours"] = json!(false);
    }
    if patch["colors"].is_number() || (patch["inlay"] == true && doc["settings"]["inlay"] != true) {
        patch["paints"] = json!([]);
        patch["border"] = json!("auto");
    }
    let changed_size =
        patch["size"].is_number() && patch["size"].as_f64() != doc["settings"]["size"].as_f64();
    let vector =
        doc["settings"]["source"]["contours"].is_object() && doc["settings"]["useContours"] == true;
    if patch["colors"].is_number() || (changed_size && !vector) {
        patch["regionPaints"] = json!({});
    }
    let settings = doc["settings"]
        .as_object_mut()
        .context("Invalid product settings.")?;
    settings.extend(patch.as_object().unwrap().clone());
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_preserve_palette_and_transparency() {
        let image = RgbaImage::from_fn(13, 9, |x, _| {
            if x < 6 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 255])
            }
        });
        let art = art(&DynamicImage::ImageRgba8(image));
        let bytes = STANDARD.decode(art["rgba"].as_str().unwrap()).unwrap();
        assert!(bytes
            .chunks_exact(4)
            .all(|p| p == [255, 0, 0, 255] || p == [0, 0, 255, 255]));
        let mut doc = json!({"settings":{}});
        set_relief(&mut doc, &DynamicImage::ImageRgba8(RgbaImage::new(16, 16)));
        assert_eq!(
            STANDARD
                .decode(doc["settings"]["pixels"].as_str().unwrap())
                .unwrap(),
            vec![255; 160 * 160]
        );
    }
    #[test]
    fn sample_sizes() {
        let doc = preset("relief");
        let s = &doc["settings"];
        assert_eq!(s["cols"], 160);
        assert_eq!(
            STANDARD
                .decode(s["pixels"].as_str().unwrap())
                .unwrap()
                .len(),
            160 * s["rows"].as_u64().unwrap() as usize
        );
    }
    #[test]
    fn requests_are_local_and_keep_selected_source() {
        let library =
            json!({"names":["Star"],"items":[{"number":3,"name":"Star","aliases":["Sun"]}]});
        let current = json!({"kind":"product","name":"Star","version":1,"settings":{"source":{"kind":"art"}}});
        let p = prompt(r#"55 mm Sun 8x2 mm magnet "ALEX""#, &current, &library).unwrap();
        assert_eq!(p["settings"]["label"], "ALEX");
        assert_eq!(p["settings"]["size"], 55.0);
        assert_eq!(p["settings"]["magnet"], 8.0);
        assert_eq!(p["settings"]["depth"], 2.0);
        assert_eq!(
            prompt("flat #003 necklace", &current, &library).unwrap()["settings"]["product"],
            "necklace"
        );
        assert!(prompt("nonexistent monster", &current, &library).is_err());
    }
}
