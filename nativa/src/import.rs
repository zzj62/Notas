//! Explicit, one-way import of the previous Notas library.
use super::*;
use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<table\b[^>]*>.*?</table>|<div\b[^>]*(?:data-src|data-web)=["'][^"']+["'][^>]*>.*?</div>|<img\b[^>]*>"#).unwrap()
});
static ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(data-src|src|alt|data-name|data-web)=["']([^"']+)["']"#).unwrap()
});
static ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<tr\b[^>]*>(.*?)</tr>").unwrap());
static CELL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<t[dh]\b[^>]*>(.*?)</t[dh]>").unwrap());
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)<a\b[^>]*data-note="([A-Za-z0-9-]+)"[^>]*>"#).unwrap());

pub fn parse_table(html: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<_>> = ROW
        .captures_iter(html)
        .map(|row| {
            CELL.captures_iter(&row[1])
                .map(|cell| Doc::html(&cell[1]).text)
                .collect()
        })
        .collect();
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 || cols.saturating_mul(rows.len()) > 100_000 {
        return vec![];
    }
    for row in &mut rows {
        row.resize(cols, String::new())
    }
    rows
}

struct Importer {
    assets: PathBuf,
    dest: PathBuf,
    seen: HashMap<String, String>,
    missing: HashSet<String>,
}
impl Importer {
    fn asset(&mut self, file: &str) -> Option<String> {
        if let Some(k) = self.seen.get(file) {
            return Some(k.clone());
        }
        let (stem, ext) = file.split_once('.')?;
        if stem.len() != 32
            || !stem.bytes().all(|c| c.is_ascii_hexdigit())
            || !matches!(
                ext,
                "png" | "jpg" | "webp" | "gif" | "bin" | "pdf" | "mp3" | "webm" | "wav" | "m4a"
            )
        {
            return None;
        }
        let path = self.assets.join(file).canonicalize().ok()?;
        if path.parent()? != self.assets.canonicalize().ok()?
            || fs::metadata(&path).ok()?.len() > 67108864
        {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let k = format!("{:x}", Sha256::digest(&bytes))[..24].to_string();
        let dest = self.dest.join(&k);
        if dest.exists() {
            if fs::read(dest).ok()? != bytes {
                return None;
            }
        } else {
            atomic(&dest, &bytes).ok()?
        }
        self.seen.insert(file.into(), k.clone());
        Some(k)
    }
    fn parse(&mut self, h: &str) -> Doc {
        let mut clean = String::new();
        let mut end = 0;
        let mut d = Doc::default();
        let mut links = vec![];
        for m in BLOCK.find_iter(h) {
            clean.push_str(&h[end..m.start()]);
            end = m.end();
            let s = m.as_str();
            let at = Doc::html(&clean).text.len();
            if s.starts_with("<table") {
                let rows = parse_table(s);
                if rows.is_empty() {
                    clean.push_str(s);
                    continue;
                }
                let i = d.tables.len();
                d.blocks.push((at, format!("table-{i}")));
                if s.contains("<th>") || s.contains("<thead") {
                    d.headers.push(i)
                }
                d.tables.push(rows);
            } else {
                let mut attrs = HashMap::new();
                for c in ATTR.captures_iter(s) {
                    attrs
                        .entry(c[1].to_owned())
                        .or_insert_with(|| html_escape::decode_html_entities(&c[2]).into_owned());
                }
                if let Some(web) = attrs.get("data-web") {
                    let k = id();
                    let title = Doc::html(s).text.chars().take(120).collect();
                    d.cards.push((k.clone(), web.clone(), title));
                    d.blocks.push((at, k));
                } else if let Some(src) = attrs.get("data-src").or_else(|| attrs.get("src")) {
                    let file = src
                        .trim_start_matches("/assets/")
                        .split('?')
                        .next()
                        .unwrap_or("");
                    if let Some(k) = self.asset(file) {
                        let name = attrs
                            .get("data-name")
                            .or_else(|| attrs.get("alt"))
                            .map_or(file, |n| n.as_str())
                            .replace(['/', '\\', ':'], "-");
                        let name = if s.contains("<audio")
                            && windows_io::media(&name).is_none()
                            && let Some((_, ext)) = file.rsplit_once('.')
                        {
                            format!("{name}.{ext}")
                        } else {
                            name
                        };
                        d.blocks.push((at, k.clone()));
                        d.files.push((k, name));
                    } else {
                        self.missing.insert(file.chars().take(80).collect());
                        clean.push_str("<div>[Adjunto no importado]</div>")
                    }
                }
            }
            clean.push_str("<br>");
        }
        clean.push_str(&h[end..]);
        for link in LINK.captures_iter(&clean) {
            links.push((
                Doc::html(&clean[..link.get(0).unwrap().start()]).text.len(),
                link[1].to_string(),
            ))
        }
        let mut parsed = Doc::html(&clean);
        for (start, key) in links {
            if let Some((_, _, style)) = parsed
                .styles
                .iter_mut()
                .find(|(a, _, t)| *a >= start && t == "a")
            {
                *style = format!("note:{key}")
            }
        }
        for (pos, _) in &mut d.blocks {
            *pos = (*pos).min(parsed.text.len())
        }
        d.text = parsed.text;
        d.styles = parsed.styles;
        d
    }
}
impl App {
    pub fn import_legacy(&mut self, root: PathBuf) -> Result<(), String> {
        let raw = fs::read(root.join("notas.json")).map_err(|e| e.to_string())?;
        let data: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let rows = data["notes"].as_array().ok_or("Biblioteca inválida.")?;
        let mut loader = Importer {
            assets: root.join("Adjuntos"),
            dest: self.dir.join("Adjuntos"),
            seen: Default::default(),
            missing: Default::default(),
        };
        let mut ids = self
            .db
            .notes
            .iter()
            .map(|n| n.id.clone())
            .collect::<HashSet<_>>();
        let root = self
            .db
            .folders
            .iter()
            .find(|f| f.name == "Importadas" && f.parent.is_empty());
        let key = root.map(|f| f.id.clone()).unwrap_or_else(id);
        let mut folders = Vec::new();
        if root.is_none() {
            folders.push(Folder {
                id: key.clone(),
                name: "Importadas".into(),
                ..Default::default()
            })
        }
        let mut parents = HashMap::new();
        let mut pending = data["folders"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| Some((f["id"].as_str().or(f.as_str())?, f)))
            .collect::<Vec<_>>();
        let mut rules = vec![];
        while !pending.is_empty() {
            let prev = pending.len();
            pending.retain(|&(old, f)| {
                let parent = f["parent"].as_str().unwrap_or_default();
                if !parent.is_empty()
                    && !parents.contains_key(parent)
                    && data["folders"]
                        .as_array()
                        .is_some_and(|all| all.iter().any(|a| a["id"] == parent))
                {
                    return true;
                }
                let parent = parents.get(parent).unwrap_or(&key).clone();
                let name = f["name"].as_str().unwrap_or(old);
                let smart = f["smart"] == true;
                let new = if let Some(existing) =
                    self.db.folders.iter().find(|x| {
                        x.name == name && x.parent == parent && smart != x.rule.is_empty()
                    }) {
                    existing.id.clone()
                } else {
                    let uid = id();
                    if smart {
                        rules.push((folders.len(), f))
                    }
                    folders.push(Folder {
                        id: uid.clone(),
                        name: name.into(),
                        parent,
                        ..Default::default()
                    });
                    uid
                };
                parents.insert(old.to_owned(), new);
                false
            });
            if pending.len() == prev {
                return Err("Hay una referencia circular entre carpetas.".into());
            }
        }
        for (i, f) in rules {
            let mut terms = vec![];
            for r in f["rules"].as_array().into_iter().flatten() {
                let v = r["value"].as_str().unwrap_or_default();
                terms.push(match r["type"].as_str().unwrap_or_default() {
                    "folder" => format!(
                        "idcarpeta:{}",
                        parents.get(v).map_or("ausente", String::as_str)
                    ),
                    "text" => format!(
                        "texto:{}",
                        url::form_urlencoded::byte_serialize(v.as_bytes()).collect::<String>()
                    ),
                    "tag" => format!("#{}", v.trim_start_matches('#')),
                    "modified" => format!("días:{v}"),
                    "created" => format!("creada:{v}"),
                    "noTag" => "sin-etiqueta".into(),
                    "pin" => "fijadas".into(),
                    "locked" => "bloqueadas".into(),
                    "tasks" => "tareas".into(),
                    "pending" => "pendientes".into(),
                    "files" => "adjuntos".into(),
                    "images" => "imágenes".into(),
                    "links" => "enlaces".into(),
                    t @ ("audio" | "pdf") => t.into(),
                    _ => return Err("Filtro desconocido en una carpeta inteligente.".into()),
                });
            }
            if terms.is_empty() {
                return Err("Carpeta inteligente sin filtros.".into());
            }
            folders[i].rule = terms.join(if f["any"] == true { " | " } else { " " });
        }
        let mut notes = vec![];
        for n in rows {
            let Some(uid) = n["id"].as_str() else {
                continue;
            };
            if uid.is_empty() || !ids.insert(uid.to_owned()) {
                continue;
            }
            let folder = n["folder"]
                .as_str()
                .and_then(|s| parents.get(s))
                .unwrap_or(&key)
                .to_owned();
            let mut note = Note::new(folder, Doc::default());
            note.id = uid.into();
            note.time = n["time"].as_i64().unwrap_or(now());
            note.created = n["created"].as_i64().unwrap_or(note.time);
            note.deleted = n["deleted"] == true || n["deleted"].as_i64().is_some_and(|t| t > 0);
            note.pin = n["pin"] == true;
            if !n["vault"].is_null() {
                note.vault = Some(n["vault"].clone())
            } else {
                note.doc = loader.parse(n["html"].as_str().unwrap_or(""));
                for past in n["history"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(20)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                {
                    if let Some(h) = past["html"].as_str() {
                        note.history
                            .push((past["time"].as_i64().unwrap_or(note.time), loader.parse(h)))
                    }
                }
            }
            notes.push(note);
        }
        if notes.is_empty() && folders.len() <= usize::from(root.is_none()) {
            return Err("No se encontraron notas nuevas para importar.".into());
        }
        let count = notes.len();
        let selected = notes.iter().find(|n| !n.deleted).map_or_else(
            || folders.first().map_or(key, |f| f.id.clone()),
            |n| n.folder.clone(),
        );
        let mut db = self.db.clone();
        db.folders.extend(folders);
        db.notes.extend(notes);
        db.validate()?;
        self.db = db;
        self.change();
        self.filter(selected);
        self.say(format!(
            "{count} notas importadas · {} adjuntos omitidos",
            loader.missing.len()
        ));
        Ok(())
    }
}
