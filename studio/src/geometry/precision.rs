//! Closed vector contours and editable inlay partitions. Resolve vector
//! intersections in the original 65 mm frame before applying a print scale.
use super::*;
use sha2::{Digest, Sha256};

pub(super) const VECTOR_SPAN: f64 = 65.;
pub(super) fn outlines(data: &Value) -> Result<(C, Profiles)> {
    let extent = num(&data["extent"], 1., 10000., "Drawing extent")?;
    let scale = VECTOR_SPAN / extent;
    let mut budget = 40000;
    let mut section = |rings: &Value| -> Result<C> {
        let rings = rings
            .as_array()
            .filter(|a| (1..=1000).contains(&a.len()))
            .context("Expected a list of closed rings.")?;
        let mut paths = Vec::new();
        for points in rings {
            let points = points
                .as_array()
                .filter(|a| (3..=budget).contains(&a.len()))
                .context("Simplify the vector drawing to 40,000 points.")?;
            budget -= points.len();
            let mut path = Vec::new();
            for point in points {
                let coords = point
                    .as_array()
                    .filter(|a| a.len() == 2)
                    .context("Invalid contour coordinates.")?;
                let coordinate = |i: usize| {
                    num(
                        &coords[i],
                        -extent * 1.01,
                        extent * 1.01,
                        "Contour coordinate",
                    )
                    .map(|v| v * scale)
                };
                path.push([coordinate(0)?, coordinate(1)?]);
            }
            paths.push(path);
        }
        let region = C::from_polygons(&paths);
        ensure!(!region.is_empty(), "Check the ring winding of the drawing.");
        Ok(region)
    };
    let art = section(&data["outline"])?;
    let [w, h] = art.bounds().dimensions();
    ensure!(
        (w.max(h) - VECTOR_SPAN).abs() <= 0.05,
        "Drawing extent must match its longest side."
    );
    let fills = data["fills"]
        .as_array()
        .filter(|a| (1..=5).contains(&a.len()))
        .context("Choose one to five fills plus the outline.")?;
    let mut profiles = Vec::new();
    let mut available = art.clone();
    for fill in fills {
        let region = section(&fill["rings"])?;
        ensure!(
            region.difference(&available).area() <= 0.001,
            "Vector fills must lie inside the outline without overlap."
        );
        let region = region.intersection(&available);
        available = available.difference(&region);
        profiles.push((region, color(&fill["color"])?.to_owned()));
    }
    profiles.push((available, color(&data["edge"])?.to_owned()));
    Ok((art, profiles))
}

fn rings(section: &C) -> Vec<Path> {
    let mut paths = section.to_polygons();
    for v in paths.iter_mut().flatten().flatten() {
        *v = round(*v, 1e7);
    }
    paths
}
fn component_id(section: &C, vector: bool) -> String {
    let mut hash = Sha256::new();
    hash.update(if vector { "vector" } else { "trace" });
    for path in section.to_polygons() {
        hash.update((path.len() as u32).to_le_bytes());
        for n in path.into_iter().flatten() {
            hash.update(n.to_le_bytes());
        }
    }
    format!("{:x}", hash.finalize())[..20].to_owned()
}
fn cleaned(section: &C) -> C {
    section
        .grow(-0.10, 12)
        .grow(0.08, 12)
        .simplify(0.027)
        .retain_area(0.085)
}

pub(super) struct Ink {
    pub tint: String,
    pub region: C,
    pub indices: Vec<usize>,
    pub changes: Vec<String>,
}
#[derive(Default)]
struct Fill {
    tint: String,
    paths: Vec<Path>,
    indices: Vec<usize>,
    changes: Vec<String>,
}

fn ink_for<'a>(inks: &'a mut Vec<Fill>, tint: &str) -> &'a mut Fill {
    if let Some(index) = inks.iter().position(|ink| ink.tint == tint) {
        return &mut inks[index];
    }
    inks.push(Fill {
        tint: tint.to_owned(),
        ..Default::default()
    });
    inks.last_mut().unwrap()
}

pub(super) struct Inlay<'a> {
    pub base: &'a C,
    pub profiles: &'a Profiles,
    pub colors: &'a [String],
    pub backing: &'a str,
    pub engraving: Option<&'a C>,
    pub vector: bool,
    pub size: f64,
}

impl Inlay<'_> {
    pub fn partition(&self, p: &Value) -> Result<(Vec<Ink>, Value)> {
        let empty = serde_json::Map::new();
        let edits = match p.get("regionPaints") {
            Some(value) => value.as_object().context("Invalid detail colors.")?,
            None => &empty,
        };
        let vector = self.vector;
        let backing = self.backing.to_ascii_lowercase();
        let scale = if vector { self.size / VECTOR_SPAN } else { 1. };
        let mut fills = Vec::new();
        for (i, tint) in self.colors.iter().enumerate() {
            ink_for(&mut fills, &tint.to_ascii_lowercase())
                .indices
                .push(i);
        }
        let order: Vec<_> = fills.iter().map(|f| f.tint.clone()).collect();
        let mut regions = Vec::new();
        let mut fixed = Vec::new();
        let mut edge = C::square(4. * VECTOR_SPAN, 4. * VECTOR_SPAN, true);
        let mut matched = 0;
        for (i, (profile, _)) in self.profiles.iter().enumerate() {
            let original = self.colors[i].to_ascii_lowercase();
            if let (0, Some(label)) = (i, self.engraving) {
                let label = if vector {
                    label.clone()
                } else {
                    cleaned(label)
                };
                ink_for(&mut fills, &original)
                    .paths
                    .extend(label.to_polygons());
                fixed.push(json!({"rings":rings(&label),"color":original}));
            }
            let next = self.profiles.get(i + 1);
            let exterior = vector && next.is_none() && original == backing;
            let section = if vector {
                if next.is_some() {
                    edge = edge.difference(profile);
                }
                if exterior {
                    edge.clone()
                } else {
                    profile.clone()
                }
            } else if let Some((next, _)) = next {
                cleaned(&profile.difference(next))
            } else {
                cleaned(profile)
            };
            for mut part in section.decompose() {
                // Open edge strokes belong to the rim. Enclosed details in
                // the very same ink are still individually selectable.
                if exterior
                    && part.bounds().min() == edge.bounds().min()
                    && part.bounds().max() == edge.bounds().max()
                {
                    continue;
                }
                let id = component_id(&part, vector);
                let shade = if let Some(value) = edits.get(&id) {
                    matched += 1;
                    let shade = color(value)?.to_ascii_lowercase();
                    ink_for(&mut fills, &shade).changes.push(id.clone());
                    shade
                } else {
                    original.clone()
                };
                if scale != 1. {
                    part = part.scale(scale, scale);
                }
                let area = part.area();
                let narrow = part.grow(-0.2, 12).is_empty();
                regions.push(json!({
                    "id":id,"color":shade,"original":original,"area":area,
                    "flagged":area<1.||narrow,"narrow":narrow,"rings":rings(&part)
                }));
                if shade != backing {
                    ink_for(&mut fills, &shade).paths.extend(part.to_polygons());
                }
            }
        }
        ensure!(
            matched == edits.len(),
            "Detail colors no longer match this artwork. Reset colors."
        );
        let mut inks = Vec::new();
        let mut remaining = self.base.clone();
        let mut carrier = Fill::default();
        for fill in fills {
            if fill.tint == backing {
                carrier = fill;
            } else if !fill.paths.is_empty() {
                let region = C::from_polygons(&fill.paths);
                remaining = remaining.difference(&region);
                inks.push(Ink {
                    tint: fill.tint,
                    region,
                    indices: fill.indices,
                    changes: fill.changes,
                });
            }
        }
        let precision = json!({"base":rings(self.base),"backing":backing,"regions":regions,"fixed":fixed,"order":order});
        inks.push(Ink {
            tint: backing,
            region: remaining,
            indices: carrier.indices,
            changes: carrier.changes,
        });
        ensure!(
            edits.is_empty() || inks.len() <= 5,
            "Use up to five colors including the backing."
        );
        Ok((inks, precision))
    }
}
