//! Native studio. All model generation, verification and export take place
//! off the UI thread. A revision number ties each result to the project that
//! requested it, including cut previews.
use crate::Model;
use anyhow::{anyhow, ensure, Context as _, Result};
use eframe::egui::*;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

mod controls;
mod drawing;
mod home;
mod project;
mod puzzle;
pub(crate) mod theme;
mod view;
use theme::*;

pub fn run(initial: Option<Value>) -> Result<()> {
    let mut viewport = ViewportBuilder::default()
        .with_title("LayerAnvil  ·  Design studio")
        .with_inner_size([1320., 900.])
        .with_min_inner_size([880., 570.]);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../studio/assets/anvil.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "LayerAnvil",
        options,
        Box::new(move |cc| Ok(Box::new(Studio::new(&cc.egui_ctx, initial)))),
    )
    .map_err(|e| anyhow!("Unable to open LayerAnvil: {e}"))
}

#[derive(PartialEq, Clone, Copy, Default)]
enum Page {
    #[default]
    Home,
    Editor,
    Discover,
    Draw,
}
#[derive(Clone, Debug, PartialEq)]
struct Cut {
    mode: &'static str,
    axis: usize,
    distance: f64,
    view: &'static str,
}

struct Build {
    rev: u64,
    model: Result<Model>,
    ms: f64,
    cutting: bool,
}
#[derive(Default)]
struct History {
    past: VecDeque<(Value, usize)>,
    future: Vec<Value>,
    bytes: usize,
    last: Option<Instant>,
}
impl History {
    fn remember(&mut self, doc: Value, force: bool) {
        self.future.clear();
        let group = !force
            && self
                .last
                .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
        self.last = Some(Instant::now());
        if group || doc.is_null() {
            return;
        }
        self.push(doc);
    }
    fn push(&mut self, doc: Value) {
        let n = serde_json::to_vec(&doc).map_or(0, |bytes| bytes.len());
        self.bytes += n;
        self.past.push_back((doc, n));
        while self.past.len() > 40 || (self.bytes > 48_000_000 && self.past.len() > 1) {
            if let Some((_, old)) = self.past.pop_front() {
                self.bytes -= old;
            }
        }
    }
}
struct Studio {
    page: Page,
    doc: Value,
    checkpoint: Value,
    last_good: Option<Value>,
    focus_detail: bool,
    custom_hex: String,
    history: History,
    model: Option<Arc<Model>>,
    cut_model: Option<Arc<Model>>,
    cut: Option<Cut>,
    viewer: view::Viewer,
    rev: u64,
    stamp: u64,
    pending: Option<Instant>,
    worker: Option<mpsc::Receiver<Build>>,
    exporter: Option<mpsc::Receiver<Result<String>>>,
    build_error: String,
    message: Option<(String, bool, Instant)>,
    timing_ms: f64,
    library: Value,
    shelf: home::Shelf,
    prompt: String,
    source_name: String,
    show_store: bool,
    selected: usize,
    linked: bool,
    primitive: String,
    orbit: puzzle::Orbit,
    draw: Option<drawing::Canvas>,
    discover: crate::discover::Discover,
    diagnostics: bool,
    recovery_open: bool,
    drafts: Vec<Value>,
    recovery: mpsc::Sender<Value>,
    warnings: mpsc::Receiver<String>,
    screenshot: Option<PathBuf>,
    capture_count: u8,
    capture_sent: bool,
    returning: Option<Value>,
    region: usize,
    flagged: bool,
    detail: bool,
    custom_color: [u8; 3],
    ready_for_edits: bool,
}
impl Studio {
    fn new(ctx: &Context, initial: Option<Value>) -> Self {
        theme::configure(ctx);
        let (save_tx, save_rx) = mpsc::channel::<Value>();
        let (warning_tx, warning_rx) = mpsc::channel();
        let context = ctx.clone();
        std::thread::spawn(move || {
            for doc in save_rx {
                if let Err(e) = crate::recovery::save(&doc) {
                    let _ = warning_tx.send(format!("Recovery copy failed. {e}"));
                    context.request_repaint();
                }
            }
        });
        let mut s = Self {
            page: Page::Home,
            doc: Value::Null,
            checkpoint: Value::Null,
            last_good: None,
            focus_detail: false,
            custom_hex: "#ffab2e".into(),
            history: Default::default(),
            model: None,
            cut_model: None,
            cut: None,
            viewer: Default::default(),
            rev: 0,
            stamp: 0,
            pending: None,
            worker: None,
            exporter: None,
            build_error: String::new(),
            message: None,
            timing_ms: 0.,
            library: Value::Null,
            shelf: home::Shelf::new(ctx),
            prompt: String::new(),
            source_name: String::new(),
            show_store: false,
            selected: 0,
            linked: false,
            primitive: "box".into(),
            orbit: Default::default(),
            draw: None,
            discover: Default::default(),
            diagnostics: false,
            recovery_open: false,
            drafts: vec![],
            recovery: save_tx,
            warnings: warning_rx,
            screenshot: std::env::var_os("LAYERANVIL_SCREENSHOT").map(PathBuf::from),
            capture_count: 0,
            capture_sent: false,
            returning: None,
            region: 0,
            flagged: false,
            detail: false,
            custom_color: [255, 171, 46],
            ready_for_edits: false,
        };
        s.refresh_library();
        if let Some(doc) = initial {
            if project::kind(&doc) == "discover" {
                s.page = Page::Discover;
            } else {
                // The command line, drag-and-drop and file picker all validate
                // project shape before an editable control can index its fields.
                match serde_json::to_vec(&doc)
                    .map_err(anyhow::Error::from)
                    .and_then(|v| project::parse_json(&v, "Artwork", &s.library))
                {
                    Ok(parsed) => s.open(parsed),
                    Err(e) => s.error(e),
                }
            }
        }
        s
    }
    fn refresh_library(&mut self) {
        match crate::catalog::library(&json!({})) {
            Ok(v) => self.library = v,
            Err(e) => self.error(e),
        }
    }
    fn error(&mut self, e: impl std::fmt::Display) {
        self.message = Some((e.to_string(), true, Instant::now()));
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), false, Instant::now()));
    }
    fn open(&mut self, doc: Value) {
        self.history
            .remember(std::mem::take(&mut self.checkpoint), true);
        self.history.last = None;
        self.returning = None;
        self.last_good = None;
        self.replace(doc);
    }
    fn replace(&mut self, doc: Value) {
        self.doc = doc;
        self.checkpoint = self.doc.clone();
        self.page = Page::Editor;
        self.selected = 0;
        self.linked = self.doc["settings"]["items"][0]["shape"] == "stl";
        self.region = 0;
        self.flagged = false;
        self.detail = false;
        self.focus_detail = false;
        self.model = None;
        self.cut_model = None;
        self.cut = None;
        self.viewer = view::Viewer::default();
        self.viewer.reset = true;
        self.message = None;
        self.show_store = false;
        self.prompt.clear();
        self.orbit = Default::default();
        self.diagnostics = false;
        self.recovery_open = false;
        self.ready_for_edits = false;
        self.schedule(false);
    }
    fn undo(&mut self, redo: bool) {
        let next = if redo {
            self.history
                .future
                .pop()
                .inspect(|_| self.history.push(self.doc.clone()))
        } else {
            self.history.past.pop_back().map(|(doc, n)| {
                self.history.bytes -= n;
                self.history.future.push(self.doc.clone());
                doc
            })
        };
        self.history.last = None;
        if let Some(doc) = next {
            let selection = self.selected;
            let same = project::kind(&self.doc) == project::kind(&doc);
            if !same {
                self.returning = None;
                self.last_good = None;
            }
            self.replace(doc);
            if same {
                self.selected = selection;
            }
            self.ready_for_edits = true;
        }
    }
    fn restore_good(&mut self) {
        if let Some(doc) = self.last_good.clone() {
            self.history
                .remember(std::mem::take(&mut self.checkpoint), true);
            self.history.last = None;
            self.replace(doc);
            self.notice("Restored the last checked design. Undo brings the draft back.");
        }
    }
    fn schedule(&mut self, debounce: bool) {
        self.rev = self.rev.wrapping_add(1);
        self.build_error.clear();
        self.pending = Some(Instant::now() + Duration::from_millis(if debounce { 210 } else { 0 }));
    }
    fn edited(&mut self) {
        if self.doc == self.checkpoint {
            return;
        }
        let old = std::mem::replace(&mut self.checkpoint, self.doc.clone());
        self.history.remember(old, false);
        self.ready_for_edits = true;
        self.cut = None;
        self.cut_model = None;
        self.schedule(true);
    }
    fn current(&self) -> Option<&Model> {
        if self.pending.is_some() || self.worker.is_some() || !self.build_error.is_empty() {
            return None;
        }
        self.display()
    }
    fn display(&self) -> Option<&Model> {
        if self.cut.is_some() {
            self.cut_model.as_deref()
        } else {
            self.model.as_deref()
        }
    }
    fn valid(&self) -> bool {
        self.current().is_some_and(|m| {
            m.report["issue"].as_str().unwrap_or("").is_empty() && m.report["watertight"] != false
        })
    }
    fn poll(&mut self, ctx: &Context) {
        while let Ok(text) = self.warnings.try_recv() {
            self.error(text);
        }
        if let Some(rx) = &self.exporter {
            match rx.try_recv() {
                Ok(result) => {
                    self.exporter = None;
                    match result {
                        Ok(text) => self.notice(text),
                        Err(e) => self.error(e),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.exporter = None;
                    self.error("Export stopped unexpectedly.");
                }
                _ => {}
            }
        }
        if let Some(rx) = &self.worker {
            match rx.try_recv() {
                Ok(b) => {
                    self.worker = None;
                    if b.rev == self.rev {
                        self.timing_ms = b.ms;
                        match b.model {
                            Ok(model) => {
                                self.stamp = self.stamp.wrapping_add(1);
                                self.viewer.refresh(&model);
                                if b.cutting {
                                    self.cut_model = Some(Arc::new(model));
                                } else {
                                    if project::kind(&self.doc) == "orbit" {
                                        self.orbit.bind(&model.report);
                                    }
                                    self.model = Some(Arc::new(model));
                                    if self.valid() {
                                        self.last_good = Some(self.doc.clone());
                                    }
                                    if self.ready_for_edits
                                        && self.valid()
                                        && self.screenshot.is_none()
                                    {
                                        let _ = self.recovery.send(self.doc.clone());
                                    }
                                }
                            }
                            Err(e) => {
                                self.build_error = format!("{e:#}");
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker = None;
                    self.build_error =
                        "Geometry could not be generated. Undo or adjust settings.".into();
                }
                _ => {}
            }
        }
        if self.worker.is_none() && self.pending.is_some_and(|t| t <= Instant::now()) {
            self.pending = None;
            if self.doc["kind"] == "builder"
                && self.doc["settings"]["items"]
                    .as_array()
                    .is_some_and(Vec::is_empty)
            {
                self.model = None;
                self.build_error = "Add a solid shape or import a closed STL to begin.".into();
                return;
            }
            let doc = self.doc.clone();
            let rev = self.rev;
            let cut = self.cut.clone();
            let base = self.model.clone();
            let context = ctx.clone();
            let (tx, rx) = mpsc::channel();
            self.worker = Some(rx);
            std::thread::spawn(move || {
                let start = Instant::now();
                let model = if let Some(c) = &cut {
                    base.as_deref()
                        .context("Choose a model first.")
                        .and_then(|m| crate::cut(&doc, m, c.mode, c.axis, c.distance, c.view))
                } else {
                    crate::build(&doc)
                };
                let _ = tx.send(Build {
                    rev,
                    model,
                    ms: start.elapsed().as_secs_f64() * 1000.,
                    cutting: cut.is_some(),
                });
                context.request_repaint();
            });
        }
        if self.pending.is_some() || self.worker.is_some() || self.exporter.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
    fn save_project(&mut self) {
        let suffix = if project::kind(&self.doc) == "orbit" {
            "orbit.json"
        } else {
            "forge.json"
        };
        let file = clean_filename(&project::title(&self.doc));
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{file}.{suffix}"))
            .save_file()
        {
            let result = (|| -> Result<()> {
                let bytes = serde_json::to_vec_pretty(&self.doc)?;
                let bytes = if bytes.len() > 12_000_000 {
                    serde_json::to_vec(&self.doc)?
                } else {
                    bytes
                };
                ensure!(bytes.len() <= 12_000_000, "The project exceeds 12 MB.");
                project::save(&path, &bytes)
            })();
            match result {
                Ok(()) => self.notice(format!("Saved {}", path.display())),
                Err(e) => self.error(e),
            }
        }
    }
    fn export(&mut self, format: &str) {
        if !self.valid() || self.exporter.is_some() || self.checkpoint != self.doc {
            return;
        }
        let model = if self.cut.is_some() {
            self.cut_model.clone()
        } else {
            self.model.clone()
        };
        let Some(model) = model else { return };
        let filename = if model.files.contains_key(format) {
            format.to_owned()
        } else {
            let suffix = match format {
                "stl" => "stl",
                "plate" => "3mf",
                "ams" => "ams.3mf",
                "collection" => "collection.zip",
                _ if self.cut.is_some() => "cut.zip",
                _ => "kit.zip",
            };
            format!("{}.{}", clean_filename(&project::title(&self.doc)), suffix)
        };
        let Some(path) = rfd::FileDialog::new().set_file_name(filename).save_file() else {
            return;
        };
        let doc = self.doc.clone();
        let format = format.to_owned();
        let (tx, rx) = mpsc::channel();
        self.exporter = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> Result<String> {
                let data;
                let bytes = if let Some(raw) = model.files.get(&format) {
                    raw.as_slice()
                } else {
                    data = crate::export(&doc, &model, &format)?;
                    data.as_slice()
                };
                ensure!(!bytes.is_empty(), "The export contains no model data.");
                project::save(&path, bytes)?;
                Ok(format!("Saved {}", path.display()))
            })();
            let _ = tx.send(result);
        });
    }
    fn pick(&mut self, mode: &str) {
        let filter = match mode {
            "relief" => &["png", "jpg", "jpeg", "webp"][..],
            "stl" => &["stl"][..],
            _ => &["json", "stl", "png", "jpg", "jpeg", "webp"][..],
        };
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("LayerAnvil", filter)
            .pick_file()
        {
            if let Err(e) = self.load(&file, mode) {
                self.error(e);
            }
        }
    }
    fn load(&mut self, path: &Path, mode: &str) -> Result<()> {
        ensure!(
            path.metadata()?.len() <= 12_000_000,
            "Choose a project or image smaller than 12 MB."
        );
        let bytes = std::fs::read(path)?;
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported")
            .trim_end_matches(".forge")
            .chars()
            .take(64)
            .collect::<String>();
        let generator = mode == "product";
        match ext.as_str() {
            "json" => {
                let mut doc = project::parse_json(&bytes, &name, &self.library)?;
                if generator && matches!(project::kind(&doc), "builder" | "creature") {
                    doc =
                        project::product(&self.library, &self.doc, &name, project::source(&doc)?)?;
                }
                self.open(doc);
            }
            "stl" => {
                let (mut part, scaled) = project::stl(&bytes, &name)?;
                if mode == "stl" && self.page == Page::Editor && self.doc["kind"] == "builder" {
                    self.insert(part)?;
                } else if generator {
                    let dims: [f64; 3] = serde_json::from_value(part["size"].clone())?;
                    let longest = dims.into_iter().fold(0., f64::max);
                    part["size"] = json!(dims.map(|x| 100. * x / longest));
                    part["pos"] = json!([0, 0, 0]);
                    self.open(project::product(
                        &self.library,
                        &self.doc,
                        &name,
                        project::builder(json!([part])),
                    )?);
                } else {
                    self.open(project::builder(json!([part])));
                }
                if scaled && !generator {
                    self.notice("Scaled the model proportionally to 200 mm.");
                }
            }
            "png" | "jpg" | "jpeg" | "webp" => {
                let image = project::image(&bytes)?;
                if mode == "relief" && self.doc["kind"] == "relief" {
                    let (w, h) = (image.width(), image.height());
                    ensure!(
                        w.max(h) <= 20 * w.min(h),
                        "Choose a relief image within a 20:1 aspect ratio."
                    );
                    project::set_relief(&mut self.doc, &image);
                } else {
                    self.open(project::product(
                        &self.library,
                        &self.doc,
                        &name,
                        project::art(&image),
                    )?);
                }
            }
            _ => anyhow::bail!("Choose .forge.json, .orbit.json, STL, PNG, JPEG or WebP."),
        }
        Ok(())
    }
    fn capture(&mut self, ctx: &Context) {
        let Some(path) = self.screenshot.as_ref() else {
            return;
        };
        if self.capture_sent {
            if let Some(image) = ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            }) {
                let raw: Vec<_> = image
                    .pixels
                    .iter()
                    .flat_map(|p| p.to_srgba_unmultiplied())
                    .collect();
                if let Err(e) = image::save_buffer(
                    path,
                    &raw,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                ) {
                    eprintln!("Screenshot failed: {e}");
                }
                ctx.send_viewport_cmd(ViewportCommand::Close);
                self.screenshot = None;
            }
        } else if self.worker.is_none() && self.pending.is_none() {
            self.capture_count += 1;
            if self.capture_count >= 5 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                self.capture_sent = true;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

fn clean_filename(title: &str) -> String {
    title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .split('_')
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        if !ctx.wants_keyboard_input() && self.page != Page::Draw {
            let hit = |key| ctx.input(|i| i.modifiers.command && i.key_pressed(key));
            if hit(Key::O) {
                self.pick("open");
            }
            if self.page == Page::Editor {
                if hit(Key::S) {
                    self.save_project();
                }
                if self.cut.is_none() && (hit(Key::Z) || hit(Key::Y)) {
                    self.undo(hit(Key::Y) || ctx.input(|i| i.modifiers.shift));
                }
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.leave_cut();
                }
            }
        }
        if self.page != Page::Discover && self.page != Page::Draw {
            if let Some(file) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                let mode = if self.page == Page::Editor {
                    match project::kind(&self.doc) {
                        "product" => "product",
                        "builder" => "stl",
                        "relief" => "relief",
                        _ => "open",
                    }
                } else {
                    "open"
                };
                if let Err(e) = self.load(&file, mode) {
                    self.error(e);
                }
            }
        }
        self.header(ctx);
        self.footer(ctx);
        match self.page {
            Page::Home => self.home(ctx),
            Page::Editor => self.editor(ctx),
            Page::Discover => {
                CentralPanel::default().show(ctx, |ui| self.discover.show(ui));
            }
            Page::Draw => self.drawing(ctx),
        }
        if self.page == Page::Editor {
            self.edited();
        }
        self.windows(ctx);
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(20));
        }
        self.capture(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editor_history_preserves_the_original_recipe() {
        let ctx = Context::default();
        let mut app = Studio::new(&ctx, Some(project::preset("keychain")));
        let old = app.doc.clone();
        app.doc["settings"]["text"] = json!("TEST");
        app.edited();
        app.undo(false);
        assert_eq!(app.doc, old);
        app.undo(true);
        assert_eq!(app.doc["settings"]["text"], "TEST");
        assert!(!app.valid(), "a new recipe must build before export");
    }
    #[test]
    fn failed_build_can_restore_checked_project_and_undo_that_restore() {
        let ctx = Context::default();
        let mut app = Studio::new(&ctx, Some(project::preset("keychain")));
        app.screenshot = Some(PathBuf::new()); // No recovery writes during tests.
        let original = app.doc.clone();
        let wait = |app: &mut Studio| {
            let start = Instant::now();
            while app.pending.is_some() || app.worker.is_some() {
                assert!(start.elapsed() < Duration::from_secs(20));
                app.poll(&ctx);
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        wait(&mut app);
        assert!(app.valid(), "{}", app.build_error);
        app.doc["settings"]["text"] = json!("");
        app.edited();
        wait(&mut app);
        assert!(!app.valid());
        assert!(app.last_good.is_some());
        app.restore_good();
        wait(&mut app);
        assert!(app.valid());
        assert_eq!(app.doc, original);
        app.undo(false);
        assert_eq!(app.doc["settings"]["text"], "");
    }
    #[test]
    fn malformed_startup_does_not_open_an_unsafe_editor() {
        let ctx = Context::default();
        let app = Studio::new(
            &ctx,
            Some(json!({"kind":"creature","settings":"untrusted","version":1})),
        );
        assert!(app.page == Page::Home);
        assert!(app.message.is_some());
        assert!(app.pending.is_none());
    }

    #[test]
    fn default_tools_open_as_printable_projects_and_roundtrip() {
        let lib: Value = serde_json::from_str(include_str!("presets.json")).unwrap();
        for name in ["builder", "creature", "relief", "keychain", "product"] {
            let doc = if name == "product" {
                let mut p =
                    project::product(&lib, &Value::Null, "Star", lib["stock"]["Star"].clone())
                        .unwrap();
                p["settings"]["inlay"] = json!(true);
                p
            } else {
                project::preset(name)
            };
            let saved = serde_json::to_vec(&doc).unwrap();
            let parsed = project::parse_json(&saved, "Tool", &lib).unwrap();
            assert_eq!(parsed, doc);
            let model = crate::build(&parsed).unwrap_or_else(|e| panic!("{name}: {e:#}"));
            assert_eq!(model.report["issue"], "", "{name}");
            assert_eq!(model.report["watertight"], true, "{name}");
            if name == "product" {
                assert!(model.report["precision"]["regions"].is_array());
            }
        }
    }

    #[test]
    fn native_gallery_and_editor_layouts_render_at_minimum_width() {
        let ctx = Context::default();
        let mut app = Studio::new(&ctx, None);
        let library: Value = serde_json::from_str(include_str!("presets.json")).unwrap();
        let model = project::product(
            &library,
            &Value::Null,
            "Star",
            library["stock"]["Star"].clone(),
        )
        .unwrap();
        for tool in [
            "home", "keychain", "creature", "relief", "builder", "orbit", "product", "draw",
        ] {
            if tool == "draw" {
                app.open_drawing(false);
            } else if tool == "product" {
                app.open(model.clone());
            } else if tool != "home" {
                app.open(project::preset(tool));
            }
            let before = app.doc.clone();
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(880., 570.))),
                    ..Default::default()
                },
                |ctx| {
                    app.header(ctx);
                    app.footer(ctx);
                    match app.page {
                        Page::Home => app.home(ctx),
                        Page::Editor => app.editor(ctx),
                        Page::Draw => app.drawing(ctx),
                        _ => unreachable!(),
                    }
                },
            );
            assert!(!output.shapes.is_empty(), "{tool}");
            assert_eq!(
                app.doc, before,
                "displaying {tool} should never change the project"
            );
        }
    }
}
