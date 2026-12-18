use super::*;
use files::Task;
use serde_json::Value;
#[derive(Default)]
pub struct Tab {
    pub id: String,
    pub name: String,
    path: String,
    encoding: String,
    eol: String,
    pub text: String,
    pub dirty: bool,
    readonly: bool,
    pub binary: bool,
    pub pos: [usize; 2],
}
fn field(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").into()
}
impl App {
    pub fn open(&mut self, paths: Vec<PathBuf>) {
        let mut events = vec![];
        self.files.run(Task::Open(paths), |v| events.push(v));
        self.events(events)
    }
    pub fn reload(&mut self) {
        let t = &self.tabs[self.tab];
        if t.dirty || t.path.is_empty() {
            self.say("Guarda el archivo antes de volver a cargarlo.");
            return;
        }
        let mut events = vec![];
        self.files
            .run(Task::Reload(t.id.clone()), |v| events.push(v));
        self.events(events)
    }
    pub(crate) fn events(&mut self, events: Vec<Value>) {
        for v in events {
            let id = field(&v, "id");
            match v["event"].as_str() {
                Some("error") => {
                    self.say(field(&v, "message"));
                    continue;
                }
                Some("focus") => {
                    if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                        self.tab = i
                    }
                }
                _ => {
                    if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                        self.tabs.remove(i);
                        self.preview = None;
                    }
                    self.tab = self.tabs.len();
                    self.tabs.push(Tab {
                        id,
                        name: field(&v, "name"),
                        text: field(&v, "text"),
                        path: field(&v, "path"),
                        encoding: field(&v, "encoding"),
                        eol: field(&v, "eol"),
                        readonly: v["readonly"] == true,
                        binary: v["text"].is_null(),
                        ..Default::default()
                    })
                }
            }
            self.desk = true;
            self.find_mode = 0;
            self.refocus = true
        }
    }
    pub fn blank(&mut self, name: String, text: String) {
        self.tab = self.tabs.len();
        self.tabs.push(Tab {
            id: id(),
            name,
            dirty: !text.is_empty(),
            text,
            encoding: "UTF-8".into(),
            eol: "CRLF".into(),
            ..Default::default()
        });
        self.desk = true;
        self.refocus = true;
    }
    pub fn write_tab(&mut self, choose: bool) -> bool {
        let t = &mut self.tabs[self.tab];
        if t.binary {
            return false;
        }
        let dest = if choose || t.path.is_empty() || t.readonly {
            let Some(p) = rfd::FileDialog::new().set_file_name(&t.name).save_file() else {
                return false;
            };
            Some(p)
        } else {
            None
        };
        let mut v = Value::Null;
        self.files.run(
            Task::Save {
                token: t.id.clone(),
                text: t.text.clone(),
                target: dest,
                utf8: choose && t.encoding == "Windows-1252",
            },
            |e| v = e,
        );
        if v["event"] == "written" {
            t.dirty = false;
            t.name = field(&v, "name");
            t.path = field(&v, "path");
            t.encoding = field(&v, "encoding");
            t.eol = field(&v, "eol");
            t.readonly = false;
            self.say("Guardado");
            true
        } else {
            self.say(field(&v, "message"));
            false
        }
    }
    pub fn remove_tab(&mut self, ctx: &Context) {
        let t = self.tabs.remove(self.tab);
        self.files.run(Task::Close(t.id), |_| {});
        self.tab = self.tab.min(self.tabs.len().saturating_sub(1));
        self.desk = !self.tabs.is_empty();
        self.find_mode = 0;
        if self.closing {
            if let Some(i) = self.tabs.iter().position(|t| t.dirty) {
                self.tab = i;
                self.dialog = "discard".into()
            } else if self.save() {
                self.exit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        }
    }
    pub fn show_image(&mut self, ui: &mut Ui, key: &str, b: &[u8]) {
        let ext = if b.get(4..8) == Some(b"ftyp") {
            if b.get(8..11) == Some(b"M4A") {
                ".m4a"
            } else {
                ".mp4"
            }
        } else if b.starts_with(&[26, 69, 223, 163]) {
            ".webm"
        } else if b.get(8..12) == Some(b"AVI ") {
            ".avi"
        } else if b.starts_with(b"fLaC") {
            ".flac"
        } else if b.starts_with(b"OggS") {
            ".ogg"
        } else if b.get(8..12) == Some(b"WAVE") {
            ".wav"
        } else if b.starts_with(b"ID3") || b.starts_with(&[255, 251]) {
            ".mp3"
        } else {
            ""
        };
        if !ext.is_empty() {
            ui.add_space(16.);
            if let Some(player) = &mut self.player {
                if !player.controls(ui) {
                    self.player = None
                }
            } else if ui.button("Reproducir").clicked() {
                match windows_io::Player::start(self.hwnd, key, b, ext) {
                    Ok(p) => self.player = Some(p),
                    Err(e) => self.say(e),
                }
            }
            return;
        }
        let pdf = b.starts_with(b"%PDF-");
        let mut page = 0;
        if let Some((id, i, _, count)) = &self.preview
            && id == key
        {
            page = *i;
            if pdf {
                ui.horizontal(|ui| {
                    if ui.button("Anterior").clicked() {
                        page = page.saturating_sub(1)
                    }
                    ui.label(format!("{} / {}", i + 1, count));
                    if ui.button("Siguiente").clicked() && page + 1 < *count {
                        page += 1
                    }
                });
            }
        }
        if self
            .preview
            .as_ref()
            .is_none_or(|(id, i, _, _)| id != key || *i != page)
        {
            let rendered = if pdf { pdf::render(b, page) } else { None };
            let (bytes, count) = rendered
                .as_ref()
                .map_or((b, 1), |(v, c)| (v.as_slice(), *c));
            let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .unwrap();
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(96 * 1024 * 1024);
            limits.max_image_width = Some(12000);
            limits.max_image_height = Some(12000);
            reader.limits(limits);
            let Ok(img) = reader.decode() else {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.);
                    self.icons.paint(
                        ui.painter(),
                        "doc",
                        ui.cursor().min + vec2(ui.available_width() / 2., 25.),
                        45.,
                        GOLD,
                    );
                    ui.add_space(60.);
                    if self.desk {
                        ui.heading(&self.tabs[self.tab].name);
                    }
                    ui.label(format!(
                        "{} KB · Vista previa no disponible para este formato.",
                        b.len() / 1024
                    ));
                });
                return;
            };
            let img = img.thumbnail(2200, 3200).to_rgba8();
            let image = ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                &img,
            );
            self.preview = Some((
                key.into(),
                page,
                ui.ctx().load_texture(key, image, TextureOptions::LINEAR),
                count,
            ));
        }
        let tex = &self.preview.as_ref().unwrap().2;
        ScrollArea::both().show(ui, |ui| {
            ui.image((
                tex.id(),
                tex.size_vec2() * (ui.available_width() / tex.size_vec2().x).min(1.) * self.zoom,
            ));
        });
    }
    pub fn file_ui(&mut self, ui: &mut Ui, p: Palette) {
        let p = p.with_transparency(self.db.light, self.db.dark_transparency);
        let full = ui.max_rect();
        let left = self.caption.width();
        let w = full.width();
        let h = full.bottom();
        let top = full.top();
        let mut header = full;
        header.max.y = top + 54.;
        let mut body = full;
        body.min.y = header.bottom();
        ui.painter().rect_filled(header, 0., p.side);
        ui.painter().rect_filled(body, 0., p.bg);
        let bar = if self.db.light {
            Color32::from_gray(245)
        } else {
            Color32::from_rgb(38, 38, 40)
        };
        ui.painter().rect_filled(
            Rect::from_min_size(body.min, vec2(full.width(), 33.)),
            0.,
            bar,
        );
        caption::control(Rect::from_min_size(
            pos2(left + 11., top + 9.),
            vec2(80., 36.),
        ));
        self.icons.paint(
            ui.painter(),
            "backNotes",
            pos2(left + 29., top + 27.),
            18.,
            p.text,
        );
        label(
            ui.painter(),
            left + 44.,
            top + 27.,
            "Notas",
            14.,
            false,
            p.text,
        );
        if ui
            .interact(
                Rect::from_min_size(pos2(left + 11., top + 9.), vec2(80., 36.)),
                Id::new("go-back"),
                Sense::click(),
            )
            .clicked()
        {
            self.desk = false
        }
        for (x, buttons) in [
            (
                left + 103.,
                vec![
                    ("plus", "Nuevo", "new"),
                    ("folder", "Abrir", "open"),
                    ("save", "Guardar", "save"),
                ],
            ),
            (
                w - 94.,
                vec![
                    ("search", "Buscar", "search"),
                    ("more", "Opciones", "filemenu"),
                ],
            ),
        ] {
            let rect = Rect::from_min_size(
                pos2(x, top + 9.),
                vec2(34. * buttons.len() as f32 + 8., 36.),
            );
            caption::control(rect);
            ui.painter().rect(
                rect,
                18.,
                p.glass,
                Stroke::new(1.0_f32, p.line),
                StrokeKind::Inside,
            );
            for (i, (icon, title, a)) in buttons.iter().enumerate() {
                if self
                    .icons
                    .button(
                        ui,
                        icon,
                        title,
                        pos2(x + 21. + i as f32 * 34., top + 27.),
                        false,
                    )
                    .clicked()
                {
                    self.action = a.to_string()
                }
            }
        }
        let compact = w - left < 445.;
        let convert = Rect::from_min_size(
            pos2(w - if compact { 136. } else { 207. }, top + 9.),
            vec2(if compact { 36. } else { 105. }, 36.),
        );
        caption::control(convert);
        self.icons.paint(
            ui.painter(),
            "new",
            convert.left_center() + vec2(16., 0.),
            18.,
            p.text,
        );
        if !compact {
            label(
                ui.painter(),
                w - 178.,
                top + 27.,
                "Crear nota",
                14.,
                false,
                p.text,
            );
        }
        if ui
            .interact(convert, Id::new("convert"), Sense::click())
            .on_hover_text("Crear nota")
            .clicked()
        {
            self.action = "convert".into()
        }
        Frame::NONE
            .inner_margin(Margin {
                left: 12,
                right: 12,
                top: 54,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(5., 0.);
                ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, t) in self.tabs.iter().enumerate() {
                            let mut name =
                                if self.tabs.iter().filter(|v| v.name == t.name).count() > 1 {
                                    format!(
                                        "{} · {}",
                                        t.name,
                                        PathBuf::from(&t.path)
                                            .parent()
                                            .and_then(|p| p.file_name())
                                            .unwrap_or_default()
                                            .to_string_lossy()
                                    )
                                } else {
                                    t.name.clone()
                                };
                            if t.dirty {
                                name.insert_str(0, "•  ")
                            }
                            let width = (name.chars().count() as f32 * 7.2 + 41.).clamp(112., 245.);
                            let (r, _) = ui.allocate_exact_size(vec2(width, 33.), Sense::hover());
                            let mut click = r;
                            click.max.x -= 25.;
                            let resp = ui
                                .interact(click, Id::new(("switch", &t.id)), Sense::click())
                                .on_hover_text(&t.path);
                            if i == self.tab || resp.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius {
                                        nw: 10,
                                        ne: 10,
                                        sw: 0,
                                        se: 0,
                                    },
                                    p.bg,
                                );
                            }
                            label(
                                &ui.painter().with_clip_rect(click),
                                r.left() + 10.,
                                r.center().y,
                                name,
                                13.,
                                false,
                                if i == self.tab { p.text } else { p.dim },
                            );
                            if resp.clicked() {
                                self.tab = i;
                                self.find_mode = 0
                            }
                            let close = Rect::from_center_size(
                                r.right_center() - vec2(14., 0.),
                                Vec2::splat(22.),
                            );
                            label(
                                ui.painter(),
                                close.left() + 6.,
                                close.center().y,
                                "×",
                                16.,
                                false,
                                p.dim,
                            );
                            if ui
                                .interact(close, Id::new(("close", &t.id)), Sense::click())
                                .clicked()
                            {
                                self.tab = i;
                                self.action = "close".into()
                            }
                        }
                    });
                });
                ui.add_space(13.);
                let t = &mut self.tabs[self.tab];
                let id = Id::new(("tab", &t.id));
                if self.player.as_ref().is_some_and(|p| p.key != t.id) {
                    self.player = None
                }
                if self.playback.as_ref().is_some_and(|(key, _)| key != &t.id) {
                    actions::mci("close notasplay");
                    self.playback = None
                }

                ui.painter()
                    .hline(0.0..=w, h - 31., Stroke::new(1.0_f32, p.line));
                label(
                    &ui.painter()
                        .with_clip_rect(Rect::from_min_max(pos2(0., h - 31.), pos2(w - 290., h))),
                    15.,
                    h - 16.,
                    &t.path,
                    12.,
                    false,
                    p.dim,
                );
                ui.set_clip_rect(Rect::from_min_max(pos2(0., top + 90.), pos2(w, h - 32.)));
                if t.binary {
                    let key = t.id.clone();
                    let val = self.files.previews.lock().unwrap().get(&key).cloned();
                    if let Some((_, b)) = val {
                        self.show_image(ui, &key, &b)
                    }
                    return;
                }
                if self.find_mode > 0 {
                    ui.horizontal_wrapped(|ui| {
                        let f = ui.add(
                            TextEdit::singleline(&mut self.find)
                                .desired_width(155.)
                                .hint_text(if self.find_mode == 3 {
                                    "Línea"
                                } else {
                                    "Buscar"
                                }),
                        );
                        if self.search_focus {
                            f.request_focus();
                            self.search_focus = false
                        }
                        let prev = self.find_mode != 3
                            && (ui.button("↑").on_hover_text("Anterior").clicked()
                                || ui.input(|i| i.modifiers.shift && i.key_pressed(Key::F3)));
                        if prev
                            || ui
                                .button(if self.find_mode == 3 { "Ir" } else { "↓" })
                                .clicked()
                            || ui.input(|i| i.key_pressed(Key::F3))
                            || f.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                        {
                            let s = &t.text;
                            let found = if self.find_mode == 3 {
                                self.find
                                    .parse::<usize>()
                                    .ok()
                                    .and_then(|n| s.split_inclusive('\n').nth(n.checked_sub(1)?))
                                    .map(|l| ((l.as_ptr() as usize) - (s.as_ptr() as usize), 0))
                            } else {
                                if prev {
                                    let k = panels::byte(s, t.pos[0]);
                                    s[..k]
                                        .rfind(&self.find)
                                        .or_else(|| s.rfind(&self.find))
                                        .map(|i| (i, self.find.chars().count()))
                                } else {
                                    let k = panels::byte(s, t.pos[1]);
                                    s[k..]
                                        .find(&self.find)
                                        .map(|i| i + k)
                                        .or_else(|| s.find(&self.find))
                                        .map(|i| (i, self.find.chars().count()))
                                }
                            };
                            if let Some((k, len)) = found {
                                let a = s[..k].chars().count();
                                select_range(ui.ctx(), id, [a, a + len]);
                            } else {
                                self.msg = "No se ha encontrado".into();
                                self.toast = Some(Instant::now())
                            }
                        }
                        if self.find_mode == 2 && !t.readonly {
                            ui.add(
                                TextEdit::singleline(&mut self.replace)
                                    .desired_width(140.)
                                    .hint_text("Reemplazar por"),
                            );
                            if ui.button("Reemplazar").clicked() && !self.find.is_empty() {
                                let a = panels::byte(&t.text, t.pos[0]);
                                let b = panels::byte(&t.text, t.pos[1]);
                                if t.text.get(a..b) == Some(self.find.as_str())
                                    && t.text.len() - (b - a) + self.replace.len() <= 8388608
                                {
                                    t.text.replace_range(a..b, &self.replace);
                                    t.dirty = true;
                                    select_range(
                                        ui.ctx(),
                                        id,
                                        [t.pos[0] + self.replace.chars().count(); 2],
                                    );
                                }
                            }
                            if ui.button("Todos").clicked() && !self.find.is_empty() {
                                let count = t.text.matches(&self.find).count();
                                if t.text
                                    .len()
                                    .saturating_sub(count.saturating_mul(self.find.len()))
                                    .saturating_add(count.saturating_mul(self.replace.len()))
                                    <= 8388608
                                {
                                    t.text = t.text.replace(&self.find, &self.replace);
                                    t.dirty = true
                                } else {
                                    self.msg = "El resultado superaría 8 MB.".into();
                                    self.toast = Some(Instant::now())
                                }
                            }
                        }
                        if ui.small_button("×").clicked() {
                            self.find_mode = 0
                        }
                    });
                }
                let prefix = &t.text[..panels::byte(&t.text, t.pos[1])];
                ui.painter().with_clip_rect(ui.ctx().screen_rect()).text(
                    pos2(w - 15., h - 16.),
                    Align2::RIGHT_CENTER,
                    format!(
                        "{}     {}      Lín. {}    Col. {}    {} %",
                        t.encoding,
                        t.eol,
                        prefix.matches('\n').count() + 1,
                        prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1,
                        (self.zoom * 100.) as i32
                    ),
                    font(12., false),
                    p.dim,
                );
                let track = ui.clip_rect().with_min_y(ui.cursor().top());
                document_scroll(ui, track)
                    .max_height((h - ui.cursor().top() - 33.).max(40.))
                    .id_salt(&t.id)
                    .show(ui, |ui| {
                        let mut lay = |ui: &Ui, s: &str, w: f32| {
                            self.plain.shape(ui, s, w, self.zoom, p.text)
                        };
                        let mut reader = t.text.as_str();
                        let mut editor = if t.readonly {
                            TextEdit::multiline(&mut reader)
                        } else {
                            TextEdit::multiline(&mut t.text)
                        };
                        editor = editor
                            .id(id)
                            .layouter(&mut lay)
                            .font(FontId::monospace(16. * self.zoom))
                            .desired_width(f32::INFINITY)
                            .desired_rows(30)
                            .margin(Margin::symmetric(11, 6))
                            .lock_focus(true)
                            .frame(false);
                        let out = text_geometry::editor(ui, editor, !t.readonly, true);
                        if self.refocus {
                            out.response.request_focus();
                            self.refocus = false
                        }
                        if out.response.changed() {
                            t.dirty = true
                        }
                        if let Some(range) = out.cursor_range {
                            let [a, b] = range.sorted_cursors();
                            t.pos = [a.ccursor.index, b.ccursor.index]
                        }
                    });
            });
    }
}
use panels::select_range;

pub fn thumbnail(file: &std::path::Path) -> Option<ColorImage> {
    let bytes = fs::read(file).ok()?;
    let (data, _) = if bytes.starts_with(b"%PDF-") {
        crate::pdf::render(&bytes, 0)?
    } else {
        (bytes, 1)
    };
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(96 * 1024 * 1024);
    limits.max_image_width = Some(12000);
    limits.max_image_height = Some(12000);
    reader.limits(limits);
    let pic = reader.decode().ok()?.thumbnail(720, 520).into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [pic.width() as usize, pic.height() as usize],
        &pic,
    ))
}
