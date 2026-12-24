use base64::{Engine, engine::general_purpose::STANDARD as B64};
use ring::{
    aead::*,
    pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};
pub fn now() -> i64 {
    chrono::Local::now().timestamp_millis()
}
pub fn id() -> String {
    let mut b = [0; 12];
    SystemRandom::new().fill(&mut b).unwrap();
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn atomic(p: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut t = tempfile::NamedTempFile::new_in(p.parent().unwrap())?;
    t.write_all(data)?;
    t.as_file().sync_all()?;
    t.persist(p)?;
    Ok(())
}
#[derive(Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Doc {
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub widths: std::collections::BTreeMap<String, u32>,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<(usize, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<(String, String, String)>,
    pub styles: Vec<(usize, usize, String)>,
    pub files: Vec<(String, String)>,
    pub tables: Vec<Vec<Vec<String>>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub merges: Vec<Merge>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Merge {
    pub table: usize,
    pub row: usize,
    pub col: usize,
    pub rows: usize,
    pub cols: usize,
}
impl Merge {
    pub fn at(spans: &[Self], t: usize, r: usize, c: usize) -> Option<(usize, usize)> {
        for m in spans {
            if m.table == t && r >= m.row && c >= m.col && r - m.row < m.rows && c - m.col < m.cols
            {
                return (r == m.row && c == m.col).then_some((m.rows, m.cols));
            }
        }
        Some((1, 1))
    }
}
impl Doc {
    pub fn html(h: &str) -> Self {
        let mut d = Self::default();
        let mut open = Vec::<(String, usize)>::new();
        for m in regex::Regex::new(r"(?s)<[^>]*>|[^<]+|<")
            .unwrap()
            .find_iter(h)
        {
            let s = m.as_str();
            if !s.starts_with('<') {
                d.text.push_str(&html_escape::decode_html_entities(s));
                continue;
            }
            let t = s
                .trim_matches(['<', '>', ' '])
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_lowercase();
            match t.as_str() {
                "h1" | "h2" | "h3" | "p" | "div" | "li" | "tr" | "pre" | "blockquote" => {
                    if !d.text.is_empty() && !d.text.ends_with('\n') {
                        d.text.push('\n')
                    }
                    if t == "li" {
                        d.text.push_str("•  ")
                    }
                }
                "br" => d.text.push('\n'),
                "input" => d.text.push_str(if s.contains("checked") {
                    "●  "
                } else {
                    "○  "
                }),
                "/td" => d.text.push('\t'),
                _ => {}
            }
            if let Some(tag) = t.strip_prefix('/') {
                if let Some(i) = open.iter().rposition(|(k, _)| k == tag) {
                    let (k, a) = open.remove(i);
                    d.styles.push((a, d.text.len(), k))
                }
                if matches!(tag, "h1" | "h2" | "h3" | "div" | "p" | "li" | "pre" | "tr")
                    && !d.text.ends_with('\n')
                {
                    d.text.push('\n')
                }
            } else if matches!(
                t.as_str(),
                "h2" | "h3" | "b" | "strong" | "mark" | "i" | "u" | "s" | "pre" | "a"
            ) {
                open.push((t, d.text.len()))
            }
        }
        while d.text.ends_with('\n') {
            d.text.pop();
        }
        d.styles.retain(|(a, b, _)| a < b && *b <= d.text.len());
        d
    }
    pub fn image_scale(&self, key: &str, size: f32, width: f32) -> f32 {
        (self
            .widths
            .get(key)
            .map_or(size * 0.65, |w| *w as f32)
            .min(width.max(1.)))
            / size.max(1.)
    }
    pub fn anchor(&mut self, cursor: usize, key: String) {
        let pos = crate::panels::byte(&self.text, cursor);
        let end = self.text[pos..]
            .find('\n')
            .map_or(self.text.len(), |i| pos + i);
        self.blocks.push((end, key));
    }
    pub fn track(&mut self, old: &str) {
        let start = old
            .chars()
            .zip(self.text.chars())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c.len_utf8())
            .sum::<usize>();
        let suffix = old[start..]
            .chars()
            .rev()
            .zip(self.text[start..].chars().rev())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c.len_utf8())
            .sum::<usize>();
        let end = old.len() - suffix;
        let new = self.text.len() - suffix;
        for (pos, _) in &mut self.blocks {
            if *pos > end {
                *pos = new + (*pos - end)
            } else if *pos > start {
                *pos = new
            }
        }
        for (a, b, _) in &mut self.styles {
            if *a >= end {
                *a = new + (*a - end)
            } else if *a > start {
                *a = start
            }
            if *b > end {
                *b = new + (*b - end)
            } else if *b > start {
                *b = new
            }
        }
        self.styles.retain(|(a, b, _)| a < b);
    }
    pub fn title(&self) -> &str {
        self.text
            .lines()
            .next()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("New Note")
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    #[serde(skip_serializing_if = "is_zero")]
    pub created: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vault_origin: Option<String>,
    pub id: String,
    pub time: i64,
    pub folder: String,
    pub pin: bool,
    pub deleted: bool,
    pub doc: Doc,
    pub history: Vec<(i64, Doc)>,
    pub vault: Option<Value>,
}
fn is_zero(v: &i64) -> bool {
    *v == 0
}
impl Note {
    fn aad(&self) -> &str {
        self.vault_origin.as_deref().unwrap_or(&self.id)
    }
    pub fn new(folder: String, doc: Doc) -> Self {
        Self {
            id: id(),
            time: now(),
            created: now(),
            folder,
            doc,
            ..Default::default()
        }
    }
    pub fn title(&self) -> &str {
        if self.vault.is_some() {
            "Locked Note"
        } else {
            self.doc.title()
        }
    }
    pub fn checkpoint(&mut self, prev: Doc) {
        if self.history.last().is_none_or(|(t, _)| now() - t > 30000) && prev != Doc::default() {
            self.history.push((self.time, prev));
            if self.history.len() > 20 {
                self.history.remove(0);
            }
        }
        self.time = now()
    }
    fn decode_private(&mut self, bytes: &[u8]) -> Result<(), String> {
        fn legacy_doc(s: &str) -> Doc {
            if s.len() > 3_000_000 {
                return Doc::html(s);
            }
            let parsed = crate::html::clipboard_html(s);
            if parsed.text.is_empty() && parsed.tables.is_empty() {
                Doc::html(s)
            } else {
                parsed
            }
        }
        if let Ok((doc, hist)) = serde_json::from_slice::<(Doc, Vec<(i64, Doc)>)>(bytes) {
            self.doc = doc;
            self.history = hist
        } else {
            let old: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
            self.doc = legacy_doc(old["html"].as_str().ok_or("Unknown format")?);
            for v in old["history"].as_array().into_iter().flatten().rev() {
                if let Some(h) = v["html"].as_str() {
                    self.history
                        .push((v["time"].as_i64().unwrap_or(self.time), legacy_doc(h)))
                }
            }
        }
        self.vault = None;
        Ok(())
    }
    pub fn protect(&mut self, pw: &str) -> Result<(), String> {
        if pw.is_empty() {
            return Err("Enter a password.".into());
        }
        if let Some(v) = &self.vault {
            let bytes = decrypt(v, pw, self.aad())?;
            self.decode_private(&bytes)?;
        } else {
            if !self.doc.files.is_empty() || self.history.iter().any(|(_, d)| !d.files.is_empty()) {
                return Err("The note or its history contains external files.".into());
            }
            self.vault = Some(encrypt(
                &serde_json::to_vec(&(&self.doc, &self.history)).unwrap(),
                pw,
                self.aad(),
            )?);
            self.doc = Doc::default();
            self.history.clear();
        }
        self.time = now();
        Ok(())
    }
}
fn key(pw: &str, salt: &[u8]) -> LessSafeKey {
    let mut k = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        600000.try_into().unwrap(),
        salt,
        pw.as_bytes(),
        &mut k,
    );
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &k).unwrap())
}
pub fn encrypt(bytes: &[u8], pw: &str, name: &str) -> Result<Value, String> {
    let mut salt = [0; 16];
    let mut iv = [0; 12];
    for b in [&mut salt[..], &mut iv[..]] {
        SystemRandom::new().fill(b).map_err(|e| e.to_string())?
    }
    let mut buf = bytes.to_vec();
    key(pw, &salt)
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(iv),
            Aad::from(name.as_bytes()),
            &mut buf,
        )
        .map_err(|e| e.to_string())?;
    Ok(json!({"salt":B64.encode(salt),"iv":B64.encode(iv),"data":B64.encode(buf)}))
}
pub fn decrypt(v: &Value, pw: &str, name: &str) -> Result<Vec<u8>, String> {
    let salt = B64
        .decode(v["salt"].as_str().unwrap_or(""))
        .map_err(|e| e.to_string())?;
    open_with_key(v, &key(pw, &salt), name)
}
fn open_with_key(v: &Value, cipher: &LessSafeKey, name: &str) -> Result<Vec<u8>, String> {
    let get = |k: &str| {
        B64.decode(v[k].as_str().unwrap_or(""))
            .map_err(|e| e.to_string())
    };
    let mut buf = get("data")?;
    let iv = Nonce::try_assume_unique_for_key(&get("iv")?).map_err(|e| e.to_string())?;
    let d = cipher
        .open_in_place(iv, Aad::from(name.as_bytes()), &mut buf)
        .map_err(|_| "Incorrect password or damaged data.")?;
    Ok(d.to_vec())
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent: String,
    pub rule: String,
    pub closed: bool,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Db {
    pub folders: Vec<Folder>,
    pub notes: Vec<Note>,
    pub light: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark_transparency: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    pub widths: [f32; 2],
    pub grid: bool,
    pub side: bool,
}
const DEFAULT_FOLDERS: [(&str, &str); 7] = [
    ("Notas", "Notes"),
    ("Viajes", "Travel"),
    ("Proyectos", "Projects"),
    ("Personal", "Personal"),
    ("Recetas", "Recipes"),
    ("Lecturas", "Reading"),
    ("Archivo", "Archive"),
];

impl Folder {
    // Older libraries stored the original folder label as both name and ID.
    pub fn display_name(&self) -> &str {
        if self.name == self.id {
            if let Some((_, label)) = DEFAULT_FOLDERS.iter().find(|(id, _)| *id == self.id) {
                return label;
            }
        }
        &self.name
    }
}
impl Db {
    fn empty() -> Self {
        let mut db = Self {
            widths: [216., 256.],
            side: true,
            ..Default::default()
        };
        for (id, name) in DEFAULT_FOLDERS {
            db.folders.push(Folder {
                id: id.into(),
                name: name.into(),
                ..Default::default()
            })
        }
        db
    }
    pub fn load(dir: &Path) -> Result<Self, String> {
        let bytes = match fs::read(dir.join("biblioteca.json")) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::empty()),
            Err(e) => return Err(e.to_string()),
        };
        let db: Self = serde_json::from_slice(&bytes)
            .map_err(|e| format!("The library is damaged. The original has been preserved. {e}"))?;
        db.validate()?;
        Ok(db)
    }
    pub fn demo() -> Self {
        let mut db = Self::empty();
        let rows: Vec<(String, String, String)> =
            serde_json::from_str(include_str!("demo.json")).unwrap();
        for (i, (f, title, body)) in rows.into_iter().enumerate() {
            let mut n = Note::new(
                db.folders[f.parse::<usize>().unwrap()].id.clone(),
                Doc::html(&format!("<h1>{title}</h1>{body}")),
            );
            n.time -= [0, 1, 25, 30, 52, 81, 95, 240, 290][i] * 3600000i64;
            db.notes.push(n)
        }
        db
    }
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let p = dir.join("biblioteca.json");
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if p.exists() {
            let old = fs::read(&p).map_err(|e| e.to_string())?;
            atomic(&dir.join("anterior.json"), &old).map_err(|e| e.to_string())?
        }
        atomic(&p, &bytes).map_err(|e| e.to_string())
    }
    pub fn matches(&self, n: &Note, k: &str) -> bool {
        if n.deleted || k == "!" {
            return n.deleted && k == "!";
        }
        if k == "*" || n.folder == k {
            return true;
        }
        let rule = if k.starts_with('#') {
            k
        } else if let Some(f) = self
            .folders
            .iter()
            .find(|f| f.id == k && !f.rule.is_empty())
        {
            &f.rule
        } else {
            return false;
        };
        rule.split('|').any(|group| {
            !group.trim().is_empty()
                && group.split_whitespace().all(|r| match r {
                    tag if tag.starts_with('#') => {
                        crate::index::tags(&n.doc.text).any(|s| s == tag.to_lowercase())
                    }
                    s if s.starts_with("idcarpeta:") || s.starts_with("folder-id:") => {
                        let mut current = &n.folder;
                        let mut found = false;
                        for _ in 0..=self.folders.len() {
                            if current == s.split_once(':').unwrap().1 {
                                found = true;
                                break;
                            }
                            let Some(f) = self.folders.iter().find(|f| &f.id == current) else {
                                break;
                            };
                            current = &f.parent;
                        }
                        found
                    }
                    s if s.starts_with("texto:") || s.starts_with("text:") => {
                        url::form_urlencoded::parse(s.split_once(':').unwrap().1.as_bytes())
                            .next()
                            .is_some_and(|(v, _)| {
                                n.doc.text.to_lowercase().contains(&v.to_lowercase())
                            })
                    }
                    s if s.starts_with("creada:") || s.starts_with("created:") => {
                        s.split_once(':').unwrap().1.parse::<i64>().is_ok_and(|d| {
                            now().saturating_sub(if n.created == 0 { n.time } else { n.created })
                                <= d.saturating_mul(86400000)
                        })
                    }
                    "sin-etiqueta" | "untagged" => {
                        n.vault.is_none() && crate::index::tags(&n.doc.text).next().is_none()
                    }
                    "tareas" | "tasks" => n.doc.text.contains(['○', '●']),
                    "tablas" | "tables" => !n.doc.tables.is_empty(),
                    "enlaces" | "links" if !n.doc.cards.is_empty() => true,
                    "enlaces" | "links" => {
                        n.doc.text.contains("https://")
                            || n.doc.text.contains("http://")
                            || n.doc.text.contains("[[")
                    }
                    "pdf" => n
                        .doc
                        .files
                        .iter()
                        .any(|(_, name)| name.to_lowercase().ends_with(".pdf")),
                    "imágenes" | "images" => n.doc.files.iter().any(|(_, name)| {
                        matches!(
                            name.rsplit('.')
                                .next()
                                .unwrap_or("")
                                .to_lowercase()
                                .as_str(),
                            "png" | "jpeg" | "jpg" | "webp" | "gif"
                        )
                    }),
                    "audio" => n.doc.files.iter().any(|(_, name)| {
                        matches!(
                            name.rsplit('.')
                                .next()
                                .unwrap_or("")
                                .to_lowercase()
                                .as_str(),
                            "mp3" | "wav" | "m4a" | "webm" | "ogg" | "flac"
                        )
                    }),
                    s if s.starts_with("días:") || s.starts_with("days:") => {
                        s.split_once(':').unwrap().1.parse::<i64>().is_ok_and(|d| {
                            now().saturating_sub(n.time) < d.saturating_mul(86400000)
                        })
                    }
                    s if s.starts_with("carpeta:") || s.starts_with("folder:") => {
                        self.folders.iter().any(|f| {
                            n.folder == f.id
                                && [f.name.as_str(), f.display_name()].iter().any(|name| {
                                    name.to_lowercase().replace(' ', "-")
                                        == s.split_once(':').unwrap().1.to_lowercase()
                                })
                        })
                    }
                    "fijadas" | "pinned" => n.pin,
                    "pendientes" | "pending" => n.doc.text.contains('○'),
                    "adjuntos" | "attachments" => !n.doc.files.is_empty(),
                    "bloqueadas" | "locked" => n.vault.is_some(),
                    "hoy" | "today" => now().saturating_sub(n.time) < 86400000,
                    _ => n.doc.text.to_lowercase().contains(&r.to_lowercase()),
                })
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo() {
        let d = Db::demo();
        assert_eq!(d.notes.len(), 9);
        assert!(d.notes[0].doc.text.contains("○  Download"));
        assert!(d.matches(&d.notes[0], "Viajes"))
    }
    #[test]
    fn secure() {
        let mut n = Db::demo().notes.remove(0);
        let d = n.doc.clone();
        n.protect("prueba").unwrap();
        assert!(!serde_json::to_string(&n).unwrap().contains("Kyoto"));
        assert!(n.protect("error").is_err());
        n.protect("prueba").unwrap();
        assert!(n.doc == d)
    }
    #[test]
    fn styles() {
        let mut d = Doc::html("á<b>é</b>");
        d.text.insert_str(0, "一");
        d.track("áé");
        assert_eq!(&d.text[d.styles[0].0..d.styles[0].1], "é")
    }
}

impl Doc {
    pub fn export(&self, html: bool) -> String {
        self.render(html, |_, _| {})
    }
    pub fn embedded(&self, dir: &Path) -> Result<String, String> {
        use base64::Engine;
        let mut failure = None;
        let mut used = std::collections::HashSet::new();
        let page = self.render(true, |out, key| {
            if failure.is_some() || !used.insert(key.to_owned()) {
                return;
            }
            let Some((_, name)) = self.files.iter().find(|(k, _)| k == key) else {
                return;
            };
            if key.len() != 24 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
                failure = Some("Invalid attachment ID.".to_owned());
                return;
            }
            let path = dir.join("Adjuntos").join(key);
            if fs::metadata(&path).is_ok_and(|m| {
                m.len() > 67108864 || m.len() * 4 / 3 + out.len() as u64 > 256 * 1024 * 1024
            }) {
                failure = Some("The export exceeds the memory limit.".into());
                return;
            }
            let bytes = match fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    failure = Some(format!("{name} · {e}"));
                    return;
                }
            };
            let ext = name
                .rsplit_once('.')
                .map_or("", |(_, x)| x)
                .to_ascii_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "gif" => "image/gif",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "wav" => "audio/wav",
                "mp3" => "audio/mpeg",
                "flac" => "audio/flac",
                "ogg" => "audio/ogg",
                "m4a" => "audio/mp4",
                "mp4" => "video/mp4",
                "webm" => "video/webm",
                "mov" => "video/quicktime",
                "pdf" => "application/pdf",
                _ => "application/octet-stream",
            };
            let attr = html_escape::encode_double_quoted_attribute(name);
            let width = self
                .widths
                .get(key)
                .map(|w| format!(" width=\"{w}\""))
                .unwrap_or_default();
            let (prefix, end) = match mime.split('/').next().unwrap() {
                "image" => (format!("<img alt=\"{attr}\"{width} src=\""), "\">".into()),
                elem @ ("video" | "audio") => (
                    format!("<{elem} controls preload=\"metadata\" src=\""),
                    format!("\"></{elem}>"),
                ),
                _ => (
                    format!("<a download=\"{attr}\" href=\""),
                    format!("\">{}</a>", html_escape::encode_text(name)),
                ),
            };
            out.push_str(&format!("<figure>{prefix}data:{mime};base64,"));
            base64::engine::general_purpose::STANDARD.encode_string(bytes, out);
            out.push_str(&end);
            out.push_str("</figure>");
        });
        failure.map_or(Ok(page), Err)
    }
    fn render(&self, html: bool, mut embed: impl FnMut(&mut String, &str)) -> String {
        if !html {
            let mut out = self.text.clone();
            for (_, url, _) in &self.cards {
                out.push('\n');
                out.push_str(url)
            }
            for table in &self.tables {
                for row in table {
                    out.push('\n');
                    out.push_str(&row.join("\t"))
                }
            }
            return out;
        }
        let mut out = String::from(
            "<!doctype html><meta charset=utf-8><style>body{font:16px 'Segoe UI',sans-serif;max-width:900px;margin:40px auto;white-space:pre-wrap}figure{margin:12px 0}img,video,audio{max-width:100%;height:auto}table{border-collapse:collapse}td{border:1px solid #ccc;padding:6px 12px}</style>",
        );
        let render_table = |index: usize| {
            let table = &self.tables[index];
            let mut html = String::new();
            html.push_str("<table>");
            for (i, row) in table.iter().enumerate() {
                let tag = if i == 0 && self.headers.contains(&index) {
                    "th"
                } else {
                    "td"
                };
                html.push_str("<tr>");
                for (j, cell) in row.iter().enumerate() {
                    let Some((rs, cs)) = Merge::at(&self.merges, index, i, j) else {
                        continue;
                    };
                    let mut spans = String::new();
                    if rs > 1 {
                        spans.push_str(&format!(" rowspan=\"{rs}\""))
                    }
                    if cs > 1 {
                        spans.push_str(&format!(" colspan=\"{cs}\""))
                    }
                    html.push_str(&format!(
                        "<{tag}{spans}>{}</{tag}>",
                        html_escape::encode_text(cell)
                    ))
                }
                html.push_str("</tr>")
            }
            html.push_str("</table>");
            html
        };
        let mut rendered = vec![false; self.tables.len()];
        let mut a = 0;
        for line in self.text.split('\n') {
            let b = a + line.len();
            let tag = if self
                .styles
                .iter()
                .any(|(i, j, k)| *i <= a && a < *j && k == "quote")
            {
                "blockquote"
            } else if a == 0 {
                "h1"
            } else if let Some((_, _, t)) = self.styles.iter().find(|(i, j, t)| {
                *i <= a && *j > a && matches!(t.as_str(), "h1" | "h2" | "h3" | "pre")
            }) {
                t.as_str()
            } else {
                "div"
            };
            let indent = self
                .styles
                .iter()
                .find_map(|(i, j, k)| {
                    if *i <= a && a < *j {
                        k.strip_prefix("indent:")?.parse::<u8>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0)
                .min(8);
            let mut block = String::new();
            if indent != 0 {
                block.push_str(&format!("margin-left:{}px;", indent as usize * 24))
            }
            if let Some(v) = self.styles.iter().find_map(|(i, j, k)| {
                if *i <= a && a < *j {
                    k.strip_prefix("align:")
                } else {
                    None
                }
            }) && matches!(v, "right" | "end" | "center" | "left" | "start")
            {
                block.push_str(&format!("text-align:{v};"))
            }
            if block.is_empty() {
                out.push_str(&format!("<{tag}>"))
            } else {
                out.push_str(&format!("<{tag} style=\"{block}\">"))
            }
            let mut cuts = vec![a, b];
            for (i, j, _) in &self.styles {
                for &k in [i, j] {
                    if k > a && k < b && self.text.is_char_boundary(k) {
                        cuts.push(k)
                    }
                }
            }
            cuts.sort_unstable();
            cuts.dedup();
            if line.is_empty() {
                out.push_str("<br>")
            }
            for range in cuts.windows(2) {
                let mut fragment =
                    html_escape::encode_text(&self.text[range[0]..range[1]]).to_string();
                for (i, j, style) in &self.styles {
                    if *i <= range[0]
                        && *j >= range[1]
                        && let Some(h) = style.strip_prefix("url:")
                        && let Ok(link) = url::Url::parse(h)
                        && matches!(link.scheme(), "https" | "http")
                    {
                        fragment = format!(
                            "<a href=\"{}\">{fragment}</a>",
                            html_escape::encode_double_quoted_attribute(h)
                        )
                    } else if *i <= range[0]
                        && *j >= range[1]
                        && let Some((kind, hex)) = style.split_once(':')
                        && matches!(kind, "fg" | "bg")
                        && matches!(hex.len(), 6 | 8)
                        && hex.bytes().all(|c| c.is_ascii_hexdigit())
                    {
                        let prop = if kind == "fg" {
                            "color"
                        } else {
                            "background-color"
                        };
                        fragment = format!("<span style=\"{prop}:#{hex}\">{fragment}</span>")
                    } else if *i <= range[0]
                        && *j >= range[1]
                        && let Some(v) = crate::css::export(style)
                    {
                        fragment = format!("<span style=\"{v}\">{fragment}</span>")
                    } else if *i <= range[0]
                        && *j >= range[1]
                        && matches!(
                            style.as_str(),
                            "b" | "i"
                                | "u"
                                | "s"
                                | "mark"
                                | "strong"
                                | "sup"
                                | "sub"
                                | "small"
                                | "code"
                        )
                    {
                        fragment = format!("<{style}>{fragment}</{style}>")
                    }
                }
                out.push_str(&fragment)
            }
            out.push_str(&format!("</{tag}>"));
            for (at, key) in &self.blocks {
                if a <= *at && *at <= b {
                    embed(&mut out, key)
                }
                if a <= *at
                    && *at <= b
                    && let Some(i) = key
                        .strip_prefix("table-")
                        .and_then(|n| n.parse::<usize>().ok())
                    && i < rendered.len()
                    && !rendered[i]
                {
                    out.push_str(&render_table(i));
                    rendered[i] = true
                }
            }
            a = b + 1;
        }
        for (k, _) in &self.files {
            embed(&mut out, k)
        }
        for (_, url, title) in &self.cards {
            if let Ok(link) = url::Url::parse(url)
                && matches!(link.scheme(), "https" | "http")
            {
                out.push_str(&format!(
                    "<a href=\"{}\">{}</a>",
                    html_escape::encode_double_quoted_attribute(url),
                    html_escape::encode_text(title)
                ))
            }
        }
        for (idx, done) in rendered.into_iter().enumerate() {
            if !done {
                out.push_str(&render_table(idx))
            }
        }

        out
    }
}

// The editing copy is never part of Db. Only authenticated ciphertext crosses the storage boundary.
pub struct PrivateEdit {
    aad: String,
    key: LessSafeKey,
    salt: Vec<u8>,
    pub uid: String,

    pub changed: Option<std::time::Instant>,
}
impl PrivateEdit {
    pub fn start(n: &Note, pw: &str) -> Result<Self, String> {
        let salt = B64
            .decode(
                n.vault
                    .as_ref()
                    .and_then(|v| v["salt"].as_str())
                    .ok_or("Missing key.")?,
            )
            .map_err(|e| e.to_string())?;
        Ok(Self {
            key: key(pw, &salt),
            salt,
            uid: n.id.clone(),
            aad: n.aad().to_owned(),

            changed: None,
        })
    }
    pub fn open(&self, n: &Note) -> Result<Note, String> {
        let bytes = open_with_key(
            n.vault.as_ref().ok_or("Note has no password")?,
            &self.key,
            &self.aad,
        )?;
        let mut note = Note {
            id: id(),
            time: n.time,
            ..Default::default()
        };
        note.decode_private(&bytes)?;
        Ok(note)
    }
    pub fn wrap(&self, note: &Note) -> Result<Value, String> {
        let mut iv = [0; 12];
        SystemRandom::new()
            .fill(&mut iv)
            .map_err(|e| e.to_string())?;
        let mut buf = serde_json::to_vec(&(&note.doc, &note.history)).map_err(|e| e.to_string())?;
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(iv),
                Aad::from(self.aad.as_bytes()),
                &mut buf,
            )
            .map_err(|e| e.to_string())?;
        Ok(json!({"salt":B64.encode(&self.salt),"iv":B64.encode(iv),"data":B64.encode(buf)}))
    }
}

impl Db {
    pub fn reparent(&mut self, source: &str, dest: &str) -> bool {
        if source == "Notas" || source.is_empty() {
            return false;
        }
        let mut k = dest;
        for _ in 0..=self.folders.len() {
            if k == source {
                return false;
            }
            if k.is_empty() {
                break;
            }
            let Some(f) = self.folders.iter().find(|f| f.id == k && f.rule.is_empty()) else {
                return false;
            };
            k = &f.parent;
        }
        if !k.is_empty() {
            return false;
        }
        let Some(f) = self
            .folders
            .iter_mut()
            .find(|f| f.id == source && f.rule.is_empty())
        else {
            return false;
        };
        f.parent = dest.into();
        if let Some(f) = self.folders.iter_mut().find(|f| f.id == dest) {
            f.closed = false
        }
        true
    }
}
