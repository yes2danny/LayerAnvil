//! Painted unit-height triangle surfaces, and two-sided relief figures
//! inflated from a sampled silhouette.
use super::*;
use std::collections::BTreeMap;

pub(super) fn paired(p: &Value, size: f64, angle: f64) -> Result<Assembly> {
    let surface = &p["source"]["surface"];
    let points = bytes(&surface["points"], 2_600_000)?;
    let triangles = bytes(&surface["triangles"], 2_600_000)?;
    let rgb = bytes(&surface["rgb"], 2_600_000)?;
    let count = points.len() / 12;
    ensure!(
        (4..=100000).contains(&count)
            && points.len() == count * 12
            && rgb.len() == 3 * count
            && triangles.len() % 12 == 0
            && (4..=160000).contains(&(triangles.len() / 12)),
        "Invalid indexed surface. Check positions, triangles and colors."
    );
    let mut properties = Vec::with_capacity(9 * count);
    let base = (size * 0.056).clamp(2.4, 4.8);
    let inset = (base * 0.56).min(size * 0.032);
    let scale = size - base + inset;
    let mut toe = Vec::new();
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for (xyz, color) in points.chunks_exact(12).zip(rgb.chunks_exact(3)) {
        let position = [0, 4, 8].map(|i| f32::from_le_bytes(xyz[i..i + 4].try_into().unwrap()));
        ensure!(
            position.iter().all(|v| v.abs() <= 5.),
            "Invalid surface position."
        );
        low = low.min(position[2]);
        high = high.max(position[2]);
        if position[2] < 0.095 {
            toe.push([
                (position[0] * scale as f32) as f64,
                (position[1] * scale as f32) as f64,
            ]);
        }
        properties.extend(position);
        properties.extend([0.; 3]);
        // +1 reserves zero for faces introduced by the base booleans.
        properties.extend(color.iter().map(|&v| f32::from(v) + 1.));
    }
    ensure!(
        low.abs() <= 0.0001 && (high - 1.).abs() <= 0.0001,
        "Surface must have unit height."
    );
    let faces: Vec<_> = triangles
        .chunks_exact(4)
        .map(|p| u32::from_le_bytes(p.try_into().unwrap()))
        .collect();
    ensure!(
        faces.iter().all(|&i| (i as usize) < count),
        "Invalid surface index."
    );
    let body = M::from_mesh_f32(&properties, 9, &faces)
        .context("The figure needs a closed, oriented surface.")?;
    ensure!(
        !body.is_empty() && body.volume() > 0.,
        "The figure needs a closed, oriented surface."
    );
    let mut foot = C::circle((scale * 0.18).max(5.), 72);
    for (k, dir) in [(0, 1.), (0, -1.), (1, 1.), (1, -1.)] {
        let &[x, y] = toe
            .iter()
            .min_by(|a, b| (a[k] * dir).total_cmp(&(b[k] * dir)))
            .context("Missing figure support points.")?;
        foot = foot.union(&C::circle((scale * 0.07).max(3.), 40).translate(x, y));
    }
    foot = foot
        .union(&C::hull_simple_polygon(&toe))
        .hull()
        .grow(1.6, 48);
    let rim = if p["border"] == "auto" {
        "#26374a"
    } else {
        color(&p["border"])?
    };
    let mut result = Assembly::new();
    result.add(foot.extrude(base * 0.75), rim, false)?;
    result.add(
        foot.grow(-0.62, 0).band(base * 0.71, base * 0.29),
        "#598f94",
        false,
    )?;
    result.add(
        body.scale(scale, scale, scale)
            .translate(0., 0., base - inset),
        "#b6bcc3",
        false,
    )?;
    result.solid = result.solid.rotate(0., 0., angle);
    result.painted = true;
    Ok(result)
}

struct Grid {
    xy: Path,
    active: Vec<usize>,
    faces: Vec<[u32; 3]>,
    rim: Vec<[usize; 2]>,
}

/// The same triangle diagonal and traversal order used for relief samples.
/// A cut edge shares a single new vertex with the adjacent triangle.
fn clipped_grid(mask: &[bool], w: usize, h: usize) -> Result<Grid> {
    let active: Vec<_> = (0..mask.len()).filter(|&i| mask[i]).collect();
    let mut index = vec![0; mask.len()];
    let mut xy = Vec::new();
    for (id, &i) in active.iter().enumerate() {
        index[i] = id;
        xy.push([(i % w) as f64, (i / w) as f64]);
    }
    let mut edges = BTreeMap::new();
    let mut corners = [Vec::new(), Vec::new()];
    let mut faces = Vec::new();
    let mut rim = Vec::new();
    let key = |a: usize, b: usize| (a.min(b), a.max(b));
    for side in 0..2 {
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                let a = y * w + x;
                let f = if side == 0 {
                    [a, a + 1, a + w + 1]
                } else {
                    [a, a + w + 1, a + w]
                };
                let count = f.iter().filter(|&&i| mask[i]).count();
                match count {
                    0 => continue,
                    3 => faces.push(f.map(|i| index[i] as u32)),
                    _ => {
                        let first = f.iter().position(|&i| mask[i] == (count == 1)).unwrap();
                        let [i, j, k] = [f[first], f[(first + 1) % 3], f[(first + 2) % 3]];
                        corners[count - 1].push([i, j, k]);
                        edges.insert(key(i, j), 0);
                        edges.insert(key(i, k), 0);
                    }
                }
            }
        }
    }
    ensure!(active.len() + edges.len() <= 32000, "Simplify the artwork.");
    for (&(a, b), id) in &mut edges {
        *id = xy.len();
        xy.push([
            ((a % w + b % w) as f64) * 0.5,
            ((a / w + b / w) as f64) * 0.5,
        ]);
    }
    let mut second = Vec::new();
    for (count, triangles) in corners.iter().enumerate() {
        for &[i, j, k] in triangles {
            let x = edges[&key(i, j)];
            let y = edges[&key(i, k)];
            if count == 0 {
                faces.push([index[i], x, y].map(|v| v as u32));
                rim.push([x, y]);
            } else {
                faces.push([x, index[j], index[k]].map(|v| v as u32));
                second.push([index[k], y, x].map(|v| v as u32));
                rim.push([y, x]);
            }
        }
    }
    faces.extend(second);
    Ok(Grid {
        xy,
        active,
        faces,
        rim,
    })
}

fn blur(values: &[f64], out: &mut [f64], w: usize) {
    // Match a zero-padded five-point stencil, including at the border
    // reached by the final four smoothing passes.
    for start in (0..values.len()).step_by(w) {
        let row = &values[start..start + w];
        let dst = &mut out[start..start + w];
        for (x, cell) in dst.iter_mut().enumerate() {
            let i = start + x;
            let right = if x + 1 < w { row[x + 1] } else { 0. };
            let left = if x > 0 { row[x - 1] } else { 0. };
            let up = if i + w < values.len() {
                values[i + w]
            } else {
                0.
            };
            let down = if i >= w { values[i - w] } else { 0. };
            *cell = (right + left + up + down + 4. * row[x]) / 8.;
        }
    }
}

fn relax(mesh: &mut Mesh, rim: &[[usize; 2]]) -> Result<()> {
    let n = mesh.vertices.len();
    let mut rate = vec![0.025f64; n];
    for &i in rim.iter().flatten() {
        rate[i] = 0.65;
        rate[i + n / 2] = 0.65;
    }
    let mut degree = vec![0usize; n];
    let mut links = Vec::with_capacity(mesh.faces.len() * 3);
    for face in &mesh.faces {
        for k in 0..3 {
            let a = face[k] as usize;
            let b = face[(k + 1) % 3] as usize;
            degree[a] += 1;
            links.push((a, b));
        }
    }
    ensure!(!degree.contains(&0), "Disconnected artwork.");
    // Propagate stronger smoothing out from the seam, preserving central relief.
    for _ in 0..7 {
        let prev = rate.clone();
        for &(a, b) in &links {
            rate[a] = rate[a].max(prev[b] * 0.94);
        }
    }
    let mut sums = vec![[0.; 3]; n];
    for _ in 0..36 {
        sums.fill([0.; 3]);
        for &(a, b) in &links {
            for (sum, coord) in sums[a].iter_mut().zip(mesh.vertices[b]) {
                *sum += coord;
            }
        }
        for (i, p) in mesh.vertices.iter_mut().enumerate() {
            for (v, &total) in p.iter_mut().zip(&sums[i]) {
                *v += (total / degree[i] as f64 - *v) * rate[i];
            }
        }
    }
    Ok(())
}

fn close_shell(
    grid: Grid,
    depth: &[f64],
    relief: &[f64],
    size: f64,
    peak: f64,
    emboss: f64,
) -> Result<M> {
    let Grid {
        mut xy,
        active,
        mut faces,
        rim,
    } = grid;
    let edge = 1.3f64.min(peak / 5.);
    let n = xy.len();
    for _ in 0..3 {
        let mut smoothed = xy.clone();
        for &[a, b] in &rim {
            for k in 0..2 {
                smoothed[a][k] = 0.6 * xy[a][k] + 0.2 * xy[b][k];
            }
        }
        for &[a, b] in &rim {
            for k in 0..2 {
                smoothed[b][k] += 0.2 * xy[a][k];
            }
        }
        xy = smoothed;
    }
    let min = [0, 1].map(|k| xy.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min));
    let max = [0, 1].map(|k| xy.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max));
    let width = max[0] - min[0];
    let scale = (size - 2.5) / (max[1] - min[1]);
    ensure!(
        scale.is_finite() && width * scale <= 209.,
        "This figure is too wide. Reduce its height."
    );
    let mut vertices = vec![[0.; 3]; 2 * n];
    for (i, [x, y]) in xy.into_iter().enumerate() {
        let x = (x - min[0] - width / 2.) * scale;
        let y = (y - min[1]) * scale;
        let mut radius = edge;
        let mut detail = 0.;
        if let Some(&j) = active.get(i) {
            radius += depth[j] * (peak / 2. - edge);
            detail = relief[j] * emboss;
        }
        vertices[i] = [x, y, radius + detail];
        vertices[i + n] = [x, y, -radius];
    }
    for i in 0..faces.len() {
        let [a, b, c] = faces[i];
        faces.push([c, b, a].map(|v| v + n as u32));
    }
    for &[a, b] in &rim {
        faces.push([a, a + n, b + n].map(|v| v as u32));
    }
    for &[a, b] in &rim {
        faces.push([a, b + n, b].map(|v| v as u32));
    }
    let mut mesh = Mesh { vertices, faces };
    relax(&mut mesh, &rim)?;
    Ok(mesh_to_solid(&mesh)?.simplify(0.022))
}

pub(super) fn inflate(p: &Value, size: f64) -> Result<Assembly> {
    let mut image = tracing::Raster::read(&p["source"])?;
    let row_bytes = 4 * image.w;
    for row in 0..image.h / 2 {
        let (lo, hi) = image.rgba.split_at_mut((image.h - row - 1) * row_bytes);
        lo[row * row_bytes..(row + 1) * row_bytes].swap_with_slice(&mut hi[..row_bytes]);
    }
    let ink = image.mask(p, false)?;
    let [x, y, u, v] = image.bounds(&ink)?;
    let pitch = (u - x).max(v - y) as f64 / 164.;
    let samples = |start: usize, end: usize| {
        let count = ((end - start) as f64 / pitch).ceil() as usize;
        let start = start as f64;
        let step = (start + pitch) - start;
        (0..count)
            .map(|i| (start + i as f64 * step) as usize)
            .collect::<Vec<_>>()
    };
    let cols = samples(x, u);
    let rows = samples(y, v);
    ensure!(
        cols.len().min(rows.len()) >= 8
            && cols.last().is_some_and(|&i| i < image.w)
            && rows.last().is_some_and(|&i| i < image.h),
        "Use a wider, connected silhouette."
    );
    let w = cols.len() + 6;
    let h = rows.len() + 6;
    let mut visible = vec![0.; w * h];
    let mut relief = vec![0.; w * h];
    for (j, &row) in rows.iter().enumerate() {
        for (i, &col) in cols.iter().enumerate() {
            let index = row * image.w + col;
            let pixel = &image.rgba[4 * index..];
            let luma = 0.299 * pixel[0] as f64 + 0.587 * pixel[1] as f64 + 0.114 * pixel[2] as f64;
            let k = (j + 3) * w + i + 3;
            visible[k] = ink[index] as f64;
            relief[k] = (1. - luma / 255.) * visible[k];
        }
    }
    let mut tmp = vec![0.; w * h];
    blur(&visible, &mut tmp, w);
    blur(&tmp, &mut visible, w);
    let mask: Vec<_> = visible.iter().map(|&v| v > 0.42).collect();
    let mut depth = vec![0.; w * h];
    for _ in 0..260 {
        blur(&depth, &mut tmp, w);
        for (i, d) in depth.iter_mut().enumerate() {
            if mask[i] {
                *d = tmp[i] + 1.;
            }
        }
    }
    let high = depth.iter().copied().fold(0f64, f64::max);
    ensure!(high >= 5., "Use a bold silhouette with more solid areas.");
    for d in &mut depth {
        *d = (*d / high).sqrt();
    }
    for _ in 0..2 {
        blur(&depth, &mut tmp, w);
        blur(&tmp, &mut depth, w);
    }
    blur(&relief, &mut tmp, w);
    blur(&tmp, &mut relief, w);
    let grid = clipped_grid(&mask, w, h)?;
    let peak = num(p.get("puff").unwrap_or(&json!(38)), 10., 80., "Fullness")? / 100. * size;
    let emboss = num(
        p.get("emboss").unwrap_or(&json!(1.2)),
        0.,
        3.,
        "Detail height",
    )?;
    let shell = close_shell(grid, &depth, &relief, size, peak, emboss)?;
    let body = shell
        .decompose()
        .into_iter()
        .max_by(|a, b| a.volume().total_cmp(&b.volume()))
        .context("Simplify the image or change the background mode.")?;
    ensure!(
        body.volume() >= 0.97 * shell.volume(),
        "The drawing has separate pieces. Join them or use Standee."
    );
    let body = body.rotate(90., 0., 0.);
    let ratio = (size - 2.5)
        / body
            .bounding_box()
            .context("Empty silhouette.")?
            .dimensions()[2];
    let body = body.scale(ratio, ratio, ratio);
    let bounds = body.bounding_box().context("Empty figure.")?;
    let body = body.translate(-bounds.center()[0], 0., 2.5 - bounds.min()[2]);
    let base_depth = 18f64.max(peak * 0.86).max(size * 0.38);
    let foot = rounded((bounds.dimensions()[0] + 6.).max(15.), base_depth, 5.);
    let rim = if p["border"] == "auto" {
        DARK
    } else {
        color(&p["border"])?
    };
    let resin = match p.get("resin") {
        Some(v) => color(v)?,
        None => "#e9ac6a",
    };
    let mut result = Assembly::new();
    result.add(foot.extrude(4.5), rim, false)?;
    result.add(body, resin, false)?;
    Ok(result)
}
