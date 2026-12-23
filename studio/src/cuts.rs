use crate::{geometry, mesh, Mesh, Model, Part};
use anyhow::{ensure, Context, Result};
use manifold3d::Manifold;
use serde_json::{json, Value};

fn on_bed(s: &Manifold, axis: usize, high: bool) -> Result<Mesh> {
    let [x, y, z] = match (axis, high) {
        (0, false) => [0., 90., 0.],
        (0, true) => [0., -90., 0.],
        (1, false) => [-90., 0., 0.],
        (1, true) => [90., 0., 0.],
        (_, false) => [180., 0., 0.],
        _ => [0., 0., 0.],
    };
    let turned = s.rotate(x, y, z);
    let b = turned.bounding_box().context("Empty cut")?;
    let [x, y, _] = b.center();
    geometry::solid_to_mesh(&turned.translate(-x, -y, -b.min()[2]))
}
fn contact(m: &Mesh) -> f64 {
    m.faces
        .iter()
        .filter_map(|f| {
            let [a, b, c] = f.map(|i| m.vertices[i as usize]);
            if [a, b, c].iter().any(|p| p[2].abs() >= 1e-5) {
                return None;
            }
            let u: [_; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let v: [_; 3] = std::array::from_fn(|i| c[i] - a[i]);
            let sum = (0..3)
                .map(|i| {
                    let j = (i + 1) % 3;
                    (u[i] * v[j] - v[i] * u[j]).powi(2)
                })
                .sum::<f64>();
            Some(sum.sqrt() * 0.5)
        })
        .sum()
}
fn scene(result: &mut Model, source: Vec<Mesh>, axis: usize, offcut: bool) {
    let mut last = None;
    for (i, mut m) in source.into_iter().enumerate() {
        let span = m.size().into_iter().fold(0., f64::max);
        if let Some((end, prior)) = last {
            let shift = end - m.bounds()[0][axis] + (span.max(prior) * 0.12).max(1.);
            for p in &mut m.vertices {
                p[axis] += shift;
            }
        }
        last = Some((m.bounds()[1][axis], span));
        let start = result.mesh.vertices.len() as u32;
        result.mesh.vertices.extend(m.vertices);
        result
            .mesh
            .faces
            .extend(m.faces.into_iter().map(|f| f.map(|v| v + start)));
        let colors = if offcut {
            ["#aab9bf", "#1d9996"]
        } else {
            ["#1d9996", "#fa914a"]
        };
        result
            .colors
            .push((result.mesh.faces.len(), colors[i].into(), -1));
    }
    let [a, b] = result.mesh.bounds();
    for p in &mut result.mesh.vertices {
        for i in 0..2 {
            p[i] -= (a[i] + b[i]) / 2.;
        }
        p[2] -= a[2];
    }
}
pub fn cut(
    p: &Value,
    model: &Model,
    mode: &str,
    axis: usize,
    distance: f64,
    view: &str,
) -> Result<Model> {
    ensure!(
        model.report["shells"] == 1,
        "Join the separate shells before cutting"
    );
    let s = geometry::source(p)?;
    if axis == 3 && mode == "split" {
        let b = s.bounding_box().context("Empty solid")?;
        let h = b.max()[2] - b.min()[2];
        let mut first = None;
        for (i, d) in [
            (0, 0.),
            (1, 0.),
            (2, 0.),
            (2, crate::round(h * 0.15, 100.)),
            (2, crate::round(h * 0.04, 100.)),
        ] {
            if let Ok(m) = split_at(&s, mode, i, d, view) {
                if m.report["issue"] == "" {
                    return Ok(m);
                }
                if first.is_none() {
                    first = Some(m);
                }
            }
        }
        return first.context("No split available. Try Flat base instead.");
    }
    split_at(&s, mode, axis, distance, view)
}
fn split_at(s: &Manifold, mode: &str, axis: usize, distance: f64, view: &str) -> Result<Model> {
    ensure!(
        matches!(mode, "split" | "base") && axis < 3 && matches!(view, "cut" | "bed"),
        "Choose split or flat base, a valid axis and a cut or bed view"
    );
    let b = s.bounding_box().context("Empty solid")?;
    let span = b.max()[axis] - b.min()[axis];
    let split = mode == "split";
    let min = if split { 0.4 } else { 0.05 };
    let max = ((span - 0.4 + 1e-7) * 100.).floor() / 100.;
    ensure!(max >= min, "Choose a thicker axis");
    let distance = if distance == 0. {
        (if split {
            crate::round(span / 2., 100.)
        } else {
            0.4
        })
        .clamp(min, max)
    } else {
        distance
    };
    ensure!(
        (min..=max).contains(&distance),
        "Cut position must be between {min} and {max} mm"
    );
    let mut n = [0.; 3];
    n[axis] = 1.;
    let (hi, lo) = s.split_by_plane(n, b.min()[axis] + distance);
    ensure!(
        [&hi, &lo]
            .iter()
            .all(|v| !v.is_empty() && v.status().is_ok()),
        "Move the cut inward"
    );
    ensure!(
        (hi.volume() + lo.volume() - s.volume()).abs() <= s.volume() * 1e-6 + 1e-8,
        "The cut changed the volume. Move the plane slightly."
    );
    let mut result = Model::default();
    let mut parts = vec![];
    let mut issue = String::new();
    for (piece, high, name) in [
        (&lo, false, "part-a"),
        (&hi, true, if split { "part-b" } else { "flat-base" }),
    ] {
        if !high && !split {
            continue;
        }
        let m = on_bed(piece, axis, high)?;
        let blob = mesh::write(&m)?;
        let actual = mesh::read(&blob)?;
        let (closed, _, v, valid) = mesh::check(&actual)?;
        let area = contact(&actual);
        let shells = piece.decompose().len();
        let size = actual.size();
        let why = if shells != 1 {
            "separate pieces"
        } else if !valid || (v - piece.volume()).abs() > 0.01 + 1e-5 * piece.volume() {
            "STL volume check failed"
        } else if area <= 0. || actual.bounds()[0][2].abs() > 1e-5 {
            "no flat bed contact"
        } else if size.iter().any(|x| !(0.39999..=220.00001).contains(x)) {
            "size outside 0.4 to 220 mm"
        } else {
            ""
        };
        if issue.is_empty() && !why.is_empty() {
            issue = format!("{name} has {why}. Move the plane or change axes.");
        }
        let file = format!("{name}.stl");
        parts.push(json!({"file":file,"dimensions":size.map(|v|crate::round(v,100.)),"volume_mm3":crate::round(v,10000.),"contact_mm2":crate::round(area,1000.),"watertight":closed,"shells":shells}));
        result.files.insert(file, blob);
        result.parts.push(Part {
            name: name.into(),
            mesh: m,
            color: if high && split { "#fa914a" } else { "#1d9996" }.into(),
        });
    }
    let label = ["x", "y", "z"][axis];
    result.report = json!({"mode":mode,"axis":label,"distance":distance,"minimum":min,"maximum":max,"span":crate::round(span,100.),"parts":parts,"issue":issue});
    result.files.insert(
        "checks.json".into(),
        serde_json::to_vec_pretty(&result.report)?,
    );
    let instructions = if split {
        "A is the low side and B is the high side. Join the matching faces after printing."
    } else {
        "The low side was removed."
    };
    result.files.insert("PRINT.txt".into(),format!("LayerAnvil · Cut solid in millimetres\nPlane measured {distance} mm from minimum {}.\n{instructions}\nEach STL is centered separately, cut face down. Import separately or arrange before slicing. Colors in the preview identify geometry only. Check bed contact, supports and thin features before printing.\n",label.to_uppercase()).into_bytes());
    if view == "cut" {
        scene(
            &mut result,
            vec![geometry::solid_to_mesh(&lo)?, geometry::solid_to_mesh(&hi)?],
            axis,
            !split,
        )
    } else {
        let meshes = result.parts.iter().map(|p| p.mesh.clone()).collect();
        scene(&mut result, meshes, 0, false)
    }
    Ok(result)
}
