use super::*;
use chrono::{DateTime, Local};
use egui_cursor::*;
mod egui_cursor {
    pub use eframe::egui::text::{CCursor, CCursorRange};
}
pub fn byte(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map_or(s.len(), |x| x.0)
}
pub fn select_range(ctx: &Context, id: Id, range: [usize; 2]) {
    let mut st = TextEdit::load_state(ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(range[0]),
        CCursor::new(range[1]),
    )));
    st.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}
pub fn date(t: i64) -> DateTime<Local> {
    DateTime::from_timestamp_millis(t)
        .unwrap_or_default()
        .into()
}
fn child(ui: &mut Ui, r: Rect, key: &str, draw: impl FnOnce(&mut Ui)) {
    ui.scope_builder(UiBuilder::new().id_salt(key).max_rect(r), |ui| {
        ui.set_clip_rect(r);
        draw(ui);
    });
}
fn tree(db: &Db, parent: &str, d: usize, out: &mut Vec<(String, String, usize)>) {
    if d > 30 {
        return;
    }
    for f in db
        .folders
        .iter()
        .filter(|f| f.parent == parent && f.rule.is_empty())
    {
        out.push((f.id.clone(), f.display_name().to_owned(), d));
        if !f.closed {
            tree(db, &f.id, d + 1, out)
        }
    }
}
impl App {
    pub fn panels(&mut self, ui: &mut Ui, p: Palette) {
        let p = p.with_transparency(self.db.light, self.db.dark_transparency);
        self.refresh();
        let r = ui.max_rect();
        let w = r.width();
        let h = r.bottom();
        let show = !self.focus && (w > 660. || self.narrow);
        let side = show && self.db.side && w > 870.;
        let x = self.db.widths[0].clamp(164., (w * 0.32).max(164.))
            * spring(ui.ctx(), "side".into(), side, 0.36).max(0.);
        let y = x + self.db.widths[1].clamp(192., (w - x - 415.).clamp(192., 465.))
            * spring(ui.ctx(), "notes".into(), show, 0.36).max(0.);
        let rect = |a, b| Rect::from_min_max(pos2(a, r.top()), pos2(b, h));
        ui.painter().rect_filled(rect(0., x), 0., p.side);
        ui.painter().rect_filled(rect(x, w), 0., p.bg);
        if x > 100. {
            child(ui, rect(0., x), "side", |ui| self.sidebar(ui, p));
        }
        if y - x > 110. {
            child(ui, rect(x, y), "notes", |ui| self.list(ui, p));
        }
        self.editor_x = y;
        child(ui, rect(y, w), "editor", |ui| self.editor(ui, p));
        for (i, k) in [x, y].into_iter().enumerate() {
            if k < 1. {
                continue;
            }
            caption::control(rect(k - 4., k + 4.));
            let resp = ui
                .interact(rect(k - 4., k + 4.), Id::new(("split", i)), Sense::drag())
                .on_hover_cursor(CursorIcon::ResizeHorizontal);
            ui.painter().vline(
                if i == 0 { k - 0.5 } else { k },
                r.top()..=h,
                Stroke::new(
                    1.0_f32,
                    if resp.dragged() {
                        ui.visuals().selection.stroke.color
                    } else {
                        p.line
                    },
                ),
            );
            if resp.dragged() {
                self.db.widths[i] = (k + resp.drag_delta().x - if i == 0 { 0. } else { x }).clamp(
                    if i == 0 { 164. } else { 192. },
                    if i == 0 {
                        w * 0.32
                    } else {
                        (w - x - 415.).clamp(192., 465.)
                    },
                );
                self.change()
            }
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, mut p: Palette) {
        if !self.db.light {
            let lift = (self
                .db
                .dark_transparency
                .unwrap_or(DEFAULT_TRANSPARENCY)
                .min(75) as f32
                - 24.)
                .max(0.)
                / 51.;
            p.dim = p.dim.lerp_to_gamma(Color32::from_gray(232), lift);
        }
        let r = ui.max_rect();
        let w = r.width();
        if self
            .icons
            .button(
                ui,
                "side",
                "Hide Folders",
                pos2(27. + self.caption.width(), r.top() + 30.),
                false,
            )
            .clicked()
        {
            self.action = "side".into()
        }
        let compact = w < self.caption.width() + 140.;
        let fw = if compact { 34. } else { 90. };
        let fr = Rect::from_center_size(pos2(w - 5. - fw / 2., r.top() + 30.), vec2(fw, 31.));
        caption::control(fr);
        let files = ui
            .interact(fr, Id::new("files"), Sense::click())
            .on_hover_text("Files · Ctrl + O");
        if files.hovered() {
            ui.painter().rect_filled(fr, 12., p.sel);
        }
        self.icons.paint(
            ui.painter(),
            "folder",
            if compact {
                fr.center()
            } else {
                fr.left_center() + vec2(12., 0.)
            },
            17.,
            p.text,
        );
        if !compact {
            label(
                ui.painter(),
                fr.left() + 25.,
                r.top() + 30.,
                "Files",
                13.,
                false,
                p.text,
            );
        }
        if files.clicked() {
            self.action = "files".into()
        }
        if self
            .icons
            .button(
                ui,
                "more",
                "Organize",
                pos2(w - 26., r.bottom() - 24.),
                false,
            )
            .clicked()
        {
            self.action = "org".into()
        }
        let mut rows = vec![
            ("".into(), "On My PC".into(), 0),
            ("*".into(), "All Notes".into(), 0),
        ];
        tree(&self.db, "", 0, &mut rows);
        rows.push(("!".into(), "Recently Deleted".into(), 0));
        rows.push(("".into(), "Smart Folders".into(), 0));
        for f in &self.db.folders {
            if !f.rule.is_empty() {
                rows.push((f.id.clone(), f.display_name().to_owned(), 0))
            }
        }
        rows.push(("".into(), "Tags".into(), 0));
        for tag in self.index.tags.keys() {
            rows.push((tag.clone(), tag.clone(), 0))
        }
        child(
            ui,
            Rect::from_min_max(pos2(0., r.top() + 55.), pos2(w, r.bottom() - 46.)),
            "tree",
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    for (key, name, depth) in rows {
                        if key.is_empty() && name != "On My PC" {
                            ui.add_space(if name == "Tags" { 6. } else { 11. })
                        }
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::hover());
                        let y = rect.center().y;
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        if key.is_empty() {
                            label(ui.painter(), 16., y, &name, 12., true, p.dim);
                            if name == "Tags" && self.index.tags.is_empty() {
                                label(
                                    ui.painter(),
                                    16.,
                                    y + 24.,
                                    "Type #tag in a note",
                                    12.,
                                    false,
                                    p.dim,
                                );
                                ui.add_space(24.)
                            }
                            if name != "On My PC"
                                && self
                                    .icons
                                    .button(ui, "plus", &name, pos2(w - 27., y), false)
                                    .clicked()
                            {
                                self.action = if name == "Tags" { "tag" } else { "smart" }.into()
                            }
                            continue;
                        }
                        let x = 36. + depth as f32 * 15.;
                        let branch = self.db.folders.iter().any(|f| f.parent == key);
                        if branch {
                            let arrow = Rect::from_center_size(pos2(x - 16., y), vec2(16., 28.));
                            if let Some(f) = self.db.folders.iter_mut().find(|f| f.id == key) {
                                label(
                                    ui.painter(),
                                    x - 20.,
                                    y,
                                    if f.closed { "›" } else { "⌄" },
                                    16.,
                                    true,
                                    p.dim,
                                );
                                if ui
                                    .interact(arrow, Id::new(("tree", &key)), Sense::click())
                                    .clicked()
                                {
                                    f.closed = !f.closed;
                                    self.change()
                                }
                            }
                        }
                        let mut hit = rect.shrink2(vec2(9., 0.));
                        if branch {
                            hit.min.x = x - 8.
                        }
                        let resp =
                            ui.interact(hit, Id::new(("folder", &key)), Sense::click_and_drag());
                        if !matches!(key.as_str(), "Notas" | "*" | "!")
                            && !key.starts_with('#')
                            && self
                                .db
                                .folders
                                .iter()
                                .any(|f| f.id == key && f.rule.is_empty())
                        {
                            resp.dnd_set_drag_payload(key.clone())
                        }
                        if let Some(source) = resp.dnd_release_payload::<String>() {
                            let dest = if key == "*" { "" } else { &key };
                            if self.db.reparent(source.as_str(), dest) {
                                self.change()
                            }
                        }
                        let selected = self.folder == key
                            || (key.starts_with('#')
                                && self.folder.split_whitespace().any(|k| k == key));
                        let fade =
                            crate::look::fade(ui.ctx(), resp.id.with("gold"), selected, 0.16);
                        if fade > 0. || resp.hovered() {
                            ui.painter().rect_filled(
                                rect.shrink2(vec2(10., 0.)),
                                7.,
                                if fade > 0. {
                                    if ui.visuals().selection.stroke.color != crate::look::GOLD {
                                        ui.visuals().selection.stroke.color.lerp_to_gamma(
                                            Color32::BLACK,
                                            if self.db.light { 0.05 } else { 0.30 },
                                        )
                                    } else if self.db.light {
                                        Color32::from_rgb(219, 170, 45)
                                    } else {
                                        Color32::from_rgb(211, 157, 35)
                                    }
                                    .gamma_multiply(fade)
                                } else {
                                    p.sel.gamma_multiply(0.45)
                                },
                            );
                        }
                        let ink = if selected { Color32::WHITE } else { p.text };
                        let smart = self
                            .db
                            .folders
                            .iter()
                            .any(|f| f.id == key && !f.rule.is_empty());
                        self.icons.paint(
                            ui.painter(),
                            if key == "!" {
                                "trash"
                            } else if key.starts_with('#') || smart {
                                "smart"
                            } else {
                                "folder"
                            },
                            pos2(x, y),
                            17.,
                            if selected {
                                ink
                            } else {
                                ui.visuals().selection.stroke.color
                            },
                        );
                        let mut clip = rect;
                        clip.max.x = (w - 40.).max(clip.min.x);
                        label(
                            &ui.painter().with_clip_rect(clip),
                            x + 17.,
                            y,
                            name,
                            14.,
                            false,
                            ink,
                        );
                        let count = self
                            .index
                            .counts
                            .get(&key)
                            .or_else(|| self.index.tags.get(&key))
                            .copied()
                            .unwrap_or(0);
                        ui.painter().text(
                            pos2(w - 21., y),
                            Align2::RIGHT_CENTER,
                            count,
                            font(13., false),
                            if selected { ink } else { p.dim },
                        );
                        if resp.clicked() {
                            self.search.clear();
                            if key.starts_with('#')
                                && ui.input(|i| i.modifiers.ctrl)
                                && self.folder.starts_with('#')
                            {
                                let mut tags = self
                                    .folder
                                    .split_whitespace()
                                    .map(str::to_owned)
                                    .collect::<Vec<_>>();
                                if selected {
                                    tags.retain(|t| t != &key)
                                } else {
                                    tags.push(key.clone())
                                }
                                self.filter(if tags.is_empty() {
                                    "*".into()
                                } else {
                                    tags.join(" ")
                                })
                            } else {
                                self.filter(key.clone())
                            }
                        }
                        if resp.secondary_clicked()
                            && !matches!(key.as_str(), "*" | "!")
                            && !key.starts_with('#')
                        {
                            self.target = key.clone();
                            self.action = "foldermenu".into()
                        }
                        if let Some(i) = resp.dnd_release_payload::<usize>()
                            && (!smart && key != "*")
                            && self.db.notes[*i].vault.is_none()
                        {
                            if key.starts_with('#') {
                                let n = &mut self.db.notes[*i];
                                let old = n.doc.clone();
                                n.doc.text.push_str(&format!(" {key}"));
                                n.checkpoint(old);
                            } else if key == "!" {
                                self.db.notes[*i].deleted = true
                            } else {
                                self.db.notes[*i].folder = key;
                                self.db.notes[*i].deleted = false
                            }
                            self.change();
                            self.filter(self.folder.clone())
                        }
                    }
                });
            },
        );
        let y = r.bottom() - 24.;
        self.icons
            .paint(ui.painter(), "plus", pos2(28., y), 16., p.text);
        label(ui.painter(), 44., y, "New Folder", 14., false, p.text);
        if ui
            .interact(
                Rect::from_min_max(pos2(8., y - 18.), r.max - vec2(46., 0.)),
                Id::new("newfolder"),
                Sense::click(),
            )
            .clicked()
        {
            self.action = "folder".into()
        }
    }
    fn list(&mut self, ui: &mut Ui, p: Palette) {
        let r = ui.max_rect();
        let x = r.left();
        let mut a = (x + 28.).max(self.caption.width() + 21.);
        if x < 5. {
            if self
                .icons
                .button(ui, "side", "Show Folders", pos2(a, r.top() + 30.), false)
                .clicked()
            {
                self.action = "side".into()
            }
            a += 34.;
        }
        for (k, l, on) in [
            ("list", "List", !self.db.grid),
            ("grid", "Gallery", self.db.grid),
        ] {
            if on && x < 5. && r.width() < self.caption.width() + 157. {
                continue;
            }
            if self
                .icons
                .button(ui, k, l, pos2(a, r.top() + 30.), on)
                .clicked()
            {
                self.db.grid = k == "grid";
                self.change()
            }
            a += 34.
        }
        if self
            .icons
            .button(
                ui,
                "trash",
                "Delete or Restore",
                pos2(r.right() - 28., r.top() + 30.),
                false,
            )
            .clicked()
        {
            self.action = "trash".into()
        }
        self.refresh();
        if self.index.rows.is_empty() {
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                "No Notes",
                font(20., false),
                p.dim,
            );
        }
        child(
            ui,
            Rect::from_min_max(pos2(x, r.top() + 55.), r.max),
            "rows",
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ui.spacing_mut().scroll = eframe::egui::style::ScrollStyle::solid();
                ui.spacing_mut().scroll.bar_width = 6.;
                ui.spacing_mut().scroll.bar_inner_margin = 2.;
                ui.spacing_mut().scroll.bar_outer_margin = 2.;
                ScrollArea::vertical()
                    .scroll_bar_visibility(
                        eframe::egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                    )
                    .id_salt(&self.folder)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let origin = ui.cursor().min;
                        let width = ui.available_width();
                        let h = if self.db.grid { 146. } else { 62. };
                        ui.set_min_height(self.index.height);
                        let y0 = ui.clip_rect().top() - origin.y;
                        let first = self.index.rows.partition_point(|r| r.top + h < y0);
                        for k in first..self.index.rows.len() {
                            let index::Row {
                                idx: i,
                                top,
                                group,
                                days,
                            } = self.index.rows[k];
                            let y = origin.y + top;
                            if y > ui.clip_rect().bottom() + 36. {
                                break;
                            }
                            if !group.is_empty() {
                                label(ui.painter(), x + 17., y - 23., group, 13., true, p.dim);
                                ui.painter().hline(
                                    x..=x + width,
                                    y - 7.,
                                    Stroke::new(1.0_f32, p.line),
                                );
                            }
                            let row = Rect::from_min_size(pos2(x, y), vec2(width, h));
                            if !ui.is_rect_visible(row) {
                                continue;
                            }
                            let n = &self.db.notes[i];
                            let dt = date(n.time);
                            let resp =
                                ui.interact(row, Id::new(("note", &n.id)), Sense::click_and_drag());
                            resp.dnd_set_drag_payload(i);
                            let card = row.shrink2(vec2(10., if self.db.grid { 4. } else { 0. }));
                            let fade = crate::look::fade(
                                ui.ctx(),
                                resp.id.with("selected"),
                                i == self.idx,
                                0.15,
                            );
                            let hover = crate::look::fade(
                                ui.ctx(),
                                resp.id.with("hover"),
                                resp.hovered(),
                                0.12,
                            );
                            if fade > 0. || hover > 0. || self.db.grid {
                                ui.painter().rect_filled(
                                    card,
                                    7.,
                                    p.sel.gamma_multiply(
                                        fade.max(0.32 * hover).max(if self.db.grid {
                                            0.25
                                        } else {
                                            0.
                                        }),
                                    ),
                                );
                            } else {
                                ui.painter().hline(
                                    x + 25.0..=r.right() - 24.,
                                    row.bottom(),
                                    Stroke::new(1.0_f32, p.line),
                                );
                            }
                            let mut painter = ui.painter().with_clip_rect(card.shrink(5.));
                            if self.db.grid
                                && let Some((key, _)) = n.doc.files.first()
                            {
                                self.thumb_used.insert(key.clone(), self.frames);
                                if !self.thumbs.contains_key(key)
                                    && self.thumbs.len() < 32
                                    && let Some(tx) = &self.thumb_tx
                                {
                                    self.thumbs.insert(key.clone(), None);
                                    let _ =
                                        tx.send((key.clone(), self.dir.join("Adjuntos").join(key)));
                                }
                                if let Some(Some(tex)) = self.thumbs.get(key) {
                                    let size = tex.size_vec2()
                                        * (68. / tex.size_vec2().x).min(70. / tex.size_vec2().y);
                                    let dest = Rect::from_center_size(
                                        card.right_center() - vec2(43., 0.),
                                        size,
                                    );
                                    painter.image(
                                        tex.id(),
                                        dest,
                                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                        Color32::WHITE,
                                    );
                                    let mut clip = card.shrink(6.);
                                    clip.max.x = dest.left() - 8.;
                                    painter = painter.with_clip_rect(clip);
                                }
                            }
                            let y = card.top() + 21.;
                            let title = n.title().chars().take(80).collect::<String>();
                            let mut job = text::LayoutJob::simple(
                                title,
                                font(15., true),
                                p.text,
                                (painter.clip_rect().right() - x - 32.).max(40.),
                            );
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            let title = ui.fonts(|f| f.layout_job(job));
                            painter.galley(pos2(x + 25., y - 10.), title, p.text);
                            let stamp = dt.format(if days == 0 { "%H:%M" } else { "%-m/%-d/%y" });
                            let mut lines =
                                n.doc.text.lines().skip(1).filter(|s| !s.trim().is_empty());
                            let preview = if n.vault.is_some() {
                                "Password protected".to_owned()
                            } else if self.db.grid {
                                lines
                                    .next()
                                    .unwrap_or("")
                                    .chars()
                                    .take(90)
                                    .collect::<String>()
                            } else {
                                n.doc
                                    .text
                                    .lines()
                                    .skip(1)
                                    .take(4)
                                    .flat_map(|l| {
                                        l.trim_start_matches(['•', ' ']).chars().chain([' '])
                                    })
                                    .take(90)
                                    .collect()
                            };
                            let text =
                                format!("{stamp}   {}", preview.trim_start_matches(['•', ' ']));
                            let mut job = text::LayoutJob::simple(
                                text,
                                font(13., false),
                                p.dim,
                                (painter.clip_rect().right() - x - 32.).max(40.),
                            );
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            let gal = ui.fonts(|f| f.layout_job(job));
                            painter
                                .with_clip_rect(Rect::from_min_size(
                                    pos2(x + 25., y + 12.),
                                    vec2(card.width(), 18.),
                                ))
                                .galley(pos2(x + 25., y + 12.), gal, p.dim);
                            if self.db.grid {
                                for (k, s) in lines.take(3).enumerate() {
                                    label(
                                        &painter,
                                        x + 25.,
                                        y + 43. + k as f32 * 19.,
                                        s.chars().take(85).collect::<String>(),
                                        13.,
                                        false,
                                        p.dim,
                                    )
                                }
                            }
                            if resp.clicked() || resp.secondary_clicked() {
                                self.select(i);
                                self.narrow = false;
                                if resp.secondary_clicked() {
                                    self.action = "more".into()
                                }
                            }
                        }
                    });
            },
        );
    }
    fn editor(&mut self, ui: &mut Ui, p: Palette) {
        let r = ui.max_rect();
        let x = r.left();
        let mut scroll = false;
        if let Some(n) = self
            .private_view
            .as_mut()
            .or_else(|| self.db.notes.get_mut(self.idx))
        {
            let uid = n.id.clone();
            let dt = date(n.time);
            let locked = n.vault.is_some();
            let area = document_scroll(ui, r.with_min_y(r.top() + 55.))
                .id_salt(&uid)
                .auto_shrink(false);
            let area = if self.perf.start.is_some() {
                area.vertical_scroll_offset(self.frames as f32 * 22.)
            } else if self.test
                && matches!(
                    std::env::args().nth(2).as_deref(),
                    Some("scroll" | "scrollhover")
                )
            {
                if self.frames == 1 {
                    n.doc
                        .text
                        .push_str(&"\nSample text for scrolling".repeat(80));
                }
                area.vertical_scroll_offset(230.)
            } else {
                area
            };
            let out = area.show(ui, |ui| {
                if let Some(t) = self.selected_at
                    && ui.ctx().style().animation_time > 0.
                {
                    let u = (t.elapsed().as_secs_f32() / 0.14).min(1.);
                    if u < 1. {
                        let tail = (1. - u).powi(3);
                        ui.set_opacity(1. - 0.65 * tail);
                        ui.add_space((tail * 6.).round());
                        ui.ctx().request_repaint();
                    }
                }
                if locked {
                    ui.add_space((r.height() * 0.5 - 40.).max(66.));
                    ui.vertical_centered(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.), Sense::hover());
                        self.icons.paint(
                            ui.painter(),
                            "lock",
                            rect.center(),
                            42.,
                            ui.visuals().selection.stroke.color,
                        );
                        ui.add_space(9.);
                        ui.label(
                            RichText::new("Locked Note")
                                .font(font(18., true))
                                .color(p.text),
                        );
                        ui.add_space(9.);
                        if ui
                            .add_sized(
                                [146., 32.],
                                Button::new(RichText::new("Unlock Note").font(font(14., false)))
                                    .corner_radius(10.),
                            )
                            .clicked()
                        {
                            self.action = "unlock".into()
                        }
                    });
                    return;
                }
                ui.add_space(62.);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(dt.format("%B %-d, %Y at %-I:%M %p").to_string())
                            .size(12.5)
                            .color(p.dim),
                    );
                });
                Frame::NONE
                    .inner_margin(Margin::symmetric(27, 0))
                    .show(ui, |ui| {
                        ui.add_space(3.);
                        let id = Id::new(("edit", &uid));
                        if self.refocus {
                            ui.memory_mut(|m| m.request_focus(id));
                            self.refocus = false
                        }
                        if self.force_cursor {
                            select_range(ui.ctx(), id, self.cursor);
                            self.force_cursor = false
                        }
                        let old_cursor = self.cursor;
                        let old = ui
                            .input(|i| {
                                i.events.iter().any(|e| {
                                    matches!(
                                        e,
                                        Event::Text(_)
                                            | Event::Paste(_)
                                            | Event::Cut
                                            | Event::Key { .. }
                                            | Event::PointerButton { .. }
                                            | Event::Ime(_)
                                            | Event::Touch { .. }
                                    )
                                })
                            })
                            .then(|| n.doc.clone());
                        if !self.rich.folded.is_empty()
                            && ui.memory(|m| m.has_focus(id))
                            && ui.input(|i| {
                                i.events.iter().any(|e| {
                                    matches!(
                                        e,
                                        Event::Text(_)
                                            | Event::Paste(_)
                                            | Event::Cut
                                            | Event::Key { pressed: true, .. }
                                    )
                                })
                            })
                        {
                            self.rich.folded.clear()
                        }
                        self.rich
                            .prepare(&n.doc, &self.thumbs, ui.available_width(), self.zoom);
                        let styles = &n.doc.styles;
                        let mut lay = |ui: &Ui, s: &str, w: f32| {
                            self.rich.shape(ui, s, w, styles, p, self.zoom)
                        };
                        let ed = text_geometry::editor(
                            ui,
                            TextEdit::multiline(&mut n.doc.text)
                                .id(id)
                                .frame(false)
                                .margin(0)
                                .desired_rows(1)
                                .desired_width(f32::INFINITY)
                                .interactive(!n.deleted)
                                .layouter(&mut lay),
                            !n.deleted,
                            false,
                        );
                        if n.doc.text.is_empty() && n.doc.blocks.is_empty() {
                            ui.painter().with_clip_rect(ed.text_clip_rect).text(
                                ed.galley_pos + vec2(2., 3. * self.zoom),
                                Align2::LEFT_TOP,
                                "New Note",
                                font(23. * self.zoom, true),
                                p.dim,
                            );
                        }
                        self.rich.headings(ui, &ed, &n.doc.styles, p);
                        for (k, (y, h)) in &self.rich.positions {
                            if k.starts_with("quote-") {
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        ed.galley_pos + vec2(3. * self.zoom, *y),
                                        vec2(3. * self.zoom, *h),
                                    ),
                                    1.,
                                    p.dim,
                                );
                            }
                        }
                        if !n.deleted {
                            ed.response.context_menu(|ui| {
                                ui.set_min_width(170.);
                                for (label, k) in [
                                    ("Undo", "undo"),
                                    ("Redo", "redo"),
                                    ("Cut", "cut"),
                                    ("Copy", "copy"),
                                    ("Paste", "paste"),
                                    ("Select All", "selectall"),
                                    ("Format…", "Aa"),
                                    ("Add Link…", "link"),
                                    ("Add Table", "table"),
                                ] {
                                    if ui.selectable_label(false, label).clicked() {
                                        self.action = k.into();
                                        ui.close_menu()
                                    }
                                }
                            });
                        }
                        if let Some(range) = ed.cursor_range {
                            let [a, b] = range.sorted_cursors();
                            self.cursor = [a.ccursor.index, b.ccursor.index]
                        }
                        if ed.response.changed()
                            && let Some(old) = &old
                        {
                            n.doc.track(&old.text);
                            if self.cursor[0] == self.cursor[1] {
                                let k = byte(&n.doc.text, self.cursor[0]);
                                let enter = old.text.len() + 1 == n.doc.text.len()
                                    && n.doc.text[..k].ends_with('\n');
                                if enter {
                                    self.rich.pending.retain(|tag| {
                                        !matches!(tag.as_str(), "h1" | "h2" | "h3" | "body" | "pre")
                                    })
                                }
                                if !self.rich.pending.is_empty()
                                    && k > byte(&old.text, old_cursor[0])
                                {
                                    let a = byte(&old.text, old_cursor[0]);
                                    if a < k && n.doc.text.is_char_boundary(a) {
                                        for tag in &self.rich.pending {
                                            if let Some((_, end, _)) = n
                                                .doc
                                                .styles
                                                .iter_mut()
                                                .find(|(_, b, t)| *b == a && t == tag)
                                            {
                                                *end = k
                                            } else {
                                                n.doc.styles.push((a, k, tag.clone()))
                                            }
                                        }
                                    }
                                }
                                let change = rich::auto_prefix(&n.doc.text, k, enter);
                                if n.doc.text[..k].ends_with(">>")
                                    && old.text.len() + 1 == n.doc.text.len()
                                {
                                    self.cursor =
                                        [self.cursor[0].saturating_sub(2), self.cursor[0]];
                                    self.action = "link".into();
                                }
                                if let Some((a, prefix)) = change {
                                    let orig = n.doc.text.clone();
                                    n.doc.text.replace_range(a..k, &prefix);
                                    n.doc.track(&orig);
                                    self.cursor =
                                        [orig[..a].chars().count() + prefix.chars().count(); 2];
                                    self.force_cursor = true;
                                    ui.ctx().request_repaint();
                                }
                            }
                        }
                        for ri in
                            rich::visible_rows(&ed.galley, ui.clip_rect(), ed.galley_pos.y, 32.)
                        {
                            let row = &ed.galley.rows[ri];
                            let first = self.rich.row_chars[ri];
                            if row.rect.height() <= 0.
                                || (ri > 0 && !ed.galley.rows[ri - 1].ends_with_newline)
                            {
                                continue;
                            }
                            let Some(g) = row.glyphs.first().filter(|g| matches!(g.chr, '●' | '○'))
                            else {
                                continue;
                            };
                            let after_marker = 1 + row
                                .glyphs
                                .iter()
                                .skip(1)
                                .take(2)
                                .take_while(|g| g.chr == ' ')
                                .count();
                            let label_x = row.glyphs.get(after_marker).map_or_else(
                                || {
                                    row.glyphs
                                        .last()
                                        .map_or(0., |last| last.pos.x + last.advance_width)
                                },
                                |g| g.pos.x,
                            );
                            let center = ed.galley_pos
                                + vec2(
                                    (label_x - 21. * self.zoom).max(9. * self.zoom),
                                    row.rect.center().y,
                                );
                            let hit = Rect::from_center_size(center, Vec2::splat(22. * self.zoom));
                            if !ui.is_rect_visible(hit) {
                                continue;
                            }
                            if self.cursor[0] == self.cursor[1]
                                && (first..first + after_marker).contains(&self.cursor[0])
                                && ed.response.has_focus()
                                && ui.input(|i| {
                                    i.pointer.primary_clicked()
                                        && i.pointer
                                            .interact_pos()
                                            .is_some_and(|p| !hit.contains(p))
                                })
                            {
                                self.cursor = [first + after_marker; 2];
                                select_range(ui.ctx(), id, self.cursor);
                                ui.ctx().request_repaint();
                            }
                            let task = id.with(("task", ri));
                            let mut checked = g.chr == '●';
                            let mut pressed = false;
                            let mut hover = false;
                            if !n.deleted {
                                let resp = ui
                                    .interact(hit, task, Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                pressed = resp.is_pointer_button_down_on();
                                hover = resp.hovered();
                                if hover || pressed {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
                                }
                                if resp.clicked() {
                                    let a = byte(&n.doc.text, first);
                                    if n.doc.text[a..].starts_with(g.chr) {
                                        checked = !checked;
                                        n.doc.text.replace_range(
                                            a..a + 3,
                                            if checked { "●" } else { "○" },
                                        );
                                        ui.memory_mut(|m| m.surrender_focus(id));
                                        self.force_cursor = false;
                                        self.refocus = false;
                                        self.cursor = old_cursor;
                                        ui.ctx().request_repaint();
                                    }
                                }
                            }
                            let painter = ui.painter();
                            let scale = self.zoom
                                * (1.
                                    - 0.2
                                        * spring(
                                            ui.ctx(),
                                            task.with("press"),
                                            pressed,
                                            if pressed { 0.075 } else { 0.36 },
                                        ));
                            let progress =
                                spring(ui.ctx(), task.with("tick"), checked, 0.35).max(0.);
                            let fill = fade(ui.ctx(), task.with("fill"), checked, 0.16);
                            let edge = fade(ui.ctx(), task.with("edge"), hover || checked, 0.16);
                            let tint = ui.visuals().selection.stroke.color;
                            painter.circle_stroke(
                                center,
                                8.5 * scale,
                                Stroke::new(
                                    scale,
                                    Color32::from_rgb(166, 166, 171).lerp_to_gamma(tint, edge),
                                ),
                            );
                            if fill > 0. {
                                painter.circle_filled(
                                    center,
                                    9. * scale,
                                    tint.gamma_multiply(fill),
                                );
                            }
                            if progress > 0. {
                                self.icons.paint(
                                    painter,
                                    "tick",
                                    center,
                                    16. * scale * progress,
                                    Color32::WHITE.gamma_multiply(progress.min(1.)),
                                )
                            }
                        }
                        if ed.response.clicked() {
                            self.rich.pending.clear();
                            self.rich.cell = None;
                        }
                        if ed.response.clicked()
                            && !n.deleted
                            && let Some(pos) = ed.response.interact_pointer_pos()
                        {
                            let k = ed.galley.cursor_from_pos(pos - ed.galley_pos).ccursor.index;
                            let a = byte(&n.doc.text, k);

                            if ui.input(|i| i.modifiers.ctrl) {
                                let start = n.doc.text[..a]
                                    .char_indices()
                                    .rev()
                                    .find(|(_, c)| c.is_whitespace())
                                    .map_or(0, |(i, c)| i + c.len_utf8());
                                let link = n.doc.styles.iter().find_map(|(l, r, s)| {
                                    if *l <= a && a < *r {
                                        s.strip_prefix("url:")
                                    } else {
                                        None
                                    }
                                });
                                if let Some(word) =
                                    link.or_else(|| n.doc.text[start..].split_whitespace().next())
                                    && let Ok(url) = url::Url::parse(word)
                                    && matches!(url.scheme(), "http" | "https")
                                {
                                    ui.ctx().open_url(OpenUrl::new_tab(url.to_string()))
                                }
                                if let Some((_, _, style)) =
                                    n.doc.styles.iter().find(|(l, r, style)| {
                                        *l <= a && a < *r && style.starts_with("note:")
                                    })
                                {
                                    self.target = style[5..].into();
                                    self.action = "follow_id".into()
                                } else if let Some(start) = n.doc.text[..a].rfind("[[")
                                    && let Some(end) = n.doc.text[start + 2..].find("]]")
                                    && start + 2 + end >= a
                                {
                                    self.target = n.doc.text[start + 2..start + 2 + end].to_owned();
                                    self.action = "follow".into()
                                }
                            }
                        }
                        if !n.deleted {
                            for (at, key) in &mut n.doc.blocks {
                                let Some(&(offset, _)) = self.rich.positions.get(key) else {
                                    continue;
                                };
                                let c = ed.galley_pos + vec2(-10., offset + 18.);
                                let hit = Rect::from_center_size(c, vec2(18., 30.));
                                let drag = ui
                                    .interact(hit, id.with(("move", key.as_str())), Sense::drag())
                                    .on_hover_cursor(CursorIcon::Grab)
                                    .on_hover_text("Drag to another paragraph");
                                if ui.is_rect_visible(hit) {
                                    for x in [-2., 2.] {
                                        for y in [-4., 0., 4.] {
                                            ui.painter().circle_filled(
                                                c + vec2(x, y),
                                                1.25,
                                                if drag.hovered() {
                                                    ui.visuals().selection.stroke.color
                                                } else {
                                                    p.dim
                                                },
                                            );
                                        }
                                    }
                                }
                                if (drag.dragged() || drag.drag_stopped())
                                    && let Some(pt) = ui.input(|i| i.pointer.latest_pos())
                                {
                                    let cursor = ed.galley.cursor_from_pos(pt - ed.galley_pos);
                                    let k = byte(&n.doc.text, cursor.ccursor.index);
                                    let end = n.doc.text[k..]
                                        .find('\n')
                                        .map_or(n.doc.text.len(), |i| k + i);
                                    let row = ed
                                        .galley
                                        .from_ccursor(eframe::egui::text::CCursor::new(
                                            n.doc.text[..end].chars().count(),
                                        ))
                                        .rcursor
                                        .row;
                                    if let Some(r) = ed.galley.rows.get(row) {
                                        let y = ed.galley_pos.y + r.rect.bottom();
                                        ui.ctx().debug_painter().hline(
                                            ed.galley_pos.x..=ui.max_rect().right(),
                                            y,
                                            (2., ui.visuals().selection.stroke.color),
                                        );
                                    }
                                    if drag.drag_stopped() {
                                        *at = end;
                                    }
                                }
                            }
                        }
                        table::draw(ui, n, &mut self.rich, p, self.zoom, ed.galley_pos);
                        let mut removed_card = None;
                        for (key, url, title) in &n.doc.cards {
                            if let Some(mut slot) =
                                rich::container(ui, &self.rich, key, ed.galley_pos)
                            {
                                let width = slot.available_width().min(435.);
                                let (r, resp) =
                                    slot.allocate_exact_size(vec2(width, 82.), Sense::click());
                                let painter = slot.painter_at(r);
                                painter.rect(
                                    r,
                                    12.,
                                    p.line.gamma_multiply(0.56),
                                    Stroke::new(1.0_f32, p.line),
                                    StrokeKind::Inside,
                                );
                                self.icons.paint(
                                    &painter,
                                    "link",
                                    r.left_center() + vec2(30., 0.),
                                    25.,
                                    ui.visuals().selection.stroke.color,
                                );
                                label(
                                    &painter,
                                    r.left() + 59.,
                                    r.top() + 29.,
                                    title,
                                    16.,
                                    true,
                                    p.text,
                                );
                                label(
                                    &painter,
                                    r.left() + 59.,
                                    r.top() + 53.,
                                    url,
                                    13.,
                                    false,
                                    p.dim,
                                );
                                if resp.clicked()
                                    && let Ok(link) = url::Url::parse(url)
                                    && matches!(link.scheme(), "https" | "http")
                                {
                                    slot.ctx().open_url(OpenUrl::new_tab(url))
                                }
                                resp.context_menu(|ui| {
                                    if ui.button("Copy Link").clicked() {
                                        ui.ctx().copy_text(url.clone());
                                        ui.close_menu()
                                    }
                                    if !n.deleted && ui.button("Remove Card").clicked() {
                                        removed_card = Some(key.clone());
                                        ui.close_menu()
                                    }
                                });
                            }
                        }
                        if let Some(k) = removed_card {
                            n.doc.blocks.retain(|(_, key)| key != &k);
                            n.doc.cards.retain(|(key, _, _)| key != &k)
                        }

                        let mut remove = None;
                        for (idx, (key, name)) in n.doc.files.iter().enumerate() {
                            let mut slot = rich::container(ui, &self.rich, key, ed.galley_pos);
                            if slot.is_none() && n.doc.blocks.iter().any(|(_, k)| k == key) {
                                continue;
                            }
                            let ui = slot.as_mut().unwrap_or(ui);
                            if let Some(ext) = windows_io::media(name) {
                                if self
                                    .player
                                    .as_ref()
                                    .is_some_and(|p| p.inline && p.key == *key)
                                {
                                    let p = self.player.as_mut().unwrap();
                                    let top = ui.cursor().top();
                                    let keep = p.controls(ui);
                                    let video = ui.cursor().top() - top > 68.;
                                    if !keep {
                                        self.player = None;
                                    }
                                    if video && keep && self.rich.video.as_ref() != Some(key) {
                                        self.rich.video = Some(key.clone());
                                        ui.ctx().request_repaint();
                                    }
                                } else if windows_io::play_button(ui) {
                                    match windows_io::Player::attachment(
                                        self.hwnd,
                                        key,
                                        self.dir.join("Adjuntos").join(key),
                                        ext,
                                    ) {
                                        Ok(mut player) => {
                                            player.inline = true;
                                            self.player = Some(player);
                                            ui.ctx().request_repaint();
                                        }
                                        Err(e) => {
                                            self.msg = e;
                                            self.toast = Some(Instant::now())
                                        }
                                    }
                                }
                            }
                            if self.rich.video.as_ref() == Some(key)
                                && self.player.as_ref().is_none_or(|p| p.key != *key)
                            {
                                self.rich.video = None;
                                ui.ctx().request_repaint();
                            }
                            if ui.clip_rect().is_positive()
                                && matches!(
                                    name.rsplit('.')
                                        .next()
                                        .unwrap_or("")
                                        .to_ascii_lowercase()
                                        .as_str(),
                                    "jpeg" | "jpg" | "png" | "webp" | "gif" | "pdf"
                                )
                            {
                                self.thumb_used.insert(key.clone(), self.frames);
                                if !self.thumbs.contains_key(key)
                                    && let Some(tx) = &self.thumb_tx
                                {
                                    self.thumbs.insert(key.clone(), None);
                                    let _ =
                                        tx.send((key.clone(), self.dir.join("Adjuntos").join(key)));
                                }
                                if let Some(Some(t)) = self.thumbs.get(key) {
                                    let size = t.size_vec2()
                                        * n.doc.image_scale(
                                            key,
                                            t.size_vec2().x,
                                            ui.available_width(),
                                        );
                                    let image = ui.add(
                                        Image::new((t.id(), size))
                                            .corner_radius(6.)
                                            .sense(Sense::click()),
                                    );
                                    if !n.deleted {
                                        let rect = image.rect;
                                        let handle = Rect::from_center_size(
                                            rect.right_bottom() - vec2(8., 8.),
                                            Vec2::splat(18.),
                                        );
                                        let drag = ui
                                            .interact(
                                                handle,
                                                ui.id().with(("size", key)),
                                                Sense::click_and_drag(),
                                            )
                                            .on_hover_cursor(CursorIcon::ResizeNwSe)
                                            .on_hover_text(
                                                "Drag to resize · Double-click to reset",
                                            );
                                        if image.hovered() || drag.hovered() || drag.dragged() {
                                            ui.painter().circle_filled(
                                                handle.center(),
                                                5.,
                                                Color32::WHITE,
                                            );
                                            ui.painter().circle_stroke(
                                                handle.center(),
                                                5.,
                                                (1.5, ui.visuals().selection.stroke.color),
                                            );
                                        }
                                        if drag.double_clicked() {
                                            n.doc.widths.remove(key);
                                        } else if (drag.dragged() || drag.drag_stopped())
                                            && let Some(pt) = ui.input(|i| i.pointer.latest_pos())
                                        {
                                            let width = (pt.x - rect.left() + 8.)
                                                .max(40.)
                                                .min(ui.available_width().max(40.));
                                            ui.painter().rect_stroke(
                                                Rect::from_min_size(
                                                    rect.min,
                                                    size * (width / size.x),
                                                ),
                                                6.,
                                                (1.5, ui.visuals().selection.stroke.color),
                                                StrokeKind::Inside,
                                            );
                                            if drag.drag_stopped() {
                                                n.doc.widths.insert(key.clone(), width as u32);
                                            }
                                        }
                                    }
                                    if image.clicked() {
                                        self.target = key.clone();
                                        self.action = "view".into()
                                    }
                                }
                            }
                            ui.horizontal(|ui| {
                                if ui.link(name).clicked() {
                                    self.target = key.clone();
                                    self.action = "view".into()
                                }
                                if !n.deleted && ui.small_button("Remove").clicked() {
                                    remove = Some(idx)
                                }
                                if ui.small_button("Save Copy…").clicked()
                                    && let Some(path) =
                                        rfd::FileDialog::new().set_file_name(name).save_file()
                                    && let Err(e) = safe_copy(&self.dir, key, &path)
                                {
                                    self.msg = e.to_string();
                                    self.toast = Some(Instant::now())
                                }
                            });
                        }
                        if let Some(idx) = remove {
                            let (key, _) = n.doc.files.remove(idx);
                            n.doc.widths.remove(&key);
                            n.doc.blocks.retain(|(_, k)| k != &key);
                        }
                        if let Some(old) = old
                            && n.doc != old
                        {
                            self.rich
                                .record(old.clone(), old_cursor, ed.response.changed());
                            n.checkpoint(old);
                            if let Some(session) = &mut self.private_edit {
                                session.changed = Some(Instant::now())
                            } else {
                                self.index.invalid = true;
                                self.dirty = Some(Instant::now())
                            }
                        } else if ed.response.changed() {
                            n.time = now();
                            if let Some(session) = &mut self.private_edit {
                                session.changed = Some(Instant::now())
                            } else {
                                self.index.invalid = true;
                                self.dirty = Some(Instant::now())
                            }
                        }
                        let free = ui.available_width();
                        if ui
                            .allocate_response(vec2(free, 160.), Sense::click())
                            .clicked()
                        {
                            self.cursor = [n.doc.text.chars().count(); 2];
                            self.force_cursor = true;
                            ui.ctx().request_repaint()
                        }
                    });
            });
            if let Some(w) = &mut self.wheel {
                w.position = out.state.offset.y;
            }
            scroll = out.state.offset.y > 3.;
        }

        let left = x.max(self.caption.width());
        let available = r.right() - left;
        let sw = if available > 680. {
            (available * 0.20).min(210.)
        } else {
            0.
        };
        let w = available - if sw > 0. { sw + 14. } else { 0. };
        let mut tools = vec![
            ("Aa", "Format"),
            ("check", "Checklist"),
            ("table", "Table"),
            ("clip", "Attach"),
            ("link", "Link"),
            ("mic", "Record Audio"),
            ("draw", "Draw"),
        ];

        let mut right = vec![
            if self.private_edit.is_some() {
                ("lock", "Lock Again")
            } else {
                ("pin", "Pin")
            },
            ("share", "Export"),
            ("more", "More Options"),
        ];
        if w < 485. {
            right.drain(..2);
        }
        let len = |n: usize| 34. * n as f32 + 8.;
        while len(tools.len()) + len(right.len()) + 136. > w && tools.len() > 1 {
            tools.pop();
        }
        let gap = 14.;
        let mut a = left + 16.;
        let first = if ui.ctx().screen_rect().width() <= 660. {
            ("list", "Show Notes")
        } else {
            ("focus", "Focus")
        };
        for (gi, group) in [vec![first, ("new", "New Note")], tools, right]
            .into_iter()
            .enumerate()
        {
            let width = len(group.len());
            let pill = Rect::from_min_size(pos2(a, r.top() + 12.), vec2(width, 36.));
            caption::control(pill);
            let pressed = ui.input(|i| {
                i.pointer.primary_down()
                    && i.pointer.interact_pos().is_some_and(|pt| pill.contains(pt))
            });
            let amount = spring(
                ui.ctx(),
                Id::new(("pill", gi)),
                pressed,
                if pressed { 0.08 } else { 0.32 },
            );
            let pill = pill.shrink2(pill.size() * 0.0135 * amount);
            if scroll && let Some(b) = self.blur {
                b.paint(ui, pill)
            }
            let paint = ui.painter();
            if self.db.light {
                paint.rect_filled(
                    pill.translate(vec2(0., 2.)).expand(1.),
                    19.,
                    Color32::from_black_alpha(9),
                );
            }
            paint.rect(
                pill,
                18.,
                p.glass,
                Stroke::new(1.0_f32, p.line),
                StrokeKind::Inside,
            );
            for (j, (k, l)) in group.iter().enumerate() {
                if self.private_edit.is_none()
                    && self
                        .db
                        .notes
                        .get(self.idx)
                        .is_some_and(|n| n.vault.is_some())
                    && !matches!(*k, "new" | "focus" | "more" | "list")
                {
                    self.icons.paint(
                        ui.painter(),
                        k,
                        pos2(a + 21. + 34. * j as f32, r.top() + 30.),
                        19.,
                        p.text.gamma_multiply(0.35),
                    );
                    continue;
                }
                let on = self.dialog == *k
                    || match *k {
                        "focus" => self.focus,
                        "pin" => self.db.notes.get(self.idx).is_some_and(|n| n.pin),
                        "mic" => self.voice.active,
                        _ => false,
                    };
                if self
                    .icons
                    .button(ui, k, l, pos2(a + 21. + 34. * j as f32, r.top() + 30.), on)
                    .clicked()
                {
                    if matches!(*k, "Aa" | "more" | "share") {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(
                                Id::new("popup_anchor"),
                                pos2(a + 21. + 34. * j as f32, pill.bottom()),
                            )
                        })
                    }
                    self.action = if *k == "lock" {
                        "relock".into()
                    } else {
                        k.to_string()
                    }
                }
            }
            a += width + gap;
        }
        let a = r.right() - sw - 16.;
        if sw > 0. {
            let pill = Rect::from_min_size(pos2(a, r.top() + 12.), vec2(sw, 36.));
            caption::control(pill);
            if scroll && let Some(b) = self.blur {
                b.paint(ui, pill);
            }
            let paint = ui.painter();
            paint.rect(
                pill,
                18.,
                p.glass,
                Stroke::new(1.0_f32, p.line),
                StrokeKind::Inside,
            );
            self.icons
                .paint(paint, "search", pos2(a + 18., r.top() + 30.), 16., p.dim);
            let resp = ui.put(
                Rect::from_min_size(pos2(a + 31., r.top() + 18.), vec2(sw - 39., 24.)),
                TextEdit::singleline(&mut self.search)
                    .hint_text("Search")
                    .frame(false)
                    .margin(1),
            );
            if self.search_focus {
                resp.request_focus();
                self.search_focus = false
            }
            if resp.changed() {
                self.filter(self.folder.clone())
            }
        }
    }
}

fn safe_copy(dir: &std::path::Path, key: &str, path: &std::path::Path) -> std::io::Result<()> {
    if path.exists() && path.canonicalize()?.starts_with(dir.canonicalize()?) {
        return Err(std::io::Error::other("Choose another destination."));
    }
    let data = fs::read(dir.join("Adjuntos").join(key))?;
    atomic(path, &data)
}
