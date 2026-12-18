use super::*;
struct Path {
    pts: Vec<Pos2>,
    color: Color32,
    size: f32,
}
pub struct Pad {
    lines: Vec<Path>,
    undone: Vec<Path>,
    ink: Color32,
    width: f32,
    erase: bool,
}
impl Default for Pad {
    fn default() -> Self {
        Self {
            lines: vec![],
            undone: vec![],
            ink: Color32::from_rgb(25, 25, 28),
            width: 2.5,
            erase: false,
        }
    }
}
impl Pad {
    pub fn draw(&mut self, ui: &mut Ui) -> Option<Vec<u8>> {
        ui.horizontal_wrapped(|ui| {
            for ink in [
                Color32::BLACK,
                Color32::from_rgb(237, 73, 71),
                GOLD,
                Color32::from_rgb(31, 166, 108),
                Color32::from_rgb(29, 128, 245),
                Color32::from_rgb(132, 70, 200),
            ] {
                let (r, resp) = ui.allocate_exact_size(vec2(22., 22.), Sense::click());
                ui.painter().circle_filled(r.center(), 8., ink);
                if self.ink == ink && !self.erase {
                    ui.painter().circle_stroke(
                        r.center(),
                        10.,
                        Stroke::new(1.4_f32, ui.visuals().text_color()),
                    );
                }
                if resp.clicked() {
                    self.ink = ink;
                    self.erase = false
                }
            }
            ui.toggle_value(&mut self.erase, "Borrador");
            ui.add(Slider::new(&mut self.width, 1.0..=18.).suffix(" px"));
        });
        let size = vec2(
            458.,
            (ui.ctx().screen_rect().height() - 212.).clamp(135., 300.),
        );
        let (r, resp) = ui.allocate_exact_size(size, Sense::drag());
        ui.painter().rect_filled(r, 8., Color32::WHITE);
        if resp.drag_started() {
            self.undone.clear();
            self.lines.push(Path {
                pts: vec![],
                size: if self.erase {
                    self.width.max(12.)
                } else {
                    self.width
                },
                color: if self.erase { Color32::WHITE } else { self.ink },
            })
        }
        if resp.dragged()
            && let Some(point) = resp.interact_pointer_pos()
            && let Some(last) = self.lines.last_mut()
        {
            let pos = (point - r.min).to_pos2();
            if last.pts.last().is_none_or(|p| p.distance(pos) > 0.6) {
                last.pts.push(pos)
            }
        }
        for line in &self.lines {
            ui.painter_at(r).add(Shape::line(
                line.pts.iter().map(|pt| r.min + pt.to_vec2()).collect(),
                Stroke::new(line.size, line.color),
            ));
        }
        let mut image = None;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.lines.is_empty(), Button::new("Deshacer"))
                .clicked()
                && let Some(l) = self.lines.pop()
            {
                self.undone.push(l)
            }
            if ui
                .add_enabled(!self.undone.is_empty(), Button::new("Rehacer"))
                .clicked()
                && let Some(l) = self.undone.pop()
            {
                self.lines.push(l)
            }
            if ui
                .add_enabled(!self.lines.is_empty(), Button::new("Insertar dibujo"))
                .clicked()
            {
                image = self.png(size)
            }
        });
        image
    }
    fn png(&self, size: Vec2) -> Option<Vec<u8>> {
        use resvg::tiny_skia::*;
        let mut pic = Pixmap::new((size.x * 2.) as u32, (size.y * 2.) as u32)?;
        pic.fill(Color::WHITE);
        for line in &self.lines {
            let mut b = PathBuilder::new();
            for (i, p) in line.pts.iter().enumerate() {
                if i == 0 {
                    b.move_to(p.x, p.y)
                } else {
                    b.line_to(p.x, p.y)
                }
            }
            if let Some(path) = b.finish() {
                let mut paint = Paint::default();
                let c = line.color;
                paint.set_color_rgba8(c.r(), c.g(), c.b(), 255);
                pic.stroke_path(
                    &path,
                    &paint,
                    &Stroke {
                        width: line.size,
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..Default::default()
                    },
                    Transform::from_scale(2., 2.),
                    None,
                )
            }
        }
        pic.encode_png().ok()
    }
}
