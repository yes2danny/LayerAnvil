use super::*;
use project::{shape, PALETTE, PRODUCTS};
use std::collections::BTreeSet;
impl Studio {
    fn product(&mut self, ui: &mut Ui) {
        let name = self.doc["name"].as_str().unwrap_or("Imported").to_owned();
        ui.horizontal(|ui| {
            if ui
                .add_sized(
                    [170., 32.],
                    Button::new(format!(
                        "{}  ...",
                        name.chars().take(19).collect::<String>()
                    )),
                )
                .clicked()
            {
                self.shelf.open = true;
            }
            if ui.button("Import").clicked() {
                self.pick("product");
            }
            if ui.button("Draw").clicked() {
                self.open_drawing(false);
            }
        });
        ui.horizontal(|ui| {
            if self.doc["settings"]["source"]["kind"] == "builder"
                && ui.link("Edit shapes  ↗").clicked()
            {
                let prior = self.doc.clone();
                self.open(prior["settings"]["source"].clone());
                self.returning = Some(prior);
            }
            if ui.link("+ Add to library").clicked() {
                self.show_store = !self.show_store;
                self.source_name = name;
            }
        });
        if self.doc["kind"] != "product" {
            return;
        }
        if self.show_store {
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.source_name)
                        .char_limit(40)
                        .desired_width(190.),
                );
                if ui.button("Add").clicked() {
                    match crate::catalog::remember(
                        &self.source_name,
                        &self.doc["settings"]["source"],
                    ) {
                        Ok(()) => {
                            self.refresh_library();
                            self.show_store = false;
                            self.doc["name"] = json!(self.source_name.trim());
                            self.notice("Source added to your local library.");
                        }
                        Err(e) => self.error(e),
                    }
                }
            });
            tip(
                ui,
                "Saves the source. Use Save project to preserve your edits.",
            );
        }
        tag(ui, "Product");
        let s = &mut self.doc["settings"];
        for row in PRODUCTS.chunks(2) {
            ui.horizontal(|ui| {
                for &(k, label) in row {
                    let active = s["product"] == k;
                    if ui
                        .add_sized(
                            [145., 29.],
                            Button::new(RichText::new(label).color(if active {
                                TEAL
                            } else {
                                INK
                            }))
                            .fill(if active { WASH } else { WHITE }),
                        )
                        .clicked()
                    {
                        s["product"] = json!(k);
                        self.viewer.reset = true;
                        self.detail = false;
                    }
                }
            });
        }
        let product = s["product"].as_str().unwrap_or("").to_owned();
        let kind = product.as_str();
        let face = matches!(kind, "keychain" | "badge" | "magnet" | "necklace");
        let art = s["source"]["kind"] == "art";
        let figure = kind == "figure";
        if face {
            toggle(ui, s, "inlay", "Flat color inlay", false);
        }
        if kind == "keychain" {
            toggle(ui, s, "balance", "Balance loop over center", false);
        }
        if figure && s["source"]["surface"].is_object() {
            toggle(ui, s, "useSurface", "Use paired 3D model", true);
        }
        let paired = figure && !s["source"]["surface"].is_null() && s["useSurface"] != false;
        let inlay = face && s["inlay"] == true;
        number(
            ui,
            s,
            "size",
            if figure {
                "Height · mm"
            } else {
                "Art size · mm"
            },
            28.,
            150.,
            1.,
        );
        if !matches!(kind, "figure" | "cutter") {
            number(ui, s, "thickness", "Backing · mm", 2., 7., 0.2);
        }
        if matches!(kind, "keychain" | "necklace") {
            number(ui, s, "hole", "Hole Ø · mm", 3., 8., 0.5);
        }
        if kind == "keychain" {
            number(ui, s, "mount", "Loop angle · °", -180., 180., 5.);
        }
        if kind == "magnet" {
            number(ui, s, "magnet", "Magnet Ø · mm", 4., 18., 0.5);
            number(ui, s, "depth", "Depth · mm", 1., 5., 0.2);
            tip(
                ui,
                "Pocket adds 0.35 mm diameter and 0.2 mm depth clearance. Check bridging.",
            );
        }
        if figure && art && !paired {
            number(ui, s, "puff", "Fullness · %", 10., 80., 1.);
            number(ui, s, "emboss", "Detail · mm", 0., 3., 0.2);
            picker(ui, s, "resin", "Preview tint");
        }
        if face || kind == "standee" {
            text_field(ui, s, "label", "Name on print", 14, true);
        }
        ui.collapsing("Source & detail", |ui| {
            if inlay && s["source"]["contours"].is_object() {
                toggle(ui, s, "useContours", "Use vector outlines", true);
            }
            let vector = inlay && !s["source"]["contours"].is_null() && s["useContours"] != false;
            if inlay && !vector {
                toggle(ui, s, "softEdges", "Smooth color outlines", false);
            }
            if inlay && kind != "magnet" {
                toggle(ui, s, "undercoat", "Light undercoat · 0.4 mm", false);
            }
            if inlay {
                toggle(ui, s, "fineWalls", "Fine walls for AMS export", false);
            }
            if art && !paired && !vector {
                choice(
                    ui,
                    s,
                    "background",
                    "Background",
                    &[
                        ("auto", "Auto"),
                        ("alpha", "Keep all"),
                        ("dark", "Dark"),
                        ("light", "Light"),
                    ],
                );
                number(ui, s, "tolerance", "Tolerance", 0., 190., 1.);
            }
            if !art || paired {
                number(ui, s, "angle", "Turn · °", -180., 180., 1.);
            }
            if !art && !figure {
                number(ui, s, "tilt", "Tilt · °", -90., 90., 1.);
                toggle(ui, s, "trimBase", "Hide named display base", true);
            }
            if !figure {
                if !vector {
                    number(ui, s, "colors", "Art colors", 1., 6., 1.);
                    number(ui, s, "smooth", "Smooth · mm", 0.15, 0.9, 0.05);
                }
                number(ui, s, "rim", "Rim · mm", 1., 6., 0.5);
                if face || kind == "standee" {
                    number(ui, s, "layer", "Band · mm", 0.4, 1.4, 0.2);
                }
            }
        });
        let old = &self.checkpoint["settings"];
        if ["colors", "inlay", "softEdges", "useContours"]
            .iter()
            .any(|k| s[*k] != old[*k])
        {
            s["border"] = json!("auto");
            s["paints"] = json!([]);
        }
        let vector = s["source"]["contours"].is_object() && s["useContours"] != false;
        if s["inlay"] != old["inlay"]
            || s["useContours"] != old["useContours"]
            || (!vector
                && [
                    "size",
                    "trimBase",
                    "tolerance",
                    "angle",
                    "tilt",
                    "colors",
                    "smooth",
                    "background",
                    "softEdges",
                ]
                .iter()
                .any(|k| s[*k] != old[*k]))
        {
            if s["regionPaints"].as_object().is_some_and(|o| !o.is_empty()) {
                s["regionPaints"] = json!({});
                self.message = Some((
                    "Outlines changed. Individual colors reset. Undo restores the old design."
                        .into(),
                    false,
                    Instant::now(),
                ));
            }
            self.detail = false;
        }
        if let Some(model) = self.model.clone() {
            if let Some(steps) = model.report["steps"].as_array().filter(|x| !x.is_empty()) {
                tag(
                    ui,
                    if inlay {
                        "Flat face · filaments"
                    } else {
                        "Filament bands · mm"
                    },
                );
                let mut palette = BTreeSet::new();
                let mut slots = 0;
                ui.horizontal_wrapped(|ui| {
                    for (i, step) in steps.iter().enumerate() {
                        let paint = step["color"].as_str().unwrap_or("#228d93");
                        if step["internal"] == true || (inlay && !palette.insert(paint)) {
                            continue;
                        }
                        slots += 1;
                        let mut color = rgb(paint);
                        if swatch(ui, &mut color).on_hover_text(paint).changed() {
                            let next = json!(hex(color));
                            for (j, layer) in steps.iter().enumerate() {
                                if (inlay && layer["color"] != paint) || (!inlay && j != i) {
                                    continue;
                                }
                                if j == 0 || layer["backing"] == true {
                                    s["border"] = next.clone();
                                }
                                let mut ink = |n: usize| {
                                    if n >= 64 {
                                        return;
                                    }
                                    if let Some(a) = s["paints"].as_array_mut() {
                                        if a.len() <= n {
                                            a.resize(n + 1, Value::Null);
                                        }
                                        a[n] = next.clone();
                                    }
                                };
                                if inlay {
                                    for k in layer["inks"]
                                        .as_array()
                                        .into_iter()
                                        .flatten()
                                        .filter_map(Value::as_u64)
                                    {
                                        ink(k as usize);
                                    }
                                    for id in layer["regionIds"]
                                        .as_array()
                                        .into_iter()
                                        .flatten()
                                        .filter_map(Value::as_str)
                                    {
                                        if s["regionPaints"].is_object() {
                                            s["regionPaints"][id] = next.clone();
                                        }
                                    }
                                } else if j > 0 {
                                    ink(j - 1);
                                }
                            }
                        }
                        ui.small(if inlay {
                            format!("#{slots}")
                        } else {
                            format!("{:.1}", step["from_mm"].as_f64().unwrap_or_default())
                        });
                    }
                });
                if ui.link("Reset colors").clicked() {
                    s["border"] = json!("auto");
                    s["paints"] = json!([]);
                    s["regionPaints"] = json!({});
                }
                if let Some(regions) = model.report["precision"]["regions"]
                    .as_array()
                    .filter(|r| !r.is_empty())
                {
                    let thin = regions.iter().filter(|r| r["narrow"] == true).count();
                    if thin > 0 {
                        ui.colored_label(
                            ERROR,
                            format!(
                                "{} narrower than a 0.4 mm nozzle.",
                                if thin == 1 {
                                    "1 detail".to_string()
                                } else {
                                    format!("{thin} details")
                                }
                            ),
                        );
                    }
                    if tab(
                        ui,
                        self.detail,
                        if self.detail {
                            "Return to 3D"
                        } else {
                            "Precision color"
                        },
                    )
                    .clicked()
                    {
                        self.detail = !self.detail;
                        self.viewer.fit(self.detail);
                        self.viewer.camera.overhang = false;
                        self.viewer.camera.mono = false;
                        if self.detail {
                            self.custom_color = rgb(regions[self.region.min(regions.len() - 1)]
                                ["color"]
                                .as_str()
                                .unwrap_or_default());
                            self.custom_hex = hex(self.custom_color);
                        }
                    }
                    if self.detail {
                        self.region = self.region.min(regions.len() - 1);
                        let ids: Vec<_> = regions
                            .iter()
                            .enumerate()
                            .filter_map(|(i, r)| if r["flagged"] == true { Some(i) } else { None })
                            .collect();
                        if !ids.is_empty()
                            && ui
                                .checkbox(
                                    &mut self.flagged,
                                    format!("Only small or thin ({})", ids.len()),
                                )
                                .changed()
                            && self.flagged
                        {
                            self.region = ids[0];
                        }
                        ui.horizontal(|ui| {
                            for (sign, caption) in [(-1, "Prev"), (1, "Next")] {
                                if ui.button(caption).clicked() {
                                    let which: Vec<_> = if self.flagged && !ids.is_empty() {
                                        ids.clone()
                                    } else {
                                        (0..regions.len()).collect()
                                    };
                                    let i =
                                        which.iter().position(|v| *v == self.region).unwrap_or(0);
                                    self.region = which
                                        [(i as i32 + sign).rem_euclid(which.len() as i32) as usize];
                                }
                            }
                            ui.label(format!("{} / {}", self.region + 1, regions.len()));
                            if ui.button("Focus").clicked() {
                                self.focus_detail = true;
                            }
                            if ui.button("Fit").clicked() {
                                self.viewer.fit(true);
                            }
                        });
                        let item = &regions[self.region];
                        tip(
                            ui,
                            format!(
                                "{:.2} mm²   ·   {}",
                                item["area"].as_f64().unwrap_or(0.),
                                item["color"].as_str().unwrap_or_default()
                            ),
                        );
                        ui.horizontal(|ui| {
                            if swatch(ui, &mut self.custom_color).changed() {
                                self.custom_hex = hex(self.custom_color);
                            }
                            let field = ui.add(
                                TextEdit::singleline(&mut self.custom_hex)
                                    .desired_width(69.)
                                    .char_limit(7),
                            );
                            let clean = self.custom_hex.trim().trim_start_matches('#');
                            let valid =
                                clean.len() == 6 && clean.bytes().all(|c| c.is_ascii_hexdigit());
                            if field.changed() && valid {
                                self.custom_color = rgb(&format!("#{clean}"));
                            }
                            if let Some(id) = item["id"].as_str() {
                                if ui.add_enabled(valid, Button::new("Use color")).clicked() {
                                    if !s["regionPaints"].is_object() {
                                        s["regionPaints"] = json!({});
                                    }
                                    s["regionPaints"][id] = json!(hex(self.custom_color));
                                }
                                if ui.button("Restore").clicked() {
                                    if let Some(colors) = s["regionPaints"].as_object_mut() {
                                        colors.remove(id);
                                    }
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for ink in &palette {
                                let [r, g, b] = rgb(ink);
                                if ui
                                    .add_sized(
                                        [27., 25.],
                                        Button::new("")
                                            .fill(Color32::from_rgb(r, g, b))
                                            .stroke(Stroke::new(1_f32, MUTED)),
                                    )
                                    .on_hover_text(format!("Use {ink}"))
                                    .clicked()
                                {
                                    self.custom_color = [r, g, b];
                                    self.custom_hex = hex(self.custom_color);
                                }
                            }
                        });
                        tip(ui,"Pick an enclosed shape on the face. Use up to five filaments including the backing.");
                    }
                }
                if slots > 5 {
                    tip(
                        ui,
                        "Reduce to five colors including the backing for AMS export.",
                    );
                } else if (slots == 5 && self.library["amsFive"] == true)
                    || (slots <= 4 && self.library["ams"] == true)
                {
                    if ui
                        .add_enabled(
                            self.valid() && self.exporter.is_none(),
                            primary("AMS project"),
                        )
                        .clicked()
                    {
                        self.export("ams");
                    }
                } else {
                    tip(
                        ui,
                        "A compatible local printer profile is required for AMS export.",
                    );
                }
            }
        }
        if kind == "stamp" {
            tip(
                ui,
                "The face is mirrored so the impression reads correctly.",
            );
        }
        if matches!(kind, "figure" | "standee") {
            tip(
                ui,
                "Preview colors only. Check bed contact, balance and supports.",
            );
        }
    }

    fn precision_canvas(&mut self, ui: &mut Ui, model: &Model) {
        let Some(regions) = model.report["precision"]["regions"].as_array() else {
            return;
        };
        let mut lo = pos2(f32::INFINITY, f32::INFINITY);
        let mut hi = pos2(f32::NEG_INFINITY, f32::NEG_INFINITY);
        let point = |v: &Value| {
            pos2(
                v[0].as_f64().unwrap_or(0.) as f32,
                v[1].as_f64().unwrap_or(0.) as f32,
            )
        };
        for ring in model.report["precision"]["base"]
            .as_array()
            .into_iter()
            .flatten()
        {
            for p in ring.as_array().into_iter().flatten() {
                let v = point(p);
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        let rect = ui.available_rect_before_wrap();
        self.viewer.camera.az = 0.;
        self.viewer.camera.tilt = std::f32::consts::FRAC_PI_2;
        if self.focus_detail {
            self.focus_detail = false;
            if let Some(item) = regions.get(self.region) {
                let mut bounds = Rect::NOTHING;
                for ring in item["rings"].as_array().into_iter().flatten() {
                    for p in ring.as_array().into_iter().flatten() {
                        bounds.extend_with(point(p));
                    }
                }
                if bounds.is_positive() && lo.x.is_finite() {
                    let middle = lo + (hi - lo) * 0.5;
                    let [width, height, _] = self.viewer.dimensions;
                    let span = width.max(height) as f32;
                    let zoom = (span * 0.36 / bounds.width().max(bounds.height()).max(0.01))
                        .clamp(1., 12.);
                    let scale =
                        (rect.width() * 0.8).min(rect.height() * 0.82) * zoom / span.max(0.01);
                    let d = bounds.center() - middle;
                    self.viewer.camera.zoom = zoom;
                    self.viewer.camera.pan = vec2(-d.x, d.y) * scale;
                }
            }
        }
        self.viewer.locked_top = true;
        self.viewer.show(ui, model, self.stamp, -1, None);
        self.viewer.locked_top = false;
        if !lo.x.is_finite() {
            return;
        }
        let cam = self.viewer.camera;
        let [w, h, _] = self.viewer.dimensions;
        let scale =
            (rect.width() * 0.8).min(rect.height() * 0.82) * cam.zoom / w.max(h).max(0.01) as f32;
        let center = rect.center() + cam.pan;
        let middle = lo + (hi - lo) * 0.5;
        let project = |v: &Value| {
            let d = point(v) - middle;
            center + vec2(d.x, -d.y) * scale
        };
        let pointer = ui.input(|i| {
            i.pointer
                .interact_pos()
                .filter(|p| rect.contains(*p) && i.pointer.primary_clicked())
        });
        let painter = ui.painter_at(rect);
        for (index, region) in regions.iter().enumerate() {
            if index != self.region && pointer.is_none() {
                continue;
            }
            let mut inside = false;
            for ring in region["rings"].as_array().into_iter().flatten() {
                let vertices: Vec<_> = ring.as_array().into_iter().flatten().map(project).collect();
                if vertices.len() < 3 {
                    continue;
                }
                if let Some(p) = pointer {
                    let mut a = vertices[vertices.len() - 1];
                    for &b in &vertices {
                        if (a.y > p.y) != (b.y > p.y)
                            && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
                        {
                            inside = !inside;
                        }
                        a = b;
                    }
                }
                if self.region == index {
                    painter.add(Shape::closed_line(
                        vertices.clone(),
                        Stroke::new(3.5_f32, INK),
                    ));
                    painter.add(Shape::closed_line(vertices, Stroke::new(1.8_f32, ACCENT)));
                }
            }
            if inside {
                self.region = index;
                self.custom_color = rgb(region["color"].as_str().unwrap_or_default());
                self.custom_hex = hex(self.custom_color);
            }
        }
    }
}

impl Studio {
    pub(super) fn editor(&mut self, ctx: &Context) {
        let kind = project::kind(&self.doc).to_owned();
        SidePanel::right("properties").exact_width(358.).resizable(false)
            .frame(Frame::new().fill(WHITE).stroke(Stroke::new(1_f32,EDGE)).inner_margin(Margin::symmetric(17,14))).show(ctx,|ui|{
            ScrollArea::vertical().id_salt((&kind,self.cut.is_some())).auto_shrink([false,false]).show(ui,|ui|{
                ui.set_width(ui.available_width().min(323.));
                if self.cut.is_some(){self.cut_controls(ui);return;}
                ui.horizontal(|ui|{
                    if ui.link("All tools").clicked(){self.page=Page::Home;}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|if ui.link("Open project").clicked(){self.pick("open");});
                });
                ui.heading(match kind.as_str(){"product"=>"Make a print","keychain"=>"Name keychain","builder"=>"Shape editor","orbit"=>"Orbit puzzles","creature"=>"Creature studio","relief"=>"Image relief",_=>"Design"});
                ui.add_space(4.);
                if kind!=project::kind(&self.doc){return;}
                match kind.as_str(){
                    "keychain"=>{
                        let s=&mut self.doc["settings"];
                        text_field(ui,s,"text","Name or message",14,true);
                        choice(ui,s,"style","Outline",&[("label","Framed"),("capsule","Capsule"),("outline","Follow letters")]);
                        choice(ui,s,"detail","Lettering",&[("raised","Raised"),("recessed","Recessed")]);
                        number(ui,s,"letter","Letter height · mm",7.,14.,0.5);
                        number(ui,s,"hole","Ring hole · mm",3.,7.,0.5);
                        number(ui,s,"thickness","Base · mm",2.,6.,0.2);
                        picker(ui,s,"color","Preview color");
                        tip(ui,"Print flat with lettering up. For raised letters, change filament just above the base.");
                    }
                    "creature"=>{
                        let s=&mut self.doc["settings"];
                        choice(ui,s,"ears","Ears",&[("leaf","Long"),("round","Round"),("point","Pointed"),("flop","Floppy")]);
                        choice(ui,s,"accessory","Crown",&[("sprout","Sprout"),("horn","Horn"),("tuft","Tuft"),("none","None")]);
                        choice(ui,s,"face","Expression",&[("bright","Bright"),("resting","Resting"),("curious","Curious")]);
                        number(ui,s,"height","Height · mm",35.,135.,1.);
                        picker(ui,s,"color","Coat color");
                        toggle(ui,s,"treeSupports","Adaptive tree supports · 3MF",true);
                        tip(ui,"Print upright. Check the nose, ears, cheeks and paws in the sliced preview.");
                        if ui.add_enabled(self.valid(),primary("Edit individual shapes")).clicked(){
                            if let Some(items)=self.current().and_then(|m|m.shapes.clone()){
                                let mut next=project::builder(items);
                                next["settings"]["adaptiveSupports"]=json!(self.doc["settings"]["treeSupports"]!=false);
                                next["settings"]["classicWalls"]=json!(self.doc["settings"]["accessory"]=="horn");
                                self.open(next);
                            }
                        }
                    }
                    "relief"=>{
                        ui.horizontal(|ui|{
                            if ui.add(primary("Choose image…")).clicked(){self.pick("relief");}
                            if ui.button("Draw relief").clicked(){self.open_drawing(true);}
                        });
                        let s=&mut self.doc["settings"];
                        tip(ui,format!("{} × {} samples   /   PNG, JPEG or WebP",s["cols"],s["rows"]));
                        choice(ui,s,"tone","Surface",&[("smooth","Continuous"),("steps","Five heights"),("stamp","Two-tone stamp")]);
                        if s["tone"]=="stamp"{number(ui,s,"threshold","Ink threshold · %",1.,99.,1.);}
                        number(ui,s,"span","Long side · mm",30.,160.,1.);
                        number(ui,s,"height","Relief · mm",0.6,8.,0.2);
                        number(ui,s,"thickness","Base · mm",1.6,6.,0.2);
                        picker(ui,s,"color","Preview color");
                        toggle(ui,s,"invert","Raise light areas",false);
                        tip(ui,"The back is flat. Your project stores a grayscale copy of the artwork.");
                    }
                    "builder"=>self.builder(ui),
                    "product"=>self.product(ui),
                    "orbit"=>{let valid=self.valid();self.orbit.show(ui,&mut self.doc,valid);}
                    _=>{tip(ui,"Open a saved project or choose a tool.");}
                }
                if self.doc["kind"]=="creature" || self.doc["kind"]=="builder"{
                    if let Some(note)=self.current().and_then(|m|m.report["supports"]["description"].as_str()){tip(ui,note);}
                    if ui.add_enabled(self.valid(),Button::new(if self.returning.is_some(){"Return to generator"}else{"Make products from this model"})).clicked(){
                        let next=project::source(&self.doc).and_then(|v|{
                            if let Some(mut project)=self.returning.take(){
                                if project["settings"]["source"]!=v{project["settings"]["regionPaints"]=json!({});}
                                project["settings"]["source"]=v;Ok(project)
                            }else{project::product(&self.library,&Value::Null,"Custom model",v)}
                        });
                        match next{Ok(v)=>self.open(v),Err(e)=>self.error(e)}
                    }
                }
                if kind!="orbit"{
                    ui.add_space(5.);ui.separator();
                    tag(ui,"Print files");
                    ui.add_enabled_ui(self.valid()&&self.exporter.is_none(),|ui|{
                        ui.horizontal(|ui|{
                            if ui.add_sized([145.,33.],Button::new("STL")).clicked(){self.export("stl");}
                            if ui.add_sized([145.,33.],Button::new("3MF")).clicked(){self.export("plate");}
                        });
                        if self.doc["kind"]=="product" && ui.button("All 8 products · ZIP").clicked(){self.export("collection");}
                        if ui.button("Split or flatten base…").clicked(){self.start_cut();}
                    });
                }
                ui.add_space(18.);
            });
        });
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                if self.doc["kind"] == "product" && self.cut.is_none() {
                    Frame::new()
                        .fill(BG)
                        .inner_margin(Margin::symmetric(18, 10))
                        .show(ui, |ui| self.prompt_bar(ui, true));
                }
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.add_space(8.);
                    self.status(ui);
                    ui.allocate_ui_with_layout(
                        vec2(
                            (ui.available_width() - 8.).min(
                                if kind == "orbit" || self.cut.is_some() {
                                    295.
                                } else {
                                    405.
                                },
                            ),
                            32.,
                        ),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            if tab(ui, false, "Fit").clicked() {
                                self.viewer.fit(false);
                                self.detail = false;
                            }
                            if tab(ui, false, "Top").clicked() {
                                self.viewer.fit(true);
                            }
                            if tab(ui, false, "−").clicked() {
                                self.viewer.magnify(0.82);
                            }
                            if tab(ui, false, "+").clicked() {
                                self.viewer.magnify(1.22);
                            }
                            let cam = &mut self.viewer.camera;
                            if tab(ui, cam.mono, "One color").clicked() {
                                cam.mono = !cam.mono;
                                cam.overhang = false;
                            }
                            if tab(ui, cam.wire, "Mesh").clicked() {
                                cam.wire = !cam.wire;
                            }
                            if self.cut.is_none()
                                && kind != "orbit"
                                && tab(ui, cam.overhang, "Overhangs")
                                    .on_hover_text(
                                        "Highlight every downward triangle above the bed",
                                    )
                                    .clicked()
                            {
                                cam.overhang = !cam.overhang;
                                cam.mono = false;
                            }
                        },
                    );
                    if self.viewer.camera.overhang {
                        ui.colored_label(ERROR, "Orange marks all downward faces above the bed.");
                    }
                    let model = if self.cut.is_some() {
                        self.cut_model.clone()
                    } else {
                        self.model.clone()
                    };
                    if let Some(model) = model {
                        let selected = if self.cut.is_none() && self.doc["kind"] == "builder" {
                            self.selected as i32
                        } else {
                            -1
                        };
                        let pose = if kind == "orbit" {
                            self.orbit.pose()
                        } else {
                            None
                        };
                        if self.detail
                            && self.doc["kind"] == "product"
                            && self.cut.is_none()
                            && model.report["precision"]["regions"].is_array()
                        {
                            self.precision_canvas(ui, &model);
                        } else if let Some(index) =
                            self.viewer.show(ui, &model, self.stamp, selected, pose)
                        {
                            if self.valid() && selected >= 0 {
                                self.selected = index as usize;
                                self.linked =
                                    self.doc["settings"]["items"][self.selected]["shape"] == "stl";
                            }
                        }
                    } else {
                        let rect = ui.available_rect_before_wrap();
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            if self.build_error.is_empty() {
                                "Building preview…"
                            } else {
                                "Adjust the design to preview it here"
                            },
                            FontId::proportional(19.),
                            MUTED,
                        );
                    }
                });
            });
    }
    fn status(&mut self, ui: &mut Ui) {
        let busy = self.worker.is_some() || self.pending.is_some();
        if !busy
            && !self.valid()
            && self.cut.is_none()
            && self.last_good.is_some()
            && ui.button("Restore last checked design").clicked()
        {
            self.restore_good();
            return;
        }
        if let Some(issue) = self
            .current()
            .and_then(|m| m.report["issue"].as_str())
            .filter(|s| !s.is_empty())
        {
            ui.colored_label(ERROR, issue);
        }
        if !self.build_error.is_empty() {
            ui.colored_label(ERROR, &self.build_error);
        }
        ui.allocate_ui_with_layout(
            vec2((ui.available_width() - 10.).min(367.), 30.),
            Layout::left_to_right(Align::Center),
            |ui| {
                if busy {
                    ui.spinner();
                    ui.label("Updating preview…");
                    return;
                }
                if !self.build_error.is_empty() {
                    if ui.button("Try again").clicked() {
                        self.schedule(false);
                    }
                    if self.display().is_some() {
                        tip(ui, "Previous preview shown");
                    }
                    return;
                }
                if let Some(model) = self.current() {
                    let [x, y, z] = self.viewer.dimensions;
                    let closed = model.report["watertight"] == true && self.valid();
                    ui.add(
                        Label::new(RichText::new(project::title(&self.doc)).strong()).truncate(),
                    );
                    ui.label(
                        RichText::new(format!("{x:.1} × {y:.1} × {z:.1} mm"))
                            .monospace()
                            .size(12.)
                            .color(MUTED),
                    );
                    if ui
                        .link(if closed {
                            "Closed solid"
                        } else {
                            "Model checks"
                        })
                        .clicked()
                    {
                        self.diagnostics = true;
                    }
                }
            },
        );
    }
    pub(super) fn insert(&mut self, item: Value) -> Result<()> {
        let size = serde_json::to_vec(&self.doc)?.len() + serde_json::to_vec(&item)?.len();
        ensure!(size < 12_000_000, "Keep the project under 12 MB.");
        let items = self.doc["settings"]["items"]
            .as_array_mut()
            .context("Missing shape list.")?;
        ensure!(items.len() < 64, "Use up to 64 shapes.");
        self.selected = items.len();
        self.linked = item["shape"] == "stl";
        items.push(item);
        self.viewer.reset = true;
        Ok(())
    }
}

impl Studio {
    fn builder(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("New blank").clicked() {
                self.doc["settings"]["items"] = json!([]);
                self.selected = 0;
            }
            if ui.button("Import STL…").clicked() {
                self.pick("stl");
            }
        });
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("primitive")
                .selected_text(&self.primitive)
                .width(155.)
                .show_ui(ui, |ui| {
                    for k in [
                        "box", "sphere", "cylinder", "cone", "ring", "star", "wedge", "text",
                    ] {
                        ui.selectable_value(&mut self.primitive, k.to_owned(), k);
                    }
                });
            if ui.add(primary("+ Add shape")).clicked() {
                let k = self.primitive.as_str();
                let len = self.doc["settings"]["items"].as_array().map_or(0, Vec::len);
                let mut item = shape(
                    k,
                    k,
                    [22., 22., 20.],
                    [0., 0., 10.],
                    false,
                    PALETTE[len % 5],
                );
                if k == "text" {
                    item["data"] = json!("NOVA");
                    item["pos"] = json!([0, 0, 1]);
                    item["size"] = json!([34, 10, 2]);
                }
                if let Err(e) = self.insert(item) {
                    self.error(e);
                }
            }
        });
        let Some(items) = self.doc["settings"]["items"].as_array_mut() else {
            return;
        };
        if items.is_empty() {
            return;
        }
        self.selected = self.selected.min(items.len() - 1);
        let label = |i: usize, item: &Value| {
            format!(
                "{:02}    {}   {}",
                i + 1,
                if item["cut"] == true { "−" } else { "+" },
                item["name"].as_str().unwrap_or("Shape")
            )
        };
        ComboBox::from_id_salt("selected")
            .selected_text(label(self.selected, &items[self.selected]))
            .width(ui.available_width() - 2.)
            .show_ui(ui, |ui| {
                for (i, v) in items.iter().enumerate() {
                    if ui
                        .selectable_value(&mut self.selected, i, label(i, v))
                        .changed()
                    {
                        self.linked = v["shape"] == "stl";
                    }
                }
            });
        let mut copy = None;
        ui.horizontal(|ui| {
            let i = self.selected;
            if ui.add_enabled(i > 0, Button::new("Up")).clicked() {
                items.swap(i, i - 1);
                self.selected -= 1;
            }
            if ui
                .add_enabled(i + 1 < items.len(), Button::new("Down"))
                .clicked()
            {
                items.swap(i, i + 1);
                self.selected += 1;
            }
            if ui.button("Copy").clicked() {
                copy = Some(items[i].clone());
            }
            if ui.button(RichText::new("Delete").color(ERROR)).clicked() {
                items.remove(i);
                self.selected = i.saturating_sub(1);
            }
        });
        if let Some(item) = copy {
            if let Err(e) = self.insert(item) {
                self.error(e);
            }
            return;
        }
        let Some(item) = items.get_mut(self.selected) else {
            return;
        };
        if !item.is_object() {
            return;
        }
        ui.horizontal(|ui| {
            if tab(ui, item["cut"] != true, "Solid").clicked() {
                item["cut"] = json!(false);
            }
            if tab(ui, item["cut"] == true, "Cut").clicked() {
                item["cut"] = json!(true);
            }
            ui.checkbox(&mut self.linked, "Link axes");
        });
        if item["shape"] == "text" {
            text_field(ui, item, "data", "Lettering", 14, true);
        }
        for (key, label, min, max, step) in [
            ("size", "Size · mm", 0.2, 220., 0.1),
            ("pos", "Center · mm", -220., 220., 0.1),
            ("rotation", "Rotation · degrees", -360., 360., 1.),
        ] {
            tag(ui, label);
            let Some(v) = item[key].as_array_mut().filter(|a| a.len() == 3) else {
                continue;
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                for (axis, l) in ["X", "Y", "Z"].iter().enumerate() {
                    let prior = v[axis].as_f64().unwrap_or(0.);
                    let mut next = prior;
                    ui.label(*l);
                    if ui
                        .add_sized(
                            [73., 28.],
                            DragValue::new(&mut next)
                                .range(min..=max)
                                .speed(step)
                                .max_decimals(2),
                        )
                        .changed()
                    {
                        if key == "size" && self.linked && prior > 0. {
                            let mut ratio = next / prior;
                            for d in v.iter().filter_map(Value::as_f64).filter(|d| *d > 0.) {
                                ratio = ratio.min(max / d).max(min / d);
                            }
                            for d in v.iter_mut() {
                                *d = json!(d.as_f64().unwrap_or(1.) * ratio);
                            }
                        } else {
                            v[axis] = json!(next);
                        }
                    }
                }
            });
        }
        text_field(ui, item, "name", "Shape name", 48, false);
        picker(ui, item, "color", "Preview color");
        let s = &mut self.doc["settings"];
        toggle(
            ui,
            s,
            "adaptiveSupports",
            "Adaptive tree supports · 3MF",
            false,
        );
        toggle(ui, s, "classicWalls", "Classic walls for fine tips", false);
        tip(ui,"Click a shape to select it. Cuts affect earlier solids. Overlap solid parts to join them.");
    }
    fn start_cut(&mut self) {
        let [x, y, z] = self.viewer.dimensions;
        let axis = if z >= x.max(y) {
            2
        } else if x >= y {
            0
        } else {
            1
        };
        self.cut = Some(Cut {
            mode: "split",
            axis,
            distance: self.viewer.dimensions[axis] * 0.5,
            view: "cut",
        });
        self.viewer.reset = true;
        self.viewer.camera.overhang = false;
        self.detail = false;
        self.schedule(false);
    }
    pub(super) fn leave_cut(&mut self) {
        if self.cut.take().is_some() {
            self.rev += 1;
            self.pending = None;
            self.build_error.clear();
            self.cut_model = None;
            if let Some(model) = self.model.as_deref() {
                self.viewer.reset = true;
                self.viewer.refresh(model);
                self.stamp += 1;
            }
        }
    }
    fn cut_controls(&mut self, ui: &mut Ui) {
        if ui.link("Back to design").clicked() {
            self.leave_cut();
            return;
        }
        let Some(base) = &self.model else { return };
        let size = base.mesh.size();
        let Some(mut c) = self.cut.clone() else {
            return;
        };
        ui.heading("Split & flatten");
        ui.horizontal(|ui| {
            if tab(ui, c.mode == "split", "Split in two").clicked() {
                c.mode = "split";
            }
            if tab(ui, c.mode == "base", "Flat base").clicked() {
                c.mode = "base";
            }
        });
        tip(
            ui,
            if c.mode == "base" {
                "Trim off the low side. The new flat face becomes the base."
            } else {
                "The gap in the preview shows the seam between both parts."
            },
        );
        tag(ui, "Cut across");
        ui.horizontal(|ui| {
            for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                if tab(ui, c.axis == i, axis).clicked() {
                    c.axis = i;
                    c.distance = size[i] * 0.5;
                }
            }
        });
        let min = if c.mode == "split" { 0.4 } else { 0.05 };
        let max = (size[c.axis] - 0.4).max(min);
        c.distance = c.distance.clamp(min, max);
        ui.label(format!("From {} · mm", ["left", "front", "bottom"][c.axis]));
        ui.add(
            Slider::new(&mut c.distance, min..=max)
                .step_by(0.01)
                .fixed_decimals(2),
        );
        if ui.button("Center").clicked() {
            c.distance = (size[c.axis] / 2.).clamp(min, max);
        }
        ui.horizontal(|ui| {
            if tab(ui, c.view == "cut", "Cut view").clicked() {
                c.view = "cut";
            }
            if tab(ui, c.view == "bed", "Bed view").clicked() {
                c.view = "bed";
            }
        });
        if Some(&c) != self.cut.as_ref() {
            self.viewer.reset = self
                .cut
                .as_ref()
                .is_some_and(|old| old.view != c.view || old.axis != c.axis);
            self.cut = Some(c);
            self.schedule(true);
        }
        if let Some(m) = self.current() {
            for (i, part) in m.report["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                tag(ui, &format!("Part {}", i + 1));
                if let Some(d) = part["dimensions"].as_array() {
                    ui.label(format!(
                        "{} mm",
                        d.iter()
                            .map(Value::to_string)
                            .collect::<Vec<_>>()
                            .join(" × ")
                    ));
                }
                if let Some(area) = part["contact_mm2"].as_f64() {
                    tip(ui, format!("{area:.1} mm² on the bed"));
                }
                if let Some(issue) = part["issue"].as_str() {
                    ui.colored_label(ERROR, issue);
                }
            }
        }
        if ui
            .add_enabled(
                self.valid() && self.exporter.is_none(),
                primary("Export STLs · ZIP"),
            )
            .clicked()
        {
            self.export("bundle");
        }
        tip(ui,"Each STL rests cut face down. Import separately. The original project stays unchanged.");
    }
}
