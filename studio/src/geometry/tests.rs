//! Geometry regressions from the previous LayerAnvil project generator.
//! Fixtures are generated in memory. No local library or printer is used.
use super::*;
use crate::mesh;

fn project(kind: &str, p: Value) -> Value {
    json!({"version":1,"kind":kind,"settings":p})
}

fn solid(project: &Value) -> Result<Model> {
    let model = build(project)?;
    let mesh = &model.mesh;
    let (_, _, volume, valid) = mesh::check(&mesh::read(&mesh::write(mesh)?)?)?;
    ensure!(
        valid && model.report["shells"] == 1,
        "Expected a single printable solid."
    );
    let bounds = mesh.bounds();
    assert!((bounds[1][0] + bounds[0][0]).abs() < 0.001);
    assert!((bounds[1][1] + bounds[0][1]).abs() < 0.001);
    assert!(bounds[0][2].abs() < 0.001);
    let expected = model.report["volume_mm3"].as_f64().unwrap();
    assert!((volume - expected).abs() < 0.01 + expected * 1e-5);
    assert_eq!(model.colors.last().unwrap().0, mesh.faces.len());
    for (i, part) in model.parts.iter().enumerate() {
        let step = &model.report["steps"][i];
        assert_eq!(step["color"], part.color);
        let bounds = part.mesh.bounds();
        assert!((bounds[0][2] - step["from_mm"].as_f64().unwrap()).abs() < 0.001);
        assert!((bounds[1][2] - step["to_mm"].as_f64().unwrap()).abs() < 0.001);
        assert!(mesh::check(&mesh::read(&mesh::write(&part.mesh)?)?)?.3);
    }
    Ok(model)
}

fn reference_volume(model: &Model, want: f64) {
    let volume = model.report["volume_mm3"].as_f64().unwrap();
    assert!(
        (volume - want).abs() < 0.01 + want * 1e-6,
        "Expected {want} mm³, got {volume} mm³"
    );
}

#[test]
fn builder_primitives_stl_and_ordered_cuts() -> Result<()> {
    let mut item = json!({"name":"Shape","size":[10,10,10],"pos":[0,0,0],"rotation":[0,0,0],"color":"#279997","cut":false});
    for (shape, volume) in [
        ("box", 1.),
        ("sphere", 0.51835758),
        ("cylinder", 0.78413712),
        ("cone", 0.26105238),
        ("ring", 0.38966327),
        ("wedge", 0.5),
        ("star", 0.41850996),
        ("text", 0.37100206),
    ] {
        item["shape"] = json!(shape);
        item["data"] = json!("RUST 1");
        let model = build(&project("builder", json!({"items":[item]})))?;
        reference_volume(&model, volume * 1000.);
    }
    item["shape"] = json!("box");
    let cube = solid(&project("builder", json!({"items":[item]})))?;
    item["shape"] = json!("stl");
    item["data"] = json!(STANDARD.encode(mesh::write(&cube.mesh)?));
    let tool = json!({"name":"Hole","shape":"cylinder","size":[5,5,20],"pos":[0,0,0],"rotation":[0,0,0],"color":"#ee7766","cut":true});
    let model = solid(&project("builder", json!({"items":[item,tool]})))?;
    reference_volume(&model, 1000. - 0.78413712 * 250.);
    assert!(model
        .colors
        .iter()
        .any(|(_, tint, index)| tint == "#ee7766" && *index == 1));
    assert!(build(&project("builder", json!({"items":[tool,item]}))).is_err());
    Ok(())
}

#[test]
fn all_tag_styles_keep_hole_and_letter_height() -> Result<()> {
    for (style, raised, recessed) in [
        ("label", 3709.8654968, 3159.0693564),
        ("outline", 2164.531071, 1847.3642581),
        ("capsule", 3388.5924192, 3071.4256064),
    ] {
        for (detail, volume, z) in [("raised", raised, 4.), ("recessed", recessed, 3.)] {
            let tag = project(
                "keychain",
                json!({"style":style,"text":"A B09","thickness":3,"letter":10,"hole":5,"detail":detail,"color":"#4972f5"}),
            );
            let model = solid(&tag)?;
            reference_volume(&model, volume);
            assert_eq!(model.mesh.size()[2], z);
            assert!(source(&tag)?.genus() >= 1);
        }
    }
    Ok(())
}

#[test]
fn relief_styles_and_flat_image() -> Result<()> {
    let pixels: Vec<_> = (0..=255u8).collect();
    let mut design = project(
        "relief",
        json!({"rows":16,"cols":16,"pixels":STANDARD.encode(&pixels),"span":52,"thickness":2.4,"height":4,
        "threshold":43,"invert":false,"color":"#007799"}),
    );
    for (tone, volume) in [
        ("smooth", 11897.6001593),
        ("stamp", 12690.7735727),
        ("steps", 11897.6002579),
    ] {
        design["settings"]["tone"] = json!(tone);
        reference_volume(&solid(&design)?, volume);
    }
    design["settings"]["pixels"] = json!(STANDARD.encode([128; 256]));
    assert!(build(&design).is_err());
    Ok(())
}

#[test]
fn creature_editable_round_trip() -> Result<()> {
    let figure = project(
        "creature",
        json!({"ears":"round","height":72,"color":"#906733","face":"bright","accessory":"horn"}),
    );
    let model = solid(&figure)?;
    reference_volume(&model, 57056.9672879);
    let items = model.shapes.unwrap();
    assert_eq!(items[0]["name"], "Plinth");
    assert!(items
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["name"] == "Nose"));
    let converted = solid(&project("builder", json!({"items":items})))?;
    assert_eq!(mesh::write(&model.mesh)?, mesh::write(&converted.mesh)?);
    Ok(())
}

// Same enclosed white highlight, eye and cheek as tests/test_products.py.
fn artwork() -> Value {
    let mut pixels = Vec::new();
    for y in 0i32..64 {
        for x in 0i32..64 {
            let color = if (19..24).contains(&y) && (20..25).contains(&x) {
                [255u8; 4]
            } else if (16..32).contains(&y) && (16..29).contains(&x) {
                [25, 22, 35, 255]
            } else if (31..39).contains(&y) && (40..50).contains(&x) {
                [234, 44, 22, 255]
            } else if (x - 31).pow(2) + (y - 31).pow(2) < 27 * 27 {
                [247, 189, 29, 255]
            } else {
                [255; 4]
            };
            pixels.extend(color);
        }
    }
    json!({"kind":"art","cols":64,"rows":64,"rgba":STANDARD.encode(pixels)})
}

fn product(kind: &str, source: Value) -> Value {
    project(
        "product",
        json!({"source":source,"product":kind,"size":65,"angle":0,"colors":4,
        "smooth":0.25,"background":"auto","tolerance":35,"rim":2,"thickness":4,
        "layer":0.6,"border":"auto","hole":5,"mount":0,"magnet":8,"depth":2}),
    )
}

#[test]
fn all_eight_products_from_artwork() -> Result<()> {
    for (kind, volume) in [
        ("keychain", 18258.8569876),
        ("badge", 18026.7722807),
        ("magnet", 17906.4938796),
        ("necklace", 18480.8293369),
        ("stamp", 16397.8285177),
        ("cutter", 6337.9381925),
        ("standee", 25284.2825777),
        ("figure", 82769.7249786),
    ] {
        let model = solid(&product(kind, artwork()))?;
        reference_volume(&model, volume);
        if !model.parts.is_empty() {
            assert_eq!(model.parts.len(), 5);
            assert_eq!(model.parts[4].color, "#ffffff");
        }
    }
    let mut magnet = product("magnet", artwork());
    magnet["settings"]["depth"] = json!(4);
    assert!(build(&magnet).unwrap_err().to_string().contains("roof"));
    Ok(())
}

#[test]
fn saved_raster_ids_and_stale_edits() -> Result<()> {
    for (soft, volume, id) in [
        (false, 18206.6422351, "834231b1e3e59931c1c6"),
        (true, 18156.2573265, "e35e1963fa770ebb7676"),
    ] {
        let mut project = product("keychain", artwork());
        project["settings"]["inlay"] = json!(true);
        project["settings"]["softEdges"] = json!(soft);
        project["settings"]["regionPaints"] = json!({(id):"#123456"});
        let model = solid(&project)?;
        reference_volume(&model, volume);
        assert!(model.parts.iter().any(|part| part.color == "#123456"));
        let sum = model
            .parts
            .iter()
            .map(|part| mesh::check(&part.mesh).unwrap().2)
            .sum::<f64>();
        assert!((sum - volume).abs() < 0.02);
        project["settings"]["regionPaints"] = json!({"stale":"#123456"});
        assert!(build(&project)
            .unwrap_err()
            .to_string()
            .contains("no longer match"));
    }
    Ok(())
}

#[test]
fn vector_inlay_keeps_small_detail_across_sizes() -> Result<()> {
    let rect = |x: f64, y: f64, w: f64, h: f64| [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    let mut hole = rect(30., 30., 30., 30.);
    hole.reverse();
    let source = json!({"kind":"art","contours":{"extent":100,"edge":"#112233","outline":[rect(0.,0.,100.,100.)],"fills":[
        {"color":"#ffdd44","rings":[rect(10.,10.,80.,80.),hole]},
        {"color":"#ffffff","rings":[rect(35.,35.,0.6,0.6),rect(40.,40.,3.,3.),rect(5.,1.,0.3,5.)]},
        {"color":"#cd0000","rings":[rect(65.,4.,5.,5.)]}
    ]}});
    let mut job = product("keychain", source);
    job["settings"]["size"] = json!(100);
    job["settings"]["inlay"] = json!(true);
    let model = solid(&job)?;
    reference_volume(&model, 49987.9388054);
    let regions = model.report["precision"]["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 6);
    assert_eq!(regions.iter().filter(|v| v["flagged"] == true).count(), 2);
    let glint = regions
        .iter()
        .find(|v| v["area"].as_f64().unwrap() < 0.4)
        .unwrap();
    let id = glint["id"].as_str().unwrap();
    job["settings"]["regionPaints"] = json!({(id):"#55DD99"});
    job["settings"]["size"] = json!(80);
    job["settings"]["undercoat"] = json!(true);
    let changed = solid(&job)?;
    let glint = changed.parts.iter().find(|p| p.color == "#55dd99").unwrap();
    assert!((mesh::check(&glint.mesh)?.2 - 0.36 * 0.8 * 0.8 * 0.6).abs() < 0.0001);
    assert_eq!(
        changed.report["steps"].as_array().unwrap().last().unwrap()["internal"],
        true
    );
    Ok(())
}

#[test]
fn painted_figure_preserves_black_and_checks_indices() -> Result<()> {
    let cube = solid_to_mesh(&M::cube(0.6, 0.6, 1., false).translate(-0.3, -0.3, 0.))?;
    let points: Vec<_> = cube
        .vertices
        .iter()
        .flatten()
        .flat_map(|&x| (x as f32).to_le_bytes())
        .collect();
    let faces: Vec<_> = cube
        .faces
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut job = product(
        "figure",
        json!({"kind":"art","surface":{"points":STANDARD.encode(points),"triangles":STANDARD.encode(faces),"rgb":STANDARD.encode(vec![0;3*cube.vertices.len()])}}),
    );
    let model = solid(&job)?;
    assert_eq!(model.surface.len(), model.mesh.faces.len() * 9);
    assert!(model.surface.chunks_exact(3).any(|c| c == [0, 0, 0]));
    assert!(model.surface.chunks_exact(3).any(|c| c == [38, 55, 74]));
    job["settings"]["source"]["surface"]["triangles"] = json!(STANDARD.encode([255; 48]));
    assert!(build(&job).is_err());
    Ok(())
}

#[test]
fn projected_builder_keeps_the_nose_and_omits_only_the_named_base() -> Result<()> {
    let source = project(
        "builder",
        json!({"items":[
            {"name":"Plinth","shape":"cylinder","size":[42,42,4],"pos":[0,0,2],"rotation":[0,0,0],"cut":false,"color":"#223344"},
            {"name":"Head","shape":"sphere","size":[32,25,32],"pos":[0,0,17],"rotation":[0,0,0],"cut":false,"color":"#66ccdd"},
            {"name":"Nose","shape":"sphere","size":[6,18,6],"pos":[0,-13,17],"rotation":[0,0,0],"cut":false,"color":"#ee8844"}
        ]}),
    );
    let mut job = product("keychain", source);
    let p = &mut job["settings"];
    p["angle"] = json!(26);
    p["tilt"] = json!(-17);
    p["mount"] = json!(19);
    p["balance"] = json!(true);
    p["trimBase"] = json!(true);
    let model = solid(&job)?;
    reference_volume(&model, 16985.9546569);
    assert!(model.parts.iter().any(|p| p.color == "#ee8844"));
    assert!(!model.parts.iter().any(|p| p.color == "#223344"));
    job["settings"]["product"] = json!("figure");
    let figure = solid(&job)?;
    reference_volume(&figure, 142667.3197064);
    assert!(figure.colors.iter().any(|(_, color, _)| color == "#223344"));
    Ok(())
}
