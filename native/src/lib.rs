//! Native mesh and raster operations. Python owns all XML
//! containing user strings, object IDs, materials, transforms and ZIP metadata.
#![forbid(unsafe_code)]

mod deflate;
mod parallel;
mod stl;
mod trace;

use rayon::prelude::*;
use std::fmt::Write;

const ROW: usize = 3 * size_of::<u64>();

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

fn encode(vertices: &[u8], faces: &[u8]) -> String {
    // NumPy provides packed little-endian triples. No alignment assumptions.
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

#[pyo3::pymodule]
mod _layeranvil_mesh {
    use super::{encode, stl, trace, ROW};
    use pyo3::{exceptions::PyValueError, prelude::*, types::PyBytes};

    #[pyfunction]
    fn deflate_bytes<'py>(
        py: Python<'py>,
        data: &[u8],
        level: u32,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let compressed = py
            .detach(|| super::deflate::compress(data, level))
            .map_err(PyValueError::new_err)?;
        Ok(PyBytes::new(py, &compressed))
    }

    #[pyfunction(signature = (affinity=None))]
    fn worker_limit(affinity: Option<usize>) -> usize {
        super::parallel::limit(affinity)
    }

    #[pyfunction]
    fn ink_mask<'py>(
        py: Python<'py>,
        pixels: &[u8],
        w: usize,
        h: usize,
        mode: &str,
        tolerance: f64,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let mask = py
            .detach(|| trace::ink(pixels, w, h, mode, tolerance))
            .map_err(PyValueError::new_err)?;
        Ok(PyBytes::new(py, &mask))
    }

    #[pyfunction]
    fn segment_rgb<'py>(
        py: Python<'py>,
        samples: &[u8],
        count: usize,
        flat: bool,
    ) -> PyResult<(Bound<'py, PyBytes>, Bound<'py, PyBytes>)> {
        let (labels, colors) = py
            .detach(|| trace::segment(samples, count, flat))
            .map_err(PyValueError::new_err)?;
        Ok((PyBytes::new(py, &labels), PyBytes::new(py, &colors)))
    }

    #[pyfunction]
    fn contour_runs<'py>(
        py: Python<'py>,
        mask: &[u8],
        w: usize,
        h: usize,
        scale: f64,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let rects = py
            .detach(|| trace::contours(mask, w, h, scale))
            .map_err(PyValueError::new_err)?;
        Ok(PyBytes::new(py, &rects))
    }

    #[pyfunction]
    fn smooth_ring<'py>(py: Python<'py>, points: &[u8]) -> PyResult<Bound<'py, PyBytes>> {
        let curve = py
            .detach(|| trace::smooth(points))
            .map_err(PyValueError::new_err)?;
        Ok(PyBytes::new(py, &curve))
    }

    #[pyfunction]
    fn front_view<'py>(
        py: Python<'py>,
        points: &[u8],
        faces: &[u8],
        colors: &[u8],
        w: usize,
        h: usize,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let image = py
            .detach(|| trace::render(points, faces, colors, w, h))
            .map_err(PyValueError::new_err)?;
        Ok(PyBytes::new(py, &image))
    }

    #[pyfunction]
    fn read_stl<'py>(
        py: Python<'py>,
        blob: &[u8],
    ) -> PyResult<(Bound<'py, PyBytes>, Bound<'py, PyBytes>)> {
        let (vertices, faces) = py
            .detach(|| stl::read(blob))
            .map_err(PyValueError::new_err)?;
        Ok((PyBytes::new(py, &vertices), PyBytes::new(py, &faces)))
    }

    #[pyfunction(signature = (vertices, faces, normals=None))]
    fn write_stl<'py>(
        py: Python<'py>,
        vertices: &[u8],
        faces: &[u8],
        normals: Option<&[u8]>,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let output = py
            .detach(|| stl::Mesh::new(vertices, faces)?.write(normals))
            .map_err(PyValueError::new_err)?;
        Ok(PyBytes::new(py, &output))
    }

    #[pyfunction]
    fn mesh_volume(py: Python<'_>, vertices: &[u8], faces: &[u8]) -> PyResult<f64> {
        py.detach(|| stl::Mesh::new(vertices, faces)?.volume())
            .map_err(PyValueError::new_err)
    }

    #[pyfunction]
    fn check_mesh(
        py: Python<'_>,
        vertices: &[u8],
        faces: &[u8],
    ) -> PyResult<(bool, bool, f64, bool)> {
        py.detach(|| stl::Mesh::new(vertices, faces)?.check())
            .map_err(PyValueError::new_err)
    }

    #[pyfunction]
    fn mesh_xml<'py>(
        py: Python<'py>,
        vertices: &[u8],
        faces: &[u8],
    ) -> PyResult<Bound<'py, PyBytes>> {
        if !vertices.len().is_multiple_of(ROW) || !faces.len().is_multiple_of(ROW) {
            return Err(PyValueError::new_err(
                "Expected complete XYZ and triangle triples",
            ));
        }
        let body = py.detach(|| encode(vertices, faces));
        Ok(PyBytes::new(py, body.as_bytes()))
    }
}
