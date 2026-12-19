use super::*;
type Cell = (usize, usize, usize);
fn cell_id(uid: &str, cell: Cell) -> Id {
    Id::new(("cell", uid, cell))
}
const MENU: &[(&str, &str)] = &[
    ("Add Row Below", "row"),
    ("Add Column Right", "col"),
    ("Move Row Up", "up"),
    ("Move Row Down", "down"),
    ("Move Column Left", "left"),
    ("Move Column Right", "right"),
    ("Toggle Header", "header"),
    ("Sort A to Z", "asc"),
    ("Sort Z to A", "desc"),
    ("Delete Row", "delrow"),
    ("Delete Column", "delcol"),
    ("Delete Table", "remove"),
];
pub fn apply(doc: &mut Doc, (t, r, c): Cell, key: &str) -> Option<Cell> {
    let table = doc.tables.get_mut(t)?;
    let cols = table.get(r)?.len();
    if c >= cols {
        return None;
    }
    let mut pos = (t, r, c);
    let header = doc.headers.contains(&t);
    if key != "header" {
        doc.merges.retain_mut(|m| {
            if m.table != t {
                if key == "remove" && m.table > t {
                    m.table -= 1
                }
                return true;
            }
            let (at, index, size) = if matches!(key, "row" | "delrow") {
                (r, &mut m.row, &mut m.rows)
            } else {
                (c, &mut m.col, &mut m.cols)
            };
            match key {
                "row" | "col" => {
                    if at < *index {
                        *index += 1
                    } else if at - *index + 1 < *size {
                        *size += 1
                    }
                }
                "delrow" if table.len() == 1 => {}
                "delcol" if cols == 1 => {}
                "delrow" | "delcol" => {
                    if at < *index {
                        *index -= 1
                    } else if at == *index {
                        return false;
                    } else if at - *index < *size {
                        *size -= 1
                    }
                }
                _ => return false,
            }
            m.rows > 1 || m.cols > 1
        })
    }
    match key {
        "remove" => {
            doc.tables.remove(t);
            doc.blocks.retain(|(_, key)| *key != format!("table-{t}"));
            for (_, key) in &mut doc.blocks {
                if let Some(i) = key
                    .strip_prefix("table-")
                    .and_then(|n| n.parse::<usize>().ok())
                    && i > t
                {
                    *key = format!("table-{}", i - 1)
                }
            }
            doc.headers.retain(|i| *i != t);
            for i in &mut doc.headers {
                if *i > t {
                    *i -= 1
                }
            }
            return None;
        }
        "row" => {
            table.insert(r + 1, vec![String::new(); cols]);
            pos = (t, r + 1, c)
        }
        "col" => {
            for row in table {
                row.insert(c + 1, String::new())
            }
            pos.2 += 1
        }
        "delrow" if table.len() > 1 => {
            table.remove(r);
            pos.1 = r.min(table.len() - 1)
        }
        "delcol" if cols > 1 => {
            for row in table {
                row.remove(c);
            }
            pos.2 = c.min(cols - 2)
        }
        "up" if r > 0 => {
            table.swap(r - 1, r);
            pos.1 -= 1
        }
        "down" if r + 1 < table.len() => {
            table.swap(r + 1, r);
            pos.1 += 1
        }
        "left" if c > 0 => {
            for row in table {
                row.swap(c - 1, c)
            }
            pos.2 -= 1
        }
        "right" if c + 1 < cols => {
            for row in table {
                row.swap(c + 1, c)
            }
            pos.2 += 1
        }
        "header" => {
            if header {
                doc.headers.retain(|i| *i != t)
            } else {
                doc.headers.push(t)
            }
        }
        "asc" | "desc" => {
            let data = &mut table[usize::from(header)..];
            data.sort_by_cached_key(|row| row[c].to_lowercase());
            if key == "desc" {
                data.reverse()
            }
        }
        _ => {}
    }
    Some(pos)
}
pub fn draw(ui: &mut Ui, n: &mut Note, state: &mut rich::Rich, p: Palette, z: f32, origin: Pos2) {
    let mut op = None;
    let mut focus = None;
    if let Some((t, r, c)) = state.cell
        && ui.memory(|m| m.has_focus(cell_id(&n.id, (t, r, c))))
        && !n.deleted
        && let Some(table) = n.doc.tables.get_mut(t)
        && let Some(row) = table.get(r)
    {
        let cols = row.len();
        let prev = ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab));
        if prev || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
            let mut next = if prev {
                (r * cols + c).saturating_sub(1)
            } else {
                r * cols + c + 1
            };
            while next > 0
                && next < table.len() * cols
                && Merge::at(&n.doc.merges, t, next / cols, next % cols).is_none()
            {
                if prev { next -= 1 } else { next += 1 }
            }
            if next >= table.len() * cols {
                table.push(vec![String::new(); cols]);
            }
            focus = Some((t, next / cols, next % cols));
        }
    }
    if let Some(cell) = focus {
        state.cell = Some(cell);
        ui.memory_mut(|m| m.request_focus(cell_id(&n.id, cell)))
    }
    for (t, table) in n.doc.tables.iter_mut().enumerate() {
        let key = format!("table-{t}");
        let mut slot = rich::container(ui, state, &key, origin);
        if slot.is_none() && n.doc.blocks.iter().any(|(_, k)| *k == key) {
            continue;
        }
        let ui = slot.as_mut().unwrap_or(ui);
        let cols = table.first().map_or(1, Vec::len).max(1);
        let cw = ((ui.available_width() - 2.) / cols as f32).clamp(98., 350.);
        ui.add_space(10.);
        let header = n.doc.headers.contains(&t);
        ScrollArea::horizontal()
            .id_salt(("table", &n.id, t))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let ch = 32. * z.max(0.9);
                let row_count = table.len();
                let (grid, _) = ui.allocate_exact_size(
                    vec2(cw * cols as f32, ch * row_count as f32),
                    Sense::hover(),
                );
                for (r, row) in table.iter_mut().enumerate() {
                    {
                        for (c, v) in row.iter_mut().enumerate() {
                            let k = (t, r, c);
                            let id = cell_id(&n.id, k);
                            let Some((rs, cs)) = Merge::at(&n.doc.merges, t, r, c) else {
                                continue;
                            };
                            let rect = Rect::from_min_size(
                                grid.min + vec2(cw * c as f32, ch * r as f32),
                                vec2(cw * cs.min(cols) as f32, ch * rs.min(row_count) as f32),
                            );
                            let mut cell = ui.new_child(UiBuilder::new().id_salt(k).max_rect(rect));
                            let ui = &mut cell;
                            let selected = ui.memory(|m| m.has_focus(id));
                            let fill = if header && r == 0 {
                                p.line.gamma_multiply(0.65)
                            } else {
                                p.bg
                            };
                            ui.painter().rect(
                                rect,
                                0.,
                                fill,
                                Stroke::new(
                                    1.0_f32,
                                    if selected {
                                        ui.visuals().selection.stroke.color
                                    } else {
                                        p.line
                                    },
                                ),
                                StrokeKind::Inside,
                            );
                            let resp = ui.put(
                                rect.shrink2(vec2(5., 3.)),
                                TextEdit::singleline(v)
                                    .id(id)
                                    .frame(false)
                                    .interactive(!n.deleted)
                                    .font(font(14. * z, header && r == 0)),
                            );
                            if !n.deleted {
                                if resp.has_focus() || resp.secondary_clicked() {
                                    state.cell = Some(k)
                                }
                                let menu_id = resp.id.with("table_tools");
                                let show = state.table_menu && state.cell == Some(k);
                                if show {
                                    state.table_menu = false;
                                    ui.memory_mut(|m| m.open_popup(menu_id))
                                }
                                if resp.secondary_clicked() {
                                    ui.memory_mut(|m| m.open_popup(menu_id))
                                }
                                #[allow(deprecated)]
                                popup_below_widget(
                                    ui,
                                    menu_id,
                                    &resp,
                                    PopupCloseBehavior::CloseOnClick,
                                    |ui| {
                                        ui.set_min_width(215.);
                                        for &(name, cmd) in MENU {
                                            if ui.selectable_label(false, name).clicked() {
                                                op = Some((k, cmd));
                                            }
                                        }
                                    },
                                );
                            }
                        }
                    }
                }
            });
    }
    if let Some((pos, cmd)) = op {
        state.cell = apply(&mut n.doc, pos, cmd);
        if let Some(c) = state.cell {
            ui.memory_mut(|m| m.request_focus(cell_id(&n.id, c)))
        }
    }
}
