use super::*;
use serde_json::json;
use std::io::Cursor;

const PROJECT: &str = "Metadata/project_settings.config";
const OBJECTS: &str = "Metadata/model_settings.config";

fn project(settings: Option<&str>, objects: Option<&str>, extra: &[(&str, &str)]) -> Vec<u8> {
    let mut files =
        std::collections::BTreeMap::from([("3D/3dmodel.model".into(), b"<model/>".to_vec())]);
    if let Some(s) = settings {
        files.insert(PROJECT.into(), s.as_bytes().to_vec());
    }
    if let Some(s) = objects {
        files.insert(OBJECTS.into(), s.as_bytes().to_vec());
    }
    for &(name, text) in extra {
        files.insert(name.into(), text.as_bytes().to_vec());
    }
    crate::zip_files(&files).unwrap()
}

#[test]
fn canonical_listing_and_exact_profile() {
    for host in [
        "makerworld.com",
        "https://www.makerworld.com/en",
        "https://makerworld.com/zh-CN",
    ] {
        let s = selection(&format!("{host}/models/123-sprout?from=app#profileId-456")).unwrap();
        assert_eq!(
            s.urls(),
            (
                "https://makerworld.com/en/models/123#profileId-456".into(),
                "http://127.0.0.1:18483/model-sources?tab=makerworld#layeranvil=123.456".into()
            )
        );
    }
    assert_eq!(selection("makerworld.com/models/2/").unwrap().profile, None);
    assert_eq!(
        selection("makerworld.com/models/2#profileId=7")
            .unwrap()
            .profile
            .as_deref(),
        Some("7")
    );
}

#[test]
fn never_drop_an_ambiguous_selection() {
    for link in [
        "https://makerworld.com.example.org/models/2",
        "https://makerworld.com@localhost/models/2",
        "http://makerworld.com/models/2",
        "makerworld.com/models/2#profileId-123oops",
        "https://makerworld.com/models/2?profileId=5",
        "makerworld.com/models/1-slug%23profileId-9",
        "makerworld.com/models/1?%70rofileID=9",
        "makerworld.com/models/0",
        "makerworld.com/models/1/other",
        "makerworld.com/models/1#other",
        "file:///test",
        "makerworld.com/models/012",
    ] {
        assert!(selection(link).is_err(), "{link}");
    }
}

#[test]
fn inspect_installed_system_presets_only() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path().join("machine");
    std::fs::create_dir(&dir)?;
    std::fs::write(dir.join("private.json"), "{}")?;
    assert!(installed_presets(root.path()).is_empty());
    std::fs::write(dir.join(format!("{MACHINE}.json")), "{}")?;
    assert_eq!(installed_presets(root.path()), vec![MACHINE]);
    Ok(())
}

#[test]
fn preserve_slots_and_keep_overrides_scoped() -> Result<()> {
    let settings = json!({"enable_support":false,"bridge_no_support":true,"nozzle_diameter":[null,0.4],
        "filament_type":["PLA","PLA","PLA","PLA","PLA","PLA","PLA","PLA","Support PLA"],
        "wall_loops":5,"custom_gcode":"private"});
    let meta = r#"<config>
          <object id="2">
            <metadata key="enable_support" value="true"/>
            <metadata key="bridge_no_support" value="0"/>
            <part id="3">
              <metadata key="enable_support" value="false"/>
              <metadata key="source_file" value="private"/>
            </part>
            <part id="4"><metadata key="support_on_build_plate_only" value="1"/></part>
          </object>
          <object id="5"><metadata key="support_critical_regions_only" value="0"/></object>
          <plate><metadata key="enable_support" value="1"/></plate>
        </config>"#;
    let data = review(&mut Cursor::new(project(
        Some(&settings.to_string()),
        Some(meta),
        &[],
    )))?;
    assert_eq!(data["enable_support"], "0");
    assert_eq!(data["bridge_no_support"], "1");
    assert!(has_warnings(&data));
    assert_eq!(data["wall_loops"], "5");
    assert_eq!(data["nozzle_diameter"], "?, 0.4");
    assert!(!nozzle_match(&data));
    assert!(nozzle_match(&json!({"nozzle_diameter":"0.40, 0.4"})));
    assert_eq!(
        data["filament_type"],
        "PLA, PLA, PLA, PLA, PLA, PLA, PLA, PLA, Support PLA"
    );
    assert!(!data.to_string().contains("private"));
    assert_eq!(
        data["objects"],
        json!([
            {"object":"2","values":{"enable_support":"1","bridge_no_support":"0"}},
            {"object":"2","part":"3","values":{"enable_support":"0"}},
            {"object":"2","part":"4","values":{"support_on_build_plate_only":"1"}},
            {"object":"5","values":{"support_critical_regions_only":"0"}}
        ])
    );
    let only = review(&mut Cursor::new(project(None, Some(meta), &[])))?;
    assert!(only["printer_settings_id"].is_null());
    assert_eq!(only["objects"], data["objects"]);
    Ok(())
}

#[test]
fn reject_conflicts_and_malformed_or_sliced_jobs() {
    for data in [
        b"invalid".to_vec(),
        project(None, None, &[]),
        project(Some("[]"), None, &[]),
        project(Some("{"), None, &[]),
        project(Some("{}"), None, &[("Metadata/plate_1.GCODE", "")]),
        project(
            Some(r#"{"enable_support":"0","enable_support":"1"}"#),
            None,
            &[],
        ),
        project(Some("{}"), Some("<!DOCTYPE config><config/>"), &[]),
        project(
            Some("{}"),
            Some(
                r#"<config><object><metadata key="enable_support" value="1"/><metadata key="enable_support" value="0"/></object></config>"#,
            ),
            &[],
        ),
        project(
            Some("{}"),
            Some(r#"<config><object><metadata key="enable_support"/></object></config>"#),
            &[],
        ),
        project(
            Some("{}"),
            None,
            &[("metadata/project_settings.config", "{}")],
        ),
        project(Some(&" ".repeat(1024 * 1024 + 1)), None, &[]),
    ] {
        assert!(review(&mut Cursor::new(data)).is_err());
    }
}

#[test]
fn review_ignores_geometry_contents_and_accepts_case_variants() -> Result<()> {
    let mut data = project(
        None,
        None,
        &[(
            "metadata/project_settings.config",
            r#"{"layer_height":"0.16"}"#,
        )],
    );
    let mut cursor = Cursor::new(&mut data);
    let mut archive = zip::ZipArchive::new(&mut cursor)?;
    let offset = archive.by_name("3D/3dmodel.model")?.data_start() as usize;
    drop(archive);
    data[offset] ^= 0xff; // A geometry CRC error must never surface in a metadata-only inspection.
    let v = review(&mut Cursor::new(data))?;
    assert_eq!(v["layer_height"], "0.16");
    Ok(())
}

#[test]
fn local_review_renders_on_narrow_and_wide_screens() -> Result<()> {
    let ctx = Context::default();
    crate::ui::theme::configure(&ctx);
    let data = project(
        Some(
            r#"{"printer_settings_id":"Bambu Lab X2D 0.4 nozzle","nozzle_diameter":["0.4","0.40"],"support_remove_small_overhang":"1"}"#,
        ),
        None,
        &[],
    );
    let mut page = Discover {
        last_check: Some(Instant::now()),
        focused: true,
        status: Status::Configured,
        report: Some(review(&mut Cursor::new(data))?),
        filename: "test.3mf".into(),
        selected: Some(selection("makerworld.com/models/123#profileId-456")?),
        ..Default::default()
    };
    for width in [440., 880., 1320., 1920.] {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 1500.))),
            focused: true,
            ..Default::default()
        };
        let frame = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| page.show(ui));
        });
        assert!(!frame.shapes.is_empty());
        assert!(page.checking.is_none());
        assert!(page.reading.is_none());
        assert!(!frame
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, eframe::egui::OutputCommand::OpenUrl(_))));
        assert!(ctx.fonts(|f| f.has_glyphs(&FontId::proportional(14.), "↗")));
        for shape in frame.shapes {
            if let eframe::egui::Shape::Text(t) = shape.shape {
                if t.galley.job.text.trim().is_empty() {
                    continue;
                }
                let rect = t.visual_bounding_rect();
                assert!(
                    rect.max.x <= width + 1.,
                    "{} clipped at {width} / {rect:?}",
                    t.galley.job.text
                );
            }
        }
    }
    Ok(())
}
