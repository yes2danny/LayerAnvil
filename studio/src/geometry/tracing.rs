//! Project a builder model, or remove the edge-connected background of a
//! sampled image. Preserve scan order through clustering, slicing and editing.
use super::*;
use crate::{parallel, trace};
use rayon::prelude::*;

pub(super) struct Raster {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}
impl Raster {
    pub(super) fn read(source: &Value) -> Result<Self> {
        let w = integer(&source["cols"], 8, 256, "Image width")?;
        let h = integer(&source["rows"], 8, 256, "Image height")?;
        let rgba = bytes(&source["rgba"], (4 * w * h).div_ceil(3) * 4)?;
        ensure!(rgba.len() == 4 * w * h, "Invalid image samples.");
        Ok(Self { w, h, rgba })
    }
    pub(super) fn mask(&self, p: &Value, alpha: bool) -> Result<Vec<u8>> {
        let tolerance = num(&p["tolerance"], 0., 190., "Tolerance")?;
        let mode = if alpha {
            "alpha"
        } else {
            p["background"].as_str().context("Choose a background.")?
        };
        trace::ink(&self.rgba, self.w, self.h, mode, tolerance).map_err(anyhow::Error::msg)
    }
    pub(super) fn bounds(&self, mask: &[u8]) -> Result<[usize; 4]> {
        let [mut x, mut y, mut u, mut v] = [self.w, self.h, 0, 0];
        let mut count = 0;
        for (i, &m) in mask.iter().enumerate() {
            if m == 0 {
                continue;
            }
            count += 1;
            x = x.min(i % self.w);
            y = y.min(i / self.w);
            u = u.max(i % self.w + 1);
            v = v.max(i / self.w + 1);
        }
        ensure!(
            count >= 25,
            "No silhouette found. Check background mode and tolerance."
        );
        Ok([x, y, u, v])
    }
}

fn render(items: &Value, angle: f64, tilt: f64) -> Result<Raster> {
    let assembly = assemble(items)?;
    let model = assembly.solid.rotate(0., 0., angle).rotate(tilt, 0., 0.);
    ensure!(
        !model.is_empty() && model.num_tri() <= 200000,
        "Use a non-empty source under 200,000 triangles."
    );
    let raw = model.to_meshgl();
    let vertices = raw.vert_properties();
    let (mut x, mut z) = (f64::INFINITY, f64::INFINITY);
    let (mut right, mut top) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for v in vertices.chunks_exact(raw.num_prop()) {
        x = x.min(v[0] as f64);
        z = z.min(v[2] as f64);
        right = right.max(v[0] as f64);
        top = top.max(v[2] as f64);
    }
    let width = (right - x).max(top - z);
    ensure!(width >= 0.01, "Choose a larger source.");
    let scale = 237. / width;
    let w = ((right - x) * scale + 1.).ceil() as usize + 2;
    let h = ((top - z) * scale + 1.).ceil() as usize + 2;
    let mut points = Vec::with_capacity(raw.num_vert() * 24);
    for v in vertices.chunks_exact(raw.num_prop()) {
        for c in [
            (v[0] as f64 - x) * scale + 1.,
            (v[2] as f64 - z) * scale + 1.,
            v[1] as f64,
        ] {
            points.extend(c.to_le_bytes());
        }
    }
    let faces: Vec<_> = raw
        .tri_verts()
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let mut paint = vec![0u8; raw.num_tri() * 3];
    let runs = raw.run_index();
    for (i, pid) in raw.run_original_id().into_iter().enumerate() {
        let tint = rgb(assembly.lookup(pid).map_or("#467b9d", |(_, v)| v));
        for pixel in paint[runs[i] as usize..runs[i + 1] as usize].chunks_exact_mut(3) {
            pixel.copy_from_slice(&tint);
        }
    }
    let rgba = trace::render(&points, &faces, &paint, w, h).map_err(anyhow::Error::msg)?;
    Ok(Raster { w, h, rgba })
}

fn reduce(samples: &[u8], count: usize, flat: bool) -> Result<(Vec<u8>, Vec<String>)> {
    let (mut labels, colors) = trace::segment(samples, count, flat).map_err(anyhow::Error::msg)?;
    let mut weights = vec![0usize; colors.len() / 3];
    for &label in &labels {
        weights[label as usize] += 1;
    }
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(weights[i]));
    if flat {
        // Trace the darkest linework last so it retains its full width.
        let darkest = (0..order.len())
            .min_by_key(|&i| {
                let a = 3 * order[i];
                colors[a..a + 3].iter().map(|&v| u16::from(v)).sum::<u16>()
            })
            .context("No palette.")?;
        let dark = order.remove(darkest);
        order.push(dark);
    }
    let mut palette = Vec::new();
    let mut rank = vec![0; order.len()];
    for (index, i) in order.into_iter().enumerate() {
        rank[i] = index as u8;
        let a = i * 3;
        palette.push(format!(
            "#{:02x}{:02x}{:02x}",
            colors[a],
            colors[a + 1],
            colors[a + 2]
        ));
    }
    for label in &mut labels {
        *label = rank[*label as usize];
    }
    Ok((labels, palette))
}

fn read_xy(bytes: &[u8]) -> Path {
    bytes
        .chunks_exact(16)
        .map(|p| {
            [
                f64::from_le_bytes(p[..8].try_into().unwrap()),
                f64::from_le_bytes(p[8..].try_into().unwrap()),
            ]
        })
        .collect()
}

fn soften(section: &C, pitch: f64) -> Result<C> {
    let mut paths = vec![];
    let step = (pitch * 0.65).min(0.15);
    for path in section.to_polygons() {
        let edges: Vec<_> = path
            .iter()
            .copied()
            .zip(path.iter().copied().cycle().skip(1))
            .map(|(a, b)| {
                let d = [b[0] - a[0], b[1] - a[1]];
                // Match the scaled, fused complex magnitude used for
                // sampling by the desktop generator.
                let hi = d[0].abs().max(d[1].abs());
                let lo = d[0].abs().min(d[1].abs());
                let r = if hi == 0. { 0. } else { lo / hi };
                (a, d, hi * r.mul_add(r, 1.).sqrt())
            })
            .collect();
        let length = edges.iter().map(|e| e.2).sum::<f64>();
        if length < 0.65 {
            continue;
        }
        let mut samples = Vec::new();
        let mut start = 0.;
        let mut cursor = 0usize;
        for (a, d, span) in edges {
            // Interpolate on cumulative distances, as in the saved-project
            // NumPy recipe. Reusing span here changes low bits of region IDs.
            let end = start + span;
            let reciprocal = 1. / (end - start);
            while (cursor as f64) * step < end {
                let x = cursor as f64 * step - start;
                for k in 0..2 {
                    samples.extend((a[k] + d[k] * reciprocal * x).to_le_bytes());
                }
                cursor += 1;
            }
            start = end;
        }
        let points = trace::smooth(&samples).map_err(anyhow::Error::msg)?;
        paths.push(read_xy(&points));
    }
    Ok(C::from_polygons(&paths).simplify(0.035))
}

fn outline(mask: &[u8], w: usize, h: usize, pitch: f64, smooth: f64, flat: bool) -> Result<C> {
    let data = trace::contours(mask, w, h, pitch).map_err(anyhow::Error::msg)?;
    let paths: Vec<_> = data.chunks_exact(64).map(read_xy).collect();
    let r = if flat { smooth * 0.56 } else { smooth };
    let section = C::from_polygons(&paths)
        .grow(r, 12)
        .grow(-2. * r, 12)
        .grow(r, 12)
        .simplify((pitch * 0.46).max(0.055))
        .retain_area(0.22);
    if flat {
        soften(&section, pitch)
    } else {
        Ok(section)
    }
}

// Cache only the projection/tracing stage. Hardware, backing, paint changes
// and print checks always run again. A digest avoids retaining up to eight
// copies of imported meshes and images. The lock never covers CAD work.
pub(super) fn profiles(
    p: &Value,
    source: &Value,
    size: f64,
    smooth: f64,
    count: usize,
    flat: bool,
) -> Result<Profiles> {
    use sha2::{Digest, Sha256};
    use std::{collections::VecDeque, sync::Mutex};
    type Entry = ([u8; 32], Profiles);
    static CACHE: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());
    if std::env::var("LAYERANVIL_TRACE_CACHE").as_deref() == Ok("0") {
        return trace_source(p, source, size, smooth, count, flat);
    }
    let input = (
        source,
        p.get("angle"),
        p.get("tilt").unwrap_or(&Value::from(0)).clone(),
        p.get("background"),
        p.get("tolerance"),
        size,
        smooth,
        count,
        flat,
    );
    let key: [u8; 32] = Sha256::digest(serde_json::to_vec(&input)?).into();
    {
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(index) = cache.iter().position(|e| e.0 == key) {
            let entry = cache.remove(index).unwrap();
            let result = entry.1.clone();
            cache.push_front(entry);
            return Ok(result);
        }
    }
    let result = trace_source(p, source, size, smooth, count, flat)?;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache.retain(|e| e.0 != key);
    cache.truncate(7);
    cache.push_front((key, result.clone()));
    Ok(result)
}

fn trace_source(
    p: &Value,
    source: &Value,
    size: f64,
    smooth: f64,
    count: usize,
    flat: bool,
) -> Result<Profiles> {
    let builder = source["kind"] == "builder";
    let tilt = num(p.get("tilt").unwrap_or(&json!(0)), -90., 90., "Tilt")?;
    let image = if builder {
        render(
            &source["settings"]["items"],
            num(&p["angle"], -180., 180., "View angle")?,
            tilt,
        )?
    } else {
        Raster::read(source)?
    };
    let mask = image.mask(p, builder)?;
    let [x, y, u, v] = image.bounds(&mask)?;
    let (w, h) = (u - x, v - y);
    let mut samples = Vec::new();
    let mut indices = Vec::new();
    for row in y..v {
        for col in x..u {
            let i = row * image.w + col;
            if mask[i] != 0 {
                indices.push((row - y) * w + col - x);
                samples.extend_from_slice(&image.rgba[4 * i..4 * i + 3]);
            }
        }
    }
    let (labels, palette) = reduce(&samples, count, flat)?;
    let mut field = vec![0; w * h];
    for (i, label) in indices.into_iter().zip(labels) {
        field[i] = label + 1;
    }
    let pitch = size / w.max(h) as f64;
    let region = |i: usize| {
        let visible: Vec<_> = field.iter().map(|&v| u8::from(v as usize > i)).collect();
        outline(&visible, w, h, pitch, smooth, flat)
    };
    let count = palette.len();
    let sections: Vec<_> =
        if let Some(pool) = parallel::pool(if count > 1 { field.len() } else { 0 }, 10000) {
            pool.install(|| (0..count).into_par_iter().map(region).collect())
        } else {
            (0..count).map(region).collect()
        };
    let mut profiles: Profiles = Vec::new();
    for (paint, section) in palette.into_iter().zip(sections) {
        let mut section = section?;
        if let Some((last, _)) = profiles.last() {
            section = section.intersection(last);
        }
        if section.is_empty() || section.area() < 0.5 {
            break;
        }
        profiles.push((section, paint));
    }
    ensure!(
        !profiles.is_empty(),
        "Increase scale or reduce smoothing to retain visible features."
    );
    Ok(profiles)
}
