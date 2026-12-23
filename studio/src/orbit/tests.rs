use super::maze::{ANGLE, COLS, PITCH};
use super::*;

#[test]
fn project_validation_and_round_trip() -> Result<()> {
    let input = json!({"seed":847291,"level":"classic","gap":0.35});
    let (p, _) = Project::parse(&input)?;
    let (data, code) = p.json_and_code()?;
    assert_eq!(code, "E0DF5F36");
    assert_eq!(
        String::from_utf8(data)?,
        include_str!("../../../examples/Orbit/design.orbit.json").replace("\r\n", "\n")
    );
    for (key, bad) in [
        ("version", json!(2)),
        ("seed", json!(1_000_000_000)),
        ("seed", json!(false)),
        ("seed", json!(1.1)),
        ("level", json!("alien")),
        ("gap", json!(0.2499)),
        ("gap", json!(0.5501)),
        ("diameter", json!(65)),
        ("finish", json!("weave")),
        ("initials", json!("ABCD")),
        ("initials", json!("A B")),
        ("initials", json!("aa")),
        ("route", json!([])),
        ("route", json!([[0, 0], [1, 0], [0, 0]])),
        ("bad-key", json!(true)),
    ] {
        let mut invalid = input.clone();
        invalid[key] = bad;
        assert!(Project::parse(&invalid).is_err(), "{invalid}");
    }
    Ok(())
}

#[test]
fn solution_card_and_guide_match_desktop() -> Result<()> {
    let (p, m) = Project::parse(&json!({"seed":847291,"level":"classic","gap":0.35}))?;
    let (_, code) = p.json_and_code()?;
    assert_eq!(
        spoiler::card(&p, &m, &code),
        include_str!("../../../examples/Orbit/SPOILER.html").replace("\r\n", "\n")
    );
    assert_eq!(
        spoiler::guide(&p, &m, &code),
        include_str!("../../../examples/Orbit/SPOILER.txt").replace("\r\n", "\n")
    );
    Ok(())
}

#[test]
fn kit_matches_desktop_solids_and_mechanical_checks() -> Result<()> {
    let model = build(&json!({"seed":847291,"level":"classic","gap":0.35}))?;
    assert_eq!(model.files.len(), 13);
    let report: Value = serde_json::from_slice(&model.files["checks.json"])?;
    let reference: Value =
        serde_json::from_str(include_str!("../../../examples/Orbit/checks.json"))?;
    assert_eq!(report, reference);
    for name in [
        "01-fit-core.stl",
        "01-fit-lid.stl",
        "02-orbit-core.stl",
        "02-orbit-lid.stl",
    ] {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/Orbit")
            .join(name);
        let baseline = mesh::read(&std::fs::read(file)?)?;
        let actual = mesh::read(&model.files[name])?;
        assert_eq!(baseline.bounds(), actual.bounds(), "{name}");
        // Triangulation order can differ across platforms. Compare the actual
        // occupied space, in both directions, to catch shifted or missing detail.
        let a = crate::geometry::mesh_to_solid(&baseline)?;
        let b = crate::geometry::mesh_to_solid(&actual)?;
        for delta in [a.difference(&b), b.difference(&a)] {
            delta.status()?;
            assert!(
                delta.volume().abs() < 0.05,
                "{name} differs by {} mm³",
                delta.volume()
            );
        }
    }
    for plate in ["01-fit.3mf", "02-orbit.3mf"] {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&model.files[plate]))?;
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("3D/3dmodel.model")?, &mut xml)?;
        assert!(xml.contains("unit=\"millimeter\""));
        assert_eq!(xml.matches("<item ").count(), 2);
        let report = &report["plates"][plate.trim_end_matches(".3mf")];
        let count = report["core"]["triangles"].as_u64().unwrap()
            + report["lid"]["triangles"].as_u64().unwrap();
        assert_eq!(xml.matches("<triangle ").count(), count as usize);
    }
    Ok(())
}

#[test]
fn sizes_finishes_clearance_extremes_and_real_lid_motion() -> Result<()> {
    // Volume references from desktop Manifold 4.0.0 in mm³, before STL encoding.
    for (input, core_mm3, lid_mm3) in [
        (
            json!({"seed":2,"level":"mini","gap":0.25}),
            42453.535770,
            30311.516209,
        ),
        (
            json!({"seed":847291,"level":"classic","gap":0.35}),
            47775.123541,
            34114.951271,
        ),
        (
            json!({"seed":4,"level":"expert","gap":0.55}),
            58039.724973,
            40697.442660,
        ),
        (
            json!({"seed":999999999,"level":"mini","gap":0.3,"diameter":54,"finish":"solar","initials":"A1Z"}),
            32010.223785,
            22943.002716,
        ),
        (
            json!({"seed":0,"level":"expert","gap":0.5,"diameter":84,"finish":"plain","initials":"J"}),
            80520.880975,
            64982.370206,
        ),
    ] {
        let (p, m) = Project::parse(&input)?;
        let d = Design::new(&m, &p);
        let core = d.core();
        let lid = d.lid()?;
        validate_solid(&core)?;
        let checks = d.verify(&core)?;
        assert_eq!(checks["clear_sweeps"], m.rows * COLS);
        assert_eq!(checks["blocked_probes"], m.rows * COLS);
        assert!(
            (core.volume() - core_mm3).abs() < 0.05,
            "Core {} mm³ {input}",
            core.volume()
        );
        assert!(
            (lid.volume() - lid_mm3).abs() < 0.05,
            "Lid {} mm³ {input}",
            lid.volume()
        );
        for &[x, y] in &m.path {
            let pose = lid
                .rotate(0., 0., (x * ANGLE) as f64)
                .translate(0., 0., (y * PITCH) as f64);
            let hit = pose.intersection(&core);
            hit.status()?;
            assert!(hit.volume() < 1e-5, "{x}, {y} in {input}");
        }
        assert!(lid.translate(0., 0., 3.).intersection(&core).volume() > 1.);
    }
    Ok(())
}
