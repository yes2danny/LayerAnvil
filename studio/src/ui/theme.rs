use eframe::egui::*;
use serde_json::{json, Value};

pub const INK: Color32 = Color32::from_rgb(28, 42, 48);
pub const MUTED: Color32 = Color32::from_rgb(77, 101, 108);
pub const PAPER: Color32 = Color32::from_rgb(247, 248, 245);
pub const BG: Color32 = Color32::from_rgb(235, 241, 239);
pub const TEAL: Color32 = Color32::from_rgb(6, 111, 112);
pub const WASH: Color32 = Color32::from_rgb(222, 241, 237);
pub const EDGE: Color32 = Color32::from_rgb(209, 222, 222);
pub const ACCENT: Color32 = Color32::from_rgb(254, 165, 98);
pub const ERROR: Color32 = Color32::from_rgb(157, 58, 21);
pub const WHITE: Color32 = Color32::WHITE;

pub fn configure(ctx: &Context) {
    let mut style = Style {
        visuals: Visuals::light(),
        ..Default::default()
    };
    let v = &mut style.visuals;
    v.panel_fill = PAPER;
    v.window_fill = WHITE;
    v.extreme_bg_color = WHITE;
    v.faint_bg_color = BG;
    v.hyperlink_color = TEAL;
    v.selection.bg_fill = Color32::from_rgb(158, 213, 207);
    v.selection.stroke = Stroke::new(1.0_f32, INK);
    for (w, bg, edge) in [
        (&mut v.widgets.noninteractive, WHITE, EDGE),
        (&mut v.widgets.inactive, WHITE, EDGE),
        (&mut v.widgets.hovered, WASH, TEAL),
        (&mut v.widgets.active, WASH, TEAL),
        (&mut v.widgets.open, WASH, TEAL),
    ] {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.bg_stroke = Stroke::new(1.0_f32, edge);
        w.fg_stroke = Stroke::new(1.5_f32, INK);
        w.corner_radius = CornerRadius::same(7);
        w.expansion = 0.0;
    }
    style.spacing.button_padding = vec2(10., 6.);
    style.spacing.item_spacing = vec2(7., 7.);
    style.spacing.interact_size.y = 29.;
    style.spacing.slider_width = 128.;
    style.spacing.combo_width = 128.;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(23.));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.));
    ctx.set_style(style);
}

pub fn primary(text: &str) -> Button<'static> {
    Button::new(RichText::new(text.to_owned()).strong().color(WHITE))
        .fill(TEAL)
        .stroke(Stroke::NONE)
}
pub fn orange(text: &str) -> Button<'static> {
    Button::new(RichText::new(text.to_owned()).strong().color(INK))
        .fill(ACCENT)
        .stroke(Stroke::NONE)
}
pub fn tab(ui: &mut Ui, active: bool, text: &str) -> Response {
    ui.add(
        Button::new(RichText::new(text).color(if active { TEAL } else { INK }))
            .fill(if active { WASH } else { WHITE })
            .stroke(Stroke::new(
                1_f32,
                if active {
                    Color32::from_rgb(127, 194, 185)
                } else {
                    EDGE
                },
            )),
    )
}
pub fn tag(ui: &mut Ui, text: &str) {
    ui.add_space(4.);
    ui.label(
        RichText::new(text.to_uppercase())
            .monospace()
            .size(12.)
            .strong()
            .color(TEAL),
    );
}
pub fn tip(ui: &mut Ui, text: impl Into<String>) {
    ui.add(Label::new(RichText::new(text).size(13.).color(MUTED)).wrap());
}
pub fn rgb(s: &str) -> [u8; 3] {
    if let Some(Ok(hex)) = s
        .strip_prefix('#')
        .filter(|c| c.len() == 6)
        .map(|c| u32::from_str_radix(c, 16))
    {
        [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
    } else {
        [34, 141, 147]
    }
}
pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn swatch(ui: &mut Ui, color: &mut [u8; 3]) -> Response {
    let response = ui.color_edit_button_srgb(color);
    ui.painter().rect_stroke(
        response.rect.expand(1.),
        3,
        Stroke::new(1_f32, Color32::from_rgb(154, 174, 174)),
        StrokeKind::Inside,
    );
    response
}

pub fn picker(ui: &mut Ui, value: &mut Value, key: &str, label: &str) {
    line(ui, label, |ui| {
        let mut color = rgb(value[key].as_str().unwrap_or("#228d93"));
        ui.horizontal(|ui| {
            if swatch(ui, &mut color).changed() {
                value[key] = Value::String(hex(color));
            }
            ui.monospace(hex(color));
        });
    });
}

pub fn line(ui: &mut Ui, label: &str, f: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let space = (ui.available_width() - 148.).max(75.);
        ui.allocate_ui_with_layout(
            vec2(space, 28.),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(space);
                ui.add(Label::new(label).wrap());
            },
        );
        f(ui);
    });
}
pub fn toggle(ui: &mut Ui, v: &mut Value, k: &str, label: &str, fallback: bool) {
    let mut x = v[k].as_bool().unwrap_or(fallback);
    if ui.checkbox(&mut x, label).changed() {
        v[k] = json!(x);
    }
}
pub fn number(ui: &mut Ui, v: &mut Value, k: &str, label: &str, min: f64, max: f64, step: f64) {
    let mut x = v[k].as_f64().unwrap_or(min);
    line(ui, label, |ui| {
        let precision = if step >= 1. {
            0
        } else if step >= 0.1 {
            1
        } else if step >= 0.01 {
            2
        } else {
            3
        };
        let speed = if step < 1. { step / 3.0 } else { step * 0.25 };
        if ui
            .add_sized(
                [70., 28.],
                DragValue::new(&mut x)
                    .range(min..=max)
                    .speed(speed)
                    .max_decimals(precision),
            )
            .changed()
        {
            v[k] = if precision == 0 {
                json!(x.round() as i64)
            } else {
                json!((x * 1000.).round() / 1000.)
            };
        }
        if ui.small_button("−").clicked() {
            x = (x - step).max(min);
            v[k] = if precision == 0 {
                json!(x.round() as i64)
            } else {
                json!((x * 1000.).round() / 1000.)
            };
        }
        if ui.small_button("+").clicked() {
            x = (x + step).min(max);
            v[k] = if precision == 0 {
                json!(x.round() as i64)
            } else {
                json!((x * 1000.).round() / 1000.)
            };
        }
    });
}
pub fn text_field(ui: &mut Ui, v: &mut Value, k: &str, label: &str, max: usize, upper: bool) {
    let mut text = v[k].as_str().unwrap_or_default().to_owned();
    ui.label(label);
    if ui
        .add(
            TextEdit::singleline(&mut text)
                .id_salt(k)
                .desired_width(f32::INFINITY)
                .char_limit(max)
                .margin(Margin::symmetric(9, 7)),
        )
        .changed()
    {
        if upper {
            text.make_ascii_uppercase();
            text.retain(|c| c.is_ascii_alphanumeric() || (c == ' ' && k != "initials"));
        }
        v[k] = json!(text);
    }
}
pub fn choice(ui: &mut Ui, v: &mut Value, k: &str, label: &str, options: &[(&str, &str)]) {
    let current = v[k].as_str().unwrap_or_default().to_string();
    let selected = options
        .iter()
        .find(|(key, _)| *key == current)
        .map_or(current.as_str(), |(_, s)| *s);
    line(ui, label, |ui| {
        ComboBox::from_id_salt(k)
            .width(137.)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for &(key, text) in options {
                    if ui.selectable_label(key == current, text).clicked() {
                        v[k] = json!(key);
                    }
                }
            });
    });
}
