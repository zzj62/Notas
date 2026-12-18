use super::*;
use eframe::{
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use std::sync::{Arc, Mutex};
#[derive(Default)]
pub struct Run {
    pub start: Option<Instant>,
    prev: Option<Instant>,
    launch: f64,
    intervals: Vec<f64>,
    gpu: Arc<Mutex<(Option<glow::Query>, Vec<f64>, String)>>,
}
impl Run {
    pub fn frame(&mut self, ctx: &Context, n: u32) {
        let Some(start) = self.start else { return };
        let now = Instant::now();
        if n == 1 {
            self.launch = start.elapsed().as_secs_f64() * 1000.;
        }
        if let Some(prev) = self.prev.replace(now)
            && n > 20
        {
            self.intervals.push((now - prev).as_secs_f64() * 1000.);
        }
        if n >= 170 {
            let mut gpu = self.gpu.lock().unwrap();
            let stats = |data: &mut Vec<f64>| {
                data.sort_by(f64::total_cmp);
                if data.is_empty() {
                    return "sin datos".to_owned();
                }
                format!(
                    "{} muestras, p50 {:.3} ms, p95 {:.3} ms",
                    data.len(),
                    data[data.len() / 2],
                    data[data.len() * 95 / 100]
                )
            };
            let text = format!(
                "{}\nInicio hasta primera actualización {:.1} ms\nIntervalo entre fotogramas durante scroll {}\nGPU GL_TIME_ELAPSED {}\n",
                gpu.2.clone(),
                self.launch,
                stats(&mut self.intervals),
                stats(&mut gpu.1)
            );
            let _ = fs::write("rendimiento.txt", text);
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        for begin in [true, false] {
            let state = self.gpu.clone();
            let painter = if begin {
                ctx.layer_painter(LayerId::background())
            } else {
                ctx.debug_painter()
            };
            painter.add(PaintCallback {
                rect: ctx.screen_rect(),
                callback: Arc::new(CallbackFn::new(move |_, painter| unsafe {
                    let gl = painter.gl();
                    let mut state = state.lock().unwrap();
                    if begin {
                        if state.2.is_empty() {
                            state.2 = gl.get_parameter_string(glow::RENDERER)
                        }
                        if let Ok(q) = gl.create_query() {
                            gl.begin_query(glow::TIME_ELAPSED, q);
                            state.0 = Some(q)
                        }
                    } else if let Some(q) = state.0.take() {
                        gl.end_query(glow::TIME_ELAPSED);
                        let ns = gl.get_query_parameter_u32(q, glow::QUERY_RESULT);
                        if n > 20 && ns > 0 {
                            state.1.push(ns as f64 / 1e6)
                        }
                        gl.delete_query(q);
                    }
                })),
            });
        }
        ctx.request_repaint();
    }
}

#[derive(Default)]
pub struct Wheel {
    started: Option<Instant>,
    sent: usize,
    pub position: f32,
    samples: Vec<f64>,
}
impl Wheel {
    pub fn input(&mut self, raw: &mut RawInput) {
        let Some(start) = self.started else { return };
        let elapsed = start.elapsed().as_secs_f64();
        raw.events.push(Event::PointerMoved(pos2(750., 330.)));
        while self.sent < 60 && elapsed >= self.sent as f64 * 0.025 {
            raw.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -40.),
                modifiers: Default::default(),
            });
            self.sent += 1;
        }
    }
    pub fn finish(&mut self, ctx: &Context) {
        let t = self
            .started
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f64();
        self.samples.push(t);
        if t < 2.0 {
            ctx.request_repaint();
            return;
        }
        let mut gaps = self
            .samples
            .windows(2)
            .filter(|w| w[0] > 0.15 && w[1] < 1.5)
            .map(|w| (w[1] - w[0]) * 1000.)
            .collect::<Vec<_>>();
        gaps.sort_by(f64::total_cmp);
        if !gaps.is_empty() {
            let _ = fs::write(
                "rueda.txt",
                format!(
                    "{} eventos, {:.1} px, {} intervalos, mediana {:.2} ms, p95 {:.2} ms",
                    self.sent,
                    self.position,
                    gaps.len(),
                    gaps[gaps.len() / 2],
                    gaps[gaps.len() * 95 / 100]
                ),
            );
        }
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}
