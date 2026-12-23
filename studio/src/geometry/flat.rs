use super::*;

pub(super) fn keychain(p: &Value) -> Result<Assembly> {
    let text = p["text"].as_str().context("Choose a name.")?;
    let size = num(&p["letter"], 7., 14., "Letter height")?;
    let hole = num(&p["hole"], 3., 7., "Hole diameter")?;
    let base = num(&p["thickness"], 2., 6., "Thickness")?;
    let style = p["style"].as_str().context("Choose a tag shape.")?;
    ensure!(
        matches!(style, "capsule" | "outline" | "label")
            && matches!(p["detail"].as_str(), Some("raised" | "recessed")),
        "Choose a tag shape and lettering style."
    );
    let label = text_profile(text, size / 7.26)?;
    let width = (text.len() as f64 * 6.2 - 0.94) * size / 7.26;
    let depth = size + 9.;
    let length = width + hole + 15.;
    ensure!(
        length <= 210.,
        "Use fewer letters or a smaller font to stay within 210 mm."
    );
    let x = -length / 2. + 4. + hole / 2.;
    let mut letters = label.translate((hole + 5.) / 2., 0.);
    let body = if style == "outline" {
        // Tie isolated strokes and spaces back into one continuous spine.
        letters
            .grow(2.25, 24)
            .union(&rounded(length - 6., 5.6, 2.5))
            .union(&C::circle(hole / 2. + 3.4, 64).translate(x, 0.))
            .grow(1.1, 24)
            .grow(-1.1, 24)
    } else {
        rounded(
            length,
            depth,
            if style == "capsule" {
                depth / 2. - 0.1
            } else {
                3.8
            },
        )
    };
    let aperture = C::circle(hole / 2., 64).translate(x, 0.);
    let mut assembly = Assembly::new();
    assembly.add(
        body.difference(&aperture).extrude(base),
        color(&p["color"])?,
        false,
    )?;
    let raised = p["detail"] == "raised";
    if style == "label" {
        letters = letters.union(&body.grow(-1.15, 0).difference(&body.grow(-2.05, 0)));
    }
    assembly.add(
        letters.band(base - if raised { 0.2 } else { 0.8 }, 1.2),
        CREAM,
        !raised,
    )?;
    Ok(assembly)
}

pub(super) fn height_map(p: &Value) -> Result<Assembly> {
    let w = integer(&p["cols"], 8, 160, "Pixel width")?;
    let h = integer(&p["rows"], 8, 160, "Pixel height")?;
    let raw = bytes(&p["pixels"], (w * h).div_ceil(3) * 4)?;
    ensure!(raw.len() == w * h, "Invalid pixel count.");
    let width = num(&p["span"], 30., 160., "Long side")?;
    let low = num(&p["thickness"], 1.6, 6., "Base")?;
    let high = num(&p["height"], 0.6, 8., "Relief height")?;
    let mid = num(&p["threshold"], 1., 99., "Threshold")? / 100.;
    let invert = p["invert"].as_bool().context("Invalid invert setting.")?;
    let tone = p["tone"].as_str().context("Choose a relief style.")?;
    let pitch = width / (w.max(h) - 1) as f64;
    let mut mesh = Mesh::default();
    let (mut min, mut max) = (1f64, 0f64);
    for y in 0..h {
        for x in 0..w {
            let mut value = raw[(h - 1 - y) * w + x] as f64 / 255.;
            if !invert {
                value = 1. - value;
            }
            value = match tone {
                "smooth" => value,
                "stamp" => u8::from(value >= mid) as f64,
                "steps" => round(value, 4.),
                _ => bail!("Choose a relief style."),
            };
            min = min.min(value);
            max = max.max(value);
            mesh.vertices.push([
                (x as f64 - (w - 1) as f64 / 2.) * pitch,
                (y as f64 - (h - 1) as f64 / 2.) * pitch,
                low + high * value,
            ]);
        }
    }
    ensure!(
        max - min >= 0.005,
        "The relief is flat. Change the threshold or choose different artwork."
    );
    let ring: Vec<_> = (0..w - 1)
        .chain((0..h - 1).map(|y| y * w + w - 1))
        .chain((1..w).rev().map(|x| w * (h - 1) + x))
        .chain((1..h).rev().map(|y| y * w))
        .collect();
    for &i in &ring {
        let [x, y, _] = mesh.vertices[i];
        mesh.vertices.push([x, y, 0.]);
    }
    let center = mesh.vertices.len();
    mesh.vertices.push([0.; 3]);
    for side in 0..2 {
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                let a = y * w + x;
                let face = if side == 0 {
                    [a, a + 1, a + w + 1]
                } else {
                    [a, a + w + 1, a + w]
                };
                mesh.faces.push(face.map(|i| i as u32));
            }
        }
    }
    for side in 0..3 {
        for (i, &b) in ring.iter().enumerate() {
            let j = (i + 1) % ring.len();
            let (c, d, e) = (ring[j], i + w * h, j + w * h);
            let face = match side {
                0 => [b, d, e],
                1 => [e, c, b],
                _ => [e, d, center],
            };
            mesh.faces.push(face.map(|k| k as u32));
        }
    }
    let mut assembly = Assembly::new();
    assembly.add(
        mesh_to_solid(&mesh)?.simplify(0.003),
        color(&p["color"])?,
        false,
    )?;
    Ok(assembly)
}
