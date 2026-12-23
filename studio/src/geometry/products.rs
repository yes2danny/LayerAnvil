//! Carrier and hardware geometry. The fused preview has positive contact
//! between adjacent bands, while material parts share exact flat boundaries.
use super::*;
use precision::{Inlay, VECTOR_SPAN};

fn positive(section: &C) -> C {
    let loops: Vec<_> = section
        .to_polygons()
        .into_iter()
        .filter(|path| {
            path.iter()
                .zip(path.iter().cycle().skip(1))
                .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
                .sum::<f64>()
                > 0.
        })
        .collect();
    C::from_polygons(&loops)
}

fn backer(art: &C, rim: f64) -> C {
    let mut clean = positive(&art.grow(rim, 32)).simplify(0.055);
    for r in [2., 5., 12.] {
        if clean.decompose().len() <= 1 {
            return clean;
        }
        clean = positive(&clean.grow(r, 24).grow(-r, 24)).simplify(0.05);
    }
    if clean.decompose().len() > 1 {
        clean.hull()
    } else {
        clean
    }
}

type Point = [f64; 2];
fn disk([x, y]: Point, r: f64) -> C {
    C::circle(r, 64).translate(x, y)
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn shift(a: Point, v: Point, d: f64) -> Point {
    [a[0] + d * v[0], a[1] + d * v[1]]
}
fn delta(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn norm(a: Point) -> f64 {
    a[0].hypot(a[1])
}
fn segments(paths: &[Path]) -> impl Iterator<Item = (Point, Point)> + '_ {
    paths.iter().flat_map(|path| {
        path.iter()
            .copied()
            .zip(path.iter().copied().cycle().skip(1))
    })
}

fn balanced_loop(base: &C, paths: &[Path], up: Point, r: f64) -> Result<(Point, Point, Point)> {
    // Approach from outside along the area centroid, then attach to the
    // actual closest point on the outline, including on sloping edges.
    let mut center = [0.; 2];
    let mut total = 0.;
    for (a, b) in segments(paths) {
        let wedge = a[0] * b[1] - a[1] * b[0];
        total += wedge;
        for k in 0..2 {
            center[k] += (a[k] + b[k]) * wedge;
        }
    }
    ensure!(total > 0., "Move the loop to a wider area.");
    center = center.map(|x| x / (3. * total));
    let side = [up[1], -up[0]];
    let mut ceiling = f64::NEG_INFINITY;
    for (prev, current) in segments(&base.grow(r + 1.3, 64).to_polygons()) {
        let (a, b) = (delta(current, center), delta(prev, center));
        let (x, u) = (dot(a, side), dot(b, side));
        if (x > 0.) != (u > 0.) {
            let (y, v) = (dot(a, up), dot(b, up));
            ceiling = ceiling.max(y + (v - y) * x / (x - u));
        }
    }
    ensure!(ceiling.is_finite(), "Move the loop to a wider area.");
    let q = shift(center, up, ceiling);
    let p = segments(paths)
        .map(|(a, b)| {
            let d = delta(b, a);
            let t = dot(delta(q, a), d) / dot(d, d).max(1e-12);
            shift(a, d, t.clamp(0., 1.))
        })
        .min_by(|&a, &b| norm(delta(a, q)).total_cmp(&norm(delta(b, q))))
        .context("Empty outline.")?;
    let direction = delta(q, p);
    let length = norm(direction);
    ensure!(length > 0., "Move the loop to a wider area.");
    Ok((p, q, direction.map(|v| v / length)))
}

fn add_loop(base: &C, hole: f64, angle: f64, balance: bool) -> Result<C> {
    let up = [angle.to_radians().sin(), angle.to_radians().cos()];
    let r = hole / 2.;
    let paths = base.to_polygons();
    let (p, q, direction) = if balance {
        balanced_loop(base, &paths, up, r)?
    } else {
        let p = paths
            .iter()
            .flatten()
            .copied()
            .min_by(|&a, &b| dot(b, up).total_cmp(&dot(a, up)))
            .context("Empty outline.")?;
        (p, shift(p, up, r + 1.3), up)
    };
    let root = disk(shift(p, direction, -1.3), r + 1.8);
    let outline = base.union(&root.union(&disk(q, r + 2.4)).hull());
    let outline = if balance { positive(&outline) } else { outline };
    Ok(outline.difference(&disk(q, r)))
}

fn inset_pocket(base: &C, diameter: f64) -> Result<Point> {
    let region = base
        .grow(-diameter / 2. - 1.65, 24)
        .decompose()
        .into_iter()
        .min_by(|a, b| b.area().total_cmp(&a.area()))
        .context("This magnet will not fit. Reduce its diameter or enlarge the artwork.")?;
    let center = region.bounds().center();
    if disk(center, 0.06).difference(&region).is_empty() {
        return Ok(center);
    }
    region
        .to_polygons()
        .into_iter()
        .flatten()
        .min_by(|&a, &b| norm(delta(a, center)).total_cmp(&norm(delta(b, center))))
        .context("Empty magnet pocket.")
}

fn figure(p: &Value, source: &Value, size: f64, angle: f64) -> Result<Assembly> {
    if source["kind"] == "art" {
        if source["surface"].is_object() && flag(p, "useSurface", true)? {
            return sculpt::paired(p, size, angle);
        }
        return sculpt::inflate(p, size);
    }
    let mut model = assemble(&source["settings"]["items"])?;
    let height = model
        .solid
        .bounding_box()
        .context("Choose a nonempty model.")?
        .dimensions()[2];
    ensure!(height >= 0.01, "Choose a nonempty model.");
    let k = size / height;
    model.solid = model.solid.scale(k, k, k).rotate(0., 0., angle);
    Ok(model)
}

fn step(result: &mut Assembly, region: &C, bottom: f64, top: f64, tint: &str) -> Result<()> {
    let extra = if bottom == 0. { 0. } else { 0.12 };
    result.add(
        region.band(bottom - extra, top - bottom + extra),
        tint,
        false,
    )?;
    result.layers.push((
        region.band(bottom, top - bottom),
        json!({"from_mm":round(bottom,1000.),"to_mm":round(top,1000.),"color":tint}),
    ));
    Ok(())
}

fn add_inlay(
    result: &mut Assembly,
    params: Inlay<'_>,
    p: &Value,
    bottom: f64,
    layer: f64,
) -> Result<()> {
    let base = params.base;
    let paint = params.backing;
    result.add(base.band(bottom - 0.1, layer + 0.1), paint, false)?;
    let (inks, precision) = params.partition(p)?;
    result.precision = precision;
    result.contours = params.vector;
    for ink in &inks {
        if ink.region.is_empty() {
            continue;
        }
        result.layers.push((ink.region.band(bottom,layer),json!({
            "from_mm":bottom,"to_mm":round(bottom+layer,1000.),"color":ink.tint,
            "inks":ink.indices,"regionIds":ink.changes,"backing":ink.tint.eq_ignore_ascii_case(paint)
        })));
    }
    if flag(p, "undercoat", false)? && p["product"] != "magnet" && inks.len() > 1 {
        let tint = &inks
            .iter()
            .min_by_key(|ink| std::cmp::Reverse(brightness(&ink.tint)))
            .unwrap()
            .tint;
        let mut patches = C::empty();
        for ink in &inks {
            if !ink.tint.eq_ignore_ascii_case(paint) {
                patches = patches.union(&ink.region.grow(-1.15, 24).grow(0.30, 24));
            }
        }
        let core = patches
            .intersection(&base.grow(-1.45, 32))
            .simplify(0.025)
            .retain_area(3.);
        ensure!(
            !tint.eq_ignore_ascii_case(paint) && !core.is_empty(),
            "The undercoat needs a light face color and wider filled regions."
        );
        let insert = core.band(bottom - 0.4, 0.4);
        result.layers[0].0 = result.layers[0].0.difference(&insert);
        result.layers.push((
            insert,
            json!({"from_mm":round(bottom-0.4,1000.),"to_mm":bottom,"color":tint,"internal":true}),
        ));
    }
    Ok(())
}

pub(super) fn product(p: &Value) -> Result<Assembly> {
    let kind = p["product"].as_str().context("Unknown product.")?;
    ensure!(
        matches!(
            kind,
            "keychain"
                | "badge"
                | "magnet"
                | "necklace"
                | "stamp"
                | "cutter"
                | "standee"
                | "figure"
        ),
        "Unknown product."
    );
    let mut source = &p["source"];
    ensure!(
        matches!(source["kind"].as_str(), Some("builder" | "art")),
        "Choose 3D solids or a sampled image."
    );
    let size = num(&p["size"], 28., 150., "Design size")?;
    let angle = num(&p["angle"], -180., 180., "View angle")?;
    if kind == "figure" {
        return figure(p, source, size, angle);
    }
    let rim = num(&p["rim"], 1., 6., "Border")?;
    let thickness = num(&p["thickness"], 2., 7., "Backing")?;
    let count = integer(&p["colors"], 1, 6, "Colors")?;
    let mut smooth = num(&p["smooth"], 0.12, 0.9, "Smoothing")?;
    if kind == "standee" && source.get("standeeSmoothing").is_some() {
        smooth = smooth.max(num(
            &source["standeeSmoothing"],
            0.12,
            0.9,
            "Standee smoothing",
        )?);
    }
    num(&p["tolerance"], 0., 190., "Tolerance")?;
    let layer = num(&p["layer"], 0.4, 1.4, "Color depth")?;
    let overrides = match p.get("paints") {
        Some(paints) => paints
            .as_array()
            .filter(|a| a.len() <= 6)
            .context("Invalid palette.")?
            .as_slice(),
        None => &[],
    };
    let trimmed;
    if source["kind"] == "builder" && flag(p, "trimBase", false)? {
        let items = source["settings"]["items"]
            .as_array()
            .context("Invalid source shapes.")?;
        ensure!(items.len() <= 64, "Use 1–64 shapes.");
        let keep: Vec<_> = items
            .iter()
            .filter(|item| {
                !matches!(
                    item["name"]
                        .as_str()
                        .unwrap_or_default()
                        .to_ascii_lowercase()
                        .as_str(),
                    "display base" | "upper platform" | "plinth" | "pedestal" | "base"
                )
            })
            .collect();
        if !keep.is_empty() {
            trimmed = json!({"kind":"builder","settings":{"items":keep}});
            source = &trimmed;
        }
    }
    let inlay =
        flag(p, "inlay", false)? && matches!(kind, "keychain" | "badge" | "magnet" | "necklace");
    let vector = inlay && source["contours"].is_object() && flag(p, "useContours", true)?;
    let (art, profiles) = if vector {
        let (art, profiles) = precision::outlines(&source["contours"])?;
        let scale = size / VECTOR_SPAN;
        (
            if scale == 1. {
                art
            } else {
                art.scale(scale, scale)
            },
            profiles,
        )
    } else {
        let profiles = tracing::profiles(
            p,
            source,
            size,
            smooth,
            count,
            inlay && flag(p, "softEdges", false)?,
        )?;
        (profiles[0].0.clone(), profiles)
    };
    let mut base = backer(&art, rim);
    ensure!(
        !base.is_empty(),
        "Increase scale or reduce smoothing to retain visible features."
    );
    let mut colors = Vec::new();
    for (i, (_, tint)) in profiles.iter().enumerate() {
        match overrides.get(i) {
            Some(v) if !v.is_null() && v != "" => colors.push(color(v)?.to_owned()),
            _ => colors.push(tint.clone()),
        }
    }
    let paint = if p["border"] == "auto" {
        let darkest = if vector {
            colors.last().unwrap()
        } else {
            colors.iter().min_by_key(|c| brightness(c)).unwrap()
        };
        if (inlay || brightness(darkest) < 245) && colors.len() > 1 {
            darkest.as_str()
        } else {
            DARK
        }
    } else {
        color(&p["border"])?
    };
    let mut result = Assembly::new();
    match kind {
        "cutter" => {
            let cavity = positive(&art.grow(0.85, 24).grow(-0.85, 24)).simplify(0.08);
            let cavity = if cavity.decompose().len() > 1 {
                base
            } else {
                cavity
            };
            for (radius, h) in [(4., 2.4), (1.65, 11.), (0.86, 15.)] {
                let wall = cavity.grow(radius, 32).difference(&cavity);
                result.add(wall.extrude(h), paint, false)?;
            }
            return Ok(result);
        }
        "keychain" => {
            base = add_loop(
                &base,
                num(&p["hole"], 3., 8., "Hole")?,
                num(&p["mount"], -180., 180., "Loop angle")?,
                flag(p, "balance", false)?,
            )?
        }
        "necklace" => {
            let hole = num(&p["hole"], 3., 8., "Hole")?;
            for angle in [-65., 65.] {
                base = add_loop(&base, hole, angle, false)?;
            }
        }
        "stamp" => {
            let mut outline = art.difference(&art.grow(-1.15, 0));
            for (region, _) in profiles.iter().skip(1) {
                outline = outline.union(&region.difference(&region.grow(-1.1, 0)));
            }
            result.add(base.mirror(1., 0.).extrude(thickness), paint, false)?;
            result.add(
                outline.mirror(1., 0.).band(thickness - 0.2, 2.2),
                &profiles[0].1,
                false,
            )?;
            return Ok(result);
        }
        _ => {}
    }
    let mut engraving = None;
    let title = p["label"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    if !title.is_empty() {
        let [x, y] = base.bounds().min();
        let u = base.bounds().max()[0];
        let factor = ((u - x - 5.) / (title.len() as f64 * 6.2)).clamp(0.72, 1.6);
        let label = text_profile(&title, factor)?;
        let w = (u - x).max(title.len() as f64 * factor * 6.2 + 6.);
        let h = 7.26 * factor + 6.;
        let (cx, cy) = ((x + u) / 2., y - h / 2. + 1.8);
        base = base.union(&rounded(w, h, 2.7).translate(cx, cy));
        engraving = Some(label.translate(cx, cy));
    }
    step(&mut result, &base, 0., thickness, paint)?;
    if kind == "magnet" {
        let bore = num(&p["magnet"], 4., 18., "Magnet diameter")? + 0.35;
        let depth = num(&p["depth"], 1., 5., "Magnet thickness")? + 0.2;
        ensure!(
            thickness - depth >= 1.19,
            "Increase the backing. The pocket needs 1.2 mm of roof above the magnet."
        );
        let center = inset_pocket(&base, bore)?;
        let tool = disk(center, bore / 2.).band(-0.4, depth + 0.4);
        result.layers[0].0 = result.layers[0].0.difference(&tool);
        result.add(tool, paint, true)?;
    }
    if inlay {
        let params = Inlay {
            base: &base,
            profiles: &profiles,
            colors: &colors,
            backing: paint,
            engraving: engraving.as_ref(),
            vector,
            size,
        };
        add_inlay(&mut result, params, p, thickness, layer)?;
        return Ok(result);
    }
    for (i, (mut region, _)) in profiles.into_iter().enumerate() {
        if let (0, Some(label)) = (i, &engraving) {
            region = region.union(label);
        }
        step(
            &mut result,
            &region,
            thickness + i as f64 * layer,
            thickness + (i + 1) as f64 * layer,
            &colors[i],
        )?;
    }
    if kind == "standee" {
        let [a, b] = base.bounds().min();
        let [c, d] = base.bounds().max();
        let foot = rounded(c - a + 6., ((d - b) * 0.37).max(19.), 4.);
        // The original Manifold wrapper evaluated NumTri on a copy. Keep
        // the source CSG tree lazy so the rotated foot has the same seam.
        let _ = result.solid.clone().num_tri();
        result.solid = result
            .solid
            .translate(-(a + c) / 2., -b + 1., -thickness / 2.)
            .rotate(90., 0., 0.);
        result.add(foot.extrude(4.), paint, false)?;
        result.layers.clear();
    }
    Ok(result)
}
