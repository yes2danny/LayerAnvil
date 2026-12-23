//! Discover is a local inspector. A user may open the public listing or hand
//! only decimal IDs to a verified local companion. No automatic job submission.
mod companion;
mod review;
#[cfg(test)]
mod tests;

use crate::ui::theme::{primary, tag, tip, BG, EDGE, ERROR, INK, MUTED, TEAL, WASH, WHITE};
use anyhow::{ensure, Context as _, Result};
use companion::Status;
pub use companion::{companion, stop};
use eframe::egui::*;
use percent_encoding::percent_decode_str;
use regex::Regex;
use review::{review, FIELDS};
use serde_json::Value;
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{mpsc, LazyLock},
    time::{Duration, Instant},
};

const HOST: &str = "http://127.0.0.1:18483/";
const GUIDE: &str =
    "https://github.com/yes2danny/bambuddy/blob/codex/layeranvil-handoff/LAYERANVIL.md";
const MACHINE: &str = "Bambu Lab X2D 0.4 nozzle";
const PRESETS: [(&str, &str); 3] = [
    ("machine", MACHINE),
    ("process", "0.16mm Standard @BBL X2D"),
    ("process", "0.20mm Standard @BBL X2D"),
];

#[derive(Debug, PartialEq)]
struct Selection {
    model: String,
    profile: Option<String>,
}
impl Selection {
    fn urls(&self) -> (String, String) {
        let mut source = format!("https://makerworld.com/en/models/{}", self.model);
        let mut buddy = format!(
            "{HOST}model-sources?tab=makerworld#layeranvil={}",
            self.model
        );
        if let Some(id) = &self.profile {
            source.push_str(&format!("#profileId-{id}"));
            buddy.push_str(&format!(".{id}"));
        }
        (source, buddy)
    }
}

fn selection(link: &str) -> Result<Selection> {
    static LISTING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"^(?i:(?:https://)?(?:www\.)?makerworld\.com)/(?:[a-zA-Z]{2}(?:-[a-zA-Z]{2,4})?/)?models/([1-9][0-9]{0,14})(?:-[^/]*)?/?$"
    ).unwrap()
    });
    static PROFILE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^profileId[-=]([1-9][0-9]{0,14})$").unwrap());
    ensure!(
        (1..=4096).contains(&link.chars().count()),
        "Paste a MakerWorld model link."
    );
    let text = link.trim();
    ensure!(
        !text.contains('\\') && !text.chars().any(|c| c < ' '),
        "Invalid model link."
    );
    let (listing, fragment) = text.split_once('#').unwrap_or((text, ""));
    let (path, query) = listing.split_once('?').unwrap_or((listing, ""));
    let model = LISTING
        .captures(path)
        .context("Use a full https://makerworld.com/models/ link.")?[1]
        .to_owned();
    let profile = if fragment.is_empty() {
        None
    } else {
        Some(
            PROFILE
                .captures(fragment)
                .context("Unknown selection. Copy the original MakerWorld profile link.")?[1]
                .to_owned(),
        )
    };
    ensure!(
        !percent_decode_str(query)
            .decode_utf8_lossy()
            .to_ascii_lowercase()
            .contains("profileid")
            && !percent_decode_str(path).decode_utf8_lossy().contains('#'),
        "Use the full link with #profileId- followed by the profile number."
    );
    Ok(Selection { model, profile })
}

fn installed_presets(root: &Path) -> Vec<&'static str> {
    PRESETS
        .into_iter()
        .filter_map(|(group, name)| {
            root.join(group)
                .join(format!("{name}.json"))
                .is_file()
                .then_some(name)
        })
        .collect()
}

fn presets() -> Vec<&'static str> {
    std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| installed_presets(&path.join("Bambu Studio/resources/profiles/BBL")))
        .unwrap_or_default()
}

fn nozzle_match(data: &Value) -> bool {
    data["nozzle_diameter"].as_str().is_some_and(|s| {
        s.split(", ").all(|x| {
            x.strip_prefix("0.4")
                .is_some_and(|suffix| suffix.bytes().all(|c| c == b'0'))
        })
    })
}

fn has_warnings(settings: &Value) -> bool {
    FIELDS
        .iter()
        .any(|&(k, _)| settings[k].as_str().is_some_and(|s| review::warning(k, s)))
}

fn settings(ui: &mut Ui, data: &Value, partial: bool) {
    for (i, (key, label)) in FIELDS.into_iter().enumerate() {
        let v = data[key].as_str();
        if v.is_none() && (partial || i >= 13) {
            continue;
        }
        let text = v.unwrap_or("Unspecified");
        let alert = review::warning(key, text);
        let shown = if review::flag(key) {
            match text {
                "1" => "Yes",
                "0" => "No",
                _ => text,
            }
        } else {
            text
        };
        ui.horizontal_top(|ui| {
            ui.add_sized(
                [ui.available_width() * 0.47, 18.],
                Label::new(RichText::new(label).color(if alert { ERROR } else { MUTED }))
                    .halign(Align::Min)
                    .wrap(),
            );
            ui.add(
                Label::new(
                    RichText::new(shown)
                        .strong()
                        .color(if alert { ERROR } else { INK }),
                )
                .wrap(),
            );
        });
    }
}

fn show_review(ui: &mut Ui, data: &Value) {
    if data["printer_settings_id"] != MACHINE {
        ui.colored_label(ERROR,"Different or unknown source printer. Re-slice with the correct X2D preset and review changed settings.");
    } else if !nozzle_match(data) {
        ui.colored_label(ERROR,"The preset names the X2D 0.4 mm nozzle. The saved diameters differ or are missing. Check both nozzles in the slicer.");
    } else {
        ui.colored_label(
            TEAL,
            "The source names the X2D 0.4 mm preset. Verify the installed hardware before slicing.",
        );
    }
    let rows = data["objects"].as_array().map_or(&[][..], Vec::as_slice);
    if rows.iter().any(|row| has_warnings(&row["values"])) {
        ui.colored_label(ERROR,"Highlighted object or part settings can limit support. Check the affected overhangs in the sliced preview.");
    } else if has_warnings(data) {
        ui.colored_label(ERROR,"Project defaults can limit support. Check overhangs without overrides in the sliced preview.");
    }
    let jump = !rows.is_empty() && ui.link("Jump to project defaults").clicked();
    for row in rows {
        let mut title = format!("Object {}", row["object"].as_str().unwrap_or("?"));
        if let Some(id) = row["part"].as_str() {
            title.push_str(&format!("  ·  Part {id}"));
        }
        ui.separator();
        ui.strong(format!("{title}   /   Support overrides"));
        settings(ui, &row["values"], true);
    }
    ui.separator();
    let heading = ui.strong("Project defaults");
    if jump {
        heading.scroll_to_me(Some(Align::TOP));
    }
    settings(ui, data, false);
    ui.separator();
    tip(ui,"Object and part settings can override project defaults. Check overhangs, support contact and filament assignments in the sliced preview.");
}

fn card(ui: &mut Ui, fill: Color32, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(14.)
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.;
            content(ui);
        });
}

#[derive(Default)]
pub struct Discover {
    link: String,
    selected: Option<Selection>,
    link_error: String,
    status: Status,
    presets: Vec<&'static str>,
    checking: Option<mpsc::Receiver<(Status, Vec<&'static str>)>>,
    last_check: Option<Instant>,
    focused: bool,
    filename: String,
    report: Option<Value>,
    file_error: String,
    reading: Option<mpsc::Receiver<Result<Value>>>,
    browser_error: bool,
}

impl Discover {
    fn refresh(&mut self, ctx: &Context) {
        if self.checking.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.checking = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((companion::status(), presets()));
            ctx.request_repaint();
        });
    }

    fn files(&mut self, files: &[PathBuf], ctx: &Context) {
        // Dropping the old receiver prevents a slow previous import replacing a
        // newer review. No project contents are stored in the studio library.
        self.reading = None;
        self.report = None;
        self.file_error.clear();
        self.filename.clear();
        let [path] = files else {
            self.file_error = "Choose one 3MF file at a time.".into();
            return;
        };
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        {
            self.file_error = "Choose a 3MF project file.".into();
            return;
        }
        self.filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let path = path.clone();
        let (tx, rx) = mpsc::channel();
        self.reading = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let review = File::open(&path)
                .context("Could not open this 3MF.")
                .and_then(|mut file| review(&mut file));
            let _ = tx.send(review);
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &Context) {
        if let Some(result) = self.checking.as_ref().map(|rx| rx.try_recv()) {
            match result {
                Ok((status, names)) => {
                    self.status = status;
                    self.presets = names;
                    self.checking = None;
                    self.last_check = Some(Instant::now());
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.status = Status::Offline;
                    self.checking = None;
                    self.last_check = Some(Instant::now());
                }
                _ => (),
            }
        }
        if let Some(result) = self.reading.as_ref().map(|rx| rx.try_recv()) {
            match result {
                Ok(value) => {
                    self.reading = None;
                    match value {
                        Ok(v) => self.report = Some(v),
                        Err(e) => self.file_error = e.to_string(),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.reading = None;
                    self.file_error = "Could not read these 3MF project settings.".into();
                }
                _ => (),
            }
        }
        let focused = ctx.input(|i| i.focused);
        let period = Duration::from_secs(if self.status == Status::Offline {
            4
        } else {
            30
        });
        if (focused && !self.focused) || self.last_check.is_none_or(|at| at.elapsed() >= period) {
            self.refresh(ctx);
        }
        self.focused = focused;
        ctx.request_repaint_after(period);
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if !files.is_empty() {
            let paths: Vec<_> = files
                .into_iter()
                .map(|f| f.path.unwrap_or_default())
                .collect();
            self.files(&paths, ctx);
        }
    }

    fn open(&mut self, url: &str) {
        self.browser_error = webbrowser::open(url).is_err();
    }

    fn makerworld(&mut self, ui: &mut Ui) {
        card(ui, WHITE, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("MakerWorld");
                if ui.link("Browse MakerWorld ↗").clicked() {
                    self.open("https://makerworld.com/en");
                }
            });
            tip(ui,"Paste a model or print profile link. Only the model and profile numbers are kept for review.");
            let field = ui.add(
                TextEdit::singleline(&mut self.link)
                    .desired_width(f32::INFINITY)
                    .hint_text("https://makerworld.com/…")
                    .margin(Margin::symmetric(9, 8)),
            );
            if field.changed() {
                self.selected = None;
                self.link_error.clear();
            }
            if ui.add(primary("Check link")).clicked()
                || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                self.selected = None;
                self.link_error.clear();
                match selection(&self.link) {
                    Ok(s) => {
                        self.link = s.urls().0;
                        self.selected = Some(s);
                    }
                    Err(e) => self.link_error = e.to_string(),
                }
            }
            if !self.link_error.is_empty() {
                ui.colored_label(ERROR, &self.link_error);
            }
            if let Some(s) = &self.selected {
                let (source, buddy) = s.urls();
                ui.separator();
                let mut title = format!("Model {}", s.model);
                if let Some(id) = &s.profile {
                    title.push_str(&format!("  ·  Profile {id}"));
                }
                ui.strong(title);
                tip(
                    ui,
                    if s.profile.is_some() {
                        "Choose Resolve in Bambuddy to verify this profile on MakerWorld. Downloads require Bambu sign-in."
                    } else {
                        "No profile number was included. Choose Resolve in Bambuddy, then select a profile on the listing. Downloads require Bambu sign-in."
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button("View listing ↗").clicked() {
                        self.open(&source);
                    }
                    if self.status != Status::Offline
                        && ui
                            .add(primary(if self.status == Status::Setup {
                                "Set up and review ↗"
                            } else {
                                "Review in Bambuddy ↗"
                            }))
                            .clicked()
                    {
                        self.open(&buddy);
                    }
                });
                if self.status == Status::Offline {
                    tip(
                        ui,
                        "Bambuddy is offline. You can still review a downloaded project below.",
                    );
                }
            }
        });
    }

    fn inspector(&mut self, ui: &mut Ui) {
        card(ui, WHITE, |ui| {
            ui.heading("Inspect a 3MF");
            tip(
                ui,
                "Check the creator’s printer, filament and support settings before slicing.",
            );
            let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
            let zone = ui.add_sized(
                [ui.available_width(), 70.],
                Button::new(
                    RichText::new("Drop a 3MF here or choose a file")
                        .strong()
                        .color(TEAL),
                )
                .fill(if hovering { WASH } else { BG }),
            );
            if zone.clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("3MF project", &["3mf"])
                    .pick_file()
                {
                    self.files(&[path], ui.ctx());
                }
            }
            tip(ui, "Up to 64 MiB  ·  Checked locally on this computer");
            if !self.file_error.is_empty() {
                ui.colored_label(ERROR, &self.file_error);
            }
            if self.reading.is_some() {
                ui.spinner();
                ui.label("Checking saved settings…");
            }
            if let Some(report) = &self.report {
                ui.separator();
                ui.strong(&self.filename);
                show_review(ui, report);
            }
        });
    }

    fn target(&mut self, ui: &mut Ui) {
        card(ui, WASH, |ui| {
            tag(ui, "Target printer");
            ui.heading("Bambu Lab X2D");
            ui.separator();
            ui.strong("Installed Bambu Studio presets");
            if self.last_check.is_none() {
                ui.label("Checking this PC…");
            } else if self.presets.is_empty() {
                tip(
                    ui,
                    "No standard X2D presets found at the default Windows location.",
                );
            } else {
                for name in &self.presets {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(9., 14.), Sense::hover());
                        ui.painter().circle_filled(rect.center(), 3.5, TEAL);
                        ui.colored_label(TEAL, *name);
                    });
                }
            }
            tip(
                ui,
                "Check both nozzles, the plate and AMS slots on your printer before slicing.",
            );
        });
        ui.add_space(8.);
        card(ui, WHITE, |ui| {
            ui.heading("Bambuddy");
            let (label,description)=match self.status{
                Status::Offline=>("Offline","Start LayerAnvil Discover with the companion to review links in Bambuddy. Local file inspection works offline."),
                Status::Setup=>("Setup needed","Create a local login in Bambuddy. Your selection follows you through setup."),
                Status::Configured=>("Ready","Check a link and open it in Bambuddy. Sign in locally if prompted."),
                Status::Unknown=>("Running","Sign in locally if prompted."),
            };
            if self.last_check.is_none() {
                ui.label("Checking the local companion…");
            } else {
                ui.colored_label(
                    if self.status == Status::Offline {
                        MUTED
                    } else {
                        TEAL
                    },
                    label,
                );
                tip(ui, description);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.checking.is_none(), Button::new("Refresh"))
                    .clicked()
                {
                    self.refresh(ui.ctx());
                }
                if self.status != Status::Offline && ui.button("Open Bambuddy ↗").clicked() {
                    self.open(HOST);
                }
                if ui.link("Setup guide ↗").clicked() {
                    self.open(GUIDE);
                }
            });
        });
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.poll(ui.ctx());
        ScrollArea::vertical().id_salt("discover").show(ui,|ui|{
            let width=ui.available_width().min(1080.);
            let inset=((ui.available_width()-width)/2.).max(8.);
            Frame::new().inner_margin(Margin::symmetric(inset as i8,20)).show(ui,|ui|{
                tag(ui,"Discover");
                ui.label(RichText::new("Find your next print.").size(32.).strong().color(INK));
                tip(ui,"Explore MakerWorld profiles or check a 3MF for your X2D. Review only. No print jobs are sent.");
                if self.browser_error{ui.colored_label(ERROR,"Could not open the system browser.");}
                ui.add_space(12.);
                if ui.available_width()>=730.{
                    let w=ui.available_width();
                    let right=(w*0.35).max(292.);
                    ui.horizontal_top(|ui|{
                        ui.allocate_ui_with_layout(vec2(w-right-16.,1.),Layout::top_down(Align::Min),|ui|{
                            self.makerworld(ui);ui.add_space(8.);self.inspector(ui);
                        });
                        ui.allocate_ui_with_layout(vec2(right,1.),Layout::top_down(Align::Min),|ui|self.target(ui));
                    });
                }else{
                    self.makerworld(ui);self.inspector(ui);self.target(ui);
                }
            });
        });
    }
}
