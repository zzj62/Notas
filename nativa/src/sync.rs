use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

fn hash<T: Serialize>(v: &T) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(v).unwrap()))
}
fn io(e: impl ToString) -> String {
    e.to_string()
}
type Index = HashMap<String, String>;
fn fingerprints(db: &Db) -> Index {
    let mut map = Index::new();
    for n in &db.notes {
        map.insert(n.id.clone(), hash(n));
    }
    for f in &db.folders {
        map.insert(f.id.clone(), hash(f));
    }
    map
}
fn merge(local: &mut Db, mut remote: Db, last: &Index) -> Result<usize, String> {
    let mut duplicates = 0;
    let mut renamed = BTreeMap::new();
    for f in &remote.folders {
        if let Some(here) = local.folders.iter().find(|x| x.id == f.id) {
            let old = last.get(&f.id);
            if old != Some(&hash(here))
                && old != Some(&hash(f))
                && (here.name != f.name || here.parent != f.parent || here.rule != f.rule)
            {
                renamed.insert(f.id.clone(), id());
                duplicates += 1;
            }
        }
    }
    for f in &mut remote.folders {
        if let Some(new) = renamed.get(&f.id) {
            f.id = new.clone();
            f.name.push_str(" (conflicto)");
        }
        if let Some(new) = renamed.get(&f.parent) {
            f.parent = new.clone()
        }
        for (old, new) in &renamed {
            f.rule = f
                .rule
                .replace(&format!("idcarpeta:{old}"), &format!("idcarpeta:{new}"));
        }
    }
    for f in remote.folders {
        if let Some(here) = local.folders.iter_mut().find(|x| x.id == f.id) {
            if last.get(&f.id) == Some(&hash(here)) {
                *here = f
            }
        } else {
            local.folders.push(f)
        }
    }
    for mut n in remote.notes {
        if let Some(new) = renamed.get(&n.folder) {
            n.folder = new.clone();
        }
        if let Some(here) = local.notes.iter_mut().find(|x| x.id == n.id) {
            let old = last.get(&n.id);
            if hash(here) == hash(&n) || old == Some(&hash(&n)) {
                continue;
            }
            if old == Some(&hash(here)) {
                *here = n;
                continue;
            }
            if n.vault.is_some() {
                n.vault_origin.get_or_insert_with(|| n.id.clone());
            } else {
                n.doc.text.push_str("\n\n#conflicto");
            }
            n.id = id();
            n.deleted = false;
            duplicates += 1;
        }
        local.notes.push(n)
    }
    Ok(duplicates)
}
impl App {
    pub fn sync(&mut self, folder: &std::path::Path, password: &str) -> Result<usize, String> {
        self.finish_write()?;
        let path = folder.join("Biblioteca-NotasNativa.cifrada");
        let anchor = self
            .dir
            .join(format!("sync-{}.json", hash(&folder.to_string_lossy())));
        let last: Index = if anchor.exists() {
            serde_json::from_slice(&fs::read(&anchor).map_err(io)?).map_err(io)?
        } else {
            Index::new()
        };
        let mut combined = self.db.clone();
        let mut files = BTreeMap::<String, String>::new();
        let mut duplicates = 0;
        let mut initial = None;
        if path.try_exists().map_err(io)? {
            let raw = fs::read(&path).map_err(io)?;
            initial = Some(Sha256::digest(&raw));
            let bytes = decrypt(
                &serde_json::from_slice(&raw).map_err(io)?,
                password,
                "NotasNativa",
            )?;
            let (remote, payload): (Db, BTreeMap<String, String>) =
                serde_json::from_slice(&bytes).map_err(io)?;
            remote.validate()?;
            duplicates = merge(&mut combined, remote, &last)?;
            files = payload;
        }
        combined.validate()?;
        for n in &combined.notes {
            for d in std::iter::once(&n.doc).chain(n.history.iter().map(|(_, d)| d)) {
                if d.tables.iter().any(|t| {
                    t.is_empty() || t[0].is_empty() || t.iter().any(|r| r.len() != t[0].len())
                }) {
                    return Err("Tabla dañada.".into());
                }
                for (k, _) in &d.files {
                    let dest = self.dir.join("Adjuntos").join(k);
                    if let Some(data) = files.get(k) {
                        let bytes = STANDARD.decode(data).map_err(io)?;
                        if dest.exists() {
                            if fs::read(&dest).map_err(io)? != bytes {
                                return Err(
                                    "Hay dos adjuntos diferentes con el mismo identificador."
                                        .into(),
                                );
                            }
                        } else {
                            atomic(&dest, &bytes).map_err(io)?
                        }
                    } else {
                        files.insert(k.clone(), STANDARD.encode(fs::read(dest).map_err(io)?));
                    }
                }
            }
        }
        let data = serde_json::to_vec(&(&combined, &files)).map_err(io)?;
        let sealed = serde_json::to_vec(&encrypt(&data, password, "NotasNativa")?).map_err(io)?;
        let current = if path.try_exists().map_err(io)? {
            Some(Sha256::digest(fs::read(&path).map_err(io)?))
        } else {
            None
        };
        if current != initial {
            return Err(
                "La biblioteca remota cambió durante la operación. Vuelve a intentarlo.".into(),
            );
        }
        atomic(&path, &sealed).map_err(io)?;
        combined.save(&self.dir)?;
        self.db = combined;
        self.index = Default::default();
        atomic(
            &anchor,
            &serde_json::to_vec(&fingerprints(&self.db)).map_err(io)?,
        )
        .map_err(io)?;
        Ok(duplicates)
    }
}
impl Db {
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = std::collections::HashSet::new();
        let tree = self
            .folders
            .iter()
            .map(|f| (&f.id, &f.parent))
            .collect::<BTreeMap<_, _>>();
        if tree.len() != self.folders.len() {
            return Err("Identificadores de carpeta repetidos.".into());
        }
        for f in &self.folders {
            let mut p = &f.parent;
            let mut seen = std::collections::HashSet::new();
            while !p.is_empty() {
                if !seen.insert(p) {
                    return Err("Jerarquía de carpetas circular.".into());
                }
                let Some(parent) = tree.get(p) else { break };
                p = parent;
            }
        }
        for n in &self.notes {
            if !ids.insert(&n.id) {
                return Err("Identificadores de nota repetidos.".into());
            }
            for d in std::iter::once(&n.doc).chain(n.history.iter().map(|(_, d)| d)) {
                if d.tables.iter().any(|t| {
                    t.is_empty() || t[0].is_empty() || t.iter().any(|r| r.len() != t[0].len())
                }) {
                    return Err("Tabla dañada.".into());
                }
                if !d
                    .files
                    .iter()
                    .all(|(k, _)| k.len() == 24 && k.bytes().all(|b| b.is_ascii_hexdigit()))
                {
                    return Err("Identificador de adjunto inválido.".into());
                }
                if !d.styles.iter().all(|(a, b, _)| {
                    a <= b && d.text.is_char_boundary(*a) && d.text.is_char_boundary(*b)
                }) {
                    return Err("Formato de texto dañado.".into());
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_and_folder_conflicts() {
        let mut a = Db::demo();
        let mut b = a.clone();
        let last = fingerprints(&a);
        a.folders[0].name = "Local".into();
        b.folders[0].name = "Remota".into();
        a.notes[0].protect("local").unwrap();
        b.notes[0].protect("remota").unwrap();
        assert_eq!(merge(&mut a, b, &last).unwrap(), 2);
        a.validate().unwrap();
        let remote = a.notes.last().unwrap();
        assert_ne!(a.notes[0].id, remote.id);
        assert!(
            PrivateEdit::start(remote, "remota")
                .unwrap()
                .open(remote)
                .is_ok()
        );
        assert!(a.folders.iter().any(|f| f.name == "Remota (conflicto)"));
    }
    #[test]
    fn both_edits_survive() {
        let mut a = Db::demo();
        let mut b = a.clone();
        let last = fingerprints(&a);
        a.notes[1].doc.text.push('a');
        b.notes[1].doc.text.push('b');
        assert_eq!(merge(&mut a, b, &last).unwrap(), 1);
        assert_eq!(a.notes.len(), 10);
        assert!(a.notes[1].doc.text.ends_with('a'));
        assert!(a.notes[9].doc.text.contains("#conflicto"))
    }
    #[test]
    fn two_computers() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("shared");
        fs::create_dir(&shared).unwrap();
        let mut a = App {
            db: Db::demo(),
            dir: dir.path().join("a"),
            ..Default::default()
        };
        let mut b = App {
            dir: dir.path().join("b"),
            ..Default::default()
        };
        for app in [&a, &b] {
            fs::create_dir_all(app.dir.join("Adjuntos")).unwrap()
        }
        a.sync(&shared, "pw").unwrap();
        assert!(b.sync(&shared, "wrong").is_err());
        b.sync(&shared, "pw").unwrap();
        assert_eq!(b.db.notes.len(), 9);
        b.db.notes[0].doc = Doc {
            text: "áé".into(),
            ..Default::default()
        };
        b.sync(&shared, "pw").unwrap();
        a.sync(&shared, "pw").unwrap();
        assert_eq!(a.db.notes[0].doc.text, "áé");
    }
}
