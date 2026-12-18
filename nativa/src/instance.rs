use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
    UI::WindowsAndMessaging::AllowSetForegroundWindow,
};

// File lock arbitrates simultaneous launches. A named event wakes the primary
// without polling. Each launch publishes one complete, atomically renamed request.
pub fn start(
    dir: &Path,
    proxy: std::sync::mpsc::Sender<Vec<PathBuf>>,
    ctx: std::sync::Arc<std::sync::OnceLock<eframe::egui::Context>>,
) -> io::Result<Option<File>> {
    fs::create_dir_all(dir)?;
    let queue = dir.join("Abrir");
    fs::create_dir_all(&queue)?;
    let event_name = format!(
        "Local\\NotasNativa-{:x}\0",
        Sha256::digest(dir.as_os_str().as_encoded_bytes())
    );
    let name: Vec<u16> = event_name.encode_utf16().collect();
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("app.lock"))?;
    let paths: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .filter(|x| x != "--")
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .collect();
    let primary = match lock.try_lock() {
        Ok(()) => true,
        Err(std::fs::TryLockError::WouldBlock) => false,
        Err(std::fs::TryLockError::Error(e)) => return Err(e),
    };
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
    if event.is_null() {
        return Err(io::Error::last_os_error());
    }
    if !primary {
        let mut file = tempfile::NamedTempFile::new_in(&queue)?;
        file.write_all(&serde_json::to_vec(&paths)?)?;
        let dest = file.path().with_extension("open");
        file.persist_noclobber(dest)?;
        if let Some(pid) = fs::read_to_string(dir.join("owner"))
            .ok()
            .and_then(|s| s.parse().ok())
        {
            unsafe {
                AllowSetForegroundWindow(pid);
            }
        }
        unsafe {
            SetEvent(event);
            CloseHandle(event);
        }
        return Ok(None);
    }
    fs::write(dir.join("owner"), std::process::id().to_string())?;
    if !paths.is_empty() {
        let _ = proxy.send(paths);
    }
    let handle = event as usize;
    std::thread::spawn(move || {
        let event = handle as *mut _;
        loop {
            if let Ok(entries) = fs::read_dir(&queue) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().is_none_or(|ext| ext != "open") {
                        continue;
                    }
                    if let Ok(bytes) = fs::read(&path)
                        && let Ok(files) = serde_json::from_slice::<Vec<PathBuf>>(&bytes)
                    {
                        if proxy.send(files).is_err() {
                            return;
                        }
                        if let Some(c) = ctx.get() {
                            c.request_repaint();
                        }
                        let _ = fs::remove_file(path);
                    }
                }
            }
            if unsafe { WaitForSingleObject(event, INFINITE) } != 0 {
                break;
            }
        }
        unsafe {
            CloseHandle(event);
        }
    });
    Ok(Some(lock))
}
