//! Binary STL and checks on the *read-back* mesh. Never trust the supplied
//! normals for orientation or allocate from a count before checking the length.
use crate::parallel;
use rayon::prelude::*;
use std::collections::HashMap;

type Point = [f64; 3];
const ROW: usize = 24;
const HEADER: usize = 84;
const FACET: usize = 50;
const MERGE_SCALE: f64 = 1e8; // trimesh 5.2.6 tol.merge, millimetres
const ZERO: f64 = 1e-13;
type Result<T> = std::result::Result<T, &'static str>;

pub fn read(blob: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let records = blob.get(HEADER..).ok_or("Missing STL header")?;
    let count = u32::from_le_bytes(blob[80..84].try_into().unwrap()) as usize;
    if count == 0 || count.checked_mul(FACET) != Some(records.len()) {
        return Err("Invalid binary STL length or triangle count");
    }
    let mut seen = HashMap::with_capacity(count / 2);
    let mut vertices = Vec::with_capacity(ROW * (count / 2 + 2));
    let mut faces = Vec::with_capacity(count * ROW);
    for record in records.chunks_exact(FACET) {
        for corner in record[12..48].chunks_exact(12) {
            let coords: Point = std::array::from_fn(|i| {
                f32::from_le_bytes(corner[i * 4..i * 4 + 4].try_into().unwrap()) as f64
            });
            if coords
                .iter()
                .any(|x| !x.is_finite() || (x * MERGE_SCALE).abs() >= i64::MAX as f64)
            {
                return Err("Invalid STL coordinate");
            }
            // Keep the first unrounded point for each key, in encounter order.
            let key = coords.map(|x| (x * MERGE_SCALE).round_ties_even() as i64);
            let index = seen.entry(key).or_insert_with(|| {
                let index = (vertices.len() / ROW) as u64;
                for x in coords {
                    vertices.extend_from_slice(&x.to_le_bytes());
                }
                index
            });
            faces.extend_from_slice(&index.to_le_bytes());
        }
    }
    Ok((vertices, faces))
}

fn cross([a, b, c]: [Point; 3]) -> Point {
    let u: Point = std::array::from_fn(|i| b[i] - a[i]);
    let v: Point = std::array::from_fn(|i| c[i] - b[i]);
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

fn edge_keys([a, b, c]: [u32; 3]) -> [u64; 3] {
    // 31 bits per endpoint, low bit holds directed orientation.
    [(a, b), (b, c), (c, a)]
        .map(|(u, v)| ((u.min(v) as u64) << 32) | ((u.max(v) as u64) << 1) | u64::from(u > v))
}

pub struct Mesh<'a> {
    vertices: &'a [u8],
    faces: &'a [u8],
}

impl<'a> Mesh<'a> {
    pub fn new(vertices: &'a [u8], faces: &'a [u8]) -> Result<Self> {
        if !vertices.len().is_multiple_of(ROW)
            || !faces.len().is_multiple_of(ROW)
            || vertices.len() / ROW > i32::MAX as usize
            || faces.len() / ROW > u32::MAX as usize
        {
            return Err("Invalid vertex or face buffer");
        }
        Ok(Self { vertices, faces })
    }

    fn triangle(&self, face: &[u8]) -> Result<([u32; 3], [Point; 3])> {
        let mut indices = [0; 3];
        let mut points = [[0.0; 3]; 3];
        for (i, field) in face.chunks_exact(8).enumerate() {
            let index = u64::from_le_bytes(field.try_into().unwrap());
            if index >= (self.vertices.len() / ROW) as u64 {
                return Err("Invalid triangle index");
            }
            indices[i] = index as u32;
            let start = index as usize * ROW;
            for (x, bytes) in points[i]
                .iter_mut()
                .zip(self.vertices[start..].chunks_exact(8))
            {
                *x = f64::from_le_bytes(bytes.try_into().unwrap());
                if !x.is_finite() || x.abs() > f32::MAX as f64 {
                    return Err("Invalid mesh coordinate");
                }
            }
        }
        Ok((indices, points))
    }

    pub fn write(&self, normals: Option<&[u8]>) -> Result<Vec<u8>> {
        if normals.is_some_and(|bytes| bytes.len() != self.faces.len() / 2) {
            return Err("Expected one float32 normal per face");
        }
        let count = self.faces.len() / ROW;
        let mut blob = vec![0; HEADER + FACET * count];
        blob[80..84].copy_from_slice(&(count as u32).to_le_bytes());
        let records = &mut blob[HEADER..];
        if let Some(pool) = parallel::pool(count, 8192) {
            pool.install(|| {
                records
                    .par_chunks_mut(FACET * 2048)
                    .enumerate()
                    .try_for_each(|(part, chunk)| self.write_chunk(chunk, part * 2048, normals))
            })?;
        } else {
            self.write_chunk(records, 0, normals)?;
        }
        Ok(blob)
    }

    fn write_chunk(&self, records: &mut [u8], start: usize, normals: Option<&[u8]>) -> Result<()> {
        for (offset, (face, record)) in self.faces[start * ROW..]
            .chunks_exact(ROW)
            .zip(records.chunks_exact_mut(FACET))
            .enumerate()
        {
            let i = start + offset;
            let (_, triangle) = self.triangle(face)?;
            if let Some(bytes) = normals {
                record[..12].copy_from_slice(&bytes[i * 12..i * 12 + 12]);
            } else {
                let n = cross(triangle);
                let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if length > ZERO {
                    let inverse = length.recip();
                    for (field, x) in record[..12].chunks_exact_mut(4).zip(n) {
                        field.copy_from_slice(&((x * inverse) as f32).to_le_bytes());
                    }
                }
            }
            for (corner, point) in record[12..48].chunks_exact_mut(12).zip(triangle) {
                for (field, x) in corner.chunks_exact_mut(4).zip(point) {
                    field.copy_from_slice(&(x as f32).to_le_bytes());
                }
            }
        }
        Ok(())
    }

    fn integrate(&self, mut edges: Option<&mut Vec<u64>>) -> Result<(f64, bool)> {
        let count = self.faces.len() / ROW;
        if count == 0 {
            return Ok((0.0, false));
        }
        // Use a local reference frame to avoid cancellation far from the origin.
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for face in self.faces.chunks_exact(ROW).step_by(count / 10 + 1) {
            for point in self.triangle(face)?.1 {
                for k in 0..3 {
                    lo[k] = lo[k].min(point[k]);
                    hi[k] = hi[k].max(point[k]);
                }
            }
        }
        let origin: Point = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
        let mut sum = 0.0;
        let mut correction = 0.0;
        let mut moments = [0.0; 3];
        for face in self.faces.chunks_exact(ROW) {
            let ([a, b, c], tri) = self.triangle(face)?;
            if let Some(ref mut edges) = edges {
                edges.extend_from_slice(&edge_keys([a, b, c]));
            }
            let n = cross(tri);
            for k in 0..3 {
                let [x, y, z] = tri.map(|p| p[k] - origin[k]);
                let total = x + y + z;
                if k == 0 {
                    // Integrate x over the surface with compensated summation.
                    let term = n[0] * total - correction;
                    let next = sum + term;
                    correction = (next - sum) - term;
                    sum = next;
                }
                moments[k] += n[k] * (x * x + y * y + x * y + z * total);
            }
        }
        let volume = sum / 6.0;
        let finite =
            volume != 0.0 && (0..3).all(|k| (moments[k] / 24.0 / volume + origin[k]).is_finite());
        Ok((volume, finite))
    }

    pub fn volume(&self) -> Result<f64> {
        Ok(self.integrate(None)?.0)
    }

    pub fn check(&self) -> Result<(bool, bool, f64, bool)> {
        let count = self.faces.len() / ROW;
        if count == 0 {
            return Ok((false, false, 0.0, false));
        }
        let mut edges = Vec::with_capacity(3 * count);
        let (volume, finite) = if let Some(pool) = parallel::pool(count, 12288) {
            // Keep the floating-point accumulation serial and in face order.
            // Edge construction and sorting have no dependency on that sum.
            pool.install(|| {
                rayon::join(
                    || self.integrate(None),
                    || {
                        edges.resize(count * 3, 0);
                        self.faces
                            .par_chunks_exact(ROW)
                            .zip(edges.par_chunks_exact_mut(3))
                            .with_min_len(2048)
                            .for_each(|(face, chunk)| {
                                let id = |i: usize| {
                                    u64::from_le_bytes(face[i..i + 8].try_into().unwrap()) as u32
                                };
                                chunk.copy_from_slice(&edge_keys([id(0), id(8), id(16)]));
                            });
                        edges.par_sort_unstable();
                    },
                )
                .0
            })?
        } else {
            let result = self.integrate(Some(&mut edges))?;
            edges.sort_unstable();
            result
        };
        let mut closed = true;
        let mut wound = true;
        for group in edges.chunk_by(|a, b| a >> 1 == b >> 1) {
            if group.len() != 2 {
                closed = false;
            } else if group[0] == group[1] {
                // Opposite directions are required, except on a collapsed edge.
                let first = group[0] >> 32;
                let second = (group[0] >> 1) & 0x7fff_ffff;
                wound &= first == second;
            }
        }
        Ok((
            closed,
            wound,
            volume,
            closed && wound && finite && volume > 0.0,
        ))
    }
}
