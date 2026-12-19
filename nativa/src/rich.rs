use super::*;
use panels::byte;
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Default)]
pub struct Rich {
    pub dimensions: std::collections::HashMap<String, Vec2>,
    pub video: Option<String>,
    pub blocks: Vec<(usize, String, u32)>,
    pub positions: std::collections::HashMap<String, (f32, f32)>,
    pub folded: BTreeSet<usize>,
    pub row_chars: Vec<usize>,
    headings_index: Vec<(usize, usize)>,
    painted: std::ops::Range<usize>,
    cache: Option<(u64, Arc<Galley>)>,
    pub pending: Vec<String>,
    pub history: Vec<(Doc, [usize; 2])>,
    pub redo: Vec<(Doc, [usize; 2])>,
    last: Option<Instant>,
    pub cell: Option<(usize, usize, usize)>,
    pub table_menu: bool,
}
pub fn visible_rows(g: &Galley, clip: Rect, origin: f32, padding: f32) -> std::ops::Range<usize> {
    let top = clip.top() - origin - padding;
    let bottom = clip.bottom() - origin + padding;
    let start = g.rows.partition_point(|r| r.max_y() < top);
    let end = g.rows.partition_point(|r| r.min_y() <= bottom);
    start..end.max(start)
}

fn paint_window(g: &mut Arc<Galley>, ui: &Ui, painted: &mut std::ops::Range<usize>) {
    let y = ui.cursor().min.y;
    let clip = ui.clip_rect();
    let visible = visible_rows(g, clip, y, 64.);
    if painted.start <= visible.start && painted.end >= visible.end && painted.start < painted.end {
        return;
    }
    let next = visible_rows(g, clip, y, clip.height().clamp(320., 1400.));
    Arc::make_mut(g).update_paint_window(painted.clone(), next.clone());
    *painted = next;
}
#[derive(Default)]
pub struct PlainLayout {
    cache: Option<(u64, Arc<Galley>)>,
    painted: std::ops::Range<usize>,
}
impl PlainLayout {
    pub fn shape(&mut self, ui: &Ui, s: &str, w: f32, z: f32, color: Color32) -> Arc<Galley> {
        let key = eframe::egui::util::hash((
            s,
            w.to_bits(),
            z.to_bits(),
            color,
            ui.ctx().pixels_per_point().to_bits(),
            ui.fonts(|f| Arc::as_ptr(&f.texture_atlas()) as usize),
        ));
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            self.cache = None;
            self.painted = 0..0;
            let job = text::LayoutJob::simple(s.to_owned(), FontId::monospace(16. * z), color, w);
            self.cache = Some((key, ui.fonts(|f| f.editor_layout(job))));
        }
        let g = &mut self.cache.as_mut().unwrap().1;
        paint_window(g, ui, &mut self.painted);
        g.clone()
    }
}
impl Rich {
    pub fn release_layout(&mut self) {
        self.cache = None;
        self.row_chars = Vec::new();
        self.headings_index = Vec::new();
    }

    #[cfg(test)]
    pub fn test_task(&self) -> &eframe::egui::epaint::text::Row {
        &self.cache.as_ref().unwrap().1.rows[1]
    }

    pub fn record(&mut self, old: Doc, cursor: [usize; 2], typing: bool) {
        if !typing
            || self
                .last
                .is_none_or(|t| t.elapsed() > Duration::from_millis(650))
        {
            self.history.push((old, cursor));
            if self.history.len() > 60 {
                self.history.remove(0);
            }
            let mut bytes = 0;
            for i in (0..self.history.len()).rev() {
                let d = &self.history[i].0;
                bytes += d.text.len()
                    + d.tables
                        .iter()
                        .flatten()
                        .flatten()
                        .map(|s| 24 + s.len())
                        .sum::<usize>()
                    + d.styles.iter().map(|(_, _, s)| 40 + s.len()).sum::<usize>()
                    + d.files.len() * 120;
                if bytes > 12_000_000 {
                    self.history.drain(..=i);
                    break;
                }
            }
        }
        self.last = typing.then(Instant::now);
        self.redo.clear()
    }
    pub fn step(&mut self, doc: &mut Doc, cur: &mut [usize; 2], redo: bool) -> bool {
        let (src, dst) = if redo {
            (&mut self.redo, &mut self.history)
        } else {
            (&mut self.history, &mut self.redo)
        };
        let Some((snapshot, pos)) = src.pop() else {
            return false;
        };
        dst.push((std::mem::replace(doc, snapshot), *cur));
        *cur = pos;
        self.last = None;
        self.folded.clear();
        true
    }
    pub fn prepare(
        &mut self,
        doc: &Doc,
        thumbs: &std::collections::HashMap<String, Option<TextureHandle>>,
        width: f32,
        z: f32,
    ) {
        self.blocks.clear();
        if doc.blocks.is_empty() {
            return;
        }
        for (pos, k) in &doc.blocks {
            let height = if let Some(t) = k
                .strip_prefix("table-")
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(|i| doc.tables.get(i))
            {
                32. * z.max(0.9) * t.len() as f32 + 34.
            } else if doc.cards.iter().any(|(id, _, _)| id == k) {
                96.
            } else if doc
                .files
                .iter()
                .any(|(key, name)| key == k && windows_io::media(name).is_some())
            {
                96. + if self.video.as_ref() == Some(k) {
                    width.min(560.) * 0.5625 + 10.
                } else {
                    0.
                }
            } else {
                if let Some(Some(t)) = thumbs.get(k) {
                    self.dimensions.insert(k.clone(), t.size_vec2());
                }
                self.dimensions
                    .get(k)
                    .map_or(0., |size| size.y * doc.image_scale(k, size.x, width))
                    + 52.
            };
            self.blocks.push((*pos, k.clone(), height.to_bits()));
        }
        self.blocks.sort_by_key(|b| b.0)
    }
    pub fn shape(
        &mut self,
        ui: &Ui,
        s: &str,
        w: f32,
        styles: &[(usize, usize, String)],
        p: Palette,
        z: f32,
    ) -> Arc<Galley> {
        let key = eframe::egui::util::hash((
            s,
            w.to_bits(),
            styles,
            p.text,
            ui.visuals().selection.stroke.color,
            z.to_bits(),
            ui.ctx().pixels_per_point().to_bits(),
            // UVs are valid only while egui keeps this texture atlas.
            ui.fonts(|f| Arc::as_ptr(&f.texture_atlas()) as usize),
            &self.folded,
            &self.blocks,
        ));
        if let Some((k, g)) = &mut self.cache
            && *k == key
        {
            paint_window(g, ui, &mut self.painted);
            return g.clone();
        }
        self.cache = None;
        self.painted = 0..0;
        self.headings_index.clear();
        self.row_chars.clear();
        let mut gal = layout(ui, s, w, styles, p, z);
        let g = Arc::make_mut(&mut gal);
        self.positions.clear();
        let mut anchors = self.blocks.iter().peekable();
        let mut start = 0;
        let mut shift = 0.;
        let mut hidden = 0;
        let mut first = true;
        let mut is_heading = false;
        let mut is_first_paragraph = true;
        let mut align = 0.;
        let mut bullet_index = 0usize;
        let mut initial = true;
        let mut correction = 0.;
        let ppp = ui.ctx().pixels_per_point();
        let body_height = ui.fonts(|f| f.row_height(&font(15. * z, false)));
        // Sweep block styles once. Preserve precedence for overlapping imported spans.
        let mut spans: Vec<_> = styles
            .iter()
            .enumerate()
            .filter(|(_, (_, _, k))| {
                matches!(
                    k.as_str(),
                    "h1" | "h2" | "h3" | "quote" | "align:center" | "align:right" | "align:end"
                )
            })
            .collect();
        spans.sort_unstable_by_key(|(i, s)| (s.0, *i));
        let mut spans = spans.into_iter().peekable();
        let mut active = Vec::<(usize, &(usize, usize, String))>::new();
        let mut quote = false;
        let mut chars = 0;
        for (index, row) in g.rows.iter_mut().enumerate() {
            if row.glyphs.capacity() > row.glyphs.len() + 16 {
                row.glyphs.shrink_to_fit();
            }
            self.row_chars.push(chars);
            chars += row.glyphs.len() + usize::from(row.ends_with_newline);
            if first {
                active.retain(|(_, s)| s.1 > start);
                while let Some(span) = spans.next_if(|(_, s)| s.0 <= start) {
                    if span.1.1 > start {
                        active.push(span);
                    }
                }
                active.sort_unstable_by_key(|(i, _)| *i);
                let keys = || active.iter().map(|(_, s)| s.2.as_str());
                let level = keys()
                    .find_map(|k| match k {
                        "h1" => Some(1),
                        "h2" => Some(2),
                        "h3" => Some(3),
                        _ => None,
                    })
                    .unwrap_or(0);
                if level > 0 {
                    self.headings_index.push((index, start));
                }
                quote = keys().any(|k| k == "quote");
                align = keys()
                    .find_map(|k| match k {
                        "align:center" => Some(0.5),
                        "align:right" | "align:end" => Some(1.),
                        _ => None,
                    })
                    .unwrap_or(0.);
                if level > 0 && start > 0 {
                    correction = if initial { 1.0_f32 } else { 0. };
                    initial = false
                }
                if !s[start..].starts_with('•') {
                    bullet_index = 0;
                    if level == 0 {
                        correction = 0.
                    }
                }

                is_first_paragraph = start == 0;
                is_heading = level > 0 && !(start == 0 && level == 1);
                if level > 0 && level <= hidden {
                    hidden = 0
                }
                if hidden == 0 && level > 0 && self.folded.contains(&start) {
                    hidden = level + 10
                }
            }
            let hide = hidden != 0 && hidden < 10;
            if first && !hide && quote {
                self.positions.insert(
                    format!("quote-{start}"),
                    (row.rect.top() - shift, row.rect.height()),
                );
            }
            let dx = ((w - row.rect.right()).max(0.) * align).round();
            // The CSS baseline advances by 15 × 1.45 px instead of egui's
            // rounded 22 px. Apply the correction to the whole line.
            let mut adjust = correction * z;
            if first && s[start..].starts_with('•') {
                adjust -= ((22. - 15. * 1.45) * bullet_index as f32 * z)
                    .round()
                    .min(z);
                bullet_index += 1;
            }
            g.rect.max.x = g.rect.max.x.max(row.rect.right() + dx);
            let dy = adjust
                + if is_heading {
                    15. * z
                } else if is_first_paragraph {
                    3. * z
                } else {
                    -3. * z
                };
            let h = row.rect.height();
            // CSS heading margins apply once per paragraph, including when it wraps.
            if !first && !hide && is_heading && (h - 46. * z).abs() <= 0.6 / ppp {
                shift += ((h - 26. * z) * ppp).round() / ppp;
            }
            row.rect = row.rect.translate(vec2(dx, 0.));
            let flow_bottom = row.rect.bottom() - shift;
            if hide {
                row.rect.min.y -= shift;
                row.rect.max.y = row.rect.min.y;
                row.visuals.mesh.vertices.clear();
                row.visuals.mesh.indices.clear();
                row.visuals.mesh_bounds = Rect::NOTHING;
                row.visuals.glyph_vertex_range = 0..0;
                row.visuals.glyph_index_start = 0;
                shift += h;
            } else {
                let offset = ((dy - shift) * ppp).round() / ppp;
                let empty_height = if s.is_empty() { h } else { body_height };
                text_geometry::align_line(row, vec2(dx, offset), ppp, empty_height);
            }
            for glyph in &row.glyphs {
                start += glyph.chr.len_utf8();
            }
            if row.ends_with_newline || start >= s.len() {
                let mut bottom = flow_bottom;
                while let Some((_, key, h)) = anchors.next_if(|(at, _, _)| *at <= start) {
                    if !hide && hidden <= 10 {
                        let height = f32::from_bits(*h);
                        self.positions.insert(key.clone(), (bottom, height));
                        shift -= height;
                        bottom += height;
                    }
                }
            }
            first = row.ends_with_newline;
            if first {
                start += 1;
                if hidden > 10 {
                    hidden -= 10
                }
            }
        }
        g.rect.max.y = (g.rect.max.y - shift).max(g.rows.last().map_or(0., |r| r.rect.bottom()));
        paint_window(&mut gal, ui, &mut self.painted);
        self.cache = Some((key, gal.clone()));
        gal
    }
    pub fn headings(
        &mut self,
        ui: &mut Ui,
        out: &text_edit::TextEditOutput,
        _styles: &[(usize, usize, String)],
        p: Palette,
    ) {
        let visible = visible_rows(&out.galley, ui.clip_rect(), out.galley_pos.y, 32.);
        let first = self
            .headings_index
            .partition_point(|(i, _)| *i < visible.start);
        for &(i, start) in &self.headings_index[first..] {
            if i >= visible.end {
                break;
            }
            let row = &out.galley.rows[i];
            if row.rect.height() > 0. {
                let center = pos2(
                    out.galley_pos.x - 14.,
                    out.galley_pos.y + row.rect.center().y,
                );
                let rect = Rect::from_center_size(center, vec2(22., 24.));
                if ui.is_rect_visible(rect) {
                    let r = ui
                        .interact(rect, out.response.id.with(("fold", start)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let closed = self.folded.contains(&start);
                    let hover = ui.input(|i| {
                        i.pointer
                            .hover_pos()
                            .is_some_and(|pt| (pt.y - center.y).abs() < 22.)
                    });
                    let fade =
                        crate::look::fade(ui.ctx(), r.id.with("fade"), hover || closed, 0.12);
                    let turn = crate::look::fade(ui.ctx(), r.id.with("rotate"), !closed, 0.17);
                    let rot = emath::Rot2::from_angle(turn * std::f32::consts::FRAC_PI_2);
                    let points =
                        [vec2(-2.5, -4.), vec2(2., 0.), vec2(-2.5, 4.)].map(|v| center + rot * v);
                    ui.painter().add(Shape::line(
                        points.to_vec(),
                        Stroke::new(1.7_f32, p.dim.gamma_multiply(fade)),
                    ));
                    if r.clicked() || r.secondary_clicked() {
                        if !self.folded.remove(&start) {
                            self.folded.insert(start);
                        }
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
    }
}

pub fn auto_prefix(text: &str, k: usize, enter: bool) -> Option<(usize, String)> {
    let before = &text[..k];
    if enter && before.ends_with('\n') {
        let prev = before[..k - 1].rsplit('\n').next()?;
        let (prefix, next) = if let Some(p) = ["○  ", "●  ", "•  "]
            .into_iter()
            .find(|p| prev.starts_with(p))
        {
            (
                p,
                if p == "●  " {
                    "○  ".into()
                } else {
                    p.into()
                },
            )
        } else {
            let (num, rest) = prev.split_once(". ")?;
            let n = num.parse::<u32>().ok()?.checked_add(1)?;
            let len = num.len() + 2 + usize::from(rest.starts_with(' '));
            (&prev[..len], format!("{n}.  "))
        };
        if prev == prefix {
            Some((k - 1 - prefix.len(), "\n".into()))
        } else {
            Some((k, next))
        }
    } else {
        let line = before.rsplit('\n').next()?;
        match line {
            "[] " => Some((k - 3, "○  ".into())),
            "* " | "- " => Some((k - 2, "•  ".into())),
            "1. " => Some((k - 3, "1.  ".into())),
            _ => None,
        }
    }
}
pub fn toggle(doc: &mut Doc, range: [usize; 2], tag: &str) {
    let (a, b) = (byte(&doc.text, range[0]), byte(&doc.text, range[1]));
    let mut next = vec![];
    let mut active = false;
    for (l, r, k) in doc.styles.drain(..) {
        if k != tag || r <= a || l >= b {
            next.push((l, r, k));
            continue;
        }
        if l <= a && r >= b {
            active = true
        }
        if l < a {
            next.push((l, a, k.clone()))
        }
        if b < r {
            next.push((b, r, k))
        }
    }
    if !active && a < b {
        next.push((a, b, tag.to_owned()))
    }
    doc.styles = next
}

pub fn container(ui: &mut Ui, state: &Rich, key: &str, origin: Pos2) -> Option<Ui> {
    if !state.blocks.iter().any(|(_, k, _)| k == key) {
        return None;
    }
    let &(offset, h) = state.positions.get(key)?;
    let rect = Rect::from_min_size(
        origin + vec2(0., offset + 4.),
        vec2(ui.available_width(), h - 5.),
    );
    let mut child = ui.new_child(UiBuilder::new().id_salt(key).max_rect(rect));
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    Some(child)
}

pub fn paragraph(doc: &mut Doc, cursor: [usize; 2], action: &str) {
    let a = byte(&doc.text, cursor[0]);
    let b = byte(&doc.text, cursor[1]);
    let first = doc.text[..a].rfind('\n').map_or(0, |p| p + 1);
    let last = b + doc.text[b..].find('\n').unwrap_or(doc.text.len() - b);
    let (l, r) = if action == "clear_format" && a < b {
        (a, b)
    } else {
        (first, last)
    };
    if l >= r {
        return;
    }
    let mut out = Vec::new();
    let mut pos = first;
    for line in doc.text[first..last].split('\n') {
        let end = pos + line.len();
        let has = |name: &str| {
            doc.styles
                .iter()
                .any(|(i, j, k)| *i <= pos && pos < *j && k == name)
        };
        if pos < end {
            if action == "quote" && !has("quote") {
                out.push((pos, end, "quote".into()))
            }
            if matches!(action, "indent" | "outdent") {
                let old = (1..=8).find(|n| has(&format!("indent:{n}"))).unwrap_or(0);
                let count = if action == "indent" {
                    (old + 1).min(8)
                } else {
                    old - 1
                };
                if count > 0 {
                    out.push((pos, end, format!("indent:{count}")))
                }
            }
        }
        pos = end + 1
    }
    for (i, j, k) in std::mem::take(&mut doc.styles) {
        let remove = match action {
            "quote" => k == "quote",
            "clear_format" => true,
            _ => k.starts_with("indent:"),
        };
        if !remove || i >= r || j <= l {
            out.push((i, j, k));
            continue;
        }
        if i < l {
            out.push((i, l, k.clone()))
        }
        if j > r {
            out.push((r, j, k))
        }
    }
    doc.styles = out
}
