use super::*;
use eframe::egui::Modal;
use panels::byte;
#[link(name = "winmm")]
unsafe extern "system" {
    fn mciSendStringW(cmd: *const u16, out: *mut u16, len: u32, hwnd: isize) -> u32;
}
pub(crate) fn mci(s: &str) -> bool {
    unsafe {
        mciSendStringW(
            s.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr(),
            std::ptr::null_mut(),
            0,
            0,
        ) == 0
    }
}
impl App {
    fn ask(&mut self, kind: &str) {
        self.input.clear();
        self.again.clear();
        self.anchor = None;
        if kind == "link" {
            self.target.clear();
            self.open_links();
        }
        self.dialog = kind.into()
    }
    pub fn attach(&mut self, name: String, b: &[u8]) {
        if let Err(e) = self.try_attach(name, b) {
            self.say(e)
        }
    }
    pub(crate) fn try_attach(&mut self, name: String, b: &[u8]) -> Result<(), String> {
        if self.private_edit.is_some() {
            return Err("Las notas protegidas no admiten adjuntos externos.".into());
        }
        if b.len() > 64 * 1024 * 1024 {
            return Err("El archivo supera 64 MB.".into());
        }
        let k = id();
        if let Err(e) = atomic(&self.dir.join("Adjuntos").join(&k), b) {
            return Err(e.to_string());
        }
        let n = &mut self.db.notes[self.idx];
        let old = n.doc.clone();
        n.doc.anchor(self.cursor[0], k.clone());
        n.doc.files.push((k, name));
        self.rich.record(old.clone(), self.cursor, false);
        n.checkpoint(old);
        self.change();
        Ok(())
    }
    pub fn insert(&mut self, s: &str) {
        let n = self
            .private_view
            .as_mut()
            .unwrap_or(&mut self.db.notes[self.idx]);
        let d = &mut n.doc;
        let old = d.clone();
        let previous = self.cursor;
        let a = byte(&d.text, self.cursor[0]);
        let b = byte(&d.text, self.cursor[1]);
        d.text.replace_range(a..b, s);
        d.track(&old.text);
        self.cursor = [old.text[..a].chars().count() + s.chars().count(); 2];
        self.force_cursor = true;
        self.rich.record(old.clone(), previous, false);
        n.checkpoint(old);
        self.changed_content()
    }
    pub fn act(&mut self, a: &str, ctx: &Context) {
        if self.private_edit.is_some() {
            match a {
                "relock" => {
                    self.relock();
                    return;
                }
                "duplicate" | "mic" | "draw" | "clip" => {
                    self.say("Para evitar copias sin cifrar, esta opción está desactivada en notas protegidas.");
                    return;
                }
                "sync" | "backup" | "restore" | "import" | "trash" | "open" | "files" | "lock"
                    if !self.relock() =>
                {
                    return;
                }
                _ => {}
            }
        }
        match a {
            "print" => {
                let result = if self.desk {
                    let t = &self.tabs[self.tab];
                    if t.binary {
                        self.say("Impresión disponible para texto.");
                        return;
                    }
                    windows_io::print(self.hwnd, &t.name, &t.text)
                } else if let Some(n) = self
                    .private_view
                    .as_ref()
                    .or_else(|| self.db.notes.get(self.idx))
                    && n.vault.is_none()
                {
                    windows_io::print(self.hwnd, n.title(), &n.doc.export(false))
                } else {
                    return;
                };
                if let Err(e) = result {
                    self.say(e)
                }
            }
            "reset" => self.zoom = 1.,
            "in" => self.zoom = (self.zoom + 0.1).min(3.),
            "out" => self.zoom = (self.zoom - 0.1).max(0.55),
            "new" if self.desk => self.blank("Sin título.txt".into(), String::new()),
            "follow" | "follow_id" => {
                if let Some(i) = self.db.notes.iter().position(|n| {
                    !n.deleted
                        && if a == "follow_id" {
                            n.id == self.target
                        } else {
                            n.title() == self.target
                        }
                }) {
                    self.folder = "*".into();
                    self.search.clear();
                    self.select(i)
                } else {
                    self.say("No se encontró la nota.")
                }
            }
            "new" => self.add(Doc::default()),
            "back" => self.desk = false,
            "files" => {
                if self.tabs.is_empty() {
                    self.ask("files")
                } else {
                    self.desk = true
                }
            }
            "blank" => self.blank("Sin título.txt".into(), String::new()),
            "open" => {
                if let Some(paths) = rfd::FileDialog::new().pick_files() {
                    self.load_paths(ctx, paths)
                }
            }
            "save" if !self.desk => {
                if self.save() {
                    self.say("Biblioteca guardada")
                }
            }
            "search" if !self.desk => {
                if ctx.screen_rect().width() - self.editor_x.max(self.caption.width()) <= 680. {
                    self.ask("search")
                } else {
                    self.search_focus = true
                }
            }
            "as" | "save" if self.desk => {
                self.write_tab(a == "as");
            }
            "search" | "replace" | "goto" if self.desk => {
                self.find_mode = match a {
                    "search" => 1,
                    "replace" => 2,
                    _ => 3,
                };
                self.search_focus = true;
                self.find.clear()
            }
            "close" if self.desk => {
                if self.tabs[self.tab].dirty {
                    self.ask("discard")
                } else {
                    self.remove_tab(ctx)
                }
            }
            "filemenu" => self.ask(a),
            "reload" if self.desk => self.reload(),
            "next" if self.desk => {
                self.tab = (self.tab + 1) % self.tabs.len();
                self.find_mode = 0
            }
            "convert" if self.desk => {
                let t = &self.tabs[self.tab];
                let name = t.name.clone();
                let binary = self.files.previews.lock().unwrap().get(&t.id).cloned();
                if t.text.len() > 1500000 {
                    self.say("Demasiado texto para una nota.");
                    return;
                }
                self.add(Doc {
                    text: format!("{}\n{}", name, t.text),
                    ..Default::default()
                });
                if let Some((_, b)) = binary {
                    self.attach(name, &b)
                }
            }
            _ if self.desk => {}
            "list" => {
                self.narrow = !self.narrow;
                self.focus = false
            }
            "side" => {
                self.db.side = !self.db.side;
                self.change()
            }
            "focus" => self.focus = !self.focus,
            "light" | "dark_mode" | "light_mode" => {
                self.db.light = match a {
                    "light_mode" => true,
                    "dark_mode" => false,
                    _ => !self.db.light,
                };
                self.change()
            }
            "appearance" | "zoom_menu" | "parent" | "folder" | "smart" | "sync" | "org"
            | "foldermenu" | "more" | "backup" | "restore" | "import" => self.ask(a),
            "rename" | "sub" => {
                self.ask(a);
                if a == "rename"
                    && let Some(f) = self.db.folders.iter().find(|f| f.id == self.target)
                {
                    self.input = f.name.clone();
                    self.again = f.rule.clone()
                }
            }
            "deletefolder" => {
                let target = &self.target;
                if target == "Notas" {
                    return;
                }
                for f in &mut self.db.folders {
                    if &f.parent == target {
                        f.parent.clear()
                    }
                }
                for n in &mut self.db.notes {
                    if &n.folder == target {
                        n.folder = "Notas".into()
                    }
                }
                self.db.folders.retain(|f| &f.id != target);
                self.change();
                self.filter("*".into())
            }
            _ if self.idx >= self.db.notes.len() => self.say("Selecciona o crea una nota primero."),
            "trash" => {
                let n = &mut self.db.notes[self.idx];
                n.deleted = !n.deleted;
                self.change();
                self.filter(self.folder.clone())
            }
            "move" => self.ask(a),
            _ if self.db.notes[self.idx].deleted => self.say("Restaura la nota para editarla."),
            "pin" => {
                let n = &mut self.db.notes[self.idx];
                n.pin = !n.pin;
                self.change()
            }
            "lock" | "unlock" => self.ask(a),
            _ if self.private_edit.is_none() && self.db.notes[self.idx].vault.is_some() => {
                self.ask("unlock")
            }
            "copy" | "cut" => {
                let text = &self
                    .private_view
                    .as_ref()
                    .unwrap_or(&self.db.notes[self.idx])
                    .doc
                    .text;
                let (start, end) = (byte(text, self.cursor[0]), byte(text, self.cursor[1]));
                if start < end {
                    ctx.copy_text(text[start..end].into());
                    if a == "cut" {
                        self.insert("")
                    }
                }
            }
            "paste" => {
                if let Ok(mut c) = arboard::Clipboard::new()
                    && !c.get().html().is_ok_and(|h| self.paste_html(&h))
                    && let Ok(t) = c.get_text()
                {
                    self.insert(&t)
                }
            }
            "selectall" => {
                self.cursor = [
                    0,
                    self.private_view
                        .as_ref()
                        .unwrap_or(&self.db.notes[self.idx])
                        .doc
                        .text
                        .chars()
                        .count(),
                ];
                self.force_cursor = true
            }
            "duplicate" => self.add(self.db.notes[self.idx].doc.clone()),
            "Aa" | "history" | "link" | "tag" | "share" | "view" => self.ask(a),
            "draw" => {
                self.pad = Default::default();
                self.ask(a)
            }
            "mic" => {
                if !self.voice.active {
                    mci("close notasplay");
                    self.playback = None;
                    self.voice = voice::Recorder::begin(self.test);
                    self.ask("mic")
                }
            }
            "clip" => {
                if let Some(paths) = rfd::FileDialog::new().pick_files() {
                    for path in paths {
                        if fs::metadata(&path).is_ok_and(|m| m.len() <= 67108864) {
                            match fs::read(&path) {
                                Ok(b) => self.attach(
                                    path.file_name().unwrap().to_string_lossy().to_string(),
                                    &b,
                                ),
                                Err(e) => self.say(e),
                            }
                        } else {
                            self.say("Archivo no accesible o mayor de 64 MB.")
                        }
                    }
                }
            }
            "as" | "html" => {
                let d = &self
                    .private_view
                    .as_ref()
                    .unwrap_or(&self.db.notes[self.idx])
                    .doc;
                let name = d
                    .title()
                    .replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "-")
                    .chars()
                    .take(100)
                    .collect::<String>();
                let html = a == "html";
                let file = format!("{name}.{}", if html { "html" } else { "txt" });
                if let Some(path) = rfd::FileDialog::new().set_file_name(file).save_file() {
                    if html {
                        let doc = d.clone();
                        let dir = self.dir.clone();
                        let files = self.files.clone();
                        self.start_job(ctx, move || {
                            let text = doc.embedded(&dir)?;
                            files.export_html(&path, &text)?;
                            Ok(worker::Output::Export)
                        });
                        return;
                    }
                    let text = d.export(false);
                    let token = id();
                    let mut result = serde_json::Value::Null;
                    self.files.run(
                        files::Task::Save {
                            token: token.clone(),
                            target: Some(path),
                            text,
                            utf8: true,
                        },
                        |e| result = e,
                    );
                    self.files.run(files::Task::Close(token), |_| {});
                    self.say(
                        result["message"]
                            .as_str()
                            .unwrap_or("Exportación completada"),
                    )
                }
            }
            "undo" | "redo" => {
                let n = self
                    .private_view
                    .as_mut()
                    .unwrap_or(&mut self.db.notes[self.idx]);
                if self.rich.step(&mut n.doc, &mut self.cursor, a == "redo") {
                    n.time = now();
                    self.force_cursor = true;
                    self.changed_content()
                }
            }
            "table" => {
                if let Some((t, r, c)) = self.rich.cell
                    && self
                        .private_view
                        .as_ref()
                        .unwrap_or(&self.db.notes[self.idx])
                        .doc
                        .tables
                        .get(t)
                        .and_then(|v| v.get(r))
                        .is_some_and(|row| c < row.len())
                {
                    self.rich.table_menu = true;
                    return;
                }
                let n = self
                    .private_view
                    .as_mut()
                    .unwrap_or(&mut self.db.notes[self.idx]);
                let old = n.doc.clone();
                n.doc
                    .anchor(self.cursor[0], format!("table-{}", n.doc.tables.len()));
                n.doc.tables.push(vec![vec![String::new(); 2]; 2]);
                self.rich.record(old.clone(), self.cursor, false);
                n.checkpoint(old);
                self.changed_content()
            }
            "quote" | "indent" | "outdent" | "clear_format" => {
                let n = self
                    .private_view
                    .as_mut()
                    .unwrap_or(&mut self.db.notes[self.idx]);
                let old = n.doc.clone();
                rich::paragraph(&mut n.doc, self.cursor, a);
                if old != n.doc {
                    self.rich.record(old.clone(), self.cursor, false);
                    n.checkpoint(old);
                    self.changed_content()
                }
                if a == "clear_format" {
                    self.rich.pending.clear()
                }
                self.force_cursor = true
            }
            "check" | "bullet" | "number" => {
                let s = &self
                    .private_view
                    .as_ref()
                    .unwrap_or(&self.db.notes[self.idx])
                    .doc
                    .text;
                let k = byte(s, self.cursor[0]);
                let line = s[..k].rfind('\n').map_or(0, |i| i + 1);
                let mut prefix = match a {
                    "check" => "○  ",
                    "bullet" => "•  ",
                    _ => "1.  ",
                };
                let mut len = 0;
                if s[line..].starts_with(prefix) {
                    len = prefix.chars().count();
                    prefix = ""
                }
                let pos = s[..line].chars().count();
                self.cursor = [pos, pos + len];
                self.insert(prefix)
            }
            "b" | "i" | "u" | "mark" | "s" | "pre" | "h1" | "h2" | "h3" | "body" => {
                let n = self
                    .private_view
                    .as_mut()
                    .unwrap_or(&mut self.db.notes[self.idx]);
                let old = n.doc.clone();
                let d = &mut n.doc;
                if !matches!(a, "h1" | "h2" | "h3" | "body" | "pre") {
                    if self.cursor[0] == self.cursor[1] {
                        if let Some(i) = self.rich.pending.iter().position(|k| k == a) {
                            self.rich.pending.remove(i);
                        } else {
                            self.rich.pending.push(a.to_owned())
                        }
                        self.force_cursor = true;
                        return;
                    }
                    rich::toggle(d, self.cursor, a);
                    self.rich.record(old.clone(), self.cursor, false);
                    n.checkpoint(old);
                    self.force_cursor = true;
                    self.changed_content();
                    return;
                }
                let mut start = byte(&d.text, self.cursor[0]);
                let mut end = byte(&d.text, self.cursor[1]);
                if start == end || matches!(a, "h1" | "h2" | "h3" | "body") {
                    start = d.text[..start].rfind('\n').map_or(0, |k| k + 1);
                    end += d.text[end..].find('\n').unwrap_or(d.text.len() - end)
                }
                if start == end {
                    self.rich
                        .pending
                        .retain(|tag| !matches!(tag.as_str(), "h1" | "h2" | "h3" | "body" | "pre"));
                    self.rich.pending.push(a.to_owned());
                    self.force_cursor = true;
                    return;
                }
                if matches!(a, "h1" | "h2" | "h3" | "body") {
                    d.styles.retain(|(x, y, k)| {
                        *x >= end
                            || *y <= start
                            || !matches!(k.as_str(), "h1" | "h2" | "h3" | "body")
                    })
                }
                let style = (start, end, a.into());
                if let Some(i) = d.styles.iter().position(|v| *v == style) {
                    d.styles.remove(i);
                } else {
                    d.styles.push(style)
                }
                self.force_cursor = true;
                self.rich.record(old.clone(), self.cursor, false);
                n.checkpoint(old);
                self.changed_content()
            }
            _ => {}
        }
    }
    pub fn modal(&mut self, ctx: &Context) {
        if self.dialog.is_empty() {
            return;
        }
        if self.dialog == "link" {
            self.link_sheet(ctx);
            return;
        }
        if self.dialog == "mic" {
            self.recording_panel(ctx);
            return;
        }
        let kind = self.dialog.clone();
        let mut done = false;
        let mut next = "";
        let mut go = false;
        let menu = matches!(
            kind.as_str(),
            "appearance"
                | "zoom_menu"
                | "Aa"
                | "org"
                | "filemenu"
                | "files"
                | "foldermenu"
                | "share"
                | "more"
        );
        let key = Id::new(("modal", &kind));
        let p = palette(self.db.light);
        let mut modal = Modal::new(key);
        let mut alpha = 1.;
        let inner = match kind.as_str() {
            "appearance" if !self.db.light => 215.,
            "Aa" | "appearance" | "zoom_menu" => 156.,
            "more" => 172.,
            "org" | "share" | "files" => 205.,
            _ => 254.,
        };
        let mut scale = 1.;
        if menu {
            let (point, t0) = *self.anchor.get_or_insert_with(|| {
                (
                    ctx.data_mut(|d| d.remove_temp::<Pos2>(Id::new("popup_anchor")))
                        .or_else(|| ctx.pointer_latest_pos())
                        .unwrap_or(ctx.screen_rect().center()),
                    ctx.input(|i| i.time),
                )
            });
            let dt = ctx.input(|i| i.time) - t0;
            let f = if ctx.style().animation_time > 0. {
                (dt as f32 / 0.285).clamp(0., 1.)
            } else {
                1.
            };
            let t = easing((f / 0.60).min(1.));
            alpha = t.min(1.);
            scale = 0.93 + 0.07 * t;
            if f < 1. {
                ctx.request_repaint()
            }
            let anchor = pos2(
                (point.x - 17.).clamp(6., (ctx.screen_rect().right() - inner - 20.).max(6.)),
                if point.y < 50. { 51. } else { point.y + 5. },
            );
            modal = modal
                .area(
                    Area::new(key)
                        .order(Order::Foreground)
                        .default_height((ctx.screen_rect().height() - 80.).min(685.))
                        .fixed_pos(anchor - vec2(0., (1. - easing(f)) * 4.))
                        .constrain(true)
                        .sense(Sense::hover())
                        .movable(false),
                )
                .backdrop_color(Color32::TRANSPARENT);
        }
        let mut panel = Frame::popup(&ctx.style())
            .inner_margin(if menu { 6 } else { 18 })
            .corner_radius(16.)
            .fill(if self.db.light {
                Color32::from_rgb(251, 251, 252)
            } else {
                Color32::from_rgb(42, 42, 45)
            })
            .stroke(Stroke::new(1.0_f32, p.line));
        if menu {
            panel.corner_radius = 15.into();
            panel.shadow = eframe::egui::epaint::Shadow {
                offset: [0, 12],
                blur: 34,
                spread: 0,
                color: Color32::from_black_alpha(35),
            };
            panel.stroke.color = if self.db.light {
                Color32::from_gray(216)
            } else {
                Color32::from_gray(70)
            };
            if self.blur.is_some() {
                panel.fill = Color32::TRANSPARENT;
            }
        }
        let glass = self.blur.is_some() && !matches!(kind.as_str(), "view" | "draw");
        if glass {
            panel.fill = Color32::TRANSPARENT;
        }
        if !menu && ctx.style().animation_time > 0. {
            let start = *self
                .anchor
                .get_or_insert_with(|| (Pos2::ZERO, ctx.input(|i| i.time)));
            let dt = ((ctx.input(|i| i.time) - start.1) as f32 / 0.145).clamp(0., 1.);
            alpha = easing(dt).min(1.);
            if dt < 1. {
                ctx.request_repaint();
            }
        }
        let response = modal.frame(panel).show(ctx, |ui| {
            ui.set_opacity(alpha);
            ui.set_min_width(if menu { inner } else { 285. });
            ui.set_max_width(if menu { inner } else { 630. });
            ui.spacing_mut().item_spacing.y = if menu { 0. } else { 6. };
            let bg = ui.painter().add(Shape::Noop);
            let tint = ui.painter().add(Shape::Noop);
            self.modal_content(ui, ctx, &kind, &mut done, &mut next, &mut go);
            if glass && let Some(blur) = self.blur {
                let rect = ui.min_rect().expand(if menu { 6. } else { 18. });
                let painter = ui.painter().with_clip_rect(ctx.screen_rect());
                if alpha >= 0.99 {
                    painter.set(bg, blur.callback(rect, true));
                }
                let col = if self.db.light {
                    Color32::from_rgb(250, 250, 251)
                } else {
                    Color32::from_rgb(42, 42, 45)
                };
                painter.set(
                    tint,
                    Shape::rect_filled(
                        rect,
                        14.,
                        col.gamma_multiply(if alpha >= 0.99 { 0.87 } else { alpha }),
                    ),
                );
            }
        });
        if menu && scale != 1. {
            let origin = response.response.rect.center_top();
            ctx.transform_layer_shapes(
                response.response.layer_id,
                eframe::egui::emath::TSTransform::new(origin.to_vec2() * (1. - scale), scale),
            );
        }
        if go
            && self.private_edit.is_none()
            && matches!(
                kind.as_str(),
                "lock" | "unlock" | "backup" | "sync" | "restore" | "import"
            )
        {
            self.submit_job(ctx, kind);
            return;
        }
        if go {
            match self.submit(&kind) {
                Ok(()) => done = true,
                Err(e) => self.say(e),
            }
        }
        if done || response.should_close() {
            if kind == "view" {
                mci("close notasplay");
                self.playback = None;
                self.attachment = None;
            }
            if kind == "discard" && !done {
                self.closing = false
            }
            self.dialog.clear();
            self.input.clear();
            self.again.clear();
            if kind == "discard" && self.closing && !self.exit && self.tabs.iter().any(|t| t.dirty)
            {
                self.dialog = kind.clone()
            }

            if !next.is_empty() {
                self.act(next, ctx)
            }
            ctx.request_repaint();
        }
    }
    fn modal_content(
        &mut self,
        ui: &mut Ui,
        ctx: &Context,
        kind: &str,
        done: &mut bool,
        next: &mut &'static str,
        go: &mut bool,
    ) {
        let title = match kind {
            "unlock" => "Desbloquear nota",
            "Aa" => "Formato",
            "sync" => "Sincronización cifrada",
            "org" => "Organizar",
            "more" => "Más opciones",
            "filemenu" | "files" => "Archivos",
            "folder" => "Nueva carpeta",
            "smart" => "Carpeta inteligente",
            "sub" => "Nueva subcarpeta",
            "parent" => "Mover carpeta a…",
            "foldermenu" => "Carpeta",
            "rename" => "Renombrar",
            "tag" => "Añadir etiqueta",
            "history" => "Historial de versiones",
            "move" => "Mover a…",
            "search" => "Buscar notas",
            "discard" => "Cambios sin guardar",
            "draw" => "Dibujo",

            "share" => "Exportar texto",
            "backup" => "Crear copia cifrada",
            "restore" => "Importar copia cifrada",
            "import" => "Importar notas de la versión anterior",
            "lock" => {
                if self.db.notes[self.idx].vault.is_some() {
                    "Quitar contraseña"
                } else {
                    "Bloquear con contraseña"
                }
            }
            _ => "Adjunto",
        };

        let zoom = format!("Zoom · {:.0} %", self.zoom * 100.);
        let items: &[(&str, &str)] = match kind {
            "appearance" => &[("Claro", "light_mode"), ("Oscuro", "dark_mode")],
            "zoom_menu" => &[
                ("Acercar", "in"),
                ("Alejar", "out"),
                ("Tamaño real", "reset"),
            ],
            "Aa" => &[
                ("Título", "h1"),
                ("Encabezado", "h2"),
                ("Subencabezado", "h3"),
                ("Monoespaciado", "pre"),
                ("Cuerpo", "body"),
                ("Negrita", "b"),
                ("Cursiva", "i"),
                ("Subrayado", "u"),
                ("Tachado", "s"),
                ("Resaltar", "mark"),
                ("Lista con viñetas", "bullet"),
                ("Lista numerada", "number"),
                ("Cita", "quote"),
                ("Aumentar sangría", "indent"),
                ("Reducir sangría", "outdent"),
                ("Quitar formato", "clear_format"),
            ],
            "org" => &[
                ("Nueva carpeta", "folder"),
                ("Nueva carpeta inteligente", "smart"),
                ("Importar notas anteriores…", "import"),
                ("Sincronizar…", "sync"),
                ("Copia cifrada…", "backup"),
                ("Importar copia…", "restore"),
                ("Cambiar apariencia", "light"),
            ],
            "filemenu" => &[
                ("Guardar como…", "as"),
                ("Imprimir…", "print"),
                ("Buscar y reemplazar", "replace"),
                ("Ir a línea", "goto"),
                ("Volver a cargar", "reload"),
                ("Acercar", "in"),
                ("Alejar", "out"),
                ("Cerrar pestaña", "close"),
            ],
            "files" => &[
                ("Abrir archivos…    Ctrl + O", "open"),
                ("Nuevo texto", "blank"),
            ],
            "foldermenu" => &[
                ("Nueva subcarpeta", "sub"),
                ("Mover carpeta…", "parent"),
                ("Cambiar nombre", "rename"),
                ("Eliminar carpeta y conservar notas", "deletefolder"),
            ],
            "more"
                if self.private_edit.is_none()
                    && self
                        .db
                        .notes
                        .get(self.idx)
                        .is_some_and(|n| n.vault.is_some()) =>
            {
                &[
                    ("Desbloquear", "unlock"),
                    ("Quitar contraseña…", "lock"),
                    ("Mover a…", "move"),
                    ("Cambiar apariencia", "light"),
                    ("Eliminar", "trash"),
                ]
            }
            "more" => &[
                ("Apariencia", "appearance"),
                (&zoom, "zoom_menu"),
                (
                    if self.db.notes.get(self.idx).is_some_and(|n| n.pin) {
                        "Soltar nota"
                    } else {
                        "Fijar nota"
                    },
                    "pin",
                ),
                ("Mover a…", "move"),
                ("Etiquetas…", "tag"),
                ("Historial de versiones", "history"),
                if self.private_edit.is_some() {
                    ("Volver a bloquear", "relock")
                } else {
                    ("Bloquear con contraseña", "lock")
                },
                if self.private_edit.is_some() {
                    ("Quitar contraseña…", "lock")
                } else {
                    ("Duplicar", "duplicate")
                },
                ("Insertar tabla", "table"),
                ("Adjuntar archivos", "clip"),
                ("Añadir enlace", "link"),
                ("Grabar audio", "mic"),
                ("Dibujar", "draw"),
                ("Exportar…", "share"),
                (
                    if self.db.notes.get(self.idx).is_some_and(|n| n.deleted) {
                        "Restaurar"
                    } else {
                        "Eliminar"
                    },
                    "trash",
                ),
            ],
            "share" => &[
                ("Texto plano (.txt)", "as"),
                ("Página web (.html)", "html"),
                ("Imprimir…", "print"),
            ],
            _ => &[],
        };
        if !items.is_empty() {
            let p = palette(self.db.light);
            ScrollArea::vertical()
                .max_height(ui.ctx().screen_rect().height() - 100.)
                .show(ui, |ui| {
                    for &(name, k) in items {
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 29.), Sense::click());
                        let hover = crate::look::fade(
                            ui.ctx(),
                            resp.id.with("menu_hover"),
                            resp.hovered(),
                            0.105,
                        );
                        let ink = Color32::from_rgb(48, 33, 1);
                        let dim = if hover > 0.5 { ink } else { p.text };
                        if hover > 0. {
                            ui.painter().rect_filled(
                                r,
                                8.,
                                Color32::from_rgb(243, 190, 62).gamma_multiply(hover),
                            );
                        }
                        let icon = match k {
                            "appearance" => "appearance",
                            "zoom_menu" => "search",
                            "lock" | "tag" | "history" | "clip" | "link" | "mic" | "draw"
                            | "share"
                                if kind == "more" =>
                            {
                                ""
                            }
                            "open" | "files" | "move" | "folder" | "sub" | "parent" => "folder",
                            "lock" | "relock" | "unlock" => "lock",
                            "foldermenu" | "more" => "more",
                            "light" => "appearance",
                            "duplicate" => "copy",
                            "smart" | "tag" => "smart",
                            "b" => "bold",
                            "i" => "italic",
                            "u" => "underline",
                            "bullet" | "number" => "list",
                            "backup" | "as" => "save",
                            "restore" | "reload" => "back",
                            "table" | "clip" | "link" | "mic" | "draw" | "pin" | "sync"
                            | "trash" | "history" | "share" | "check" | "search" => k,
                            _ => "",
                        };
                        if !icon.is_empty() {
                            self.icons.paint(
                                ui.painter(),
                                icon,
                                r.left_center() + vec2(20., -1.),
                                16.,
                                dim,
                            );
                        }
                        let (main, hint) = name.split_once("    ").unwrap_or((name, ""));
                        label(
                            ui.painter(),
                            r.left() + if icon.is_empty() { 12. } else { 39. },
                            r.center().y,
                            main,
                            13.5,
                            false,
                            if hover > 0.5 { ink } else { p.text },
                        );
                        ui.painter().text(
                            r.right_center() - vec2(10., 0.),
                            Align2::RIGHT_CENTER,
                            hint,
                            font(12., false),
                            dim,
                        );
                        if resp.clicked() {
                            *next = k;
                            *done = true
                        }
                    }
                    if kind == "appearance" && !self.db.light {
                        ui.add_space(4.);
                        ui.separator();
                        ui.add_space(6.);
                        let mut percent = self
                            .db
                            .dark_transparency
                            .unwrap_or(DEFAULT_TRANSPARENCY)
                            .min(75);
                        ui.horizontal(|ui| {
                            ui.add_space(10.);
                            ui.label(
                                RichText::new("Transparencia")
                                    .font(font(13.5, false))
                                    .color(p.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(10.);
                                ui.label(
                                    RichText::new(format!("{percent} %"))
                                        .font(font(12.5, false))
                                        .color(p.dim),
                                );
                            });
                        });
                        ui.add_space(4.);
                        ui.horizontal(|ui| {
                            ui.add_space(11.);
                            ui.spacing_mut().slider_width = (ui.available_width() - 11.).max(70.);
                            ui.visuals_mut().selection.bg_fill = GOLD;
                            let slider = ui
                                .add(
                                    Slider::new(&mut percent, 0..=75)
                                        .show_value(false)
                                        .trailing_fill(true),
                                )
                                .on_hover_text(
                                    "Barra lateral e islas · Doble clic para restablecer",
                                );
                            if slider.double_clicked() {
                                percent = DEFAULT_TRANSPARENCY;
                            }
                            if slider.changed() || slider.double_clicked() {
                                self.db.dark_transparency = Some(percent);
                                self.change();
                                ctx.request_repaint();
                            }
                        });
                        ui.add_space(7.);
                    }
                });
        } else {
            ui.heading(title);
            ui.separator();
            match kind {
                "discard" => {
                    ui.label(format!(
                        "¿Guardar los cambios en «{}»?",
                        self.tabs[self.tab].name
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Guardar").clicked() && self.write_tab(false) {
                            *done = true;
                            self.remove_tab(ctx)
                        }
                        if ui.button("Descartar").clicked() {
                            *done = true;
                            self.remove_tab(ctx)
                        }
                    });
                }
                "view" => {
                    let key = self.target.clone();
                    if self.attachment.as_ref().is_none_or(|(id, _)| id != &key)
                        && let Ok(b) = fs::read(self.dir.join("Adjuntos").join(&key))
                    {
                        self.attachment = Some((key.clone(), std::sync::Arc::new(b)))
                    }
                    if let Some((_, b)) = self.attachment.clone() {
                        self.show_image(ui, &key, &b)
                    }
                }
                "draw" => {
                    if let Some(b) = self.pad.draw(ui) {
                        self.attach("Dibujo.png".into(), &b);
                        *done = true
                    }
                }
                "parent" => {
                    let mut parent = None;
                    if ui.button("En mi PC").clicked() {
                        parent = Some(String::new())
                    }
                    for f in &self.db.folders {
                        if !f.rule.is_empty() {
                            continue;
                        }
                        let mut cur = f;
                        let mut valid = true;
                        for _ in 0..=self.db.folders.len() {
                            if cur.id == self.target {
                                valid = false;
                                break;
                            }
                            let Some(up) = self.db.folders.iter().find(|u| u.id == cur.parent)
                            else {
                                break;
                            };
                            cur = up;
                        }
                        if valid && ui.button(&f.name).clicked() {
                            parent = Some(f.id.clone())
                        }
                    }
                    if let Some(id) = parent
                        && let Some(f) = self.db.folders.iter_mut().find(|f| f.id == self.target)
                    {
                        f.parent = id;
                        *done = true;
                        self.change()
                    }
                }
                "move" => {
                    for f in &self.db.folders {
                        if f.rule.is_empty() && ui.button(&f.name).clicked() {
                            self.db.notes[self.idx].folder = f.id.clone();
                            *done = true
                        }
                    }
                    if *done {
                        self.change();
                        self.filter(self.folder.clone())
                    }
                }
                "history" => {
                    let n = self
                        .private_view
                        .as_mut()
                        .unwrap_or(&mut self.db.notes[self.idx]);
                    let mut restore = None;
                    if n.history.is_empty() {
                        ui.label("Todavía no hay versiones anteriores.");
                    }
                    ScrollArea::vertical().max_height(350.).show(ui, |ui| {
                        for (t, d) in n.history.iter().rev() {
                            if ui
                                .button(format!(
                                    "{}    {}",
                                    panels::date(*t).format("%d/%m/%Y %H:%M"),
                                    d.title()
                                ))
                                .on_hover_text(&d.text)
                                .clicked()
                            {
                                restore = Some(d.clone())
                            }
                        }
                    });
                    if let Some(doc) = restore {
                        let old = std::mem::replace(&mut n.doc, doc);
                        n.history.push((n.time, old));
                        if n.history.len() > 20 {
                            n.history.remove(0);
                        }
                        n.time = now();
                        self.changed_content();
                        *done = true
                    }
                }
                "import" => {
                    ui.label("Se copiarán las notas nuevas, sus carpetas, el historial y los adjuntos compatibles. Se omiten la papelera y las notas ya importadas. Se conserva la biblioteca original.");
                    if ui.button("Importar copia").clicked() {
                        *go = true
                    }
                }
                _ => {
                    let pw = matches!(kind, "unlock" | "lock" | "backup" | "restore" | "sync");
                    if kind == "sync" {
                        ui.label("Usa una carpeta compartida entre instalaciones de Notas.");
                    }
                    let confirm = kind == "backup"
                        || kind == "sync"
                        || kind == "lock" && self.db.notes[self.idx].vault.is_none();
                    let box1 = ui.add(
                        TextEdit::singleline(&mut self.input)
                            .password(pw)
                            .hint_text(if pw { "Contraseña" } else { "Escribe aquí" }),
                    );
                    if !box1.has_focus() && !ui.ctx().wants_keyboard_input() {
                        box1.request_focus()
                    }
                    if confirm {
                        ui.add(
                            TextEdit::singleline(&mut self.again)
                                .password(true)
                                .hint_text("Repite la contraseña"),
                        );
                    }
                    if kind == "smart"
                        || kind == "rename"
                            && self
                                .db
                                .folders
                                .iter()
                                .any(|f| f.id == self.target && !f.rule.is_empty())
                    {
                        ui.label("Combina filtros con espacios. Usa | para admitir alternativas.");
                        ui.horizontal_wrapped(|ui| {
                            for k in [
                                "pendientes",
                                "tareas",
                                "fijadas",
                                "sin-etiqueta",
                                "imágenes",
                                "adjuntos",
                                "pdf",
                                "audio",
                                "enlaces",
                                "tablas",
                                "hoy",
                                "días:7",
                                "bloqueadas",
                                "|",
                            ] {
                                if ui.small_button(k).clicked() {
                                    if !self.again.is_empty() {
                                        self.again.push(' ')
                                    }
                                    self.again.push_str(k)
                                }
                            }
                        });
                        ui.label("También puedes escribir #etiquetas, texto o carpeta:Viajes.");
                        ui.text_edit_singleline(&mut self.again);
                    }
                    if ui.button("Aceptar").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        *go = true
                    }
                    if *go && confirm && self.input != self.again {
                        self.say("Las contraseñas no coinciden.");
                        *go = false
                    }
                }
            }
        }
        if !items.is_empty() {
            return;
        }
        ui.separator();
        if ui.button("Cerrar").clicked() {
            self.closing = false;
            *done = true
        }
    }
    pub(crate) fn submit(&mut self, k: &str) -> Result<(), String> {
        let value = self.input.trim().to_owned();
        if value.is_empty() && k != "import" {
            return Err("Completa el campo.".into());
        }
        match k {
            "search" => {
                self.search = value;
                self.filter(self.folder.clone())
            }
            "unlock" => {
                self.finish_write()?;
                let session = PrivateEdit::start(&self.db.notes[self.idx], &self.input)?;
                let candidate = session.open(&self.db.notes[self.idx])?;
                self.private_view = Some(candidate);
                self.rich = Default::default();
                self.cursor = [0; 2];
                self.force_cursor = true;
                self.private_edit = Some(session);
            }
            "lock" => {
                self.finish_write()?;
                let mut candidate = self.db.notes[self.idx].clone();
                candidate.protect(&self.input)?;
                let previous = std::mem::replace(&mut self.db.notes[self.idx], candidate);
                let bytes = serde_json::to_vec(&self.db).map_err(|e| e.to_string())?;
                if let Err(e) = atomic(&self.dir.join("anterior.json"), &bytes)
                    .and_then(|_| atomic(&self.dir.join("biblioteca.json"), &bytes))
                {
                    self.db.notes[self.idx] = previous;
                    return Err(e.to_string());
                }
                self.rich = Default::default();
                self.index = Default::default();
                self.dirty = None;
                self.cursor = [0; 2];
            }
            "tag" => self.insert(&format!(" #{}", value.trim_start_matches('#'))),
            "rename" => {
                if let Some(f) = self.db.folders.iter_mut().find(|f| f.id == self.target) {
                    f.name = value;
                    if !f.rule.is_empty() && !self.again.trim().is_empty() {
                        f.rule = self.again.clone()
                    }
                }
                self.change()
            }
            "folder" | "sub" | "smart" => {
                let key = id();
                let mut f = Folder {
                    id: key.clone(),
                    name: value,
                    ..Default::default()
                };
                if k == "smart" {
                    if self.again.trim().is_empty() {
                        return Err("Añade un filtro.".into());
                    }
                    f.rule = self.again.clone()
                }
                if k == "sub" {
                    let parent = self
                        .db
                        .folders
                        .iter_mut()
                        .find(|f| f.id == self.target && f.rule.is_empty())
                        .ok_or("Elige una carpeta normal.")?;
                    parent.closed = false;
                    f.parent = self.target.clone()
                }
                self.db.folders.push(f);
                self.filter(key);
                self.change()
            }
            "import" => self.import_legacy(self.dir.parent().unwrap().join("NotasRust"))?,
            "sync" => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    let count = self.sync(&path, &self.input.clone())?;
                    self.say(format!(
                        "Sincronización completada · {count} copias en conflicto."
                    ))
                }
            }
            "backup" => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("Biblioteca.nativa")
                    .save_file()
                {
                    if path.extension().is_none_or(|e| e != "nativa") {
                        return Err("Usa la extensión .nativa para la copia.".into());
                    }
                    let mut files = std::collections::BTreeMap::new();
                    use base64::Engine;
                    for n in &self.db.notes {
                        for d in std::iter::once(&n.doc).chain(n.history.iter().map(|(_, d)| d)) {
                            for (k, _) in &d.files {
                                if !files.contains_key(k) {
                                    files.insert(
                                        k,
                                        base64::engine::general_purpose::STANDARD.encode(
                                            fs::read(self.dir.join("Adjuntos").join(k))
                                                .map_err(|e| e.to_string())?,
                                        ),
                                    );
                                }
                            }
                        }
                    }
                    let data = serde_json::to_vec(&(&self.db, files)).unwrap();
                    let encrypted = encrypt(&data, &self.input, "NotasNativa")?;
                    atomic(&path, &serde_json::to_vec(&encrypted).unwrap())
                        .map_err(|e| e.to_string())?;
                    self.say("Copia cifrada guardada.")
                }
            }
            "restore" => {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    let v = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                    let bytes = decrypt(&v, &self.input, "NotasNativa")?;
                    let (db, files): (Db, std::collections::BTreeMap<String, String>) =
                        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                    use base64::Engine;
                    db.validate()?;
                    for (k, data) in files {
                        if k.len() != 24 || !k.bytes().all(|b| b.is_ascii_hexdigit()) {
                            return Err("Adjunto no válido.".into());
                        }
                        let dest = self.dir.join("Adjuntos").join(k);
                        if !dest.exists() {
                            atomic(
                                &dest,
                                &base64::engine::general_purpose::STANDARD
                                    .decode(data)
                                    .map_err(|e| e.to_string())?,
                            )
                            .map_err(|e| e.to_string())?
                        }
                    }
                    for f in db.folders {
                        if !self.db.folders.iter().any(|a| a.id == f.id) {
                            self.db.folders.push(f)
                        }
                    }
                    for n in db.notes {
                        if !self.db.notes.iter().any(|a| a.id == n.id) {
                            self.db.notes.push(n)
                        }
                    }
                    self.change();
                    self.say("Se han añadido las notas que faltaban.")
                }
            }
            _ => {}
        }
        Ok(())
    }
}
