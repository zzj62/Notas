use encoding_rs::WINDOWS_1252;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

const MAX: u64 = 64 * 1024 * 1024;
const TEXT_MAX: usize = 8 * 1024 * 1024;
type Result<T> = std::result::Result<T, String>;
pub type Previews = Arc<Mutex<HashMap<String, (String, Arc<Vec<u8>>)>>>;
pub enum Task {
    Open(Vec<PathBuf>),
    Close(String),
    Reload(String),
    Save {
        token: String,
        target: Option<PathBuf>,
        text: String,
        utf8: bool,
    },
}
#[derive(Clone)]
struct Source {
    path: PathBuf,
    hash: [u8; 32],
    encoding: String,
    endings: String,
}
#[derive(Default, Clone)]
pub struct Files {
    sources: HashMap<String, Source>,
    next: u64,
    pub previews: Previews,
    pub private: PathBuf,
}
fn error(e: std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => "El archivo ya no está en esta ubicación.".into(),
        PermissionDenied => "No tienes permiso para acceder a este archivo.".into(),
        _ => e.to_string(),
    }
}
fn read(path: &Path) -> Result<Vec<u8>> {
    let meta = fs::metadata(path).map_err(error)?;
    if !meta.is_file() {
        return Err("Selecciona un archivo, no una carpeta.".into());
    }
    if meta.len() > MAX {
        return Err("Supera el límite de 64 MB por archivo.".into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path)
        .map_err(error)?
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(error)?;
    if bytes.len() as u64 > MAX {
        return Err("El archivo ha crecido durante la lectura.".into());
    }
    Ok(bytes)
}
fn mime(bytes: &[u8], ext: &str) -> &'static str {
    if bytes.starts_with(b"%PDF-") {
        return "application/pdf";
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "image/png";
    }
    if bytes.starts_with(&[255, 216, 255]) {
        return "image/jpeg";
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return "image/gif";
    }
    if bytes.starts_with(b"RIFF") {
        match bytes.get(8..12) {
            Some(b"WEBP") => return "image/webp",
            Some(b"WAVE") => return "audio/wav",
            _ => {}
        }
    }
    match ext {
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "webm" | "weba" => "audio/webm",
        "mp4" | "m4v" => "video/mp4",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}
fn decode(bytes: &[u8], ext: &str) -> Option<(String, &'static str)> {
    if bytes.len() > TEXT_MAX
        || matches!(
            ext,
            "exe"
                | "com"
                | "dll"
                | "sys"
                | "msi"
                | "lnk"
                | "zip"
                | "7z"
                | "rar"
                | "docx"
                | "doc"
                | "xlsx"
                | "xls"
                | "pptx"
                | "ppt"
                | "pdf"
                | "png"
                | "jpg"
                | "bmp"
                | "gif"
                | "ico"
                | "bin"
                | "db"
                | "sqlite"
                | "iso"
                | "ttf"
                | "woff"
                | "woff2"
        )
    {
        return None;
    }
    if bytes.starts_with(b"MZ") && bytes.get(2..50).is_some_and(|s| s.contains(&0)) {
        return None;
    }
    let (text, codec) = if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        if !bytes.len().is_multiple_of(2) {
            return None;
        }
        let little = bytes[0] == 255;
        let words: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                if little {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            })
            .collect();
        (
            String::from_utf16(&words).ok()?,
            if little { "UTF-16 LE" } else { "UTF-16 BE" },
        )
    } else if let Some(raw) = bytes.strip_prefix(&[239, 187, 191]) {
        (std::str::from_utf8(raw).ok()?.to_string(), "UTF-8 BOM")
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        (s.to_string(), "UTF-8")
    } else if matches!(
        ext,
        "txt"
            | "md"
            | "log"
            | "csv"
            | "tsv"
            | "ini"
            | "cfg"
            | "srt"
            | "sql"
            | "xml"
            | "htm"
            | "html"
            | "bat"
            | "cmd"
            | "ps1"
            | "conf"
            | "properties"
            | "json"
            | "nfo"
            | "tex"
    ) {
        (
            WINDOWS_1252
                .decode_without_bom_handling_and_without_replacement(bytes)?
                .into_owned(),
            "Windows-1252",
        )
    } else {
        return None;
    };
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}'))
    {
        return None;
    }
    Some((text, codec))
}
fn endings(text: &str) -> &'static str {
    let pairs = text.matches("\r\n").count();
    let cr = text.matches('\r').count() > pairs;
    let lf = text.matches('\n').count() > pairs;
    if (pairs > 0) as u8 + cr as u8 + lf as u8 > 1 {
        "Mixto"
    } else if lf {
        "LF"
    } else if cr {
        "CR"
    } else {
        "CRLF"
    }
}
fn encode(s: &str, codec: &str, eol: &str) -> Result<Vec<u8>> {
    let normalized;
    let s = if s.contains('\r') {
        normalized = s.replace("\r\n", "\n").replace('\r', "\n");
        &normalized
    } else {
        s
    };
    let text = match eol {
        "LF" => s.to_string(),
        "CR" => s.replace('\n', "\r"),
        _ => s.replace('\n', "\r\n"),
    };
    let mut result = Vec::new();
    match codec {
        "Windows-1252" => {
            let (encoded, _, errors) = WINDOWS_1252.encode(&text);
            if errors {
                return Err(
                    "Hay caracteres que no caben en Windows-1252. Usa Guardar como UTF-8.".into(),
                );
            }
            result.extend_from_slice(&encoded);
        }
        "UTF-16 LE" | "UTF-16 BE" => {
            for word in std::iter::once(0xfeff).chain(text.encode_utf16()) {
                let bytes = if codec == "UTF-16 LE" {
                    word.to_le_bytes()
                } else {
                    word.to_be_bytes()
                };
                result.extend_from_slice(&bytes);
            }
        }
        _ => {
            if codec == "UTF-8 BOM" {
                result.extend([239, 187, 191])
            }
            result.extend_from_slice(text.as_bytes());
        }
    }
    if result.len() > TEXT_MAX {
        return Err("El texto supera el límite de edición de 8 MB.".into());
    }
    Ok(result)
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
fn write(path: &Path, bytes: &[u8], expected: Option<[u8; 32]>) -> Result<()> {
    let parent = path.parent().ok_or("Ruta no válida.")?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(error)?;
    tmp.write_all(bytes).map_err(error)?;
    tmp.as_file().sync_all().map_err(error)?;
    if let Some(old) = expected {
        if fs::symlink_metadata(path)
            .map_err(error)?
            .permissions()
            .readonly()
        {
            return Err("Archivo de solo lectura. Usa Guardar como.".into());
        }
        let actual: [u8; 32] = Sha256::digest(read(path)?).into();
        if actual != old {
            return Err(
                "El archivo cambió fuera de Notas. Guarda una copia o vuelve a cargarlo.".into(),
            );
        }
        let temp = tmp.into_temp_path();
        // Keep Windows ACLs and alternate streams when updating an existing file.
        if unsafe {
            ReplaceFileW(
                wide(path).as_ptr(),
                wide(&temp).as_ptr(),
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        } == 0
        {
            return Err(error(std::io::Error::last_os_error()));
        }
    } else {
        tmp.persist_noclobber(path).map_err(|e| error(e.error))?;
    }
    Ok(())
}
fn display(path: &Path) -> String {
    let p = path.to_string_lossy();
    if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    p.trim_start_matches(r"\\?\").to_string()
}
impl Files {
    pub fn new(private: PathBuf) -> Self {
        Self {
            private,
            ..Self::default()
        }
    }
    fn check(&self, path: &Path) -> Result<PathBuf> {
        let full = if path.try_exists().map_err(error)? {
            fs::canonicalize(path).map_err(error)?
        } else {
            fs::canonicalize(path.parent().ok_or("Ruta no válida.")?)
                .map_err(error)?
                .join(path.file_name().ok_or("Falta el nombre.")?)
        };
        if full.starts_with(&self.private)
            || self
                .private
                .parent()
                .is_some_and(|p| full.starts_with(p.join("NotasRust")))
            || full
                .file_name()
                .is_none_or(|n| n.to_string_lossy().contains(':'))
        {
            return Err("Esta ubicación está reservada. Elige otro archivo.".into());
        }
        Ok(full)
    }
    fn open(&mut self, path: &Path, reload: Option<&str>) -> Result<Value> {
        let path = self.check(path)?;
        if let Some((id, _)) = self.sources.iter().find(|(_, s)| s.path == path)
            && reload.is_none()
        {
            return Ok(json!({"event":"focus","id":id}));
        }
        let bytes = read(&path)?;
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let kind = mime(&bytes, &ext);
        self.next += 1;
        let token = reload
            .map(str::to_owned)
            .unwrap_or_else(|| self.next.to_string());
        let hash = Sha256::digest(&bytes).into();
        let mut data = json!({"event":"open","id":token,"path":display(&path),"name":path.file_name().unwrap().to_string_lossy(),"size":bytes.len(),"type":kind,"readonly":fs::metadata(&path).map_err(error)?.permissions().readonly()});
        let mut src = Source {
            path,
            hash,
            encoding: String::new(),
            endings: String::new(),
        };
        let mut previews = self.previews.lock().unwrap();
        if kind == "application/octet-stream"
            && let Some((text, codec)) = decode(&bytes, &ext)
        {
            previews.remove(&token);
            src.encoding = codec.into();
            src.endings = endings(&text).into();
            data["text"] = Value::String(text.replace("\r\n", "\n").replace('\r', "\n"));
            data["encoding"] = json!(codec);
            data["eol"] = json!(src.endings);
        } else {
            if previews
                .iter()
                .filter(|(k, _)| *k != &token)
                .map(|(_, (_, b))| b.len())
                .sum::<usize>()
                + bytes.len()
                > 128 * 1024 * 1024
            {
                return Err("Cierra alguna vista previa antes de abrir más archivos.".into());
            }
            data["large"] = json!(bytes.len() > TEXT_MAX);
            previews.insert(token.clone(), (kind.to_string(), Arc::new(bytes)));
        }
        self.sources.insert(token, src);
        Ok(data)
    }
    pub fn export_html(&self, path: &Path, text: &str) -> Result<()> {
        let path = self.check(path)?;
        if path
            .extension()
            .is_none_or(|x| !x.eq_ignore_ascii_case("html") && !x.eq_ignore_ascii_case("htm"))
        {
            return Err("Usa la extensión .html".into());
        }
        if self.sources.values().any(|s| s.path == path) {
            return Err("El destino ya está abierto.".into());
        }
        let old = if path.try_exists().map_err(error)? {
            let original = read(&path)?;
            std::str::from_utf8(&original)
                .map_err(|_| "No se puede reemplazar un archivo binario.")?;
            Some(Sha256::digest(original).into())
        } else {
            None
        };
        write(&path, text.as_bytes(), old)
    }
    fn save(
        &mut self,
        token: &str,
        target: Option<PathBuf>,
        text: &str,
        utf8: bool,
    ) -> Result<Value> {
        let src = self.sources.get(token);
        let path = match target.as_ref() {
            Some(p) => self.check(p)?,
            None => src.ok_or("Usa Guardar como.")?.path.clone(),
        };
        if self
            .sources
            .iter()
            .any(|(id, s)| id != token && s.path == path)
        {
            return Err("El destino ya está abierto en otra pestaña.".into());
        }
        let encoding = if utf8 {
            "UTF-8"
        } else {
            src.map_or("UTF-8", |s| &s.encoding)
        };
        if encoding.is_empty() {
            return Err("Este formato no es texto.".into());
        }
        let eol = src.map_or("CRLF", |s| &s.endings);
        if eol == "Mixto" && target.is_none() {
            return Err(
                "Hay saltos de línea mixtos. Usa Guardar como para normalizarlos a CRLF.".into(),
            );
        }
        let bytes = encode(text, encoding, eol)?;
        let expected = if let Some(source) = src.filter(|s| s.path == path) {
            Some(source.hash)
        } else if path.try_exists().map_err(error)? {
            let original = read(&path)?;
            let ext = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if decode(&original, &ext).is_none() {
                return Err("No se puede reemplazar un archivo binario con texto.".into());
            }
            Some(Sha256::digest(original).into())
        } else {
            None
        };
        write(&path, &bytes, expected)?;
        let result = json!({"event":"written","id":token,"path":display(&path),"name":path.file_name().unwrap().to_string_lossy(),"encoding":encoding,"eol":if eol=="Mixto"{"CRLF"}else{eol},"size":bytes.len()});
        self.sources.insert(
            token.into(),
            Source {
                path,
                hash: Sha256::digest(&bytes).into(),
                encoding: encoding.into(),
                endings: if eol == "Mixto" {
                    "CRLF".into()
                } else {
                    eol.into()
                },
            },
        );
        Ok(result)
    }
    pub fn run(&mut self, task: Task, mut emit: impl FnMut(Value)) {
        match task {
            Task::Open(paths) => {
                for p in paths {
                    emit(self.open(&p, None).unwrap_or_else(
                        |e| json!({"event":"error","message":format!("{} · {e}",display(&p))}),
                    ))
                }
            }
            Task::Close(id) => {
                self.sources.remove(&id);
                self.previews.lock().unwrap().remove(&id);
            }
            Task::Reload(id) => {
                if let Some(s) = self.sources.get(&id).cloned() {
                    emit(
                        self.open(&s.path, Some(&id))
                            .unwrap_or_else(|e| json!({"event":"error","message":e})),
                    )
                }
            }
            Task::Save {
                token,
                target,
                text,
                utf8,
            } => emit(
                self.save(&token, target, &text, utf8)
                    .unwrap_or_else(|e| json!({"event":"error","id":token,"message":e})),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        for enc in [
            "UTF-8",
            "UTF-8 BOM",
            "UTF-16 LE",
            "UTF-16 BE",
            "Windows-1252",
        ] {
            for end in ["CR", "LF", "CRLF"] {
                let b = encode("España €\nfin\n", enc, end).unwrap();
                let (s, c) = decode(&b, "txt").unwrap();
                assert_eq!(enc, c);
                assert_eq!(end, endings(&s));
                assert_eq!(
                    b,
                    encode(&s.replace("\r\n", "\n").replace('\r', "\n"), c, end).unwrap()
                );
            }
        }
        assert!(encode("🍋", "Windows-1252", "LF").is_err());
        assert!(decode(b"abc\0def", "txt").is_none());
    }
    #[test]
    fn conflict() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("nota española.txt");
        write(&p, b"first", None).unwrap();
        write(&p, b"second", Some(Sha256::digest(b"first").into())).unwrap();
        assert!(write(&p, b"bad", Some(Sha256::digest(b"first").into())).is_err());
        assert_eq!(read(&p).unwrap(), b"second");
    }
}
