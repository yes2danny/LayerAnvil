use crate::parallel;
use rayon::prelude::*;
use std::fmt::Write;

pub(crate) const ROW: usize = 3 * size_of::<u64>();

fn vertex_rows(vertices: &[u8], out: &mut String) {
    for row in vertices.chunks_exact(ROW) {
        let coord = |i: usize| f64::from_le_bytes(row[i..i + 8].try_into().unwrap());
        let (x, y, z) = (coord(0), coord(8), coord(16));
        // Match max(z, 0), including signed zero, before rounding.
        let z = if z < 0.0 { 0.0 } else { z };
        write!(out, r#"<vertex x="{x:.7}" y="{y:.7}" z="{z:.7}" />"#).unwrap();
    }
}

fn triangle_rows(faces: &[u8], out: &mut String) {
    for row in faces.chunks_exact(ROW) {
        let index = |i: usize| i64::from_le_bytes(row[i..i + 8].try_into().unwrap());
        let (a, b, c) = (index(0), index(8), index(16));
        write!(out, r#"<triangle v1="{a}" v2="{b}" v3="{c}" />"#).unwrap();
    }
}

fn rows(data: &[u8], width: usize, out: &mut String, encode: fn(&[u8], &mut String)) {
    let Some(pool) = parallel::pool(data.len() / ROW, 4096) else {
        return encode(data, out);
    };
    // Indexed collection preserves the exact order of vertex and face IDs.
    let chunks: Vec<String> = pool.install(|| {
        data.par_chunks(ROW * 2048)
            .map(|chunk| {
                let mut part = String::with_capacity(chunk.len() / ROW * width);
                encode(chunk, &mut part);
                part
            })
            .collect()
    });
    for chunk in chunks {
        out.push_str(&chunk);
    }
}

pub(crate) fn encode(vertices: &[u8], faces: &[u8]) -> String {
    // Packed little-endian triples. No alignment assumptions.
    let mut out = String::with_capacity(80 + vertices.len() / ROW * 62 + faces.len() / ROW * 48);
    out.push_str("<mesh>");
    if vertices.is_empty() {
        out.push_str("<vertices />");
    } else {
        out.push_str("<vertices>");
        rows(vertices, 62, &mut out, vertex_rows);
        out.push_str("</vertices>");
    }
    if faces.is_empty() {
        out.push_str("<triangles />");
    } else {
        out.push_str("<triangles>");
        rows(faces, 48, &mut out, triangle_rows);
        out.push_str("</triangles>");
    }
    out.push_str("</mesh>");
    out
}
