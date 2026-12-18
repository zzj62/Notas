use super::*;
use panels::byte;

#[derive(Default)]
pub struct Picker {
    pub opened: Option<f64>,
    selection: [usize; 2],
    label: String,
    current: usize,
}

#[derive(Debug)]
enum Destination {
    Web(url::Url),
    Card(url::Url),
    Note(usize),
}
fn web(text: &str) -> Option<url::Url> {
    let u = url::Url::parse(text.trim()).ok()?;
    (matches!(u.scheme(), "http" | "https")
        && u.has_host()
        && u.username().is_empty()
        && u.password().is_none())
    .then_some(u)
}
impl App {
    pub fn open_links(&mut self) {
        let d = &self
            .private_view
            .as_ref()
            .unwrap_or(&self.db.notes[self.idx])
            .doc;
        let mut selection = self.cursor;
        selection.sort();
        let selected = d.text[byte(&d.text, selection[0])..byte(&d.text, selection[1])].trim();
        let label = if selected == ">>" {
            String::new()
        } else {
            selected.to_owned()
        };
        if web(&label).is_some() {
            self.input = label.clone();
        }
        self.picker = Picker {
            selection,
            label,
            ..Default::default()
        };
    }
    fn options_for_link(&self) -> Vec<(String, Destination)> {
        let q = self.input.trim();
        if let Some(url) = web(q) {
            return vec![
                (
                    format!("Insertar enlace · {}", url.host_str().unwrap_or_default()),
                    Destination::Web(url.clone()),
                ),
                (
                    "Crear tarjeta con vista previa".into(),
                    Destination::Card(url),
                ),
            ];
        }
        let needle = q.to_lowercase();
        self.db
            .notes
            .iter()
            .enumerate()
            .filter(|(i, n)| {
                *i != self.idx
                    && !n.deleted
                    && n.vault.is_none()
                    && n.title().to_lowercase().contains(&needle)
            })
            .take(50)
            .map(|(i, n)| {
                let folder = self
                    .db
                    .folders
                    .iter()
                    .find(|f| f.id == n.folder)
                    .map_or("Notas", |f| &f.name);
                (
                    format!("{}  ·  {}", n.title(), folder),
                    Destination::Note(i),
                )
            })
            .collect()
    }
    fn put_link(&mut self, dest: Destination) {
        self.cursor = self.picker.selection;
        let start = byte(
            &self
                .private_view
                .as_ref()
                .unwrap_or(&self.db.notes[self.idx])
                .doc
                .text,
            self.cursor[0],
        );
        let (kind, fallback) = match dest {
            Destination::Web(url) => (format!("url:{url}"), self.input.trim().to_owned()),
            Destination::Note(i) => {
                let n = &self.db.notes[i];
                (format!("note:{}", n.id), n.title().to_owned())
            }
            Destination::Card(url) => {
                let title = url
                    .path_segments()
                    .and_then(|v| v.filter(|x| !x.is_empty()).next_back())
                    .unwrap_or_else(|| {
                        url.host_str()
                            .unwrap_or_default()
                            .trim_start_matches("www.")
                    })
                    .replace(['-', '_'], " ");
                let key = id();
                self.insert("");
                let d = &mut self
                    .private_view
                    .as_mut()
                    .unwrap_or(&mut self.db.notes[self.idx])
                    .doc;
                d.anchor(self.cursor[0], key.clone());
                d.cards.push((key, url.to_string(), title));
                return;
            }
        };
        let label = if self.picker.label.is_empty() {
            fallback
        } else {
            self.picker.label.clone()
        };
        self.insert(&format!("{label}\u{a0}"));
        let d = &mut self
            .private_view
            .as_mut()
            .unwrap_or(&mut self.db.notes[self.idx])
            .doc;
        d.styles.retain(|(a, b, k)| {
            !(*a >= start
                && *b <= start + label.len() + 2
                && (k == "a" || k.starts_with("url:") || k.starts_with("note:")))
        });
        d.styles.push((start, start + label.len(), kind));
    }

    pub fn link_sheet(&mut self, ctx: &Context) {
        let light = self.db.light;
        let ink = if light {
            Color32::from_rgb(41, 41, 43)
        } else {
            Color32::from_rgb(244, 244, 246)
        };
        let hover = if light {
            Color32::from_black_alpha(14)
        } else {
            Color32::from_white_alpha(18)
        };
        let edge = if light {
            Color32::from_black_alpha(20)
        } else {
            Color32::from_white_alpha(32)
        };
        let gold = if light {
            Color32::from_rgb(220, 170, 39)
        } else {
            Color32::from_rgb(255, 202, 83)
        };
        let tint = if light {
            Color32::from_rgb(250, 250, 251)
        } else {
            Color32::from_rgb(44, 44, 47)
        };
        let now = ctx.input(|i| i.time);
        let first = self.picker.opened.is_none();
        let age = now - *self.picker.opened.get_or_insert(now);
        let t = if ctx.style().animation_time > 0. {
            (age as f32 / 0.171).clamp(0., 1.)
        } else {
            1.
        };
        let alpha = easing(t).clamp(0., 1.);
        let id = Id::new("link_sheet");
        let width = (ctx.screen_rect().width() * 0.93).min(430.) - 44.;
        let mut cancel = false;
        let mut chosen = None;
        let mut frame = Frame::NONE
            .inner_margin(Margin::symmetric(21, 19))
            .corner_radius(15.)
            .stroke(Stroke::new(1.0_f32, edge));
        frame.shadow = epaint::Shadow {
            offset: [0, 14],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(34),
        };
        let response = Modal::new(id)
            .backdrop_color(Color32::from_black_alpha(34))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_opacity(alpha);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let bg = ui.painter().add(Shape::Noop);
                let fill = ui.painter().add(Shape::Noop);
                let (title, _) = ui.allocate_exact_size(vec2(width, 22.), Sense::hover());
                label(
                    ui.painter(),
                    title.left(),
                    title.center().y,
                    "Añadir enlace",
                    16.,
                    true,
                    ink,
                );
                ui.add_space(16.);
                let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                let down = key(Key::ArrowDown);
                let up = key(Key::ArrowUp);
                let enter = key(Key::Enter);
                let input_id = id.with("query");
                if first {
                    ctx.memory_mut(|m| m.request_focus(input_id));
                }
                let field = Frame::NONE
                    .inner_margin(Margin::symmetric(10, 7))
                    .corner_radius(8.)
                    .fill(hover)
                    .stroke(Stroke::new(1.0_f32, gold))
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.input)
                                .id(input_id)
                                .frame(false)
                                .margin(0)
                                .font(font(14., false))
                                .text_color(ink)
                                .hint_text("Buscar nota o pegar una URL")
                                .desired_width(width - 22.),
                        )
                    })
                    .inner;
                if field.changed() || field.clicked() {
                    self.picker.current = 0;
                }
                let options = self.options_for_link();
                let mut pos = self.picker.current.min(options.len());
                if down {
                    pos = (pos + 1).min(options.len());
                }
                if up {
                    pos = pos.saturating_sub(1);
                }
                self.picker.current = pos;
                if pos == 0 && !field.has_focus() {
                    field.request_focus();
                }
                ui.add_space(11.);
                let height = (ctx.screen_rect().height() * 0.4)
                    .min(ctx.screen_rect().height() * 0.94 - 172.)
                    .max(31.);
                let mut area = ScrollArea::vertical()
                    .id_salt(id.with("results"))
                    .max_height(height)
                    .auto_shrink([false, true]);
                if field.changed() || first {
                    area = area.vertical_scroll_offset(0.);
                }
                area.show(ui, |ui| {
                    if options.is_empty() {
                        ui.label(
                            RichText::new("Sin coincidencias")
                                .font(font(14., false))
                                .color(ink),
                        );
                    }
                    for (i, (name, dest)) in options.into_iter().enumerate() {
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click());
                        let active = pos == i + 1;
                        if active && (down || up) {
                            resp.request_focus();
                            resp.scroll_to_me(None);
                        }
                        if active || resp.hovered() {
                            ui.painter().rect_filled(r, 8., hover);
                            ui.painter().rect_stroke(
                                r,
                                8.,
                                (1., if active { gold } else { edge }),
                                StrokeKind::Inside,
                            );
                        }
                        let mut job = text::LayoutJob::simple(
                            name,
                            font(14., false),
                            ink,
                            (r.width() - 24.).max(1.),
                        );
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        let gal = ui.fonts(|f| f.layout_job(job));
                        ui.painter().galley(
                            pos2(r.left() + 12., r.center().y - gal.size().y * 0.5),
                            gal,
                            ink,
                        );
                        if resp.clicked() || (enter && i == pos.saturating_sub(1)) {
                            chosen = Some(dest);
                        }
                    }
                });
                ui.add_space(16.);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let b =
                        Button::new(RichText::new("Cancelar").font(font(14., false)).color(ink))
                            .fill(Color32::from_rgba_unmultiplied(128, 128, 128, 32))
                            .stroke(Stroke::NONE)
                            .corner_radius(8.)
                            .min_size(vec2(78., 31.));
                    cancel = ui.add(b).clicked();
                });
                let rect = ui.min_rect().expand2(vec2(21., 19.));
                let painter = ui.painter().with_clip_rect(ctx.screen_rect());
                if alpha >= 0.99
                    && let Some(blur) = self.blur
                {
                    painter.set(bg, blur.callback(rect, true));
                }
                let opacity = if self.blur.is_none() {
                    1.
                } else if light {
                    0.79
                } else {
                    0.85
                };
                painter.set(
                    fill,
                    Shape::rect_filled(rect, 14., tint.gamma_multiply(opacity * alpha)),
                );
            });
        if t < 1. {
            let scale = 0.93 + 0.07 * alpha;
            let shift = (response.response.rect.center_top().to_vec2() + vec2(0., -4. / 0.07))
                * (1. - scale);
            ctx.transform_layer_shapes(
                response.response.layer_id,
                emath::TSTransform::new(shift, scale),
            );
            ctx.request_repaint();
        }
        if chosen.is_some() || cancel || response.should_close() {
            if let Some(dest) = chosen {
                self.put_link(dest)
            } else {
                self.cursor = self.picker.selection;
                self.force_cursor = true;
            }
            self.picker = Default::default();
            self.input.clear();
            self.dialog.clear();
            self.refocus = true;
            ctx.request_repaint();
        }
    }
}
