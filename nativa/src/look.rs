use eframe::egui::*;
use std::collections::HashMap;
pub const GOLD: Color32 = Color32::from_rgb(233, 175, 35);
pub const ACCENTS: [(&str, [u8; 3], [u8; 3]); 8] = [
    ("Gold", [233, 175, 35], [233, 175, 35]),
    ("Red", [214, 56, 52], [255, 103, 95]),
    ("Pink", [209, 43, 107], [255, 106, 158]),
    ("Purple", [149, 65, 194], [205, 135, 255]),
    ("Indigo", [89, 85, 200], [148, 144, 255]),
    ("Blue", [0, 109, 218], [75, 165, 255]),
    ("Teal", [0, 129, 142], [80, 208, 218]),
    ("Green", [30, 142, 72], [75, 205, 115]),
];
pub fn accent_color(name: Option<&str>, light: bool) -> Color32 {
    let Some((_, day, night)) = ACCENTS.iter().find(|(key, _, _)| Some(*key) == name) else {
        return GOLD;
    };
    let [r, g, b] = if light { *day } else { *night };
    Color32::from_rgb(r, g, b)
}
pub fn font(s: f32, b: bool) -> FontId {
    if b {
        FontId::new(s, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(s)
    }
}
pub fn setup(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let faces = [
        ("ui", "segoeui", FontFamily::Proportional),
        ("bold", "segoeuib", FontFamily::Name("bold".into())),
        ("i", "segoeuii", FontFamily::Name("i".into())),
        ("bi", "segoeuiz", FontFamily::Name("bi".into())),
        ("semi", "seguisb", FontFamily::Name("semi".into())),
        ("mono", "consola", FontFamily::Monospace),
        ("serif", "georgia", FontFamily::Name("serif".into())),
        ("serif_b", "georgiab", FontFamily::Name("serif_b".into())),
        ("serif_i", "georgiai", FontFamily::Name("serif_i".into())),
        ("serif_bi", "georgiaz", FontFamily::Name("serif_bi".into())),
        ("sans", "arial", FontFamily::Name("sans".into())),
        ("sans_b", "arialbd", FontFamily::Name("sans_b".into())),
        ("sans_i", "ariali", FontFamily::Name("sans_i".into())),
        ("sans_bi", "arialbi", FontFamily::Name("sans_bi".into())),
    ];
    // FontRef borrows these immutable bytes for the lifetime of the process.
    static FONTS: std::sync::OnceLock<HashMap<&'static str, Vec<u8>>> = std::sync::OnceLock::new();
    let data = FONTS.get_or_init(|| {
        let dir = std::path::PathBuf::from(
            std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()),
        )
        .join("Fonts");
        faces
            .iter()
            .filter_map(|&(_, file, _)| {
                std::fs::read(dir.join(format!("{file}.ttf")))
                    .ok()
                    .map(|b| (file, b))
            })
            .collect()
    });
    for (key, file, fam) in faces {
        let mut list = f.families[&FontFamily::Proportional].clone();
        if let Some(b) = data.get(file) {
            f.font_data
                .insert(key.into(), FontData::from_static(b).into());
            list.insert(0, key.into())
        }
        f.families.insert(fam, list);
    }
    ctx.set_fonts(f);
    // Convert only changed atlas tiles, once on upload. Keep the CPU atlas linear.
    ctx.on_end_pass(
        "Segoe coverage",
        std::sync::Arc::new(|ctx| {
            if let Some(mut delta) = ctx.fonts(|fonts| fonts.font_image_delta()) {
                if let ImageData::Font(img) = &delta.image {
                    delta.image = ImageData::Color(std::sync::Arc::new(ColorImage {
                        size: img.size,
                        pixels: img.srgba_pixels(Some(0.36)).collect(),
                    }))
                }
                ctx.tex_manager().write().set(TextureId::default(), delta)
            }
        }),
    );
}
#[derive(Default)]
pub struct Icons(HashMap<String, TextureHandle>);
impl Icons {
    pub fn new(ctx: &Context) -> Self {
        let paths: HashMap<String, String> =
            serde_json::from_str(include_str!("icons.json")).unwrap();
        let mut icons = HashMap::new();
        for (name, d) in paths {
            let w = if name == "more" { 3.5 } else { 1.60 };
            let s = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" viewBox="0 0 24 24"><path d="{d}" fill="none" stroke="white" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            );
            let tree = resvg::usvg::Tree::from_str(&s, &Default::default()).unwrap();
            let mut pix = resvg::tiny_skia::Pixmap::new(72, 72).unwrap();
            resvg::render(&tree, Default::default(), &mut pix.as_mut());
            icons.insert(
                name.clone(),
                ctx.load_texture(
                    name,
                    ColorImage::from_rgba_premultiplied([72, 72], pix.data()),
                    TextureOptions::LINEAR,
                ),
            );
        }
        Self(icons)
    }
    pub fn paint(&self, p: &Painter, name: &str, c: Pos2, s: f32, tint: Color32) {
        if let Some(t) = self.0.get(name) {
            p.image(
                t.id(),
                Rect::from_center_size(c, Vec2::splat(s)),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                tint,
            );
        } else {
            p.text(c, Align2::CENTER_CENTER, name, font(15., true), tint);
        }
    }
    pub fn button(&self, ui: &mut Ui, name: &str, label: &str, c: Pos2, on: bool) -> Response {
        let r = Rect::from_center_size(c, vec2(33., 30.));
        if c.y <= 32. {
            crate::caption::control(r);
        }
        let resp = ui
            .interact(r, ui.id().with((name, label)), Sense::click())
            .on_hover_text(label);
        let f = crate::look::fade(ui.ctx(), resp.id.with("h"), resp.hovered() || on, 0.12);
        if f > 0. {
            ui.painter()
                .rect_filled(r, 14., ui.visuals().text_color().gamma_multiply(f * 0.095));
        }
        self.paint(
            ui.painter(),
            name,
            c,
            (if name == "plus" { 15. } else { 19. })
                + 1.4 * spring(ui.ctx(), resp.id.with("hover"), resp.hovered(), 0.30)
                - 2.4
                    * spring(
                        ui.ctx(),
                        resp.id.with("down"),
                        resp.is_pointer_button_down_on(),
                        if resp.is_pointer_button_down_on() {
                            0.085
                        } else {
                            0.32
                        },
                    ),
            if name == "plus" {
                ui.visuals().selection.stroke.color
            } else {
                ui.visuals().text_color()
            },
        );
        resp
    }
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub side: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub sel: Color32,
    pub glass: Color32,
}
pub fn palette(light: bool) -> Palette {
    let c = Color32::from_rgb;
    // Both the OpenGL framebuffer and DWM composite premultiplied sRGB bytes.
    let a = |r, g, b, alpha: u8| Color32::from_rgb(r, g, b).gamma_multiply(alpha as f32 / 255.);
    if light {
        Palette {
            bg: Color32::WHITE,
            side: a(250, 249, 247, 158),
            line: c(231, 231, 231),
            text: c(48, 48, 49),
            dim: c(123, 123, 128),
            sel: c(222, 222, 223),
            glass: a(255, 255, 255, 158),
        }
    } else {
        Palette {
            bg: c(29, 29, 31),
            side: a(24, 24, 26, 194),
            line: c(54, 54, 56),
            text: c(237, 237, 238),
            dim: c(180, 180, 186),
            sel: c(72, 72, 76),
            glass: a(44, 44, 47, 191),
        }
    }
}
pub const DEFAULT_TRANSPARENCY: u8 = 24;
impl Palette {
    pub fn with_transparency(mut self, light: bool, setting: Option<u8>) -> Self {
        if !light {
            let percent = setting.unwrap_or(DEFAULT_TRANSPARENCY).min(75);
            let tint = Color32::from_rgb(24, 24, 26);
            self.side = tint.gamma_multiply(1. - percent as f32 / 100.);
            // Match the original glass at the default and preserve the high-transparency range.
            let glass_percent = if percent <= DEFAULT_TRANSPARENCY {
                percent as f32 * 25. / DEFAULT_TRANSPARENCY as f32
            } else {
                (25. + (percent - DEFAULT_TRANSPARENCY) as f32 * 15. / 26.)
                    .max(percent as f32 * 0.8)
                    .min(50.)
            };
            self.glass = Color32::from_rgb(44, 44, 47).gamma_multiply(1. - glass_percent / 100.);
        }
        self
    }
}
pub fn label(p: &Painter, x: f32, y: f32, t: impl ToString, size: f32, b: bool, color: Color32) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        t,
        if b && size <= 13. {
            FontId::new(size, FontFamily::Name("semi".into()))
        } else {
            font(size, b)
        },
        color,
    );
}
pub fn layout(
    ui: &Ui,
    text: &str,
    width: f32,
    styles: &[(usize, usize, String)],
    col: Palette,
    z: f32,
) -> std::sync::Arc<Galley> {
    let mut job = text::LayoutJob::default();
    job.wrap.max_width = width;
    // Resolve only the intervals intersecting this line, including multiline styles.
    let mut order: Vec<_> = styles.iter().collect();
    order.sort_unstable_by_key(|s| s.0);
    let mut remaining = order.into_iter().peekable();
    let mut active: Vec<&(usize, usize, String)> = Vec::new();
    let mut bounds = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        let task = line.starts_with(['○', '●']);
        let prefix = if task {
            3 + line[3..].bytes().take(2).take_while(|&b| b == b' ').count()
        } else {
            0
        };
        bounds.clear();
        bounds.extend([start, end]);
        if task {
            bounds.push(start + prefix)
        }
        active.retain(|s| s.1 > start);
        while let Some(span) = remaining.next_if(|s| s.0 < end) {
            active.push(span)
        }
        for &(a, b, _) in &active {
            for &k in [a, b] {
                if k > start && k < end && text.is_char_boundary(k) {
                    bounds.push(k)
                }
            }
        }
        let mut tag_end = 0;
        for (i, c) in line.char_indices() {
            if i < tag_end && c == '#' {
                continue;
            }
            if matches!(c, '○' | '●' | '#') {
                bounds.push(start + i);
                bounds.push(
                    start
                        + i
                        + if c == '#' {
                            {
                                tag_end = i + line[i..]
                                    .find(char::is_whitespace)
                                    .unwrap_or(line.len() - i);
                                tag_end - i
                            }
                        } else {
                            c.len_utf8()
                        },
                )
            }
        }
        bounds.sort_unstable();
        bounds.dedup();
        for pair in bounds.windows(2) {
            let i = pair[0];
            let s = &text[i..pair[1]];
            let has = |k: &str| {
                active.iter().any(|(a, b, t)| {
                    *a <= i
                        && i < *b
                        && (t == k || k == "a" && (t.starts_with("note:") || t.starts_with("url:")))
                })
            };
            let indent = if i == start {
                active
                    .iter()
                    .filter(|(a, b, _)| *a <= i && i < *b)
                    .filter_map(|(_, _, k)| k.strip_prefix("indent:")?.parse::<u8>().ok())
                    .max()
                    .unwrap_or(0)
                    .min(8) as f32
                    * 24.
                    + if has("quote") { 18. } else { 0. }
            } else {
                0.
            };
            let prop = |prefix: &str| {
                active
                    .iter()
                    .filter(|(a, b, k)| *a <= i && i < *b && k.starts_with(prefix))
                    .min_by_key(|(a, b, _)| b - a)
                    .and_then(|(_, _, k)| k.strip_prefix(prefix))
            };
            let number = |prefix: &str| prop(prefix)?.parse::<f32>().ok().filter(|n| n.is_finite());
            let paint = |prefix: &str| {
                let hex = prop(prefix)?;
                let n = u32::from_str_radix(hex, 16).ok()?;
                match hex.len() {
                    6 => Some(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)),
                    8 => Some(Color32::from_rgba_unmultiplied(
                        (n >> 24) as u8,
                        (n >> 16) as u8,
                        (n >> 8) as u8,
                        n as u8,
                    )),
                    _ => None,
                }
            };
            let heading = has("h2") || has("h3");
            let title = !task
                && (start == 0
                    && !has("body")
                    && !heading
                    && !has("pre")
                    && !has("quote")
                    && !line.starts_with('•'))
                || has("h1");
            let size = if title {
                23.
            } else if has("h3") {
                16.
            } else if heading {
                18.
            } else {
                15.
            };
            let size = number("size:").map_or(size, |v| v.clamp(8., 72.));
            let compact = has("sup") || has("sub");
            let size = if compact {
                size * 0.73
            } else if has("small") {
                size * 0.82
            } else {
                size
            };
            let bold = (title || heading || has("b") || has("strong")) && !has("normal-weight");
            let italic = has("i") && !has("normal-style");
            let mut f = font(size * z, bold);
            if has("pre") || has("code") {
                f.family = FontFamily::Monospace
            } else if let Some(face @ ("serif" | "sans")) = prop("face:") {
                let suffix = match (bold, italic) {
                    (true, true) => "_bi",
                    (true, false) => "_b",
                    (false, true) => "_i",
                    _ => "",
                };
                f.family = FontFamily::Name(format!("{face}{suffix}").into())
            } else if italic {
                f.family = FontFamily::Name(if bold { "bi" } else { "i" }.into())
            }
            let bg = paint("bg:");
            let color = if i == start && matches!(s, "●" | "○") {
                Color32::TRANSPARENT
            } else if s.starts_with('#') || has("a") || s == "●" {
                ui.visuals().selection.stroke.color
            } else if let Some(fg) = paint("fg:")
                .filter(|c| bg.is_some() || !matches!(*c, Color32::WHITE | Color32::BLACK))
            {
                fg
            } else if let Some(bg) = bg {
                if bg.r() as u16 + bg.g() as u16 + bg.b() as u16 > 395 {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                }
            } else if s == "○" || has("quote") {
                col.dim
            } else {
                col.text
            };
            let marker = task && i < start + prefix;
            if marker {
                f = font(10. * z, false)
            }
            job.append(
                s,
                (indent
                    + if i == start && !task && !line.starts_with('•') {
                        0.65
                    } else {
                        0.
                    })
                    * z
                    + if marker && i == start {
                        let advance = ui.fonts(|fonts| {
                            line[..prefix]
                                .chars()
                                .map(|c| fonts.glyph_width(&f, c))
                                .sum::<f32>()
                        });
                        (30. * z - advance).max(0.)
                    } else if s.starts_with('•') {
                        9. * z
                    } else if s == "●" {
                        5. * z
                    } else {
                        0.
                    },
                TextFormat {
                    font_id: f,
                    extra_letter_spacing: z * if marker {
                        0.
                    } else if let Some(px) = number("spacing:") {
                        px.clamp(-2., 12.)
                    } else if title {
                        -0.55
                    } else if heading {
                        -0.3
                    } else {
                        0.012
                    },
                    color,
                    valign: if has("sup") {
                        Align::Min
                    } else if has("sub") {
                        Align::Max
                    } else {
                        Align::Center
                    },
                    line_height: Some(
                        z * if let Some(h) = number("line:") {
                            h.clamp(size, 160.)
                        } else if number("size:").is_some() {
                            size * 1.45
                        } else if title {
                            36.
                        } else if heading {
                            46.
                        } else if line.starts_with(['○', '●']) {
                            25.
                        } else {
                            22.
                        },
                    ),
                    background: if let Some(bg) = bg {
                        bg
                    } else if has("mark") {
                        ui.visuals().selection.stroke.color.gamma_multiply(0.38)
                    } else {
                        Color32::TRANSPARENT
                    },
                    underline: if has("u") || has("a") {
                        Stroke::new(1.0_f32, color)
                    } else {
                        Stroke::NONE
                    },
                    strikethrough: if has("s") {
                        Stroke::new(1.0_f32, color)
                    } else {
                        Stroke::NONE
                    },
                    ..Default::default()
                },
            );
        }
        start = end;
    }
    if text.is_empty() {
        job.append("", 0., TextFormat::simple(font(23. * z, true), col.text))
    }
    ui.fonts(|f| f.editor_layout(job))
}

// Same keyframes as the desktop stylesheet, sampled in elapsed seconds.
pub fn easing(t: f32) -> f32 {
    let mut prev = (0., 0.);
    for (end, y) in [
        (0.06, 0.13),
        (0.15, 0.43),
        (0.25, 0.72),
        (0.36, 0.91),
        (0.51, 1.015),
        (0.60, 1.026),
        (0.79, 1.007),
        (1., 1.),
    ] {
        if t <= end {
            return prev.1 + (y - prev.1) * (t - prev.0) / (end - prev.0);
        }
        prev = (end, y)
    }
    1.
}
#[derive(Clone, Copy)]
struct Motion {
    from: f32,
    to: f32,
    start: f64,
    duration: f32,
}
pub fn spring(ctx: &Context, key: Id, active: bool, period: f32) -> f32 {
    let target = if active { 1. } else { 0. };
    let cached = ctx.data(|d| d.get_temp::<Motion>(key));
    if cached.is_some_and(|m| m.from == target && m.to == target) {
        return target;
    }
    let now = ctx.input(|i| i.time);
    let reduced = ctx.style().animation_time == 0.;
    let mut m = cached.unwrap_or(Motion {
        from: target,
        to: target,
        start: now,
        duration: period,
    });
    let t = ((now - m.start) as f32 / m.duration).clamp(0., 1.);
    let mut x = if t >= 1. {
        m.to
    } else {
        m.from + (m.to - m.from) * easing(t)
    };
    if reduced {
        x = target
    }
    if cached.is_none() || target != m.to || reduced || t >= 1. {
        m = Motion {
            from: x,
            to: target,
            start: now,
            duration: period,
        };
        ctx.data_mut(|d| d.insert_temp(key, m));
    }
    if m.from != m.to {
        ctx.request_repaint()
    }
    x
}

pub fn fade(ctx: &Context, key: Id, on: bool, duration: f32) -> f32 {
    if ctx.style().animation_time == 0. {
        return if on { 1. } else { 0. };
    }
    ctx.animate_bool_with_time(key, on, duration)
}

/// Overlay the document without changing line wrapping when the thumb expands.
pub fn document_scroll(ui: &mut Ui, mut track: Rect) -> ScrollArea {
    let scroll = &mut ui.spacing_mut().scroll;
    *scroll = eframe::egui::style::ScrollStyle::floating();
    scroll.bar_outer_margin = 7.;
    scroll.floating_width = 4.;
    scroll.bar_width = 7.;
    scroll.handle_min_length = 24.;
    scroll.dormant_background_opacity = 0.;
    scroll.active_background_opacity = 0.;
    scroll.interact_background_opacity = 0.;
    scroll.dormant_handle_opacity = 0.;
    scroll.active_handle_opacity = 0.25;
    scroll.interact_handle_opacity = 0.46;
    // egui centers the minimum thumb on the proportional one. Leave space
    // for the extra half at either end, even on very long documents.
    let inset = (scroll.handle_min_length * 0.5 + 5.).min(track.height().max(0.) * 0.25);
    track.min.y += inset;
    track.max.y -= inset;
    ScrollArea::vertical().scroll_bar_rect(track)
}
