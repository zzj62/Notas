use super::*;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
pub enum Output {
    Library(
        Db,
        usize,
        String,
        Option<PrivateEdit>,
        Option<Note>,
        Option<Instant>,
        String,
    ),
    Audio(String, Vec<u8>),
    Open(files::Files, Vec<serde_json::Value>),
    Export,
}
pub type Job = Receiver<Result<Output, String>>;
impl App {
    pub fn start_job(
        &mut self,
        ctx: &Context,
        job: impl FnOnce() -> Result<Output, String> + Send + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        self.job = Some(rx);
        self.player = None;
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
    }
    pub fn load_paths(&mut self, ctx: &Context, paths: Vec<PathBuf>) {
        if self.test {
            return self.open(paths);
        }
        let mut files = self.files.clone();
        self.start_job(ctx, move || {
            let mut events = vec![];
            files.run(files::Task::Open(paths), |v| events.push(v));
            Ok(Output::Open(files, events))
        });
    }
    pub fn submit_job(&mut self, ctx: &Context, kind: String) {
        if let Err(e) = self.finish_write() {
            self.say(e);
            return;
        }
        let (db, dir, idx, folder, dirty, input, again) = (
            self.db.clone(),
            self.dir.clone(),
            self.idx,
            self.folder.clone(),
            self.dirty,
            self.input.clone(),
            self.again.clone(),
        );
        self.start_job(ctx, move || {
            let mut a = App {
                db,
                dir,
                idx,
                folder,
                dirty,
                input,
                again,
                ..Default::default()
            };
            a.submit(&kind)?;
            Ok(Output::Library(
                a.db,
                a.idx,
                a.folder,
                a.private_edit,
                a.private_view,
                a.dirty,
                a.msg,
            ))
        });
    }
    pub fn poll_job(&mut self, ctx: &Context) -> bool {
        let Some(rx) = &self.job else { return false };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => {
                if ctx.input(|i| i.viewport().close_requested()) {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    ui.disable();
                    if self.desk && !self.tabs.is_empty() {
                        self.file_ui(ui, palette(self.db.light))
                    } else {
                        self.panels(ui, palette(self.db.light))
                    }
                });
                Modal::new(Id::new("working")).show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Working…");
                    });
                });
                ctx.request_repaint_after(Duration::from_millis(32));
                return true;
            }
            Err(_) => Err("The operation was interrupted.".into()),
            Ok(r) => r,
        };
        self.job = None;
        match result {
            Err(e) => self.say(e),
            Ok(Output::Open(files, events)) => {
                self.files = files;
                self.events(events)
            }
            Ok(Output::Audio(name, data)) => match self.try_attach(name, &data) {
                Ok(()) => {
                    self.voice = Default::default();
                    self.dialog.clear()
                }
                Err(e) => self.say(e),
            },
            Ok(Output::Export) => self.say("Export complete"),
            Ok(Output::Library(db, idx, folder, edit, view, dirty, msg)) => {
                self.db = db;
                self.idx = idx;
                self.folder = folder;
                self.private_edit = edit;
                self.private_view = view;
                self.dirty = dirty;
                self.index = Default::default();
                if self.private_edit.is_none() {
                    self.select_visible(Some(idx));
                }
                self.rich = Default::default();
                self.cursor = [0; 2];
                self.force_cursor = true;
                self.thumbs.clear();
                self.thumb_used.clear();
                self.dialog.clear();
                self.input.clear();
                self.again.clear();
                if !msg.is_empty() {
                    self.say(msg)
                }
            }
        }
        ctx.request_repaint();
        false
    }
}
