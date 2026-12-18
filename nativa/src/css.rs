//! CSS resolved once at paste time. Only values representable in a note leave this module.
use cssparser::Parser;
use regex::Regex;
use scraper::{ElementRef, Selector};
use selectors::parser::{ParseRelative, SelectorList};
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Default)]
pub struct Sheet {
    rules: Vec<(Selector, String)>,
    budget: usize,
}
fn specificity(s: &str) -> Option<u32> {
    let sel = SelectorList::parse(
        &scraper::selector::Parser,
        &mut Parser::new(s),
        ParseRelative::No,
    )
    .ok()?;
    Some(sel.slice().first()?.specificity())
}
impl Sheet {
    pub fn read(s: &str) -> Self {
        static SHEET: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?is)<style\b[^>]*>(.*?)</style\s*>").unwrap());
        static COMMENTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").unwrap());
        let mut rules = Vec::new();
        let mut total = 0;
        'outer: for cap in SHEET.captures_iter(s).take(12) {
            let text = COMMENTS.replace_all(&cap[1], "");
            for block in text.split('}') {
                let Some((head, body)) = block.split_once('{') else {
                    continue;
                };
                if body.len() > 4096 || body.contains('{') || head.len() > 2048 {
                    continue;
                }
                for sel in head.split(',').take(24) {
                    let sel = sel.trim();
                    if sel.is_empty()
                        || sel.len() > 180
                        || sel.matches('(').count() > 2
                        || sel.contains(":has(")
                        || sel.split_ascii_whitespace().count() > 6
                        || sel.matches(['+', '~', '>']).count() > 5
                    {
                        continue;
                    }
                    if let Some(spec) = specificity(sel)
                        && let Ok(selector) = Selector::parse(sel)
                    {
                        total += body.len();
                        if total > 128000 || rules.len() >= 256 {
                            break 'outer;
                        }
                        rules.push((spec, selector, body.to_owned()))
                    }
                }
            }
        }
        rules.sort_by_key(|r| r.0);
        Self {
            rules: rules.into_iter().map(|(_, s, d)| (s, d)).collect(),
            budget: 1_000_000,
        }
    }
    pub fn cascade(
        &mut self,
        e: ElementRef<'_>,
        vars: &mut BTreeMap<String, String>,
    ) -> Option<String> {
        self.budget = self.budget.checked_sub(self.rules.len())?;
        if self.rules.is_empty() && e.attr("style").is_none() {
            return Some(String::new());
        }
        let mut props = BTreeMap::new();
        let mut bytes = 0;
        for body in self
            .rules
            .iter()
            .filter(|(s, _)| s.matches(&e))
            .map(|(_, s)| s.as_str())
            .chain(e.attr("style"))
        {
            bytes += body.len();
            if bytes > 32768 {
                return None;
            }
            for (prop, value) in body.split(';').filter_map(|s| s.split_once(':')) {
                let name = prop.trim();
                if name.len() > 64 || value.len() > 1024 {
                    continue;
                }
                let prop = if name.starts_with("--") {
                    name.to_owned()
                } else {
                    name.to_ascii_lowercase()
                };
                let (v, important) = match value.rsplit_once('!') {
                    Some((v, i)) if i.trim().eq_ignore_ascii_case("important") => (v.trim(), true),
                    _ => (value.trim(), false),
                };
                if v.is_empty()
                    || v.contains("url(")
                    || (!important && matches!(props.get(&prop), Some((true, _))))
                {
                    continue;
                }
                if prop == "font" {
                    let mut family: Option<usize> = None;
                    for part in v.split_ascii_whitespace() {
                        if let Some(rest) = family {
                            if let Some(i) = v[rest..].find(part) {
                                let part = &v[rest + i..];
                                insert(&mut props, "font-family", part, important)
                            }
                            break;
                        }
                        match part {
                            "italic" | "oblique" => {
                                insert(&mut props, "font-style", "italic", important)
                            }
                            "bold" | "bolder" | "500" | "600" | "700" | "800" | "900" => {
                                insert(&mut props, "font-weight", part, important)
                            }
                            _ => {
                                let (size, line) = part.split_once('/').unwrap_or((part, ""));
                                if length(size, 15.).is_some() {
                                    insert(&mut props, "font-size", size, important);
                                    if !line.is_empty() {
                                        insert(&mut props, "line-height", line, important)
                                    }
                                    family = Some(v.find(part).unwrap_or_default() + part.len());
                                }
                            }
                        }
                    }
                } else {
                    props.insert(prop, (important, v));
                }
            }
        }
        for (k, (_, v)) in &props {
            if k.starts_with("--") && vars.len() < 64 && v.len() <= 256 {
                vars.insert(k.clone(), v.to_string());
            }
        }
        let mut css = String::new();
        for (k, (_, raw)) in props {
            if k.starts_with("--") {
                continue;
            }
            let mut value = raw.to_owned();
            for _ in 0..8 {
                let Some(i) = value.rfind("var(") else { break };
                let Some(end) = value[i..].find(')').map(|n| i + n) else {
                    break;
                };
                let var = &value[i + 4..end];
                let (name, fallback) = var.split_once(',').unwrap_or((var, ""));
                let resolved = vars
                    .get(name.trim())
                    .map_or(fallback.trim(), String::as_str)
                    .to_owned();
                value.replace_range(i..=end, &resolved);
                if value.len() > 1024 {
                    return None;
                }
            }
            if value.contains([';', '{', '}']) || value.contains("var(") {
                continue;
            }
            value.make_ascii_lowercase();
            css.push_str(&k);
            css.push(':');
            css.push_str(&value);
            css.push(';');
        }
        Some(css)
    }
}
fn insert<'a>(
    props: &mut BTreeMap<String, (bool, &'a str)>,
    key: &str,
    v: &'a str,
    important: bool,
) {
    if important || !matches!(props.get(key), Some((true, _))) {
        props.insert(key.into(), (important, v));
    }
}
pub fn color(raw: &str) -> Option<String> {
    use cssparser_color::{Color, hsl_to_rgb};

    let mut parser = Parser::new(raw);
    let c = Color::parse(&mut parser).ok()?;
    parser.expect_exhausted().ok()?;
    let byte = |x: f32| (x * 255.).round() as u8;
    let (r, g, b, a) = match c {
        Color::Rgba(c) => (c.red, c.green, c.blue, c.alpha),
        Color::Hsl(c) => {
            let (r, g, b) = hsl_to_rgb(
                c.hue.unwrap_or(0.).rem_euclid(360.) / 360.,
                c.saturation.unwrap_or(0.),
                c.lightness.unwrap_or(0.),
            );
            (byte(r), byte(g), byte(b), c.alpha.unwrap_or(1.))
        }
        _ => return None,
    };
    let a = byte(a);
    match a {
        0 => None,
        255 => Some(format!("{r:02x}{g:02x}{b:02x}")),
        _ => Some(format!("{r:02x}{g:02x}{b:02x}{a:02x}")),
    }
}
pub fn length(v: &str, em: f32) -> Option<f32> {
    let v = v.trim();
    if let Some(expr) = v.strip_prefix("calc(").and_then(|v| v.strip_suffix(')'))
        && !expr.contains(['(', ')'])
    {
        let mut parts = expr.split_ascii_whitespace();
        let mut result = length(parts.next()?, em)?;
        while let Some(op) = parts.next() {
            let n = parts.next()?;
            result = match op {
                "+" => result + length(n, em)?,
                "-" => result - length(n, em)?,
                "*" => result * n.parse::<f32>().ok()?,
                "/" => result / n.parse::<f32>().ok()?,
                _ => return None,
            }
        }
        return result.is_finite().then_some(result);
    }
    for (suffix, factor) in [
        ("rem", 16.),
        ("em", em),
        ("%", em / 100.),
        ("px", 1.),
        ("pt", 96. / 72.),
    ] {
        if let Some(n) = v.strip_suffix(suffix) {
            let px = n.parse::<f32>().ok()? * factor;
            return px.is_finite().then_some(px);
        }
    }
    (v == "0").then_some(0.)
}

pub fn export(style: &str) -> Option<String> {
    match style {
        "face:serif" => Some("font-family:Georgia,serif".into()),
        "face:sans" => Some("font-family:Arial,sans-serif".into()),
        "normal-weight" => Some("font-weight:normal".into()),
        "normal-style" => Some("font-style:normal".into()),
        _ => {
            let (k, v) = style.split_once(':')?;
            let value = v.parse::<f32>().ok().filter(|n| n.is_finite())?;
            let prop = match k {
                "size" => "font-size",
                "spacing" => "letter-spacing",
                "line" => "line-height",
                _ => return None,
            };
            Some(format!("{prop}:{value}px"))
        }
    }
}
