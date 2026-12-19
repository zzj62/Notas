//! One coordinate system for the glyphs, mouse hit testing, selection and insertion point.
use super::*;
use eframe::egui::epaint::text::Row;

const CARET: Color32 = Color32::from_rgb(214, 160, 33);

pub fn selection(light: bool) -> Color32 {
    if light {
        Color32::from_rgb(252, 228, 156)
    } else {
        Color32::from_rgb(120, 91, 24)
    }
}

pub fn configure(v: &mut Visuals, accent: Color32) {
    v.selection.bg_fill = accent.gamma_multiply(0.5);
    v.text_cursor.stroke = Stroke::new(1.0_f32, if accent == GOLD { CARET } else { accent });
    v.text_cursor.preview = false;
    let ms = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCaretBlinkTime() };
    v.text_cursor.blink = ms != u32::MAX;
    let half = if ms == 0 { 0.53 } else { ms as f32 / 1000. };
    v.text_cursor.on_duration = half;
    v.text_cursor.off_duration = half;
}

fn snap(x: f32, ppp: f32) -> f32 {
    (x * ppp).round() / ppp
}

// The paragraph keeps its original advance. Only the interactive line box
// follows the font metrics. Ink bounds would make the cursor jump on accents.
pub fn align_line(row: &mut Row, delta: Vec2, ppp: f32, empty_height: f32) {
    let mut top = f32::INFINITY;
    let mut bottom = f32::NEG_INFINITY;
    for glyph in &mut row.glyphs {
        glyph.pos += delta;
        let y = glyph.pos.y - glyph.font_ascent;
        top = top.min(y);
        bottom = bottom.max(y + glyph.font_height);
    }
    if row.glyphs.is_empty() {
        top = row.rect.top() + delta.y;
        bottom = top + empty_height;
    }
    // Segoe UI reserves more space above capitals than below descenders.
    // Balance this padding without using the ink of the current word.
    let height = bottom - top;
    row.rect.min.y = snap(top + height * 0.115, ppp);
    row.rect.max.y = snap(bottom + height * 0.025, ppp);
    for v in &mut row.visuals.mesh.vertices {
        v.pos += delta;
    }
    row.visuals.mesh_bounds = row.visuals.mesh_bounds.translate(delta);
}

#[derive(Clone, Copy)]
struct Blink {
    index: usize,
    started: f64,
}

pub fn editor(
    ui: &mut Ui,
    edit: TextEdit<'_>,
    editable: bool,
    files: bool,
) -> text_edit::TextEditOutput {
    let original = ui.style().clone();
    let layer = ui.painter().add(Shape::Noop);
    let v = ui.visuals_mut();
    let accent = v.selection.stroke.color;
    let fill = if accent != GOLD {
        accent.gamma_multiply(if v.dark_mode { 0.4 } else { 0.28 })
    } else if files {
        Color32::from_rgba_unmultiplied(232, 181, 50, 96)
    } else {
        selection(!v.dark_mode)
    };
    v.selection.bg_fill = Color32::TRANSPARENT;
    // TextEdit still owns the range, IME integration, keyboard input and scrolling.
    v.text_cursor.stroke = Stroke::NONE;
    v.text_cursor.blink = false;
    let out = edit.show(ui);
    ui.set_style(original);
    if let Some(range) = out
        .cursor_range
        .filter(|r| !r.is_empty() && out.response.has_focus())
    {
        let [lo, hi] = range.sorted_cursors().map(|c| c.rcursor);
        let ppp = ui.ctx().pixels_per_point();
        let origin = out.galley_pos;
        let clip = out.text_clip_rect.intersect(ui.clip_rect());
        let mut mesh = epaint::Mesh::default();
        let rows = &out.galley.rows;
        // Skip rows outside the viewport, including in long selections.
        let first = lo
            .row
            .max(rows.partition_point(|r| origin.y + r.max_y() < clip.top()));
        for (i, row) in rows.iter().enumerate().take(hi.row + 1).skip(first) {
            if origin.y + row.min_y() > clip.bottom() {
                break;
            }
            if row.height() <= 0. {
                continue;
            }
            let left = row.x_offset(if i == lo.row { lo.column } else { 0 });
            let right = if i == hi.row {
                row.x_offset(hi.column)
            } else {
                // A selected line break should occupy one space, not half a heading.
                row.rect.right()
                    + if row.ends_with_newline {
                        row.height() * 0.22
                    } else {
                        0.
                    }
            };
            let rect = Rect::from_min_max(
                pos2(
                    snap(origin.x + left, ppp),
                    snap(origin.y + row.min_y(), ppp),
                ),
                pos2(
                    snap(origin.x + right, ppp),
                    snap(origin.y + row.max_y(), ppp),
                ),
            )
            .intersect(clip);
            if rect.is_positive() {
                mesh.add_colored_rect(rect, fill);
            }
        }
        if !mesh.is_empty() {
            ui.painter().set(layer, Shape::mesh(mesh));
        }
    }

    if editable {
        paint(
            ui,
            &out,
            if files || accent != GOLD {
                accent
            } else {
                CARET
            },
        );
    }
    out
}

fn paint(ui: &Ui, out: &text_edit::TextEditOutput, color: Color32) {
    let key = out.response.id.with("caret_time");
    let Some(range) = out
        .cursor_range
        .filter(|r| r.is_empty() && out.response.has_focus() && ui.input(|i| i.focused))
    else {
        ui.ctx().data_mut(|d| d.remove::<Blink>(key));
        return;
    };
    let (now, pressed) = ui.input(|i| {
        (
            i.time,
            i.pointer.primary_down()
                || i.events
                    .iter()
                    .any(|e| matches!(e, Event::Key { pressed: true, .. } | Event::Ime(_))),
        )
    });
    let index = range.primary.ccursor.index;
    let reset = pressed || out.response.changed() || out.response.gained_focus();
    let age = ui.ctx().data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(key, || Blink {
            index,
            started: now,
        });
        if state.index != index || reset {
            *state = Blink {
                index,
                started: now,
            };
        }
        now - state.started
    });
    let style = &ui.visuals().text_cursor;
    if style.blink {
        let on = style.on_duration as f64;
        let period = on + style.off_duration as f64;
        if period > 0. {
            let t = age % period;
            let next = if t < on { on } else { period };
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(next - t));
            if t >= on {
                return;
            }
        }
    }
    let c = range.primary.rcursor;
    let Some(row) = out.galley.rows.get(c.row) else {
        return;
    };
    if row.height() <= 0. {
        return;
    }
    let ppp = ui.ctx().pixels_per_point();
    let origin = out.galley_pos;
    let width = ppp.round().max(1.) / ppp;
    let x = snap(origin.x + row.x_offset(c.column), ppp);
    let top = snap(origin.y + row.min_y(), ppp);
    let bottom = snap(origin.y + row.max_y(), ppp);
    let caret = Rect::from_min_max(pos2(x, top), pos2(x + width, bottom));
    ui.painter()
        .with_clip_rect(out.text_clip_rect.expand(1.))
        .rect_filled(caret, 0., color);
}
