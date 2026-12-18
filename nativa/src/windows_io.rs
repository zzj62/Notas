use super::*;
use std::{
    io::Write,
    ptr::{null, null_mut},
};
use windows::{
    Win32::Media::MediaFoundation::{IMFPMediaPlayer, MFP_CREATION_OPTIONS, MFPCreateMediaPlayer},
    core::PCWSTR,
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND, SIZE},
    Graphics::Gdi::*,
    Storage::Xps::*,
    UI::{Controls::Dialogs::*, WindowsAndMessaging::*},
};
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn media(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "wav" => Some(".wav"),
        "mp3" => Some(".mp3"),
        "m4a" => Some(".m4a"),
        "webm" => Some(".webm"),
        "flac" => Some(".flac"),
        "ogg" => Some(".ogg"),
        "mp4" => Some(".mp4"),
        "avi" => Some(".avi"),
        "mov" => Some(".mov"),
        "mkv" => Some(".mkv"),
        "wmv" => Some(".wmv"),
        _ => None,
    }
}
pub struct Player {
    pub inline: bool,
    pub seen: bool,
    pub key: String,
    parent: isize,
    probe: bool,
    state: Playback,
}
enum Playback {
    Pending(
        std::thread::JoinHandle<Result<tempfile::TempPath, String>>,
        bool,
    ),
    Active(Surface),
    Failed(String),
}
struct Surface {
    hwnd: HWND,
    player: IMFPMediaPlayer,
    _file: tempfile::TempPath,
    probe: bool,
    peak: i64,
    duration: i64,
    inline: bool,
}
impl Player {
    pub fn start(parent: isize, key: &str, data: &[u8], suffix: &str) -> Result<Self, String> {
        Self::create(parent, key, data, suffix, false)
    }
    pub fn create(
        parent: isize,
        key: &str,
        data: &[u8],
        suffix: &str,
        probe: bool,
    ) -> Result<Self, String> {
        let data = data.to_vec();
        let suffix = suffix.to_string();
        Self::prepare(parent, key, probe, move || {
            let mut file = tempfile::Builder::new()
                .suffix(&suffix)
                .tempfile()
                .map_err(|e| e.to_string())?;
            file.write_all(&data).map_err(|e| e.to_string())?;
            Ok(file.into_temp_path())
        })
    }
    pub fn attachment(
        parent: isize,
        key: &str,
        path: PathBuf,
        suffix: &'static str,
    ) -> Result<Self, String> {
        Self::prepare(parent, key, false, move || {
            let mut file = tempfile::Builder::new()
                .suffix(suffix)
                .tempfile()
                .map_err(|e| e.to_string())?;
            let mut source = fs::File::open(path).map_err(|e| e.to_string())?;
            std::io::copy(&mut source, &mut file).map_err(|e| e.to_string())?;
            Ok(file.into_temp_path())
        })
    }
    fn prepare(
        parent: isize,
        key: &str,
        probe: bool,
        job: impl FnOnce() -> Result<tempfile::TempPath, String> + Send + 'static,
    ) -> Result<Self, String> {
        let worker = std::thread::Builder::new()
            .spawn(job)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            inline: false,
            seen: true,
            parent,
            key: key.into(),
            probe,
            state: Playback::Pending(worker, true),
        })
    }
    fn activate(&self, file: tempfile::TempPath, fallback: bool) -> Result<Playback, String> {
        let duration = file_duration(&file).unwrap_or_default();
        match Surface::from_file(self.parent, &file, self.probe) {
            Ok((player, hwnd)) => Ok(Playback::Active(Surface {
                player,
                hwnd,

                probe: self.probe,
                peak: 0,
                duration,
                _file: file,
                inline: self.inline,
            })),
            Err(err)
                if fallback
                    && matches!(
                        file.extension().and_then(|e| e.to_str()),
                        Some("flac" | "m4a" | "webm" | "ogg")
                    ) =>
            {
                let task = std::thread::Builder::new()
                    .stack_size(8 * 1024 * 1024)
                    .spawn(move || voice::pcm(&file).map(|p| p.into_temp_path()).ok_or(err))
                    .map_err(|e| e.to_string())?;
                Ok(Playback::Pending(task, false))
            }
            Err(e) => Err(e),
        }
    }
    pub fn controls(&mut self, ui: &mut Ui) -> bool {
        self.seen = true;
        if matches!(&self.state,Playback::Pending(t,_) if t.is_finished()) {
            let Playback::Pending(task, fallback) =
                std::mem::replace(&mut self.state, Playback::Failed(String::new()))
            else {
                unreachable!()
            };
            let result = task
                .join()
                .unwrap_or_else(|_| Err("Error al decodificar.".into()))
                .and_then(|f| self.activate(f, fallback));
            self.state = result.unwrap_or_else(Playback::Failed)
        }
        match &mut self.state {
            Playback::Active(p) => p.controls(ui),
            Playback::Pending(..) => {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
                ui.horizontal(|ui| {
                    ui.spinner();
                    !ui.button("Cancelar").clicked()
                })
                .inner
            }
            Playback::Failed(e) => {
                if self.probe {
                    let _ = fs::write("reproductor.txt", &e);
                }
                ui.horizontal(|ui| {
                    ui.label("No se pudo reproducir el archivo.")
                        .on_hover_text(e.as_str());
                    !ui.button("Cerrar").clicked()
                })
                .inner
            }
        }
    }
}
impl Surface {
    fn from_file(
        parent: isize,
        file: &std::path::Path,
        probe: bool,
    ) -> Result<(IMFPMediaPlayer, HWND), String> {
        let path = w(&file.to_string_lossy());
        // MFPlay owns decoding. The child surface belongs to this UI thread.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                windows_sys::w!("Notas · Vídeo"),
                WS_CHILD | WS_CLIPSIBLINGS,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                880,
                540,
                parent as HWND,
                null_mut(),
                null_mut(),
                null(),
            );
            if hwnd.is_null() {
                return Err("No se pudo crear el visor de vídeo.".into());
            }
            let mut player = None;
            let result = MFPCreateMediaPlayer(
                PCWSTR(path.as_ptr()),
                !probe,
                MFP_CREATION_OPTIONS(0),
                None,
                Some(windows::Win32::Foundation::HWND(hwnd)),
                Some(&mut player),
            );
            if let Some(player) = player {
                if probe {
                    if let Err(e) = player.SetMute(true).and_then(|_| player.Play()) {
                        let _ = player.Shutdown();
                        DestroyWindow(hwnd);
                        return Err(e.to_string());
                    }
                }
                let _ = player.UpdateVideo();
                Ok((player, hwnd))
            } else {
                DestroyWindow(hwnd);
                Err(format!(
                    "El códec no está disponible en Windows. {:?}",
                    result.err()
                ))
            }
        }
    }
    pub fn controls(&mut self, ui: &mut Ui) -> bool {
        use windows::Win32::{
            Media::MediaFoundation::{
                MFP_MEDIAPLAYER_STATE_PLAYING, MFP_POSITIONTYPE_100NS as UNIT,
            },
            System::{
                Com::StructuredStorage::{PROPVARIANT, PropVariantToInt64},
                Variant::VT_I8,
            },
        };

        unsafe {
            if IsWindow(self.hwnd) == 0 {
                return false;
            }

            let mut size = windows::Win32::Foundation::SIZE::default();
            if self
                .player
                .GetNativeVideoSize(Some(&mut size), None)
                .is_ok()
                && size.cx > 0
            {
                let w = ui.available_width().min(560.);
                let h = w * 0.5625;
                let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                let p = ui.ctx().pixels_per_point();
                if ui.clip_rect().contains_rect(r) && (!self.inline || r.top() > 60.) {
                    SetWindowPos(
                        self.hwnd,
                        null_mut(),
                        (r.left() * p) as i32,
                        (r.top() * p) as i32,
                        (w * p) as i32,
                        (h * p) as i32,
                        SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
                    );
                    let _ = self.player.UpdateVideo();
                } else {
                    ShowWindow(self.hwnd, SW_HIDE);
                }
            }
            let time = self
                .player
                .GetPosition(&UNIT)
                .and_then(|v| PropVariantToInt64(&v))
                .unwrap_or_default();
            if self.duration <= 0 {
                self.duration = self
                    .player
                    .GetDuration(&UNIT)
                    .and_then(|v| PropVariantToInt64(&v))
                    .unwrap_or_default();
            }
            let end = self.duration;
            if self.probe && time > self.peak {
                self.peak = time;
                let _ = fs::write(
                    "reproductor.txt",
                    format!(
                        "Duración {} ms, posición máxima {} ms",
                        end / 10000,
                        time / 10000
                    ),
                );
            }
            let playing = self.player.GetState() == Ok(MFP_MEDIAPLAYER_STATE_PLAYING);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
            let p = ui.painter();
            let gold = Color32::from_rgb(227, 164, 29);
            p.rect_filled(r, 22., ui.visuals().faint_bg_color);
            let c = r.left_center() + vec2(23., 0.);
            p.circle_filled(c, 14., gold);
            if playing {
                for x in [-3., 3.] {
                    p.rect_filled(
                        Rect::from_center_size(c + vec2(x, 0.), vec2(3., 12.)),
                        1.,
                        Color32::WHITE,
                    );
                }
            } else {
                p.add(Shape::convex_polygon(
                    vec![c + vec2(-4., -6.), c + vec2(6., 0.), c + vec2(-4., 6.)],
                    Color32::WHITE,
                    Stroke::NONE,
                ));
            }
            if ui
                .interact(
                    Rect::from_center_size(c, Vec2::splat(32.)),
                    ui.id().with("play"),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                if playing {
                    let _ = self.player.Pause();
                } else {
                    let _ = self.player.Play();
                }
            }
            let stop = r.right_center() - vec2(18., 0.);
            p.rect_filled(
                Rect::from_center_size(stop, Vec2::splat(10.)),
                2.,
                ui.visuals().text_color(),
            );
            let close = ui
                .interact(
                    Rect::from_center_size(stop, Vec2::splat(28.)),
                    ui.id().with("stop"),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Detener")
                .clicked();
            let fmt = |t: i64| format!("{}:{:02}", t / 600000000, t / 10000000 % 60);
            let text = if r.width() > 260. {
                format!("{} / {}", fmt(time), fmt(end))
            } else {
                fmt(time)
            };
            let label = p.text(
                stop - vec2(18., 0.),
                Align2::RIGHT_CENTER,
                text,
                FontId::monospace(11.),
                ui.visuals().text_color(),
            );
            let a = c + vec2(26., 0.);
            let b = pos2(label.left() - 12., a.y);
            if b.x > a.x {
                let m = a + (b - a) * (time as f32 / end.max(1) as f32).clamp(0., 1.);
                p.line_segment([a, b], (3., ui.visuals().weak_text_color()));
                p.line_segment([a, m], (3., gold));
                p.circle_filled(m, 5., gold);
                let seek = ui
                    .interact(
                        Rect::from_two_pos(a, b).expand(9.),
                        ui.id().with("seek"),
                        Sense::click_and_drag(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                if end > 0
                    && (seek.clicked() || seek.dragged())
                    && let Some(pt) = seek.interact_pointer_pos()
                {
                    let mut v = PROPVARIANT::default();
                    let x = &mut *v.Anonymous.Anonymous;
                    x.vt = VT_I8;
                    x.Anonymous.hVal =
                        (((pt.x - a.x) / (b.x - a.x)).clamp(0., 1.) as f64 * end as f64) as i64;
                    let _ = self.player.SetPosition(&UNIT, &v);
                }
            }
            if playing || end == 0 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(80));
            }
            !close
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = self.player.Shutdown();
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
pub fn print(owner: isize, name: &str, text: &str) -> Result<(), String> {
    // The print dialog always precedes StartDoc. Cancelling leaves the spooler untouched.
    unsafe {
        let mut d = PRINTDLGW {
            lStructSize: std::mem::size_of::<PRINTDLGW>() as _,
            hwndOwner: owner as HWND,
            Flags: PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE,
            nCopies: 1,
            ..Default::default()
        };
        let ok = PrintDlgW(&mut d);
        if !d.hDevMode.is_null() {
            GlobalFree(d.hDevMode);
        }
        if !d.hDevNames.is_null() {
            GlobalFree(d.hDevNames);
        }
        if ok == 0 {
            return if CommDlgExtendedError() == 0 {
                Ok(())
            } else {
                Err("No se pudo abrir la impresora.".into())
            };
        }
        let dc = d.hDC;
        if dc.is_null() {
            return Err("Impresora no disponible.".into());
        }
        let title = w(name);
        let info = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as _,
            lpszDocName: title.as_ptr(),
            ..Default::default()
        };
        let result = if StartDocW(dc, &info) <= 0 {
            false
        } else if pages(dc, text) {
            EndDoc(dc) > 0
        } else {
            AbortDoc(dc);
            false
        };
        DeleteDC(dc);
        if result {
            Ok(())
        } else {
            Err("La impresión se canceló o la impresora no respondió.".into())
        }
    }
}
unsafe fn pages(dc: HDC, text: &str) -> bool {
    unsafe {
        let dpi = GetDeviceCaps(dc, LOGPIXELSY as i32).max(72);
        let margin = dpi / 2;
        let width = GetDeviceCaps(dc, HORZRES as i32) - margin * 2;
        let bottom = GetDeviceCaps(dc, VERTRES as i32) - margin;
        let step = dpi * 15 / 72;
        if width <= 0 || bottom < margin + step {
            return false;
        }
        let font = CreateFontW(
            -dpi * 11 / 72,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            0,
            0,
            windows_sys::w!("Consolas"),
        );
        if font.is_null() {
            return false;
        }
        let prev = SelectObject(dc, font);
        let mut y = margin;
        let result = (|| {
            if StartPage(dc) <= 0 {
                return false;
            }
            for line in text.split('\n') {
                let units: Vec<_> = line.replace('\t', "    ").encode_utf16().collect();
                let mut rest = &units[..];
                loop {
                    if y + step > bottom {
                        if EndPage(dc) <= 0 || StartPage(dc) <= 0 {
                            return false;
                        }
                        y = margin
                    }
                    if !rest.is_empty() {
                        let mut size = SIZE::default();
                        let mut fit = 0;
                        if GetTextExtentExPointW(
                            dc,
                            rest.as_ptr(),
                            rest.len().min(4096) as i32,
                            width,
                            &mut fit,
                            null_mut(),
                            &mut size,
                        ) == 0
                        {
                            return false;
                        }
                        let mut count = fit as usize;
                        if count > 0 && matches!(rest[count - 1], 0xd800..=0xdbff) {
                            count -= 1
                        }
                        if count == 0 || TextOutW(dc, margin, y, rest.as_ptr(), count as i32) == 0 {
                            return false;
                        }
                        rest = &rest[count..];
                    }
                    y += step;
                    if rest.is_empty() {
                        break;
                    }
                }
            }
            EndPage(dc) > 0
        })();
        SelectObject(dc, prev);
        DeleteObject(font);
        result
    }
}
#[cfg(test)]
pub use crate::html::clipboard_html;
impl App {
    pub fn paste_html(&mut self, html: &str) -> bool {
        let (d, assets) = crate::html::parse(html, self.private_edit.is_none());
        if d.text.is_empty() && d.tables.is_empty() && d.files.is_empty() {
            return false;
        }
        let n = self
            .private_view
            .as_ref()
            .unwrap_or(&self.db.notes[self.idx]);
        if n.deleted || n.vault.is_some() {
            return false;
        }
        let off = panels::byte(&n.doc.text, self.cursor[0]);
        for (key, bytes) in &assets {
            if let Err(err) = atomic(&self.dir.join("Adjuntos").join(key), bytes) {
                self.say(err);
                return false;
            }
        }
        self.insert(&d.text);
        let doc = &mut self
            .private_view
            .as_mut()
            .unwrap_or(&mut self.db.notes[self.idx])
            .doc;
        let base = doc.tables.len();
        doc.styles
            .extend(d.styles.into_iter().map(|(a, b, k)| (a + off, b + off, k)));
        doc.headers.extend(d.headers.into_iter().map(|i| i + base));
        doc.blocks.extend(d.blocks.into_iter().map(|(pos, key)| {
            let key = if let Some(i) = key
                .strip_prefix("table-")
                .and_then(|s| s.parse::<usize>().ok())
            {
                format!("table-{}", base + i)
            } else {
                key
            };
            (pos + off, key)
        }));
        doc.widths.extend(d.widths);
        doc.files.extend(d.files);
        doc.merges.extend(d.merges.into_iter().map(|mut m| {
            m.table += base;
            m
        }));
        doc.tables.extend(d.tables);
        true
    }
    pub fn paste_clipboard(&mut self, ctx: &Context) {
        if self.desk || self.idx >= self.db.notes.len() || !self.dialog.is_empty() {
            return;
        }
        let n = self
            .private_view
            .as_ref()
            .unwrap_or(&self.db.notes[self.idx]);
        if n.deleted || n.vault.is_some() || !ctx.memory(|m| m.has_focus(Id::new(("edit", &n.id))))
        {
            return;
        }
        let paste = ctx.input(|i| {
            i.events.iter().any(|e| matches!(e, Event::Paste(_)))
                || i.modifiers.ctrl && i.key_pressed(Key::V)
        });
        if !paste || ctx.input(|i| i.modifiers.shift) {
            return;
        }
        let Ok(mut clip) = arboard::Clipboard::new() else {
            return;
        };
        if let Ok(html) = clip.get().html()
            && html.len() <= 3_000_000
            && self.paste_html(&html)
        {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Paste(_))));
            return;
        }
        if self.private_edit.is_some() {
            return;
        }
        if ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e,Event::Paste(t) if !t.is_empty()))
        }) {
            return;
        }
        if let Ok(img) = clip.get_image()
            && img.bytes.len() < 96 * 1024 * 1024
        {
            use image::ImageEncoder;
            let mut data = vec![];
            if image::codecs::png::PngEncoder::new(&mut data)
                .write_image(
                    &img.bytes,
                    img.width as u32,
                    img.height as u32,
                    image::ExtendedColorType::Rgba8,
                )
                .is_ok()
            {
                self.attach("Imagen pegada.png".into(), &data);
            }
        }
    }
}

pub fn play_button(ui: &mut Ui) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::click());
    let resp = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Reproducir");
    let p = ui.painter();
    let c = r.left_center() + vec2(23., 0.);
    p.rect_filled(r, 22., ui.visuals().faint_bg_color);
    p.circle_filled(
        c,
        if resp.hovered() { 15. } else { 14. },
        Color32::from_rgb(227, 164, 29),
    );
    p.add(Shape::convex_polygon(
        vec![c + vec2(-4., -6.), c + vec2(6., 0.), c + vec2(-4., 6.)],
        Color32::WHITE,
        Stroke::NONE,
    ));
    if r.width() > 145. {
        let a = c + vec2(26., 0.);
        let b = r.right_center() - vec2(70., 0.);
        p.line_segment([a, b], (3., ui.visuals().weak_text_color()));
        p.circle_filled(a, 5., Color32::from_rgb(227, 164, 29));
        p.text(
            r.right_center() - vec2(18., 0.),
            Align2::RIGHT_CENTER,
            "0:00",
            FontId::monospace(11.),
            ui.visuals().text_color(),
        );
    }
    resp.clicked()
}

fn file_duration(path: &std::path::Path) -> Option<i64> {
    let (samples, rate) = match path.extension()?.to_str()? {
        "flac" => {
            let info = claxon::FlacReader::open(path).ok()?.streaminfo();
            (info.samples?, info.sample_rate)
        }
        "wav" => {
            let reader = hound::WavReader::open(path).ok()?;
            (reader.duration() as u64, reader.spec().sample_rate)
        }
        _ => return None,
    };
    Some(samples.checked_mul(10_000_000)?.checked_div(rate as u64)? as i64)
}
