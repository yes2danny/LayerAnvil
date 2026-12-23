use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};

pub(super) struct Shelf {
    cards: BTreeMap<&'static str, TextureHandle>,
    pub open: bool,
    pub filter: String,
    previews: Option<Value>,
    thumbs: BTreeMap<String, TextureHandle>,
}
const CARDS: [(&str, &str, &str, [u8; 3]); 6] = [
    (
        "keychain",
        "Keychains",
        "Tags, names and bag charms",
        [225, 238, 236],
    ),
    (
        "creature",
        "Creature studio",
        "Build a figure, feature by feature",
        [248, 232, 211],
    ),
    (
        "relief",
        "Image relief",
        "Lift a drawing or photo into 3D",
        [228, 232, 243],
    ),
    (
        "builder",
        "Shape editor",
        "Combine solids, text and cutouts",
        [236, 230, 241],
    ),
    (
        "orbit",
        "Orbit puzzles",
        "Draw a maze and test the lock",
        [230, 238, 223],
    ),
    (
        "stl",
        "Remix a model",
        "Open a closed STL for editing",
        [226, 236, 235],
    ),
];
fn texture(ctx: &Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let pic = project::image(bytes).ok()?.to_rgba8();
    let size = [pic.width() as usize, pic.height() as usize];
    Some(ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied(size, pic.as_raw()),
        TextureOptions::LINEAR,
    ))
}
impl Shelf {
    pub fn new(ctx: &Context) -> Self {
        let files: [(&str, &[u8]); 6] = [
            ("logo", include_bytes!("../../../studio/assets/anvil.png")),
            (
                "keychain",
                include_bytes!("../../../studio/assets/keychain.png"),
            ),
            (
                "creature",
                include_bytes!("../../../studio/assets/creature.png"),
            ),
            (
                "relief",
                include_bytes!("../../../studio/assets/relief.png"),
            ),
            (
                "builder",
                include_bytes!("../../../studio/assets/builder.png"),
            ),
            ("orbit", include_bytes!("../../../studio/assets/orbit.png")),
        ];
        Self {
            cards: files
                .into_iter()
                .filter_map(|(name, data)| texture(ctx, name, data).map(|t| (name, t)))
                .collect(),
            open: false,
            filter: String::new(),
            previews: None,
            thumbs: BTreeMap::new(),
        }
    }
    fn thumb(&mut self, ui: &mut Ui, name: &str) {
        if !self.thumbs.contains_key(name) {
            let source = self.previews.as_ref().and_then(|v| v[name].as_str());
            if let Some(tex) = source
                .and_then(|txt| STANDARD.decode(txt).ok())
                .and_then(|bytes| texture(ui.ctx(), name, &bytes))
            {
                self.thumbs.insert(name.to_owned(), tex);
            }
        }
        if let Some(tex) = self.thumbs.get(name) {
            ui.image((tex.id(), vec2(40., 40.)));
        }
    }
}

fn nav(ui: &mut Ui, text: &str, active: bool) -> bool {
    let fill = if active {
        Color32::from_rgb(48, 77, 78)
    } else {
        INK
    };
    ui.add(
        Button::new(RichText::new(text).color(if active {
            WHITE
        } else {
            Color32::from_rgb(201, 218, 218)
        }))
        .stroke(Stroke::NONE)
        .fill(fill),
    )
    .clicked()
}
impl Studio {
    pub(super) fn header(&mut self, ctx: &Context) {
        TopBottomPanel::top("main")
            .frame(
                Frame::new()
                    .fill(INK)
                    .inner_margin(Margin::symmetric(20, 11)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(37.);
                    if let Some(logo) = self.shelf.cards.get("logo") {
                        ui.image((logo.id(), vec2(35., 35.)));
                    }
                    let title = ui
                        .add(
                            Label::new(RichText::new("LayerAnvil").size(23.).color(WHITE).strong())
                                .sense(Sense::click()),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if self.page == Page::Draw {
                        ui.label(RichText::new(" /   Drawing").color(WHITE));
                        return;
                    }
                    ui.add_space(8.);
                    if nav(ui, "Studio", self.page == Page::Home) || title.clicked() {
                        self.page = Page::Home;
                    }
                    if !self.doc.is_null() && nav(ui, "Editor", self.page == Page::Editor) {
                        self.page = Page::Editor;
                    }
                    if nav(ui, "Discover", self.page == Page::Discover) {
                        self.page = Page::Discover;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.page == Page::Editor {
                            ui.add_enabled_ui(self.valid() && self.exporter.is_none(), |ui| {
                                let label = if self.cut.is_some() {
                                    "Cut kit"
                                } else {
                                    "Print kit"
                                };
                                if ui.add_sized([106., 36.], orange(label)).clicked() {
                                    self.export("bundle");
                                }
                                ui.menu_button("Export...", |ui| self.export_menu(ui));
                            });
                            if nav(ui, "Save project", false) {
                                self.save_project();
                            }
                            if self.cut.is_none() {
                                ui.add_enabled_ui(!self.history.future.is_empty(), |ui| {
                                    if nav(ui, "Redo", false) {
                                        self.undo(true);
                                    }
                                });
                                ui.add_enabled_ui(!self.history.past.is_empty(), |ui| {
                                    if nav(ui, "Undo", false) {
                                        self.undo(false);
                                    }
                                });
                            }
                        } else {
                            if ui
                                .add_sized([128., 36.], orange("Open project  ↗"))
                                .clicked()
                            {
                                self.pick("open");
                            }
                            if nav(ui, "Recovery", self.recovery_open) {
                                self.recent();
                            }
                            if nav(ui, "My library", self.shelf.open) {
                                self.shelf.open = true;
                            }
                            if nav(ui, "GitHub  ↗", false) {
                                ctx.open_url(OpenUrl::new_tab(
                                    "https://github.com/yes2danny/LayerAnvil",
                                ));
                            }
                        }
                    });
                });
            });
    }
    pub(super) fn footer(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("bottom").frame(Frame::new().fill(WHITE).stroke(Stroke::new(1_f32,EDGE)).inner_margin(Margin::symmetric(18,6))).show(ctx,|ui|{
            if self.message.as_ref().is_some_and(|(_,error,start)|!*error && start.elapsed().as_secs()>8){self.message=None;}
            ui.horizontal(|ui|{
                ui.set_height(20.);
                if let Some((text,error,_))=&self.message{
                    let response=ui.add(Label::new(RichText::new(text).size(13.).color(if *error{ERROR}else{TEAL})).truncate().sense(Sense::click())).on_hover_text("Click to dismiss");
                    if response.clicked(){self.message=None;}
                }else if self.exporter.is_some(){ui.spinner();ui.label("Writing export…");}
                else if self.page==Page::Editor{
                    ui.add(Label::new(RichText::new("Drag to rotate   ·   Scroll to zoom   ·   Shift + drag to pan   ·   Double-click to fit").color(MUTED).size(12.)).truncate());
                }else{tip(ui,"Local studio   /   Native Rust");}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    ui.label(RichText::new(concat!("LAYERANVIL   ",env!("CARGO_PKG_VERSION"),"   /   08P")).monospace().color(MUTED).size(11.));
                });
            });
        });
    }
    fn export_menu(&mut self, ui: &mut Ui) {
        let mut options = vec![("bundle", "Print kit · ZIP")];
        if self.cut.is_none() {
            if project::kind(&self.doc) == "orbit" {
                options.extend([
                    ("01-fit.3mf", "Fit test · 3MF"),
                    ("02-orbit.3mf", "Orbit · 3MF"),
                    ("SPOILER.html", "Print card · HTML"),
                    ("SPOILER.txt", "Solution · TXT"),
                    ("02-orbit-core.stl", "Core · STL"),
                    ("02-orbit-lid.stl", "Lid · STL"),
                    ("01-fit-core.stl", "Fit core · STL"),
                    ("01-fit-lid.stl", "Fit lid · STL"),
                ]);
            } else {
                options.extend([
                    ("stl", "Single model · STL"),
                    ("plate", "Build plate · 3MF"),
                ]);
                if self.doc["kind"] == "product" {
                    options.push(("collection", "All 8 products · ZIP"));
                    if self.library["ams"] == true || self.library["amsFive"] == true {
                        options.push(("ams", "AMS project · 3MF"));
                    }
                }
            }
        }
        for (format, label) in options {
            if ui.button(label).clicked() {
                ui.close_menu();
                self.export(format);
            }
        }
        ui.separator();
        if ui.button("Model checks…").clicked() {
            ui.close_menu();
            self.diagnostics = true;
        }
    }
    pub(super) fn request(&mut self) {
        let text = if self.prompt.trim().is_empty() {
            "65 mm Sprout keychain with a 5 mm hole"
        } else {
            &self.prompt
        };
        let current = if self.page == Page::Editor {
            &self.doc
        } else {
            &Value::Null
        };
        match project::prompt(text, current, &self.library) {
            Ok(v) => {
                let lost = current["settings"]["regionPaints"]
                    .as_object()
                    .is_some_and(|m| !m.is_empty())
                    && v["settings"]["regionPaints"]
                        .as_object()
                        .is_some_and(|m| m.is_empty());
                self.open(v);
                self.ready_for_edits = true;
                if lost {
                    self.notice("The new outlines reset individual colors. Undo restores your previous design.");
                }
            }
            Err(e) => self.error(e),
        }
    }
    pub(super) fn prompt_bar(&mut self, ui: &mut Ui, compact: bool) {
        let h = if compact { 36. } else { 46. };
        ui.horizontal(|ui| {
            let hint = if compact {
                "Try a magnet, a name in quotes, or another design"
            } else {
                "65 mm Sprout keychain with a 5 mm hole"
            };
            let response = ui.add_sized(
                [(ui.available_width() - 115.).max(120.), h],
                TextEdit::singleline(&mut self.prompt)
                    .id_salt("prompt")
                    .hint_text(hint)
                    .margin(Margin::symmetric(12, 9))
                    .font(FontId::proportional(if compact { 15. } else { 17. })),
            );
            let submit = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.add_sized([104., h], primary("Generate  ↗")).clicked() || submit {
                self.request();
            }
        });
    }
    pub(super) fn home(&mut self, ctx: &Context) {
        CentralPanel::default().frame(Frame::new().fill(PAPER)).show(ctx,|ui|{
            ScrollArea::vertical().auto_shrink([false,false]).show(ui,|ui|{
                let w=ui.available_width();
                let cw=(w-64.).clamp(500.,1160.);
                let margin=((w-cw)*0.5).max(12.);
                let h=ui.available_height();
                let top=(h*0.044).clamp(15.,45.);
                ui.add_space(top);
                ui.horizontal_top(|ui|{
                    ui.add_space((margin-7.).max(0.));
                    ui.vertical(|ui|{
                        ui.set_width(cw);
                        ui.horizontal(|ui|{
                            ui.label(RichText::new("What will you make?").color(INK).size(if h<700.{36.}else{46.}).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                                if ui.button("Draw artwork").clicked(){self.open_drawing(false);}
                                if ui.button("Browse designs").clicked(){self.shelf.open=true;}
                            });
                        });
                        tip(ui,"Choose a tool or describe a print using a design from your local library.");
                        ui.add_space(7.);
                        Frame::new().fill(WASH).corner_radius(15).inner_margin(15).show(ui,|ui|{
                            ui.set_width(cw-30.);
                            self.prompt_bar(ui,false);
                            ui.horizontal(|ui|{
                                ui.label(RichText::new("Try").strong().color(TEAL));
                                for prompt in ["Flat Sprout keychain","Pebble figure","Star magnet"]{
                                    if ui.link(prompt).clicked(){self.prompt=prompt.into();self.request();}
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                                    if ui.link("Use an image, STL or project  ↗").clicked(){self.pick("product");}
                                });
                            });
                        });
                        ui.add_space(11.);
                        let card_width=(cw-32.)/3.;
                        let art_height=((h-top-264.)*0.5-64.).clamp(99.,204.);
                        for row in CARDS.chunks(3){
                            ui.horizontal(|ui|{
                                ui.spacing_mut().item_spacing.x=16.;
                                for &(kind,title,sub,fill) in row{
                                    let (rect,r)=ui.allocate_exact_size(vec2(card_width,art_height+68.),Sense::click());
                                    let painter=ui.painter();
                                    let hovered=r.hovered();
                                    painter.rect_filled(rect,14,WHITE);
                                    let pic=Rect::from_min_size(rect.min,vec2(card_width,art_height));
                                    painter.rect_filled(pic,CornerRadius{nw:14,ne:14,sw:0,se:0},Color32::from_rgb(fill[0],fill[1],fill[2]));
                                    if let Some(tex)=self.shelf.cards.get(kind){
                                        let scale=(pic.width()/tex.size_vec2().x).min(pic.height()/tex.size_vec2().y);
                                        let image=Rect::from_center_size(pic.center(),tex.size_vec2()*scale);
                                        painter.image(tex.id(),image,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),WHITE);
                                    }else{
                                        let c=pic.center()-vec2(33.,0.);
                                        let points=[vec2(0.,-28.),vec2(25.,-14.),vec2(25.,14.),vec2(0.,28.),vec2(-25.,14.),vec2(-25.,-14.)].map(|d|c+d);
                                        let pen=Stroke::new(2_f32,TEAL);
                                        painter.add(Shape::closed_line(points.to_vec(),pen));
                                        for i in [1,3,5]{painter.line_segment([c,points[i]],pen);}
                                        painter.text(c+vec2(45.,0.),Align2::LEFT_CENTER,"STL",FontId::monospace(21.),TEAL);
                                    }
                                    painter.text(pic.left_bottom()+vec2(18.,22.),Align2::LEFT_CENTER,title,FontId::proportional(20.),INK);
                                    painter.text(pic.left_bottom()+vec2(18.,46.),Align2::LEFT_CENTER,sub,FontId::proportional(13.),MUTED);
                                    painter.text(pic.right_bottom()+vec2(-18.,22.),Align2::RIGHT_CENTER,"↗",FontId::proportional(18.),TEAL);
                                    painter.rect_stroke(rect,14,Stroke::new(if hovered{2_f32}else{1_f32},if hovered{TEAL}else{EDGE}),StrokeKind::Inside);
                                    if r.on_hover_cursor(CursorIcon::PointingHand).clicked(){
                                        if kind=="stl"{self.pick("open");}else{self.open(project::preset(kind));}
                                    }
                                }
                            });
                            ui.add_space(4.);
                        }
                    });
                });
            });
        });
    }
    fn recent(&mut self) {
        match crate::recovery::list() {
            Ok(items) => {
                self.drafts = items;
                self.recovery_open = true;
            }
            Err(e) => self.error(e),
        }
    }
    pub(super) fn windows(&mut self, ctx: &Context) {
        let mut open = self.shelf.open;
        if open {
            if self.shelf.previews.is_none() {
                self.shelf.previews = crate::catalog::library(&json!({"previews":true})).ok();
            }
            let mut selected = None;
            Window::new("My library")
                .id(Id::new("shelf"))
                .default_width(560.)
                .open(&mut open)
                .show(ctx, |ui| {
                    if let Some(title) = self.library["title"].as_str() {
                        tag(ui, title);
                    }
                    ui.add(
                        TextEdit::singleline(&mut self.shelf.filter)
                            .hint_text("Name, alias or number")
                            .desired_width(f32::INFINITY),
                    );
                    let query = project::clean(self.shelf.filter.trim());
                    let rows = self.library["items"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    let names = self.library["names"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    let mut entries = Vec::new();
                    for name in names.iter().filter_map(Value::as_str) {
                        let item = rows.iter().find(|r| r["name"] == name);
                        let num = item.and_then(|row| row["number"].as_u64());
                        let title = if let Some(n) = num {
                            format!("#{n:03}    {name}")
                        } else {
                            name.to_string()
                        };
                        let aliases = item.map(|r| r["aliases"].to_string()).unwrap_or_default();
                        if query.is_empty()
                            || project::clean(&format!("{title} {aliases}")).contains(&query)
                        {
                            entries.push((num.unwrap_or(u64::MAX), name, title));
                        }
                    }
                    entries.sort_by_key(|(num, ..)| *num);
                    tip(ui, format!("{} designs", entries.len()));
                    ScrollArea::vertical().max_height(440.).show_rows(
                        ui,
                        42.,
                        entries.len(),
                        |ui, range| {
                            for (_, name, title) in &entries[range] {
                                ui.horizontal(|ui| {
                                    ui.set_height(42.);
                                    self.shelf.thumb(ui, name);
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 38.],
                                            Button::new(title.as_str()),
                                        )
                                        .clicked()
                                    {
                                        selected = Some(name.to_string());
                                    }
                                });
                            }
                        },
                    );
                    if ui.button("Refresh library").clicked() {
                        self.refresh_library();
                        self.shelf.previews = None;
                        self.shelf.thumbs.clear();
                    }
                });
            if let Some(name) = selected {
                let current = if self.page == Page::Editor {
                    &self.doc
                } else {
                    &Value::Null
                };
                match project::from_name(&self.library, current, &name) {
                    Ok(doc) => {
                        self.open(doc);
                        open = false;
                    }
                    Err(e) => self.error(e),
                }
            }
            self.shelf.open = open;
        }
        let mut open = self.recovery_open;
        if open {
            let mut action = None;
            Window::new("Recover local edits")
                .open(&mut open)
                .default_width(500.)
                .show(ctx, |ui| {
                    if self.drafts.is_empty() {
                        tip(
                            ui,
                            "No recovery copies yet. Valid edits are backed up on this computer.",
                        );
                    }
                    ScrollArea::vertical().max_height(400.).show(ui, |ui| {
                        for (i, doc) in self.drafts.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.button("Resume").clicked() {
                                    action = Some((i, true));
                                }
                                ui.label(project::title(doc));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("Remove").clicked() {
                                        action = Some((i, false));
                                    }
                                });
                            });
                        }
                    });
                });
            if let Some((i, resume)) = action {
                if resume {
                    self.open(self.drafts[i].clone());
                    open = false;
                } else if let Err(e) = crate::recovery::remove(&self.drafts[i]) {
                    self.error(e);
                } else {
                    self.drafts.remove(i);
                }
            }
            self.recovery_open = open;
        }
        if self.diagnostics {
            if let Some(model) = self.display() {
                let mut open = true;
                Window::new("Model diagnostics").open(&mut open).default_width(530.).show(ctx,|ui|{
                    let report=&model.report;
                    ui.monospace(format!("{} triangles  /  {} vertices",model.mesh.faces.len(),model.mesh.vertices.len()));
                    tip(ui,format!("Build {:.1} ms  ·  Preview {:.1} ms",self.timing_ms,self.viewer.timing_ms));
                    ScrollArea::vertical().max_height(435.).show(ui,|ui|{
                        if let Some(fields)=report.as_object(){
                            for (k,v) in fields{
                                if matches!(k.as_str(),"precision"|"project"|"edges"|"path"|"faces"|"shapes"){continue;}
                                tag(ui,k);
                                ui.add(Label::new(RichText::new(serde_json::to_string_pretty(v).unwrap_or_default().chars().take(3000).collect::<String>()).monospace().size(12.)).wrap());
                            }
                        }
                    });
                    tip(ui,"Inspect the actual toolpaths, plate contact, material and supports in your slicer.");
                });
                self.diagnostics = open;
            }
        }
    }
}
