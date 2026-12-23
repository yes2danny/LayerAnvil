//! Editable creatures. Dimensions, rotations and order must stay in sync
//! with the object picker and the historical project recipes.
use super::*;

pub(super) fn creature(p: &Value) -> Result<Assembly> {
    const INK: &str = "#243242";
    const CORAL: &str = "#ed6954";
    let height = num(&p["height"], 35., 135., "Height")?;
    let coat = color(&p["color"])?;
    let ears = p["ears"].as_str().context("Invalid ears.")?;
    let face = p["face"].as_str().context("Invalid face.")?;
    let accessory = p["accessory"].as_str().context("Invalid accessory.")?;
    ensure!(
        matches!(face, "bright" | "resting" | "curious"),
        "Unknown expression."
    );
    let mut shapes = Vec::new();
    macro_rules! blob {
        ($name:expr,$size:expr,$pos:expr,$paint:expr)=>{blob!($name,$size,$pos,$paint,[0,0,0])};
        ($name:expr,$size:expr,$pos:expr,$paint:expr,$rot:expr)=>{blob!($name,$size,$pos,$paint,$rot,"sphere")};
        ($name:expr,$size:expr,$pos:expr,$paint:expr,$rot:expr,$kind:expr)=>{
            shapes.push(json!({"name":$name,"shape":$kind,"size":$size,"pos":$pos,"color":$paint,"rotation":$rot,"cut":false}))
        };
    }
    blob!(
        "Plinth",
        [44., 37., 3.6],
        [0., 0., 1.8],
        INK,
        [0, 0, 0],
        "cylinder"
    );
    blob!("Body", [34, 29, 33], [0, 1, 18], coat);
    blob!("Belly", [23, 10, 22], [0, -9, 16], CREAM);
    blob!("Head", [43, 34, 34], [0, -1, 39], coat);
    for (s, side) in [(-1., "Left"), (1., "Right")] {
        let named = |feature: &str| format!("{side} {feature}");
        blob!(named("foot"), [14, 17, 9], [s * 10., -8., 6.], CREAM);
        blob!(
            named("paw"),
            [10, 11, 17],
            [s * 14., -6., 19.],
            coat,
            [20., -s * 23., 0.]
        );
        match ears {
            "leaf" => {
                blob!(
                    named("ear"),
                    [11, 8, 24],
                    [s * 13., 1., 55.],
                    coat,
                    [0., 23. * s, 0.]
                );
                blob!(
                    named("inner ear"),
                    [6., 4.5, 16.],
                    [s * 14., -1.2, 56.],
                    CORAL,
                    [0., 23. * s, 0.]
                );
            }
            "round" => {
                blob!(named("ear"), [16, 11, 16], [s * 15., 1., 50.], coat);
                blob!(named("inner ear"), [10, 5, 10], [s * 15., -2.8, 51.], CREAM);
            }
            "point" => {
                blob!(
                    named("ear"),
                    [17, 14, 19],
                    [s * 14., 0., 52.],
                    coat,
                    [-4., s * 15., 0.],
                    "cone"
                );
                blob!(
                    named("inner ear"),
                    [10, 5, 12],
                    [s * 14., -4., 51.],
                    CORAL,
                    [0., s * 15., 0.],
                    "cone"
                );
            }
            "flop" => blob!(
                named("ear"),
                [11, 14, 27],
                [s * 20., -0.5, 37.],
                coat,
                [8., -12. * s, 0.]
            ),
            _ => bail!("Unknown creature feature."),
        }
        if face == "resting" {
            blob!(
                named("eyelid"),
                [6., 2.4, 1.6],
                [s * 8., -16.6, 40.],
                INK,
                [0., 9. * s, 14. * s]
            );
        } else {
            blob!(
                named("eye"),
                [6.6, 4., 8.5],
                [s * 8., -16.35, 41.],
                INK,
                [0., 0., 16. * s]
            );
            blob!(
                named("glint"),
                [2.25, 1.65, 2.4],
                [s * 8. - 0.65, -18., 42.4],
                "#ffffff"
            );
        }
        blob!(
            named("cheek"),
            [6., 2.7, 3.4],
            [s * 12., -14.45, 35.6],
            CORAL,
            [0., -s * 8., s * 24.]
        );
    }
    blob!("Nose", [4., 2.7, 2.5], [0., -17.9, 38.], INK);
    if face == "curious" {
        blob!("Mouth", [3.6, 2.2, 4.], [0., -17.3, 34.], INK);
    } else {
        for s in [-1., 1.] {
            blob!(
                "Smile",
                [4.3, 1.7, 1.45],
                [s * 1.6, -17.55, 35.2],
                INK,
                [0., s * 16., 0.]
            );
        }
    }
    match accessory {
        "sprout" => {
            blob!("Stem", [3.8, 4., 9.], [0, 1, 57], "#297761");
            for s in [-1., 1.] {
                blob!(
                    "Leaf",
                    [13., 6.8, 5.6],
                    [4.6 * s, 1., 61.],
                    "#82c84c",
                    [0., -s * 27., 0.]
                );
            }
        }
        "horn" => blob!("Horn", [10, 10, 16], [0, -2, 60], CREAM, [5, 0, 0], "cone"),
        "tuft" => {
            for s in [-1f64, 0., 1.] {
                blob!(
                    "Tuft",
                    [6, 6, 11],
                    [4. * s, 0., 56. - s.abs() * 1.6],
                    "#f39744",
                    [0., s * 22., 0.]
                );
            }
        }
        "none" => {}
        _ => bail!("Unknown creature feature."),
    }
    let mut items = Value::Array(shapes);
    let original = assemble(&items)?;
    let scale = height
        / original
            .solid
            .bounding_box()
            .context("Empty creature.")?
            .dimensions()[2];
    for shape in items.as_array_mut().unwrap() {
        for angle in shape["rotation"].as_array_mut().unwrap() {
            *angle = json!(angle.as_f64().unwrap() as i32);
        }
        for key in ["size", "pos"] {
            for coord in shape[key].as_array_mut().unwrap() {
                *coord = json!(round(coord.as_f64().unwrap() * scale, 100000.));
            }
        }
    }
    let mut result = assemble(&items)?;
    result.items = items;
    Ok(result)
}
