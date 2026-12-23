//! Raster operations for the local artwork pipeline. The order of pixels,
//! color bins and rings is part of the saved-project format.
type Result<T> = std::result::Result<T, &'static str>;
const MAX_PIXELS: usize = 256 * 256;
const ISLANDS: &str = "Too many tiny islands. Reduce colors or use simpler art.";

fn pixels(w: usize, h: usize) -> Result<usize> {
    if w == 0 || h == 0 || w > 256 || h > 256 {
        return Err("Invalid image dimensions");
    }
    Ok(w * h)
}

pub fn ink(rgba: &[u8], w: usize, h: usize, mode: &str, tolerance: f64) -> Result<Vec<u8>> {
    let n = pixels(w, h)?;
    if rgba.len() != 4 * n {
        return Err("Invalid image samples.");
    }
    let mut mask: Vec<u8> = rgba.chunks_exact(4).map(|p| u8::from(p[3] > 100)).collect();
    if mode == "alpha" || (mode == "auto" && (mask[..w].contains(&0) || mask[n - w..].contains(&0)))
    {
        return Ok(mask);
    }
    let key: [f64; 3] = match mode {
        "dark" => [0.0; 3],
        "light" => [255.0; 3],
        "auto" => std::array::from_fn(|i| {
            let mut corners = [0, w - 1, n - w, n - 1].map(|j| rgba[4 * j + i]);
            corners.sort_unstable();
            (corners[1] as f64 + corners[2] as f64) * 0.5
        }),
        _ => return Err("Choose a background."),
    };
    let mut allowed = vec![false; n];
    let mut queue = Vec::with_capacity(n);
    for (i, p) in rgba.chunks_exact(4).enumerate() {
        if mask[i] == 0 || (0..3).all(|k| (p[k] as f64 - key[k]).abs() <= tolerance) {
            if i < w || i >= n - w || i % w == 0 || i % w == w - 1 {
                mask[i] = 0;
                queue.push(i);
            } else {
                allowed[i] = true;
            }
        }
    }
    // One frontier per original flood step, including the legacy cap on
    // winding channels. Transparent pixels conduct the flood, never ink.
    let mut start = 0;
    for _ in 0..3 * (w + h) {
        let end = queue.len();
        if end == start {
            break;
        }
        for j in start..end {
            let i = queue[j];
            let mut visit = |k: usize| {
                if allowed[k] {
                    allowed[k] = false;
                    mask[k] = 0;
                    queue.push(k);
                }
            };
            if i >= w {
                visit(i - w);
            }
            if i < n - w {
                visit(i + w);
            }
            if i % w != 0 {
                visit(i - 1);
            }
            if i % w != w - 1 {
                visit(i + 1);
            }
        }
        start = end;
    }
    Ok(mask)
}

type Color = [f64; 3];
fn distance(a: Color, b: Color) -> f64 {
    let [r, g, b] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    r * r + g * g + b * b
}

#[derive(Default, Clone, Copy)]
struct Bin {
    sum: [u32; 3],
    count: u32,
    label: u8,
}

fn key(p: &[u8]) -> usize {
    ((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3)
}

pub fn segment(samples: &[u8], count: usize, flat: bool) -> Result<(Vec<u8>, Vec<u8>)> {
    if samples.is_empty()
        || !samples.len().is_multiple_of(3)
        || samples.len() > 3 * MAX_PIXELS
        || !(1..=6).contains(&count)
    {
        return Err("Expected RGB samples and one to six colors");
    }
    let mut bins = vec![Bin::default(); 32768];
    let mut keys = Vec::new();
    for p in samples.chunks_exact(3) {
        let k = key(p);
        let bin = &mut bins[k];
        if bin.count == 0 {
            keys.push(k);
        }
        bin.count += 1;
        for (acc, &v) in bin.sum.iter_mut().zip(p) {
            *acc += v as u32;
        }
    }
    keys.sort_unstable();
    let colors: Vec<_> = keys
        .iter()
        .map(|&k| {
            let bin = bins[k];
            let weight = f64::from(bin.count);
            (bin.sum.map(|s| f64::from(s) / weight), weight)
        })
        .collect();
    // Strict comparisons keep the first sorted bin on ties.
    let mut seed = 0;
    for i in 1..colors.len() {
        if colors[i].1 > colors[seed].1 {
            seed = i;
        }
    }
    let mut centers = vec![colors[seed].0];
    while centers.len() < count.min(colors.len()) {
        let mut best = -1.0;
        for (i, &(c, w)) in colors.iter().enumerate() {
            let nearest = centers
                .iter()
                .map(|&a| distance(c, a))
                .fold(f64::INFINITY, f64::min);
            let score = nearest * w.powf(0.3);
            if score > best {
                best = score;
                seed = i;
            }
        }
        centers.push(colors[seed].0);
    }
    for _ in 0..8 {
        let mut sums = [[0.0; 3]; 6];
        let mut total = [0.0; 6];
        for (&k, &(c, w)) in keys.iter().zip(&colors) {
            let mut group = 0;
            let mut best = f64::INFINITY;
            for (j, &a) in centers.iter().enumerate() {
                let d = distance(c, a);
                if d < best {
                    best = d;
                    group = j;
                }
            }
            bins[k].label = group as u8;
            total[group] += w;
            for (sum, v) in sums[group].iter_mut().zip(c) {
                *sum += w * v;
            }
        }
        let mut next = centers.clone();
        for (j, a) in next.iter_mut().enumerate() {
            if total[j] > 0.0 {
                *a = sums[j].map(|s| s / total[j]);
            }
        }
        // This stopping rule returns the previous centers and current labels.
        if next
            .iter()
            .flatten()
            .zip(centers.iter().flatten())
            .all(|(a, b)| (a - b).abs() <= 1e-8 + 1e-5 * b.abs())
        {
            break;
        }
        centers = next;
    }
    let labels: Vec<u8> = samples
        .chunks_exact(3)
        .map(|p| bins[key(p)].label)
        .collect();
    let mut palette: Vec<u8> = centers
        .iter()
        .flatten()
        .map(|x| x.round_ties_even() as u8)
        .collect();
    if flat {
        // Sort group+RGB so equal frequencies prefer the lowest source RGB.
        let mut pixels = Vec::with_capacity(labels.len());
        let mut sizes = [0usize; 6];
        for (&label, p) in labels.iter().zip(samples.chunks_exact(3)) {
            sizes[label as usize] += 1;
            pixels.push(u32::from_be_bytes([label, p[0], p[1], p[2]]));
        }
        pixels.sort_unstable();
        let mut best = [0; 6];
        for group in pixels.chunk_by(|a, b| a == b) {
            let rgb = group[0].to_be_bytes();
            let j = rgb[0] as usize;
            if group.len() > best[j] && group.len() >= 3 && group.len() * 25 >= sizes[j] {
                best[j] = group.len();
                palette[j * 3..j * 3 + 3].copy_from_slice(&rgb[1..]);
            }
        }
    }
    Ok((labels, palette))
}

// Bottom-up, counterclockwise run rectangles. The existing Manifold union
// consumes this exact order to keep hole winding and detail IDs stable.
pub fn contours(mask: &[u8], w: usize, h: usize, scale: f64) -> Result<Vec<u8>> {
    if mask.len() != pixels(w, h)? || !scale.is_finite() || scale <= 0.0 {
        return Err("Invalid contour mask");
    }
    let mut out = Vec::with_capacity(h * 64);
    for (y, row) in mask.chunks_exact(w).rev().enumerate() {
        let mut x = 0;
        while x < w {
            if row[x] == 0 {
                x += 1;
                continue;
            }
            let left = x;
            while x < w && row[x] != 0 {
                x += 1;
            }
            if out.len() >= 9500 * 64 {
                return Err(ISLANDS);
            }
            for v in [left, y, x, y, x, y + 1, left, y + 1] {
                out.extend_from_slice(&(v as f64 * scale).to_le_bytes());
            }
        }
    }
    Ok(out)
}

pub fn smooth(points: &[u8]) -> Result<Vec<u8>> {
    if points.is_empty() || !points.len().is_multiple_of(16) {
        return Err("Expected closed XY samples");
    }
    let mut curve: Vec<f64> = points
        .chunks_exact(8)
        .map(|b| f64::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let n = curve.len();
    let mut next = vec![0.0; n];
    for _ in 0..8 {
        for i in 0..n {
            let prev = if i < 2 { n - 2 + i } else { i - 2 };
            let after = if i + 2 >= n { i + 2 - n } else { i + 2 };
            next[i] = (curve[prev] + 2.0 * curve[i] + curve[after]) * 0.25;
        }
        std::mem::swap(&mut curve, &mut next);
    }
    Ok(curve.into_iter().flat_map(f64::to_le_bytes).collect())
}

// Orthographic front view of a builder model. Process triangles in paint
// order; equal depth belongs to the last triangle, just as in the studio.
pub fn render(points: &[u8], faces: &[u8], colors: &[u8], w: usize, h: usize) -> Result<Vec<u8>> {
    let n = pixels(w, h)?;
    if !points.len().is_multiple_of(24)
        || !faces.len().is_multiple_of(12)
        || faces.len() > 200000 * 12
        || colors.len() != faces.len() / 4
    {
        return Err("Invalid front view mesh");
    }
    let mut image = vec![0; 4 * n];
    let mut depth = vec![f64::INFINITY; n];
    let mut budget = 35_000_000usize;
    for (face, color) in faces.chunks_exact(12).zip(colors.chunks_exact(3)) {
        let mut tri = [[0.0; 3]; 3];
        for (point, index) in tri.iter_mut().zip(face.chunks_exact(4)) {
            let idx = u32::from_le_bytes(index.try_into().unwrap()) as usize;
            if idx >= points.len() / 24 {
                return Err("Invalid projected vertex index");
            }
            for (x, b) in point.iter_mut().zip(points[idx * 24..].chunks_exact(8)) {
                *x = f64::from_le_bytes(b.try_into().unwrap());
            }
            if !point.iter().all(|x| x.is_finite())
                || point[0] < 0.0
                || point[1] < 0.0
                || point[0] > (w - 1) as f64
                || point[1] > (h - 1) as f64
            {
                return Err("Invalid projected point");
            }
        }
        let [a, b, c] = tri;
        let bounds = |k: usize| {
            (
                a[k].min(b[k]).min(c[k]).floor() as usize,
                a[k].max(b[k]).max(c[k]).ceil() as usize,
            )
        };
        let (x0, x1) = bounds(0);
        let (y0, y1) = bounds(1);
        budget = budget
            .checked_sub((x1 - x0 + 1) * (y1 - y0 + 1))
            .ok_or("Use a simpler model for the front view.")?;
        let (ux, uy, vx, vy) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
        let det = ux * vy - uy * vx;
        if det <= 1e-8 {
            continue;
        }
        for y in y0..=y1 {
            let dy = y as f64 - a[1];
            for x in x0..=x1 {
                let dx = x as f64 - a[0];
                let s = (dx * vy - dy * vx) / det;
                let t = (dy * ux - dx * uy) / det;
                if s < -1e-7 || t < -1e-7 || s + t > 1.0000001 {
                    continue;
                }
                let z = (1.0 - s - t) * a[2] + s * b[2] + t * c[2];
                let i = (h - 1 - y) * w + x;
                if z <= depth[i] {
                    depth[i] = z;
                    image[i * 4..i * 4 + 3].copy_from_slice(color);
                    image[i * 4 + 3] = 255;
                }
            }
        }
    }
    Ok(image)
}
