use crate::Doc;
use scraper::{ElementRef, Html};

fn fragment(s: &str) -> &str {
    let offset = |key: &str| {
        s.lines()
            .take(12)
            .find_map(|l| l.strip_prefix(key)?.trim().parse::<usize>().ok())
    };
    if let (Some(a), Some(b)) = (offset("StartFragment:"), offset("EndFragment:"))
        && a < b
        && let Some(part) = s.get(a..b)
    {
        return part;
    }
    let body = s.split_once("<!--StartFragment-->").map_or(s, |(_, v)| v);
    body.split_once("<!--EndFragment-->")
        .map_or(body, |(v, _)| v)
}
pub fn clipboard_html(s: &str) -> Doc {
    parse(s, false).0
}
pub type Images = Vec<(String, Vec<u8>)>;
pub fn parse(s: &str, images: bool) -> (Doc, Images) {
    if s.len() > 3_000_000 {
        return Default::default();
    }
    let mut p = Parser {
        rules: crate::css::Sheet::read(s),
        images,
        ..Default::default()
    };
    p.visit(
        Html::parse_fragment(fragment(s)).root_element(),
        0,
        false,
        15.,
        &Default::default(),
    );
    if p.overflow {
        return Default::default();
    }
    let mut d = p.doc;
    let len = d.text.trim_end_matches('\n').len();
    d.text.truncate(len);
    d.styles.retain_mut(|(a, b, _)| {
        *b = (*b).min(len);
        *a < *b
    });
    (d, p.assets)
}
#[derive(Default)]
struct Parser {
    rules: crate::css::Sheet,
    css_bytes: usize,
    doc: Doc,
    images: bool,
    assets: Images,
    lists: Vec<Option<u32>>,
    space: bool,
    table: bool,
    cells: usize,
    overflow: bool,
}
impl Parser {
    fn newline(&mut self) {
        if !self.doc.text.is_empty() && !self.doc.text.ends_with('\n') {
            self.doc.text.push('\n')
        }
        self.space = false
    }
    fn text(&mut self, s: &str, pre: bool) {
        if pre {
            self.doc.text.push_str(s);
            return;
        }
        for c in s.chars() {
            if c.is_ascii_whitespace() {
                self.space = true;
                continue;
            }
            if self.space && !self.doc.text.is_empty() && !self.doc.text.ends_with(['\n', ' ']) {
                self.doc.text.push(' ')
            }
            self.space = false;
            self.doc.text.push(c)
        }
    }
    fn visit(
        &mut self,
        e: ElementRef<'_>,
        depth: usize,
        pre: bool,
        parent_size: f32,
        inherited: &std::collections::BTreeMap<String, String>,
    ) {
        let t = e.value().name();
        if depth > 80 || self.overflow {
            self.overflow = true;
            return;
        }
        if matches!(
            t,
            "script"
                | "style"
                | "template"
                | "iframe"
                | "object"
                | "svg"
                | "head"
                | "title"
                | "noscript"
        ) || e.attr("hidden").is_some()
        {
            return;
        }
        let mut vars = inherited.clone();
        let Some(css) = self.rules.cascade(e, &mut vars) else {
            self.overflow = true;
            return;
        };
        let mut pre = pre;
        let mut image_width = e.attr("width").and_then(|v| v.parse::<u32>().ok());
        for (k, v) in css.split(';').filter_map(|s| s.split_once(':')) {
            match k {
                "text-transform" => {
                    vars.insert("transform-text".into(), v.to_owned());
                }
                "white-space" => {
                    vars.insert("pre-line".into(), (v == "pre-line").to_string());
                }
                "width" if !v.contains('%') => {
                    image_width = length(v, parent_size).map(|w| w.round() as u32)
                }
                _ => {}
            }
        }

        let px = css
            .split(';')
            .find_map(|s| {
                s.strip_prefix("font-size:")
                    .and_then(|v| length(v, parent_size))
            })
            .filter(|n| *n > 0.)
            .map(|n| n.clamp(8., 72.));
        let size = px.unwrap_or(parent_size);
        self.css_bytes += css.len();
        if self.css_bytes > 4_000_000 {
            self.overflow = true;
            return;
        }

        let mut styles: Vec<String> = vec![];
        if px.is_some() {
            styles.push(format!("size:{size:.2}"))
        }
        if t == "font"
            && let Some(color) = e.attr("color").and_then(css_color)
        {
            styles.push(format!("fg:{color}"))
        }

        for (k, v) in css.split(';').filter_map(|s| s.split_once(':')) {
            let v = v.trim().trim_end_matches("!important").trim();
            match k.trim() {
                "display" if v == "none" => return,
                "visibility" if v == "hidden" => return,
                "text-align" if matches!(v, "center" | "right" | "end" | "left" | "start") => {
                    styles.push(format!("align:{v}"))
                }
                "font-size" => {}
                "letter-spacing" => {
                    if let Some(n) = length(v, size) {
                        styles.push(format!("spacing:{:.2}", n.clamp(-2., 12.)))
                    }
                }
                "line-height" => {
                    if let Some(n) =
                        length(v, size).or_else(|| v.parse::<f32>().ok().map(|n| n * size))
                        && n.is_finite()
                    {
                        styles.push(format!("line:{:.2}", n.clamp(size, 160.)))
                    }
                }
                "white-space" => pre = matches!(v, "pre" | "pre-wrap" | "break-spaces"),
                "font-weight" if matches!(v, "normal" | "400" | "lighter") => {
                    styles.push("normal-weight".into())
                }
                "font-style" if v == "normal" => styles.push("normal-style".into()),
                "margin-left" | "padding-left" => {
                    if let Some(n) = length(v, size).map(|p| p.round() as u32)
                        && n > 0
                    {
                        styles.push(format!("indent:{}", n.div_ceil(24).min(8)))
                    }
                }
                "font-weight" if v == "bold" || v.parse::<u16>().unwrap_or(0) >= 600 => {
                    styles.push("b".into())
                }
                "font-style" if v == "italic" => styles.push("i".into()),
                "color" => {
                    if let Some(c) = css_color(v) {
                        styles.push(format!("fg:{c}"))
                    }
                }
                "vertical-align" if v == "super" => styles.push("sup".into()),
                "vertical-align" if v == "sub" => styles.push("sub".into()),
                "font-family" if v.contains("arial") || v.contains("helvetica") => {
                    styles.push("face:sans".into())
                }
                "font-family" if v.contains("georgia") || v.contains("times") || v == "serif" => {
                    styles.push("face:serif".into())
                }
                "font-family"
                    if v.contains("mono") || v.contains("consolas") || v.contains("courier") =>
                {
                    styles.push("code".into())
                }
                "background" | "background-color"
                    if !matches!(v, "transparent" | "white" | "#fff" | "#ffffff") =>
                {
                    styles.push(css_color(v).map_or_else(|| "mark".into(), |c| format!("bg:{c}")))
                }
                "text-decoration" | "text-decoration-line" => {
                    if v.contains("underline") {
                        styles.push("u".into())
                    }
                    if v.contains("line-through") {
                        styles.push("s".into())
                    }
                }
                _ => {}
            }
        }
        let block = matches!(
            t,
            "p" | "div"
                | "section"
                | "article"
                | "li"
                | "ol"
                | "ul"
                | "blockquote"
                | "pre"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "tr"
                | "table"
        );
        if block
            && !(matches!(t, "p" | "div")
                && self.doc.text.rsplit('\n').next().is_some_and(|s| {
                    s.strip_suffix(". ")
                        .is_some_and(|n| n.parse::<u32>().is_ok())
                }))
            && !(matches!(t, "p" | "div")
                && ["•  ", "○  ", "●  "]
                    .iter()
                    .any(|s| self.doc.text.ends_with(*s)))
        {
            self.newline()
        }
        let start = self.doc.text.len();
        let space_before = self.space;
        match t {
            "br" => {
                self.doc.text.push('\n');
                self.space = false;
                return;
            }
            "img" => {
                if self.images
                    && self.assets.len() < 32
                    && let Some((ext, data)) = e.attr("src").and_then(decode_image)
                {
                    let key = crate::id();
                    self.newline();
                    if self.doc.text.is_empty() {
                        self.doc.text.push('\n')
                    }
                    self.doc.blocks.push((self.doc.text.len() - 1, key.clone()));
                    self.doc
                        .files
                        .push((key.clone(), format!("Imagen pegada.{ext}")));
                    if let Some(w) = image_width {
                        self.doc.widths.insert(key.clone(), w.clamp(1, 8192));
                    }
                    self.assets.push((key, data));
                } else {
                    self.text(e.attr("alt").unwrap_or(""), false)
                }
            }
            "ol" => self.lists.push(Some(
                e.attr("start").and_then(|v| v.parse().ok()).unwrap_or(1),
            )),
            "ul" => self.lists.push(None),
            "li" => {
                if self.lists.len() > 1 {
                    styles.push(format!("indent:{}", (self.lists.len() - 1).min(8)))
                }

                if let Some(Some(n)) = self.lists.last_mut() {
                    if let Some(value) = e.attr("value").and_then(|v| v.parse().ok()) {
                        *n = value
                    }
                    self.doc.text.push_str(&format!("{n}. "));
                    *n = n.saturating_add(1)
                } else {
                    self.doc.text.push_str("•  ")
                }
            }
            "input" if e.attr("type") == Some("checkbox") => {
                if self.doc.text.ends_with("•  ") {
                    self.doc.text.truncate(self.doc.text.len() - "•  ".len())
                }
                self.doc.text.push_str(if e.attr("checked").is_some() {
                    "●  "
                } else {
                    "○  "
                })
            }
            "strong" => styles.push("b".into()),
            "em" => styles.push("i".into()),
            "del" | "strike" => styles.push("s".into()),
            "code" | "small" | "sup" | "sub" => styles.push(t.into()),
            "blockquote" => styles.push("quote".into()),
            "hr" => {
                self.newline();
                self.doc.text.push_str("──────────");
                self.newline()
            }
            "td" | "th" if self.table => self.text(" ", false),
            "h4" | "h5" | "h6" => styles.push("h3".into()),
            "pre" | "h1" | "h2" | "h3" | "b" | "i" | "mark" | "u" | "s" => {
                styles.push(t.to_owned())
            }
            "a" => {
                if let Some(h) = e.attr("href")
                    && h.len() < 8192
                    && let Ok(url) = url::Url::parse(h)
                    && matches!(url.scheme(), "http" | "https")
                {
                    styles.push(format!("url:{url}"))
                }
            }
            "table" if !self.table => {
                let mut rows = vec![];
                let mut header = false;
                let mut occupied = [0usize; 32];
                let mut merges = Vec::new();
                for (ri, tr) in e
                    .descendent_elements()
                    .filter(|v| {
                        v.value().name() == "tr"
                            && v.ancestors()
                                .filter_map(ElementRef::wrap)
                                .find(|a| a.value().name() == "table")
                                == Some(e)
                    })
                    .enumerate()
                {
                    if ri >= 500 {
                        self.overflow = true;
                        return;
                    }
                    let mut row = vec![];
                    for cell in tr
                        .child_elements()
                        .filter(|v| matches!(v.value().name(), "th" | "td"))
                    {
                        while row.len() < 32 && occupied[row.len()] > ri {
                            row.push(String::new())
                        }
                        let span = |k: &str| {
                            cell.attr(k)
                                .and_then(|v| v.parse::<usize>().ok())
                                .unwrap_or(1)
                                .clamp(1, 501)
                        };
                        let cols = span("colspan");
                        let height = span("rowspan");
                        if row.len() + cols > 32 {
                            self.overflow = true;
                            return;
                        }
                        header |= rows.is_empty() && cell.value().name() == "th";
                        let mut p = Parser {
                            table: true,
                            ..Default::default()
                        };
                        p.visit(cell, depth + 1, false, size, &vars);
                        if p.overflow {
                            self.overflow = true;
                            return;
                        }
                        if occupied[row.len()..row.len() + cols]
                            .iter()
                            .any(|&v| v > ri)
                        {
                            self.overflow = true;
                            return;
                        }
                        if height > 1 || cols > 1 {
                            merges.push(crate::Merge {
                                table: self.doc.tables.len(),
                                row: ri,
                                col: row.len(),
                                rows: height,
                                cols,
                            })
                        }
                        occupied[row.len()..row.len() + cols].fill(ri + height);
                        row.push(p.doc.text.trim().to_owned());
                        row.resize(row.len() + cols - 1, String::new())
                    }
                    if !row.is_empty() || occupied.iter().any(|&v| v > ri) {
                        rows.push(row)
                    }
                }
                if let Some(width) = rows.iter().map(Vec::len).max() {
                    self.cells += rows.len() * width;
                    if self.cells > 4096 {
                        self.overflow = true;
                        return;
                    }
                    for row in &mut rows {
                        row.resize(width, String::new())
                    }
                    let i = self.doc.tables.len();
                    if header {
                        self.doc.headers.push(i)
                    }
                    if self.doc.text.is_empty() {
                        self.doc.text.push('\n')
                    }
                    self.doc
                        .blocks
                        .push((self.doc.text.len() - 1, format!("table-{i}")));
                    for mut m in merges {
                        m.rows = m.rows.min(rows.len() - m.row);
                        if m.rows > 1 || m.cols > 1 {
                            self.doc.merges.push(m)
                        }
                    }
                    self.doc.tables.push(rows)
                }
                return;
            }
            _ => {}
        }
        for child in e.children() {
            if let Some(el) = ElementRef::wrap(child) {
                self.visit(el, depth + 1, pre || t == "pre", size, &vars)
            } else if let Some(s) = child.value().as_text() {
                let content = match vars.get("transform-text").map(String::as_str) {
                    Some("uppercase") => s.to_uppercase(),
                    Some("lowercase") => s.to_lowercase(),
                    Some("capitalize") => s
                        .split_inclusive(char::is_whitespace)
                        .map(|word| {
                            let mut ch = word.chars();
                            ch.next()
                                .map(|c| format!("{}{}", c.to_uppercase(), ch.as_str()))
                                .unwrap_or_default()
                        })
                        .collect(),
                    _ => s.to_string(),
                };
                if vars.get("pre-line").is_some_and(|v| v == "true") {
                    for (i, line) in content.split('\n').enumerate() {
                        if i > 0 {
                            self.doc.text.push('\n');
                            self.space = false
                        }
                        self.text(line, false)
                    }
                } else {
                    self.text(&content, pre || t == "pre")
                }
            }
        }
        if matches!(t, "ol" | "ul") {
            self.lists.pop();
        }
        let mut end = self.doc.text.len();
        if t == "li"
            && let Some(i) = self.doc.text[start..].find('\n')
        {
            end = start + i
        }
        let start = start + usize::from(space_before && self.doc.text[start..].starts_with(' '));
        if start < end && self.doc.styles.len() < 4096 {
            for style in styles.into_iter().take(16) {
                self.doc.styles.push((start, end, style))
            }
        }
        if block {
            self.newline()
        }
    }
}

use crate::css::{color as css_color, length};
fn decode_image(src: &str) -> Option<(&'static str, Vec<u8>)> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (mime, b64) = src.split_once(',')?;
    let (fmt, ext) = match mime.to_ascii_lowercase().as_str() {
        "data:image/png;base64" => (image::ImageFormat::Png, "png"),
        "data:image/jpeg;base64" => (image::ImageFormat::Jpeg, "jpg"),
        "data:image/gif;base64" => (image::ImageFormat::Gif, "gif"),
        "data:image/webp;base64" => (image::ImageFormat::WebP, "webp"),
        _ => return None,
    };
    let data = STANDARD.decode(b64).ok()?;
    if image::guess_format(&data).ok()? != fmt {
        return None;
    }
    let r = image::ImageReader::with_format(std::io::Cursor::new(&data), fmt);
    let (w, h) = r.into_dimensions().ok()?;
    if w == 0 || h == 0 || w > 8192 || h > 8192 || w * h > 16000000 {
        return None;
    }
    Some((ext, data))
}
