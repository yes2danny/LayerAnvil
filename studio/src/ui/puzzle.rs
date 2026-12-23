//! Orbit inspector, route drawing and play. Game state stays out of project files.
use super::view::Pose;
use super::*;
use crate::orbit::{self, Cell, Edge};

const HOME: Cell = [0, 0];
const STEP: Duration = Duration::from_millis(650);
const MOTION: Duration = Duration::from_millis(210);

#[derive(PartialEq, Clone, Copy, Default)]
enum Mode {
    #[default]
    Parts,
    Closed,
    Draw,
    Play,
    Guide,
}

#[derive(Default)]
pub(super) struct Orbit {
    mode: Mode,
    ghost: bool,
    reveal: bool,
    rows: i32,
    edges: Vec<Edge>,
    path: Vec<Cell>,
    summary: String,
    checks: String,
    sketch: Vec<Cell>,
    drag: Option<Pos2>,
    trail: Vec<Cell>,
    off: bool,
    feedback: String,
    guide: usize,
    closing: bool,
    advance: Option<Instant>,
    animation: Option<(Pose, Instant)>,
}

fn position([x, y]: Cell, off: bool) -> String {
    if off {
        "Lid removed".to_owned()
    } else {
        format!("Tick {x}  ·  Gap {:.1} mm", y as f32 * 9. + 0.6)
    }
}

fn direction_button(ui: &mut Ui, label: &str, width: f32, [dx, dy]: Cell) -> bool {
    let r = ui.add_sized([width, 32.], Button::new(label));
    let offset = if dx > 0 { width - 18. } else { 18. };
    let center = r.rect.left_center() + vec2(offset, 0.);
    let vector = vec2(dx as f32, -dy as f32) * 10.;
    ui.painter()
        .arrow(center - vector * 0.5, vector, Stroke::new(1.5_f32, TEAL));
    r.clicked()
}

fn arrows(ui: &mut Ui) -> Option<Cell> {
    if ui.ctx().wants_keyboard_input() {
        return None;
    }
    [
        (Key::ArrowUp, [0, 1]),
        (Key::ArrowDown, [0, -1]),
        (Key::ArrowLeft, [-1, 0]),
        (Key::ArrowRight, [1, 0]),
    ]
    .into_iter()
    .find_map(|(key, dir)| {
        ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
            .then_some(dir)
    })
}

// The same unwrapped projection is used for drawing, hinting, and assembly.
fn map(
    ui: &mut Ui,
    rows: i32,
    path: &[Cell],
    edges: &[Edge],
    cursor: Cell,
    edit: bool,
) -> (Rect, Response) {
    let width = ui.available_width().max(1.);
    let scale = width / 10.3;
    let sense = if edit {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, scale * (rows as f32 + 0.3)), sense);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 9., BG);
    let at = |[x, y]: Cell| rect.min + vec2(x as f32 + 0.65, (rows - 1 - y) as f32 + 0.65) * scale;
    for &[a, b] in edges {
        painter.line_segment(
            [at(a), at(b)],
            Stroke::new(scale * 0.29, Color32::from_rgb(198, 213, 213)),
        );
    }
    for pair in path.windows(2) {
        painter.line_segment([at(pair[0]), at(pair[1])], Stroke::new(scale * 0.16, TEAL));
    }
    for y in 0..rows {
        for x in 0..10 {
            let p = [x, y];
            let terminal = p == HOME || p == [0, rows - 1];
            let choice = edit && orbit::extend(&mut path.to_vec(), p, rows);
            let color = if p == HOME {
                ACCENT
            } else if terminal || choice || path.contains(&p) {
                TEAL
            } else {
                MUTED
            };
            let radius = scale
                * if terminal {
                    0.33
                } else if choice {
                    0.19
                } else {
                    0.07
                };
            painter.circle_filled(at(p), radius, color);
            if terminal {
                painter.text(
                    at(p),
                    Align2::CENTER_CENTER,
                    if p == HOME { "S" } else { "E" },
                    FontId::proportional(12.),
                    if p == HOME { INK } else { WHITE },
                );
            }
        }
    }
    painter.circle_stroke(at(cursor), scale * 0.44, Stroke::new(2_f32, INK));
    (rect, response)
}

impl Orbit {
    pub fn bind(&mut self, report: &Value) {
        self.rows = report["rows"].as_i64().unwrap_or(0) as i32;
        self.path = serde_json::from_value(report["path"].clone()).unwrap_or_default();
        self.edges = serde_json::from_value(report["edges"].clone()).unwrap_or_default();
        self.summary = format!(
            "#{}   ·   {} moves   ·   {} dead ends\nØ{} × {} mm   ·   Cavity Ø{} × {} mm",
            report["code"].as_str().unwrap_or(""),
            report["moves"],
            report["dead_ends"],
            report["diameter_mm"],
            report["height_mm"],
            report["cavity_diameter_mm"],
            report["cavity_depth_mm"]
        );
        let checks = &report["plates"]["02-orbit"];
        self.checks = format!(
            "4 closed meshes. {} clear paths and {} stops checked. Test fit on plate 01.",
            checks["clear_sweeps"], checks["blocked_probes"]
        );
        self.restart();
        self.reveal = false;
        self.guide = 0;
        self.closing = false;
        self.advance = None;
        self.animation = None;
        self.drag = None;
        self.sketch = serde_json::from_value(report["project"]["route"].clone())
            .unwrap_or_else(|_| vec![HOME]);
    }

    fn restart(&mut self) {
        self.trail = vec![HOME];
        self.off = false;
        self.feedback.clear();
        self.animation = None;
    }

    fn guided(&self, step: usize) -> (Cell, bool) {
        let i = if self.closing {
            self.path.len().saturating_sub(step)
        } else {
            step
        };
        (
            self.path
                .get(i)
                .copied()
                .or_else(|| self.path.last().copied())
                .unwrap_or(HOME),
            i == self.path.len(),
        )
    }

    fn current(&self) -> (Cell, bool) {
        match self.mode {
            Mode::Guide => self.guided(self.guide),
            Mode::Play => (*self.trail.last().unwrap_or(&HOME), self.off),
            _ => (HOME, false),
        }
    }

    pub fn pose(&self) -> Option<Pose> {
        if self.mode == Mode::Parts || self.mode == Mode::Draw || self.path.is_empty() {
            return None;
        }
        let ([x, y], off) = self.current();
        let mut result = Pose {
            tick: x as f32,
            lift: y as f32 * 9. + if off { 19. } else { 0. },
            ghost: self.ghost,
        };
        if let Some((from, start)) = self.animation {
            let f = (start.elapsed().as_secs_f32() / MOTION.as_secs_f32()).min(1.);
            let t = f * f * (3. - 2. * f);
            result.tick = from.tick + (result.tick - from.tick) * t;
            result.lift = from.lift + (result.lift - from.lift) * t;
        }
        Some(result)
    }

    fn animate(&mut self) {
        self.animation = self.pose().map(|p| (p, Instant::now()));
    }

    fn attempt(&mut self, dir: Cell) {
        if self.off {
            return;
        }
        let (p, _) = self.current();
        if p == [0, self.rows - 1] && dir == [0, 1] {
            self.animate();
            self.off = true;
        } else if let Some(next) = orbit::step(&self.edges, p, dir) {
            self.animate();
            self.trail.push(next);
            self.feedback = orbit::action(dir).to_owned();
        } else {
            self.feedback = "Blocked. Try another direction.".to_owned();
        }
    }

    fn play(&mut self, ui: &mut Ui) {
        tag(ui, "Find the exit");
        let mut direction = arrows(ui);
        ui.add_enabled_ui(!self.off, |ui| {
            ui.vertical_centered(|ui| {
                if direction_button(ui, "Lift 9 mm", 144., [0, 1]) {
                    direction = Some([0, 1]);
                }
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
                    if direction_button(ui, "CW 18°", w, [-1, 0]) {
                        direction = Some([-1, 0]);
                    }
                    if direction_button(ui, "CCW 18°", w, [1, 0]) {
                        direction = Some([1, 0]);
                    }
                });
                if direction_button(ui, "Lower 9 mm", 144., [0, -1]) {
                    direction = Some([0, -1]);
                }
            });
        });
        if let Some(dir) = direction {
            self.attempt(dir);
        }
        let steps = self.trail.len().saturating_sub(1) + usize::from(self.off);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!self.off, Button::new("Hint")).clicked() {
                let (p, _) = self.current();
                self.feedback = if p == [0, self.rows - 1] {
                    "Lift clear to open.".into()
                } else {
                    orbit::hint(&self.edges, p, self.rows)
                        .map(|dir| format!("Try {}", orbit::action(dir)))
                        .unwrap_or_default()
                };
            }
            if ui.add_enabled(steps > 0, Button::new("Undo")).clicked() {
                self.animate();
                if self.off {
                    self.off = false;
                } else {
                    self.trail.pop();
                }
                self.feedback.clear();
            }
            if ui.button("Restart").clicked() {
                self.restart();
            }
        });
        let (p, off) = self.current();
        if off {
            ui.colored_label(
                TEAL,
                format!("Solved in {steps} steps  ·  Best {}", self.path.len()),
            );
        } else {
            ui.label(format!("{}  ·  {steps} steps", position(p, off)));
            if self.feedback.starts_with("Blocked") {
                ui.colored_label(ERROR, &self.feedback);
            } else if !self.feedback.is_empty() {
                ui.colored_label(TEAL, &self.feedback);
            }
        }
        tip(
            ui,
            "Use the arrow keys or buttons. Turn the lid as seen from above.",
        );
        ui.checkbox(&mut self.reveal, "Show maze and trail");
        if self.reveal {
            map(ui, self.rows, &self.trail, &self.edges, p, false);
        }
    }

    fn guide(&mut self, ui: &mut Ui) {
        tag(ui, "Solution");
        ui.horizontal(|ui| {
            for (reverse, label) in [(false, "Open"), (true, "Lock")] {
                if tab(ui, self.closing == reverse, label).clicked() {
                    self.closing = reverse;
                    self.guide = 0;
                    self.advance = None;
                    self.animation = None;
                }
            }
        });
        let end = self.path.len();
        if let Some(at) = self.advance {
            if Instant::now() >= at {
                self.animate();
                self.guide = (self.guide + 1).min(end);
                self.advance = (self.guide < end).then(|| Instant::now() + STEP);
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.guide > 0, Button::new("Previous"))
                .clicked()
            {
                self.animate();
                self.guide -= 1;
                self.advance = None;
            }
            if ui
                .add(primary(if self.advance.is_some() {
                    "Pause"
                } else {
                    "Play"
                }))
                .clicked()
            {
                if self.advance.is_some() {
                    self.advance = None;
                } else {
                    if self.guide == end {
                        self.guide = 0;
                        self.animation = None;
                    }
                    self.advance = Some(Instant::now() + STEP);
                }
            }
            if ui
                .add_enabled(self.guide < end, Button::new("Next"))
                .clicked()
            {
                self.animate();
                self.guide += 1;
                self.advance = None;
            }
        });
        if ui
            .add(Slider::new(&mut self.guide, 0..=end).text(format!("of {end}")))
            .changed()
        {
            self.advance = None;
            self.animation = None;
        }
        let (p, off) = self.current();
        ui.label(position(p, off));
        if self.guide == end {
            ui.colored_label(
                TEAL,
                if off {
                    "Open. Lid removed."
                } else {
                    "Locked. Marks aligned."
                },
            );
        } else {
            let ([x, y], free) = self.guided(self.guide + 1);
            let next = if off {
                "Lower to the entry stop"
            } else if free {
                "Lift the lid clear"
            } else {
                orbit::action([x - p[0], y - p[1]])
            };
            ui.strong(format!("Next   ·   {next}"));
        }
        map(ui, self.rows, &self.path, &self.edges, p, false);
        tip(ui,"Hold the base still and look down on the lid. Move right on the map to turn counterclockwise.");
        if let Some(at) = self.advance {
            ui.ctx()
                .request_repaint_after(at.saturating_duration_since(Instant::now()));
        }
    }

    fn draw(&mut self, ui: &mut Ui, doc: &mut Value) {
        tag(ui, "Draw a route");
        tip(ui,"Drag from S toward the right. Enter E from its right. Backtrack to erase, or use the arrow keys.");
        let last = *self.sketch.last().unwrap_or(&HOME);
        let (rect, output) = map(ui, self.rows, &self.sketch, &[], last, true);
        if let Some(pos) = output
            .interact_pointer_pos()
            .filter(|_| output.clicked() || output.is_pointer_button_down_on())
        {
            let a = self.drag.unwrap_or(pos);
            let unit = rect.width() / 10.3;
            let count = ((pos - a).length() / (unit * 0.18)).ceil().clamp(1., 100.) as usize;
            // Interpolate fast swipes so intermediate cells are never skipped.
            for i in 1..=count {
                let p = (a + (pos - a) * (i as f32 / count as f32) - rect.min) / unit
                    - vec2(0.65, 0.65);
                let round = vec2(p.x.round(), p.y.round());
                if (p - round).length() < 0.44 {
                    orbit::extend(
                        &mut self.sketch,
                        [round.x as i32, self.rows - 1 - round.y as i32],
                        self.rows,
                    );
                }
            }
            self.drag = Some(pos);
        } else {
            self.drag = None;
        }
        if let Some([dx, dy]) = arrows(ui) {
            orbit::extend(&mut self.sketch, [last[0] + dx, last[1] + dy], self.rows);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.sketch.len() > 1, Button::new("Undo"))
                .clicked()
            {
                self.sketch.pop();
            }
            if ui.button("Clear").clicked() {
                self.sketch = vec![HOME];
            }
            if ui.button("Trace solution").clicked() {
                self.sketch = self.path.clone();
            }
        });
        let ready = self.sketch.last() == Some(&[0, self.rows - 1]);
        let finish = orbit::finish(&self.sketch, self.rows);
        if finish.is_none() {
            ui.colored_label(ERROR, "No route to E. Undo a step or backtrack.");
        } else {
            tip(
                ui,
                format!(
                    "{} steps  ·  {} moves. Branches fill unused cells.",
                    self.sketch.len() - 1,
                    orbit::move_count(&self.sketch)
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!ready && finish.is_some(), Button::new("Auto-finish"))
                .clicked()
            {
                if let Some(path) = finish {
                    self.sketch = path;
                }
            }
            if ui.add_enabled(ready, primary("Apply route")).clicked() {
                doc["route"] = json!(self.sketch);
                self.mode = Mode::Parts;
            }
        });
    }

    fn settings(&self, ui: &mut Ui, doc: &mut Value) {
        tag(ui, "Maze");
        let pinned = doc["route"].is_array();
        ui.add_enabled_ui(!pinned, |ui| {
            choice(
                ui,
                doc,
                "level",
                "Difficulty",
                &[
                    ("mini", "Mini"),
                    ("classic", "Classic"),
                    ("expert", "Expert"),
                ],
            );
        });
        if pinned {
            ui.horizontal_wrapped(|ui| {
                ui.label("Drawn route");
                if ui.button("Use random").clicked() {
                    doc["route"] = Value::Null;
                }
            });
        }
        line(ui, "Seed", |ui| {
            let mut seed = doc["seed"].as_u64().unwrap_or(847291);
            if ui
                .add_sized([99., 29.], DragValue::new(&mut seed).range(0..=999999999))
                .changed()
            {
                doc["seed"] = json!(seed);
            }
            if ui.button("⟳").on_hover_text("Shuffle the seed").clicked() {
                let n = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .subsec_nanos();
                doc["seed"] = json!(n);
            }
        });
        tag(ui, "Fit and finish");
        line(ui, "Diameter", |ui| {
            ComboBox::from_id_salt("orbit_diameter")
                .width(137.)
                .selected_text(format!("{} mm", doc["diameter"]))
                .show_ui(ui, |ui| {
                    for n in [54, 66, 84] {
                        if ui
                            .selectable_label(doc["diameter"] == n, format!("{n} mm"))
                            .clicked()
                        {
                            doc["diameter"] = json!(n);
                        }
                    }
                });
        });
        choice(
            ui,
            doc,
            "finish",
            "Finish",
            &[("orbit", "Orbit"), ("solar", "Solar"), ("plain", "Plain")],
        );
        text_field(
            ui,
            doc,
            "initials",
            "Initials  ·  up to 3 letters or digits",
            3,
            true,
        );
        number(ui, doc, "gap", "Clearance (mm)", 0.25, 0.55, 0.05);
    }

    pub fn show(&mut self, ui: &mut Ui, doc: &mut Value, valid: bool) {
        let built = valid && !self.path.is_empty();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(6., 6.);
            ui.spacing_mut().item_spacing.x = 4.;
            for (mode, label) in [
                (Mode::Parts, "Parts"),
                (Mode::Closed, "Closed"),
                (Mode::Draw, "Draw"),
                (Mode::Play, "Play"),
                (Mode::Guide, "Guide"),
            ] {
                let enabled = built || matches!(mode, Mode::Parts | Mode::Closed);
                if ui
                    .add_enabled_ui(enabled, |ui| tab(ui, self.mode == mode, label))
                    .inner
                    .clicked()
                    && self.mode != mode
                {
                    self.mode = mode;
                    self.animation = None;
                    self.advance = None;
                    if mode == Mode::Play {
                        self.ghost = false;
                    }
                    if mode == Mode::Draw {
                        self.sketch = serde_json::from_value(doc["route"].clone())
                            .unwrap_or_else(|_| vec![HOME]);
                        self.drag = None;
                    }
                }
            }
        });
        if matches!(self.mode, Mode::Play | Mode::Guide | Mode::Closed) {
            ui.checkbox(&mut self.ghost, "See through the lid");
        }
        match self.mode {
            Mode::Parts | Mode::Closed => self.settings(ui, doc),
            _ if !built => tip(ui, "Waiting for a verified maze."),
            Mode::Guide => self.guide(ui),
            Mode::Play => self.play(ui),
            Mode::Draw => self.draw(ui, doc),
        }
        if built {
            ui.separator();
            ui.label(&self.summary);
            tip(ui, &self.checks);
        }
        if let Some((_, start)) = self.animation {
            if start.elapsed() < MOTION {
                ui.ctx().request_repaint();
            } else {
                self.animation = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn puzzle() -> Orbit {
        let mut puzzle = Orbit::default();
        let path = [[0, 0], [1, 0], [1, 1], [1, 2], [1, 3], [0, 3]];
        let mut edges: Vec<_> = path.windows(2).map(|p| [p[0], p[1]]).collect();
        edges.push([[1, 0], [2, 0]]);
        puzzle.bind(&json!({
            "rows":4,"path":path,"edges":edges,"project":{"route":path},
            "moves":3,"code":"DEMO","dead_ends":1,"diameter_mm":66,"height_mm":50.4,
            "cavity_diameter_mm":48.0,"cavity_depth_mm":44.4,
            "plates":{"02-orbit":{"clear_sweeps":40,"blocked_probes":40}}
        }));
        puzzle
    }

    #[test]
    fn actual_play_and_reverse_guide() {
        let mut p = puzzle();
        assert!(p.pose().is_none());
        p.mode = Mode::Play;
        p.attempt([0, 1]);
        assert_eq!(p.current(), (HOME, false));
        assert!(p.feedback.starts_with("Blocked"));
        p.attempt([1, 0]);
        p.attempt([1, 0]);
        let back = orbit::hint(&p.edges, p.current().0, p.rows).unwrap();
        assert_eq!(back, [-1, 0]);
        p.attempt(back);
        for dir in [[0, 1], [0, 1], [0, 1], [-1, 0], [0, 1]] {
            p.attempt(dir);
        }
        p.animation = None;
        assert_eq!(p.current(), ([0, 3], true));
        assert_eq!(p.pose().unwrap().lift, 46.);
        p.mode = Mode::Guide;
        p.closing = true;
        assert_eq!(p.guided(0), ([0, 3], true));
        assert_eq!(p.guided(1), ([0, 3], false));
        assert_eq!(p.guided(p.path.len()), (HOME, false));
    }

    #[test]
    fn inspector_draws_each_mode_without_changing_the_project() {
        let ctx = Context::default();
        theme::configure(&ctx);
        let mut p = puzzle();
        let mut doc = project::preset("orbit");
        let before = doc.clone();
        for mode in [
            Mode::Parts,
            Mode::Closed,
            Mode::Draw,
            Mode::Play,
            Mode::Guide,
        ] {
            p.mode = mode;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(330., 900.))),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| p.show(ui, &mut doc, true));
            });
            assert!(!output.shapes.is_empty());
            let missing: String = "⟳°Ø×"
                .chars()
                .filter(|&c| !ctx.fonts(|f| f.has_glyph(&FontId::proportional(14.), c)))
                .collect();
            assert!(missing.is_empty(), "Missing glyphs {missing}");
            assert_eq!(before, doc);
        }
    }
}
