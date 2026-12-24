#![windows_subsystem = "windows"]
mod actions;
mod backdrop;
mod caption;
mod corners;
mod css;
mod desk;
mod files;
mod glass;
mod html;
mod import;
mod index;
mod instance;
mod links;
mod look;
mod model;
mod pacing;
mod panels;
mod pdf;
mod perf;
mod rich;
mod sketch;
mod sync;
mod table;
mod text_geometry;
mod voice;
mod windows_io;
mod worker;
use desk::Tab;
use eframe::egui::*;
use look::*;
use model::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
fn main() {
    if let Err(e) = run() {
        rfd::MessageDialog::new()
            .set_title("Notas")
            .set_description(e)
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
fn run() -> Result<(), String> {
    let boot = Instant::now();
    let test = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--test" || s == "--prueba");
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is missing")?);
    let tmp = test.then(|| tempfile::tempdir().unwrap());
    let dir = tmp
        .as_ref()
        .map(|t| t.path().to_owned())
        .unwrap_or(root.join("NotasNativa"));
    fs::create_dir_all(dir.join("Adjuntos")).map_err(|e| e.to_string())?;
    let ctxbridge = std::sync::Arc::new(std::sync::OnceLock::new());
    let (tx, rx) = std::sync::mpsc::channel();
    let Some(_lock) = instance::start(&dir, tx, ctxbridge.clone()).map_err(|e| e.to_string())?
    else {
        return Ok(());
    };

    let db = if test { Db::demo() } else { Db::load(&dir)? };
    let icon = eframe::icon_data::from_png_bytes(&image_png()).map_err(|e| e.to_string())?;
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1350., 800.])
            .with_min_inner_size([540., 390.])
            .with_transparent(true)
            .with_icon(icon),
        vsync: true,
        ..Default::default()
    };
    eframe::run_native(
        "Notas",
        opts,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            setup(ctx);
            let caption=caption::Caption::install(cc);
            if let Ok(h) = cc.window_handle()
                && let RawWindowHandle::Win32(w) = h.as_raw()
            {
                let hwnd=w.hwnd.get() as _;
                backdrop::install(hwnd);
                if caption.width() > 0. { corners::install(hwnd); }
            }
            let mut a = App {
                caption,
                hwnd: match cc.window_handle().map(|h| h.as_raw()) {
                    Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
                    _ => 0,
                },
                db,
                dir: dir.clone(),
                files: files::Files::new(dir.canonicalize()?),
                icons: Icons::new(ctx),
                blur: cc.gl.as_ref().and_then(|g| glass::Blur::init(g)),
                folder: "*".into(),
                zoom: 1.,
                test,
                ..Default::default()
            };
            let (jobs, worker) = std::sync::mpsc::channel::<(String, PathBuf)>();
            let (results, rx_images) = std::sync::mpsc::channel();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                while let Ok((id, file)) = worker.recv() {
                    let img = desk::thumbnail(&file);
                    if results.send((id, img)).is_err() {
                        break;
                    }
                    repaint.request_repaint();
                }
            });
            a.thumb_tx = Some(jobs);
            a.thumb_rx = Some(rx_images);
            if !test {
                a.start_library();
                let context = ctx.clone();
                let _ = ctxbridge.set(context);
                a.rx = Some(rx);
            } else if let Some(mode @ ("seleccion"|"seleccionclara"|"cursor"|"cursorzoom"))=std::env::args().nth(2).as_deref(){
 a.db.light=mode=="seleccionclara";
 if mode=="cursorzoom"{a.zoom=1.5;}
 a.cursor=if mode.starts_with("cursor"){[24,24]}else{[3,178]};
 a.force_cursor=true;
            } else if std::env::args().nth(2).as_deref()==Some("transparencia"){
 if std::env::args().nth(3).as_deref()==Some("blue"){a.db.accent=Some("Blue".into());a.db.light=true;}
 a.dialog="appearance".into();a.anchor=Some((pos2(1057.,32.),-1.));
            } else if let Some(mode @ ("enlace"|"enlaceurl"))=std::env::args().nth(2).as_deref(){
 a.db.light=mode=="enlaceurl"; a.act("link",ctx);
 if a.db.light{a.input="https://example.org/travel".into();}
 a.picker.opened=Some(-1.);
            } else if std::env::args().nth(2).as_deref()==Some("rueda"){
 a.wheel=Some(perf::Wheel::default());
 a.db.notes[0].doc.text.push_str(&"\nSample text for scrolling".repeat(9000));
            } else if std::env::args().nth(2).as_deref()==Some("rendimiento"){
 a.perf.start=Some(boot);
 a.db.notes[0].doc.text.push_str(&"\nSample text for scrolling".repeat(900));
 }else if matches!(std::env::args().nth(2).as_deref(),Some("multimedia"|"reproductor")){
 a.db.notes[0].doc=Doc::html("<h1>Travel journal</h1><h2>Voice memos</h2><p>Trip memories</p>");
 a.cursor=[20;2];
 let data=voice::sample();
 let flac=voice::compress(&data).unwrap();
 a.try_attach("Test Recording.flac".into(),&flac).unwrap();
 if std::env::args().nth(2).as_deref()==Some("reproductor"){
 match windows_io::Player::create(a.hwnd,&a.db.notes[0].doc.files[0].0,&flac,".flac",true){
 Ok(mut p)=>{p.inline=true;a.player=Some(p)},Err(e)=>{let _=fs::write("reproductor.txt",e);}
 }}
 a.cursor=[100;2];
 a.try_attach("Notas.png".into(),&image_png()).unwrap();
 }else if std::env::args().nth(2).as_deref() == Some("claro") {
                a.db.light = true
            } else if let Some(mode @ ("audio"|"audioclaro"|"pausa"|"sinmicro"))=std::env::args().nth(2).as_deref(){
a.db.light=mode=="audioclaro";
a.dialog="mic".into();
a.voice=voice::Recorder::preview(mode);
            } else if std::env::args().nth(2).as_deref() == Some("formato") {
                a.dialog = "Aa".into();
                a.anchor = Some((pos2(650., 48.), -1.))
            } else if std::env::args().nth(2).as_deref() == Some("mas") {
                a.dialog = "more".into();
                a.anchor = Some((pos2(1057., 32.), -1.))
            } else if std::env::args().nth(2).as_deref() == Some("protegida") {
                a.db.notes[0].protect("temporal").unwrap();
            } else if std::env::args().nth(2).as_deref() == Some("css") {
                a.db.notes[0].doc=html::clipboard_html(r#"<style>
                    .itinerario {--oro:hsl(42 93% 59%);font-size:15px}
                    .itinerario > h1 {font-family:Georgia;font-size:22pt;line-height:1.6}
                    .itinerario > p {line-height:1.65}
                    .itinerario .hora {color:var(--oro);font-weight:bold;letter-spacing:0.06em}
                    #fin {font-style:italic;text-align:right;font-size:14px}
                    </style><section class="itinerario"><h1>Kyoto in spring</h1><p><span class="hora">07:30</span>   Walk along the Kamo River before breakfast.</p><p><span class="hora">10:00</span>   Visit Kiyomizu-dera Temple.</p><p><span class="hora">16:00</span>   Walk through <strong>Gion</strong> at sunset.</p><p id="fin">Walk back across the bridge at Shijō.</p></section>"#)
            } else if std::env::args().nth(2).as_deref() == Some("html") {
                a.db.notes[0].doc = html::clipboard_html(r#"<h1>Kyoto in spring</h1><h2>Day 1 · Higashiyama</h2><p>Spring <strong>reservations</strong> in <a href="https://example.org">Kyoto</a>.</p><table><tr><th>Place</th><th colspan="2">Time</th></tr><tr><td rowspan="2">Gion</td><td>Tuesday</td><td>16:00</td></tr><tr><td>Friday</td><td>18:30</td></tr></table><blockquote>Book the tour in <strong>advance</strong>.</blockquote><h2>Before leaving</h2><ul><li><input type="checkbox" checked>Book accommodation</li><li><input type="checkbox">Charge the camera</li></ul>"#);
            } else if std::env::args().nth(2).as_deref() == Some("tabla") {
                a.db.notes[0].doc =
                    Doc::html("<h1>Travel plan</h1><h2>Kyoto</h2>Spring reservations");
                a.db.notes[0].doc.tables = vec![vec![
                    vec!["Place".into(), "Time".into(), "Status".into()],
                    vec!["Gion".into(), "16:00".into(), "Booked".into()],
                    vec!["Arashiyama".into(), "08:00".into(), "Pending".into()],
                ]];
                a.db.notes[0].doc.headers.push(0);
                a.db.notes[0].doc.anchor(25, "table-0".into());
                a.db.notes[0].doc.text.push_str("\nAfternoon itinerary")
            } else if std::env::args().nth(2).as_deref() == Some("archivos") {
                a.open(vec![PathBuf::from("../Notas.txt")])
            }
            Ok(Box::new(a))
        }),
    )
    .map_err(|e| e.to_string())
}
fn image_png() -> Vec<u8> {
    let mut c = std::io::Cursor::new(Vec::new());
    image::load_from_memory(include_bytes!("../notas.ico"))
        .unwrap()
        .write_to(&mut c, image::ImageFormat::Png)
        .unwrap();
    c.into_inner()
}
#[derive(Default)]
struct App {
    job: Option<worker::Job>,
    writer: Option<std::thread::JoinHandle<Result<(), String>>>,
    anchor: Option<(Pos2, f64)>,
    editor_x: f32,
    hwnd: isize,
    player: Option<windows_io::Player>,
    plain: rich::PlainLayout,
    rich: rich::Rich,
    index: index::Index,
    private_view: Option<Note>,
    private_edit: Option<PrivateEdit>,
    thumb_used: std::collections::HashMap<String, u32>,
    thumbs: std::collections::HashMap<String, Option<TextureHandle>>,
    thumb_rx: Option<std::sync::mpsc::Receiver<(String, Option<ColorImage>)>>,
    thumb_tx: Option<std::sync::mpsc::Sender<(String, PathBuf)>>,
    narrow: bool,
    window_title: String,
    caption: caption::Caption,
    playback: Option<(String, tempfile::NamedTempFile)>,
    attachment: Option<(String, std::sync::Arc<Vec<u8>>)>,
    rx: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
    db: Db,
    dir: PathBuf,
    icons: Icons,
    blur: Option<glass::Blur>,
    folder: String,
    idx: usize,
    focus: bool,
    search: String,
    zoom: f32,
    action: String,
    dialog: String,
    picker: links::Picker,
    input: String,
    again: String,
    target: String,
    dirty: Option<Instant>,
    msg: String,
    toast: Option<Instant>,
    cursor: [usize; 2],
    refocus: bool,
    search_focus: bool,
    force_cursor: bool,
    files: files::Files,
    tabs: Vec<Tab>,
    tab: usize,
    desk: bool,
    find: String,
    replace: String,
    find_mode: u8,
    closing: bool,
    exit: bool,
    preview: Option<(String, u32, TextureHandle, u32)>,
    test: bool,
    frames: u32,
    perf: perf::Run,
    pacing: pacing::Pacer,
    wheel: Option<perf::Wheel>,
    selected_at: Option<Instant>,
    pad: sketch::Pad,
    voice: voice::Recorder,
}
impl App {
    fn say(&mut self, s: impl ToString) {
        self.msg = s.to_string();
        self.toast = Some(Instant::now())
    }
    fn changed_content(&mut self) {
        if let Some(session) = &mut self.private_edit {
            session.changed = Some(Instant::now())
        } else {
            self.change()
        }
    }
    fn relock(&mut self) -> bool {
        if self.private_edit.is_none() {
            return true;
        }
        if let Err(e) = self.seal_edit() {
            self.say(e);
            return false;
        }
        self.private_edit = None;
        self.private_view = None;
        self.rich = Default::default();
        self.force_cursor = false;
        self.refocus = false;
        self.cursor = [0; 2];
        true
    }
    fn change(&mut self) {
        self.index.invalid = true;
        self.dirty = Some(Instant::now())
    }
    // Only one snapshot may be in flight. A later edit retains its own dirty flag.
    fn finish_write(&mut self) -> Result<(), String> {
        if let Some(job) = self.writer.take()
            && let Err(e) = job
                .join()
                .unwrap_or_else(|_| Err("Saving was interrupted.".into()))
        {
            self.change();
            return Err(e);
        }
        Ok(())
    }
    fn autosave(&mut self, ctx: &Context) {
        if self.writer.as_ref().is_some_and(|job| job.is_finished())
            && let Err(e) = self.finish_write()
        {
            self.say(format!("Could not save · {e}"))
        }
        if let Some(t) = self.dirty {
            if t.elapsed() < Duration::from_millis(450) {
                ctx.request_repaint_after(Duration::from_millis(455).saturating_sub(t.elapsed()));
                return;
            }
            if self.writer.is_some() {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            let snapshot = self.db.clone();
            let dir = self.dir.clone();
            self.dirty = None;
            self.writer = Some(std::thread::spawn(move || snapshot.save(&dir)));
            ctx.request_repaint_after(Duration::from_millis(80))
        } else if self.writer.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100))
        }
    }
    fn seal_edit(&mut self) -> Result<(), String> {
        if let (Some(edit), Some(doc)) = (&mut self.private_edit, &self.private_view)
            && edit.changed.is_some()
        {
            let n = self
                .db
                .notes
                .iter_mut()
                .find(|n| n.id == edit.uid)
                .ok_or("Protected note not found.")?;
            n.vault = Some(edit.wrap(doc)?);
            n.time = now();
            edit.changed = None;
            self.change();
        }
        Ok(())
    }
    fn save(&mut self) -> bool {
        if let Err(e) = self.seal_edit() {
            self.say(e);
            return false;
        }

        if let Err(e) = self.finish_write() {
            self.say(e);
            return false;
        }

        if self.dirty.is_none() {
            return true;
        }
        match self.db.save(&self.dir) {
            Ok(()) => {
                self.dirty = None;
                true
            }
            Err(e) => {
                self.say(format!("Could not save · {e}"));
                self.change();
                false
            }
        }
    }
    fn visible(&self) -> Vec<usize> {
        let query = self.search.to_lowercase();
        let mut ids: Vec<_> = self
            .db
            .notes
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                self.db.matches(n, &self.folder)
                    && (query.is_empty() || n.doc.text.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        ids.sort_by_key(|&i| std::cmp::Reverse((self.db.notes[i].pin, self.db.notes[i].time)));
        ids
    }
    fn select(&mut self, i: usize) {
        if self.idx != i && !self.relock() {
            return;
        }
        self.rich = Default::default();
        self.thumbs.clear();
        self.thumb_used.clear();
        self.player = None;
        if self.idx != i {
            self.selected_at = Some(Instant::now());
        }
        self.idx = i;
        self.cursor = [0; 2];
        self.preview = None;
        self.force_cursor = false;
    }
    fn start_library(&mut self) {
        if !self.dir.join("biblioteca.json").exists() {
            self.change();
        }
        self.select_visible(None);
    }
    // Storage order includes Recently Deleted. Use the same ordered rows
    // as the list, even when the library contains only deleted notes.
    fn select_visible(&mut self, preferred: Option<usize>) {
        self.refresh();
        let rows = &self.index.rows;
        let idx = preferred
            .filter(|&i| rows.iter().any(|row| row.idx == i))
            .or_else(|| rows.first().map(|row| row.idx))
            .unwrap_or(usize::MAX);
        self.select(idx);
    }
    fn filter(&mut self, k: String) {
        self.folder = k;
        self.select(self.visible().first().copied().unwrap_or(usize::MAX))
    }
    fn add(&mut self, doc: Doc) {
        let f = self
            .db
            .folders
            .iter()
            .find(|f| f.id == self.folder && f.rule.is_empty())
            .map_or("Notas".into(), |f| f.id.clone());
        if f != self.folder {
            self.folder = "*".into()
        }
        self.search.clear();
        self.desk = false;
        self.select(self.db.notes.len());
        self.db.notes.push(Note::new(f, doc));
        self.refocus = true;
        self.change()
    }
    fn shortcut(&mut self, ctx: &Context) {
        if !self.dialog.is_empty() {
            return;
        }
        if !self.desk
            && self.idx < self.db.notes.len()
            && ctx.memory(|m| {
                m.has_focus(Id::new((
                    "edit",
                    &self
                        .private_view
                        .as_ref()
                        .unwrap_or(&self.db.notes[self.idx])
                        .id,
                )))
            })
        {
            let redo = ctx.input_mut(|i| {
                i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::CTRL, Key::Y)
            });
            if redo || ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Z)) {
                self.action = if redo { "redo" } else { "undo" }.into();
                return;
            }
        }
        for (key, shift, action) in [
            (Key::P, false, "print"),
            (Key::N, true, "folder"),
            (Key::N, false, "new"),
            (Key::S, true, "as"),
            (Key::S, false, "save"),
            (Key::O, false, "open"),
            (Key::F, true, "focus"),
            (Key::F, false, "search"),
            (Key::H, false, "replace"),
            (Key::G, false, "goto"),
            (Key::W, false, "close"),
            (Key::K, false, "link"),
            (Key::L, true, "check"),
            (Key::B, false, "b"),
            (Key::I, false, "i"),
            (Key::U, false, "u"),
            (Key::Tab, false, "next"),
            (Key::Num0, false, "reset"),
            (Key::Minus, false, "out"),
            (Key::Plus, false, "in"),
            (Key::Equals, false, "in"),
        ] {
            if ctx.input_mut(|i| {
                i.modifiers.shift == shift
                    && i.consume_key(
                        if shift {
                            Modifiers::CTRL | Modifiers::SHIFT
                        } else {
                            Modifiers::CTRL
                        },
                        key,
                    )
            }) {
                self.action = action.into();
                break;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.find_mode > 0 {
                self.find_mode = 0
            } else if self.desk {
                self.desk = false
            } else if self.private_edit.is_some() {
                self.relock();
            } else if !self.search.is_empty() {
                self.search.clear()
            } else {
                self.focus = false
            }
        }
        let z = ctx.input(|i| i.zoom_delta());
        if z != 1. {
            self.zoom = (self.zoom * z).clamp(0.55, 3.)
        }
    }
}
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        self.caption.align_input(ctx, raw);
        if self.test && std::env::args().nth(2).as_deref() == Some("scrollhover") {
            let bounds = raw.screen_rect.unwrap_or_else(|| ctx.screen_rect());
            raw.events
                .push(Event::PointerMoved(pos2(bounds.right() - 10., 200.)));
        }
        if let Some(w) = &mut self.wheel {
            w.input(raw);
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.smooth_scroll_delta != Vec2::ZERO) {
            self.pacing.wait(self.hwnd)
        } else {
            self.pacing.reset();
        }
        let p = palette(self.db.light);
        let accent = accent_color(self.db.accent.as_deref(), self.db.light);
        if self.frames == 0
            || ctx.style().visuals.dark_mode == self.db.light
            || ctx.style().visuals.selection.stroke.color != accent
        {
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
            ctx.set_visuals(if self.db.light {
                Visuals::light()
            } else {
                Visuals::dark()
            });
            ctx.style_mut(|s| {
                s.visuals.override_text_color = Some(p.text);
                text_geometry::configure(&mut s.visuals, accent);
                s.visuals.selection.stroke = Stroke::new(1.5_f32, accent);
                s.spacing.button_padding = vec2(10., 5.);
                s.visuals.window_corner_radius = CornerRadius::same(16);
                s.visuals.menu_corner_radius = CornerRadius::same(14);
                for widget in [
                    &mut s.visuals.widgets.active,
                    &mut s.visuals.widgets.hovered,
                    &mut s.visuals.widgets.inactive,
                ] {
                    widget.corner_radius = CornerRadius::same(8);
                }
                let mut enabled = 1i32;
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
                        0x1042,
                        0,
                        (&mut enabled as *mut i32).cast(),
                        0,
                    );
                }
                s.animation_time = if enabled != 0 { 0.16 } else { 0. };

                s.text_styles.insert(TextStyle::Body, font(14., false));
                s.text_styles.insert(TextStyle::Button, font(14., false));
            });
        }
        if self.poll_job(ctx) {
            return;
        }
        self.frames = self.frames.saturating_add(1);
        if self.perf.start.is_some() {
            self.perf.frame(ctx, self.frames);
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.exit
            && !self.test
            && (!self.save() || self.tabs.iter().any(|t| t.dirty) || self.voice.active)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.private_edit.is_some() {
                self.say("Close the protected note before exiting.")
            } else if self.voice.active {
                self.say("Finish or cancel the recording first.")
            } else if let Some(i) = self.tabs.iter().position(|t| t.dirty) {
                self.closing = true;
                self.desk = true;
                self.tab = i;
                self.dialog = "discard".into()
            }
        }
        if self.dialog.is_empty() {
            if let Some(paths) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
                self.load_paths(ctx, paths);
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                if self.job.is_some() {
                    ctx.request_repaint();
                    return;
                }
            }
        }
        // Preserve the measured block height when releasing a texture outside the viewport.
        if self.thumbs.len() > 32 {
            let mut cold = self
                .thumb_used
                .iter()
                .filter(|(k, f)| {
                    self.frames.saturating_sub(**f) > 2
                        && self.thumbs.get(*k).is_some_and(Option::is_some)
                })
                .map(|(k, f)| (*f, k.clone()))
                .collect::<Vec<_>>();
            cold.sort_unstable();
            for (_, key) in cold.into_iter().take(self.thumbs.len() - 32) {
                self.thumbs.remove(&key);
                self.thumb_used.remove(&key);
            }
        }
        if let Some(rx) = &self.thumb_rx {
            while let Ok((key, thumb)) = rx.try_recv() {
                if self.thumbs.contains_key(&key) {
                    self.thumbs.insert(
                        key.clone(),
                        thumb.map(|img| ctx.load_texture(key, img, TextureOptions::LINEAR)),
                    );
                }
            }
        }
        let title = if self.desk && self.tab < self.tabs.len() {
            let t = &self.tabs[self.tab];
            format!("{}{} — Notas", if t.dirty { "• " } else { "" }, t.name)
        } else {
            "Notas".into()
        };
        if self.window_title != title {
            self.window_title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title))
        }
        if self.desk && self.private_edit.is_some() {
            self.relock();
        }
        self.shortcut(ctx);
        self.paste_clipboard(ctx);
        if self.player.as_ref().is_some_and(|p| {
            if p.inline {
                !p.seen || self.desk || !self.dialog.is_empty()
            } else {
                !self.desk && self.dialog != "view"
            }
        }) {
            self.player = None;
        }
        if let Some(p) = &mut self.player {
            p.seen = false;
        }
        if self.dialog.is_empty() {
            let paths = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            if !paths.is_empty() {
                if !self.desk
                    && self
                        .db
                        .notes
                        .get(self.idx)
                        .is_some_and(|n| !n.deleted && n.vault.is_none())
                    && ctx.input(|i| {
                        i.pointer
                            .latest_pos()
                            .is_some_and(|pt| pt.x > self.editor_x && !i.modifiers.ctrl)
                    })
                {
                    for path in paths {
                        if !fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 67108864) {
                            self.say("Cannot attach this file.");
                            continue;
                        }
                        if let Ok(bytes) = fs::read(&path) {
                            self.attach(
                                path.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string(),
                                &bytes,
                            )
                        } else {
                            self.say("Could not read the file.")
                        }
                    }
                } else {
                    self.load_paths(ctx, paths);
                    if self.job.is_some() {
                        ctx.request_repaint();
                        return;
                    }
                }
            }
        }
        corners::scale(self.hwnd as _, ctx.pixels_per_point());
        self.caption.begin(ctx);
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            backdrop::paint_caps(ui);
            if self.desk && !self.tabs.is_empty() {
                self.rich.release_layout();
                if self.tabs[self.tab].binary {
                    self.plain = Default::default();
                }
                self.file_ui(ui, p)
            } else {
                self.desk = false;
                self.plain = Default::default();
                self.panels(ui, p)
            }
            self.caption.show(ui, self.desk);
        });
        if !self.action.is_empty() {
            let a = std::mem::take(&mut self.action);
            self.act(&a, ctx);
            ctx.request_repaint()
        }
        self.modal(ctx);
        if let Some(t) = self.private_edit.as_ref().and_then(|p| p.changed) {
            if t.elapsed() > Duration::from_millis(400) {
                if let Err(e) = self.seal_edit() {
                    self.say(e)
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(420).saturating_sub(t.elapsed()))
            }
        }
        if self.job.is_none() {
            self.autosave(ctx);
        } else {
            ctx.request_repaint();
        }
        if let Some(t) = self.toast
            && t.elapsed() < Duration::from_secs(5)
        {
            Area::new("notice".into())
                .order(Order::Tooltip)
                .anchor(Align2::CENTER_BOTTOM, [0., -30.])
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(&self.msg);
                    });
                });
            ctx.request_repaint_after(Duration::from_secs(5).saturating_sub(t.elapsed()))
        }
        if !self.desk && self.playback.is_some() && self.dialog != "view" {
            actions::mci("close notasplay");
            self.playback = None;
        }
        if let Some(glass) = self.blur
            && let Some(radius) = corners::radius()
        {
            glass.round_window(ctx, radius);
        }
        if let Some(w) = &mut self.wheel {
            w.finish(ctx);
            return;
        }
        if self.perf.start.is_some() {
            return;
        }
        if self.test {
            if std::env::args().nth(2).as_deref() == Some("reposo") {
                static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
                let elapsed = START.get_or_init(Instant::now).elapsed();
                if elapsed > Duration::from_secs(8) {
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                } else {
                    ctx.request_repaint_after(Duration::from_millis(8100).saturating_sub(elapsed))
                }
                return;
            }
            let capture = if std::env::args().nth(2).as_deref() == Some("reproductor") {
                static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
                let elapsed = START.get_or_init(Instant::now).elapsed();
                ctx.request_repaint_after(Duration::from_millis(32));
                elapsed >= Duration::from_millis(1350)
            } else {
                self.frames == 6
            };
            if capture {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            if let Some(img) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                // PNG stores straight alpha. The framebuffer contains premultiplied bytes.
                let data: Vec<_> = img
                    .pixels
                    .iter()
                    .flat_map(|c| {
                        let [r, g, b, a] = c.to_array();
                        if a == 0 || a == 255 {
                            return [r, g, b, a];
                        }
                        let straight =
                            |v: u8| ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
                        [straight(r), straight(g), straight(b), a]
                    })
                    .collect();
                image::save_buffer(
                    format!(
                        "Prueba{}.png",
                        std::env::args()
                            .nth(2)
                            .filter(|s| matches!(
                                s.as_str(),
                                "claro"
                                    | "mas"
                                    | "archivos"
                                    | "scroll"
                                    | "scrollhover"
                                    | "formato"
                                    | "tabla"
                                    | "html"
                                    | "protegida"
                                    | "audio"
                                    | "audioclaro"
                                    | "pausa"
                                    | "sinmicro"
                                    | "css"
                                    | "transparencia"
                                    | "enlace"
                                    | "enlaceurl"
                                    | "seleccion"
                                    | "seleccionclara"
                                    | "cursor"
                                    | "cursorzoom"
                                    | "multimedia"
                                    | "reproductor"
                            ))
                            .unwrap_or_default()
                    ),
                    &data,
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
            ctx.request_repaint_after(Duration::from_millis(100))
        }
    }
}

#[cfg(test)]
mod tests;
