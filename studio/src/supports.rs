//! Survey the exported triangles. Thresholds change reinforcement only.
use crate::Mesh;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn enabled(p: &Value) -> bool {
    let s = &p["settings"];
    match p["kind"].as_str() {
        Some("creature") => s["treeSupports"] != false,
        Some("builder") => s["adaptiveSupports"] == true,
        _ => false,
    }
}
fn down(m: &Mesh, f: [u32; 3]) -> bool {
    let [a, b, c] = f.map(|i| m.vertices[i as usize]);
    (b[0] - a[0]) * (c[1] - a[1]) < (b[1] - a[1]) * (c[0] - a[0])
}
pub fn mask(m: &Mesh) -> Vec<bool> {
    let z = m.bounds()[0][2];
    m.faces
        .iter()
        .map(|&f| down(m, f) && f.iter().any(|&i| m.vertices[i as usize][2] > z))
        .collect()
}
pub fn survey(p: &Value, m: &Mesh) -> Value {
    let z = m.bounds()[0][2];
    let axes: [_; 8] = std::array::from_fn(|i| (i as f64 * std::f64::consts::PI / 8.).sin_cos());
    let mut ext = [[f64::NEG_INFINITY; 16]; 2];
    let mut height = 0.0_f64;
    let mut count = 0;
    for &f in &m.faces {
        if !down(m, f) {
            continue;
        }
        let points = f.map(|i| m.vertices[i as usize]);
        let over = points.iter().any(|a| a[2] > z) as usize;
        count += over;
        for [x, y, h] in points {
            height = height.max(h - z);
            for (j, (s, c)) in axes.iter().enumerate() {
                let q = x * c + y * s;
                ext[over][j] = ext[over][j].max(q);
                ext[over][j + 8] = ext[over][j + 8].max(-q);
            }
        }
    }
    let reach = (0..16).fold(0_f64, |v, i| v.max(ext[1][i] - ext[0][i]));
    let long = reach.is_finite() && reach >= 6.;
    let reinforced = count > 0 && (height >= 60. || reach >= 6.);
    let mut reasons = vec![];
    if height >= 60. {
        reasons.push(format!("undersides up to {height:.1} mm high"));
    }
    if !reach.is_finite() {
        reasons.push("no flat base detected".into());
    } else if long {
        reasons.push(format!("{reach:.1} mm beyond the base"));
    }
    let description = if count == 0 {
        "No downward faces above the bed. Automatic trees stay enabled.".into()
    } else if reinforced {
        format!(
            "Reinforced trees (3 mm) for {}. Denser contact layers. Small overhangs included.",
            reasons.join(" and ")
        )
    } else {
        "Standard trees. Small overhangs included.".into()
    };
    let mut settings = BTreeMap::from([
        ("enable_support", "1"),
        ("support_type", "tree(auto)"),
        ("support_remove_small_overhang", "0"),
        ("support_critical_regions_only", "0"),
        ("support_on_build_plate_only", "0"),
        ("bridge_no_support", "0"),
    ]);
    if reinforced {
        settings.insert("tree_support_branch_diameter", "3");
        settings.insert("support_interface_spacing", "0.25");
    }
    if long {
        settings.insert("support_threshold_angle", "40");
    }
    if (p["kind"] == "creature" && p["settings"]["accessory"] == "horn")
        || (p["kind"] == "builder" && p["settings"]["classicWalls"] == true)
    {
        settings.insert("wall_generator", "classic");
    }
    json!({"description":description,"faces":count,"reinforced":reinforced,"settings":settings})
}
#[test]
fn small_and_high_contacts() {
    let mut m = Mesh {
        vertices: vec![
            [0., 0., 0.],
            [0., 1., 0.],
            [1., 0., 0.],
            [0.0001, 0., 0.001],
        ],
        faces: vec![[0, 1, 2], [0, 1, 3]],
    };
    let p = json!({"kind":"creature","settings":{"accessory":"horn"}});
    assert_eq!(mask(&m), [false, true]);
    assert_eq!(survey(&p, &m)["reinforced"], false);
    m.vertices[3][2] = 60.;
    let s = survey(&p, &m);
    assert_eq!(s["reinforced"], true);
    assert_eq!(s["settings"]["wall_generator"], "classic");
    assert_eq!(s["settings"]["support_remove_small_overhang"], "0");
}
