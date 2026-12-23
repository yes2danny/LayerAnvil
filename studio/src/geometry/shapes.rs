//! Sequential solids and cut tools from the shape editor.
use super::*;

fn vector(data: &Value, low: f64, high: f64) -> Result<[f64; 3]> {
    let v = data
        .as_array()
        .filter(|v| v.len() == 3)
        .context("Expected X, Y and Z values.")?;
    let val = |i: usize| num(&v[i], low, high, "Dimension or position");
    Ok([val(0)?, val(1)?, val(2)?])
}

fn unit(solid: M) -> Result<M> {
    let b = solid.bounding_box().context("The shape is empty.")?;
    let [x, y, z] = b.center();
    let [w, h, d] = b.dimensions();
    ensure!(w > 0. && h > 0. && d > 0., "Choose a nonempty shape.");
    Ok(solid.translate(-x, -y, -z).scale(1. / w, 1. / h, 1. / d))
}

fn stl(data: &Value) -> Result<M> {
    let data = bytes(data, 11_200_000)?;
    ensure!(
        (84..=8_388_608).contains(&data.len()),
        "Choose a closed STL smaller than 8 MB."
    );
    let mut mesh = crate::mesh::read(&data)?;
    ensure!(
        !mesh.vertices.is_empty() && (4..=160000).contains(&mesh.faces.len()),
        "Use an STL with up to 160,000 triangles."
    );
    ensure!(
        crate::mesh::check(&mesh)?.3,
        "Use a closed, correctly wound STL."
    );
    for axis in 0..3 {
        let (low, high) = mesh
            .vertices
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p[axis]), hi.max(p[axis]))
            });
        ensure!(
            high > low && (high - low).is_finite(),
            "Choose a closed, nonempty STL."
        );
        let center = (high + low) / 2.;
        for v in &mut mesh.vertices {
            v[axis] = (v[axis] - center) / (high - low);
        }
    }
    let solid = mesh_to_solid(&mesh)?;
    ensure!(solid.volume() > 0., "Use a closed, correctly wound STL.");
    Ok(solid)
}

fn primitive(kind: &str, data: &Value) -> Result<M> {
    Ok(match kind {
        "text" => unit(text_profile(data.as_str().context("Invalid text.")?, 1.)?.extrude(1.))?,
        "sphere" => M::sphere(0.5, 48),
        "cylinder" => M::cylinder(1., 0.5, 0.5, 64, true),
        "cone" => M::cylinder(1., 0.5, 0., 48, true),
        "ring" => M::revolve(&C::circle(0.1, 24).translate(0.4, 0.), 64, 360.).scale(1., 1., 5.),
        "star" => {
            let points: Vec<_> = (0..10)
                .map(|i| {
                    let angle = i as f64 * std::f64::consts::PI / 5.;
                    let r = if i % 2 == 0 { 0.5 } else { 0.245 };
                    [-angle.sin() * r, angle.cos() * r]
                })
                .collect();
            unit(C::from_simple_polygon(&points).extrude(1.))?
        }
        "box" => M::cube(1., 1., 1., true),
        "wedge" => M::hull_pts(&[
            [-0.5, -0.5, -0.5],
            [0.5, -0.5, -0.5],
            [-0.5, -0.5, 0.5],
            [-0.5, 0.5, -0.5],
            [0.5, 0.5, -0.5],
            [-0.5, 0.5, 0.5],
        ]),
        "stl" => stl(data)?,
        _ => bail!("Unknown primitive."),
    })
}

pub(super) fn assemble(items: &Value) -> Result<Assembly> {
    let items = items
        .as_array()
        .filter(|v| (1..=64).contains(&v.len()))
        .context("Use 1–64 shapes.")?;
    let mut assembly = Assembly::new();
    for item in items {
        ensure!(
            item["name"]
                .as_str()
                .is_some_and(|name| name.chars().count() <= 48),
            "Invalid shape name."
        );
        let kind = item["shape"].as_str().context("Invalid shape.")?;
        let cut = item["cut"].as_bool().context("Invalid operation.")?;
        let paint = color(&item["color"])?;
        let [w, h, d] = vector(&item["size"], 0.2, 220.)?;
        let [rx, ry, rz] = vector(&item["rotation"], -360., 360.)?;
        let [x, y, z] = vector(&item["pos"], -220., 220.)?;
        let part = primitive(kind, &item["data"])?
            .scale(w, h, d)
            .rotate(rx, ry, rz)
            .translate(x, y, z);
        assembly.add(part, paint, cut)?;
    }
    Ok(assembly)
}
