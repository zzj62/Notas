use super::*;
use actions::mci;

const UNAVAILABLE: &str = "No hay un micrófono disponible o Windows ha denegado el acceso.";
#[derive(Default)]
pub struct Recorder {
    pub active: bool,
    started: Option<Instant>,
    elapsed: Duration,
    opened: Option<Instant>,
    simulated: bool,
    stopped: bool,
    focus_cancel: bool,
}
impl Recorder {
    pub fn begin(simulated: bool) -> Self {
        let active = simulated
            || (mci("open new type waveaudio alias notasrec")
                && {
                    mci(
                        "set notasrec channels 1 samplespersec 22050 bitspersample 16 alignment 2 bytespersec 44100",
                    );
                    mci("record notasrec")
                });
        if !active {
            mci("close notasrec");
        }
        let now = Instant::now();
        Self {
            active,
            started: active.then_some(now),
            opened: Some(now),
            simulated,
            focus_cancel: true,
            stopped: false,
            elapsed: Duration::ZERO,
        }
    }
    pub fn preview(mode: &str) -> Self {
        let mut r = Self::begin(true);
        r.opened = None;
        r.active = mode != "sinmicro";
        if mode != "audio" && mode != "audioclaro" {
            r.started = None
        }
        if r.active {
            r.elapsed = Duration::from_secs(12)
        }
        r
    }
    fn duration(&self, now: Instant) -> Duration {
        self.elapsed
            + self
                .started
                .map_or(Duration::ZERO, |start| now.saturating_duration_since(start))
    }
    fn toggle(&mut self, now: Instant) -> bool {
        if !self.active || self.stopped {
            return false;
        }
        let running = self.started.is_some();
        if !self.simulated
            && !mci(if running {
                "pause notasrec"
            } else {
                "resume notasrec"
            })
        {
            return false;
        }
        self.elapsed = self.duration(now);
        self.started = (!running).then_some(now);
        true
    }
    fn finish(&mut self) -> Result<Vec<u8>, String> {
        if self.simulated || !self.active {
            return Err("No se recibió audio.".into());
        }
        if !self.stopped {
            if !mci("stop notasrec") {
                return Err("No se pudo detener la grabación.".into());
            }
            self.elapsed = self.duration(Instant::now());
            self.started = None;
            self.stopped = true;
        }
        let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let path = tmp.path().join("audio.wav");
        if !mci(&format!("save notasrec \"{}\" wait", path.display())) {
            return Err("No se pudo guardar el audio. Vuelve a pulsar Insertar.".into());
        }
        let size = fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if size <= 44 {
            return Err("No se recibió audio.".into());
        }
        if size > 64 * 1024 * 1024 {
            return Err("La grabación supera el límite de 64 MB.".into());
        }
        fs::read(path).map_err(|e| e.to_string())
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        if self.active && !self.simulated {
            mci("close notasrec");
        }
    }
}

impl App {
    pub(crate) fn recording_panel(&mut self, ctx: &Context) {
        let now = Instant::now();
        let elapsed = self.voice.duration(now);
        let seconds = elapsed.as_secs();
        let active = self.voice.active;
        let running = self.voice.started.is_some();
        if running {
            ctx.request_repaint_after(
                Duration::from_secs(1) - Duration::from_nanos(elapsed.subsec_nanos() as u64),
            );
        }
        let progress = if ctx.style().animation_time == 0. {
            1.
        } else {
            self.voice.opened.map_or(1., |t| {
                (now.duration_since(t).as_secs_f32() / 0.171).min(1.)
            })
        };
        if progress < 1. {
            ctx.request_repaint()
        }
        let alpha = easing(progress).clamp(0., 1.);
        let light = self.db.light;
        let ink = if light {
            Color32::from_rgb(41, 41, 43)
        } else {
            Color32::from_rgb(244, 244, 246)
        };
        let edge = if light {
            Color32::from_gray(221)
        } else {
            Color32::from_gray(70)
        };
        let width = (ctx.screen_rect().width() * 0.93).min(430.);
        let size = vec2(width, if active { 214. } else { 240. });
        let mut choice = None;
        let key = Id::new("audio_sheet");
        let panel =
            Frame::NONE
                .inner_margin(0)
                .corner_radius(15.)
                .shadow(eframe::egui::epaint::Shadow {
                    offset: [0, 12],
                    blur: 34,
                    spread: 0,
                    color: Color32::from_black_alpha(35),
                });
        let output = Modal::new(key)
            .backdrop_color(Color32::from_black_alpha((34. * alpha) as u8))
            .frame(panel)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().with_clip_rect(ctx.screen_rect());
                let glass = self
                    .blur
                    .filter(|_| alpha >= 0.99 && width * ctx.pixels_per_point() <= 1024.);
                if let Some(blur) = glass {
                    p.add(blur.callback(rect.shrink(1.), true));
                }
                let bg = if light {
                    Color32::from_rgb(250, 250, 251)
                } else {
                    Color32::from_rgb(44, 44, 47)
                };
                let opacity = if glass.is_none() {
                    1.
                } else if light {
                    0.87
                } else {
                    0.88
                };
                p.rect(
                    rect,
                    15.,
                    bg.gamma_multiply(alpha * opacity),
                    Stroke::new(1_f32, edge.gamma_multiply(alpha)),
                    StrokeKind::Inside,
                );
                let center = rect.center().x;
                let top = rect.top();
                let ink = ink.gamma_multiply(alpha);
                p.text(
                    rect.min + vec2(22., 30.),
                    Align2::LEFT_CENTER,
                    "Grabación de audio",
                    font(16., true),
                    ink,
                );
                p.text(
                    pos2(center, top + 82.5),
                    Align2::CENTER_CENTER,
                    format!("{:02}:{:02}", seconds / 60, seconds % 60),
                    font(38., false),
                    ink,
                );
                let status = if !active {
                    UNAVAILABLE
                } else if self.voice.stopped {
                    "Grabación detenida"
                } else if running {
                    "Grabando"
                } else {
                    "En pausa"
                };
                let mut job =
                    text::LayoutJob::simple(status.into(), font(14., false), ink, width - 66.);
                job.halign = Align::Center;
                let gal = ui.fonts(|f| f.layout_job(job));
                let y = top + 128. + if active { 0. } else { 10. };
                p.circle_filled(
                    pos2(center - gal.size().x / 2. - 3.5, y),
                    5.,
                    Color32::from_rgb(255, 81, 72).gamma_multiply(alpha),
                );
                p.galley(pos2(center + 8.5, y - gal.size().y / 2. - 2.), gal, ink);
                let mut right = rect.right() - 22.;
                let middle = if running || !active {
                    "Pausar"
                } else {
                    "Continuar"
                };
                let squeeze = ((width - 58.) / 245.).min(1.);
                let widths = [77., if middle == "Pausar" { 64. } else { 85. }, 71.];
                let names = ["Cancelar", middle, "Insertar"];
                let mut boxes = [Rect::NOTHING; 3];
                for i in (0..3).rev() {
                    let w = widths[i] * squeeze;
                    boxes[i] =
                        Rect::from_min_size(pos2(right - w, rect.bottom() - 51.), vec2(w, 31.));
                    right -= w + 7.;
                }
                for (i, r) in boxes.into_iter().enumerate() {
                    let enabled = i == 0 || (active && (i != 1 || !self.voice.stopped));
                    let mut resp = ui.interact(
                        r,
                        key.with(i),
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    if enabled {
                        resp = resp.on_hover_cursor(CursorIcon::PointingHand)
                    }
                    if i == 0 && self.voice.focus_cancel && !ui.is_sizing_pass() {
                        resp.request_focus();
                        self.voice.focus_cancel = false
                    }
                    let primary = i == 2;
                    let strength = if enabled { 1. } else { 0.5 };
                    let hover = fade(ctx, resp.id.with("over"), enabled && resp.hovered(), 0.12);
                    let fill = if primary {
                        Color32::from_rgb(242, 187, 56)
                    } else {
                        Color32::from_gray(128).gamma_multiply(0.125)
                    };
                    let fg = if primary {
                        Color32::from_rgb(45, 32, 4).gamma_multiply(alpha)
                    } else {
                        ink
                    };
                    p.rect_filled(r, 8., fill.gamma_multiply(alpha * strength));
                    if hover > 0. {
                        p.rect(
                            r,
                            8.,
                            Color32::from_black_alpha((hover * 14.) as u8),
                            Stroke::new(1_f32, edge.gamma_multiply(hover)),
                            StrokeKind::Inside,
                        );
                    }
                    if resp.has_focus() {
                        p.rect_stroke(
                            r.expand(1.),
                            9.,
                            Stroke::new(
                                2_f32,
                                Color32::from_rgb(242, 187, 56).gamma_multiply(alpha),
                            ),
                            StrokeKind::Middle,
                        );
                    }
                    p.text(
                        r.center() - vec2(0., 1.),
                        Align2::CENTER_CENTER,
                        names[i],
                        font(14. * squeeze, false),
                        fg.gamma_multiply(strength),
                    );
                    if enabled && resp.clicked() {
                        choice = Some(i)
                    }
                }
            });
        if progress < 1. {
            let scale = 0.93 + 0.07 * easing(progress);
            let offset = output.response.rect.center_top().to_vec2() * (1. - scale)
                - vec2(0., 4. * (1. - alpha));
            ctx.transform_layer_shapes(
                output.response.layer_id,
                eframe::egui::emath::TSTransform::new(offset, scale),
            );
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            choice = Some(0)
        }
        if choice.is_none() && running && seconds >= 3600 {
            choice = Some(2)
        }
        match choice {
            Some(1) => {
                if !self.voice.toggle(now) {
                    self.say("No se pudo cambiar el estado de la grabación.")
                }
            }
            Some(0) | Some(2) => {
                if choice == Some(2) && !self.voice.simulated {
                    let name = chrono::Local::now()
                        .format("Grabación %Y-%m-%d %H-%M-%S.wav")
                        .to_string();
                    match self.voice.finish() {
                        Ok(b) => self.start_job(ctx, move || {
                            let encoded = std::panic::catch_unwind(|| compress(&b)).ok().flatten();
                            let (name, b) = if let Some(flac) = encoded {
                                (name.replace(".wav", ".flac"), flac)
                            } else {
                                (name, b)
                            };
                            Ok(worker::Output::Audio(name, b))
                        }),
                        Err(e) => self.say(e),
                    }
                    return;
                }
                self.voice = Recorder::default();
                self.dialog.clear();
            }
            _ => return,
        }
        ctx.request_repaint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paused_time_is_not_counted() {
        let mut r = Recorder::begin(true);
        let t = r.started.unwrap();
        assert!(r.toggle(t + Duration::from_secs(8)));
        assert_eq!(
            r.duration(t + Duration::from_secs(50)),
            Duration::from_secs(8)
        );
        assert!(r.toggle(t + Duration::from_secs(60)));
        assert_eq!(
            r.duration(t + Duration::from_secs(62)),
            Duration::from_secs(10)
        );
    }
}

// Feed PCM directly from the WAV data chunk, avoiding two full i32 buffers.
struct Wave<'a> {
    data: &'a [u8],
    spec: hound::WavSpec,
}
impl flacenc::source::Source for Wave<'_> {
    fn channels(&self) -> usize {
        self.spec.channels as usize
    }
    fn bits_per_sample(&self) -> usize {
        16
    }
    fn sample_rate(&self) -> usize {
        self.spec.sample_rate as usize
    }
    // Let flacenc count frames. Its length query happens after consuming the source.
    fn read_samples<F: flacenc::source::Fill>(
        &mut self,
        block_size: usize,
        dest: &mut F,
    ) -> Result<usize, flacenc::error::SourceError> {
        let stride = self.channels() * 2;
        let n = block_size.min(self.data.len() / stride);
        let (chunk, rest) = self.data.split_at(n * stride);
        if n > 0 {
            dest.fill_le_bytes(chunk, 2)?;
        }
        self.data = rest;
        Ok(n)
    }
}
pub fn compress(data: &[u8]) -> Option<Vec<u8>> {
    use flacenc::{component::BitRepr, error::Verify};
    let reader = hound::WavReader::new(std::io::Cursor::new(data)).ok()?;
    let sp = reader.spec();
    let bytes = reader.len() as usize * 2;
    if sp.sample_format != hound::SampleFormat::Int
        || sp.bits_per_sample != 16
        || !(1..=2).contains(&sp.channels)
        || bytes == 0
        || bytes > 64 * 1024 * 1024
        || bytes % (2 * sp.channels as usize) != 0
    {
        return None;
    }
    let offset = reader.into_inner().position() as usize;
    let config = flacenc::config::Encoder::default().into_verified().ok()?;
    let src = Wave {
        data: data.get(offset..offset + bytes)?,
        spec: sp,
    };
    let stream = flacenc::encode_with_fixed_block_size(&config, src, config.block_size).ok()?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).ok()?;
    (sink.as_slice().len() < data.len()).then(|| sink.as_slice().to_vec())
}

pub fn sample() -> Vec<u8> {
    let mut data = std::io::Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(
        &mut data,
        hound::WavSpec {
            channels: 1,
            sample_rate: 22050,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for i in 0..44100 {
        w.write_sample(((i as f32 * 0.125).sin() * 1200.) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    data.into_inner()
}

// Decode unsupported audio tracks to a bounded, seekable PCM stream.
pub fn pcm(file: &std::path::Path) -> Option<tempfile::NamedTempFile> {
    use symphonia::core::{
        audio::SampleBuffer,
        codecs::{CODEC_TYPE_NULL, CODEC_TYPE_OPUS},
        io::MediaSourceStream,
        probe::Hint,
    };
    if file.extension()?.eq_ignore_ascii_case("flac") {
        let mut decoder = claxon::FlacReader::open(file).ok()?;
        let info = decoder.streaminfo();
        if info.bits_per_sample != 16 || info.channels > 2 {
            return None;
        }
        let mut output = tempfile::Builder::new().suffix(".wav").tempfile().ok()?;
        let mut writer = hound::WavWriter::new(
            std::io::BufWriter::new(output.as_file_mut()),
            hound::WavSpec {
                channels: info.channels as u16,
                sample_rate: info.sample_rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .ok()?;
        for sample in decoder.samples() {
            if writer.len() >= 128 * 1024 * 1024 {
                return None;
            }
            writer.write_sample(sample.ok()? as i16).ok()?;
        }
        if writer.len() == 0
            || info
                .samples
                .is_some_and(|n| n * info.channels as u64 != writer.len() as u64)
        {
            return None;
        }
        writer.finalize().ok()?;
        return Some(output);
    }
    let src = MediaSourceStream::new(Box::new(fs::File::open(file).ok()?), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(file.extension()?.to_str()?);
    let mut fmt = symphonia::default::get_probe()
        .format(&hint, src, &Default::default(), &Default::default())
        .ok()?
        .format;
    let track = fmt
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.channels.is_some())?;
    let id = track.id;
    let params = &track.codec_params;
    let channels = params.channels?.count();
    if !(1..=2).contains(&channels) {
        return None;
    }
    let rate = if params.codec == CODEC_TYPE_OPUS {
        48000
    } else {
        params.sample_rate?
    };
    if !(8000..=192000).contains(&rate) {
        return None;
    }
    let mut opus = if params.codec == CODEC_TYPE_OPUS {
        Some(Box::new(
            opus_decoder::OpusDecoder::new(48000, channels).ok()?,
        ))
    } else {
        None
    };
    let mut dec = if opus.is_none() {
        Some(
            symphonia::default::get_codecs()
                .make(params, &Default::default())
                .ok()?,
        )
    } else {
        None
    };
    let mut output = tempfile::Builder::new().suffix(".wav").tempfile().ok()?;
    let buf = std::io::BufWriter::new(output.as_file_mut());
    let mut wav = hound::WavWriter::new(
        buf,
        hound::WavSpec {
            channels: channels as u16,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .ok()?;
    let mut samples = vec![0i16; 5760 * channels];
    loop {
        let packet = match fmt.next_packet() {
            Ok(packet) => packet,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(_) => return None,
        };
        if packet.track_id() != id {
            continue;
        }
        if let Some(dec) = &mut dec {
            let audio = dec.decode(&packet).ok()?;
            if audio.capacity() > 1_000_000 || audio.spec().channels.count() != channels {
                return None;
            }
            let mut pcm = SampleBuffer::<i16>::new(audio.capacity() as u64, *audio.spec());
            pcm.copy_interleaved_ref(audio);
            for &v in pcm.samples() {
                wav.write_sample(v).ok()?;
            }
        } else {
            let n = opus
                .as_mut()?
                .decode(&packet.data, &mut samples, false)
                .ok()?;
            for &v in samples.get(..n * channels)? {
                wav.write_sample(v).ok()?;
            }
        }
        if wav.len() > 128 * 1024 * 1024 {
            return None;
        }
    }
    if wav.len() == 0 {
        return None;
    }
    wav.finalize().ok()?;
    Some(output)
}
