use super::*;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
const HEIGHT: f32 = 55.;
const BUTTON: f32 = 21.;
thread_local! {
    static SCALE:std::cell::Cell<f32>=const{std::cell::Cell::new(1.)};
    static CONTROLS:std::cell::RefCell<Vec<Rect>>=const{std::cell::RefCell::new(Vec::new())};
}
// Native hit testing must follow the actual animated layout, including splitters.
pub fn control(rect: Rect) {
    if rect.top() < HEIGHT && rect.bottom() > 0. {
        CONTROLS.with_borrow_mut(|v| v.push(rect));
    }
}
#[derive(Default)]
pub struct Caption {
    hwnd: isize,
}
impl Caption {
    pub fn width(&self) -> f32 {
        if self.hwnd == 0 {
            0.
        } else {
            BUTTON * 3. + 10.
        }
    }
    pub fn begin(&self, ctx: &Context) {
        SCALE.set(ctx.pixels_per_point());
        CONTROLS.with_borrow_mut(Vec::clear);
    }
    pub fn install(cc: &eframe::CreationContext<'_>) -> Self {
        let Ok(RawWindowHandle::Win32(w)) = cc.window_handle().map(|h| h.as_raw()) else {
            return Self::default();
        };
        let hwnd = w.hwnd.get() as HWND;
        // Keep WS_THICKFRAME and WS_CAPTION so Windows owns snapping and system commands.
        unsafe {
            if SetWindowSubclass(hwnd, Some(frame_proc), 2, 0) == 0 {
                return Self::default();
            }
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
            );
        }
        Self {
            hwnd: hwnd as isize,
        }
    }
    pub fn show(&self, ui: &mut Ui, desk: bool) {
        if self.hwnd == 0 {
            return;
        }
        let hwnd = self.hwnd as HWND;
        if let Some(cmd) = Self::buttons(ui, desk, unsafe { IsZoomed(hwnd) != 0 }) {
            unsafe {
                PostMessageW(hwnd, WM_SYSCOMMAND, cmd as usize, 0);
            }
        }
    }
    pub(super) fn buttons(ui: &mut Ui, desk: bool, max: bool) -> Option<u32> {
        let ctx = ui.ctx();
        let y = if desk { 27. } else { 30. };
        let cluster = Rect::from_center_size(pos2(44., y), vec2(3. * BUTTON, 23.));
        control(cluster);
        let over = ui.rect_contains_pointer(cluster);
        let reveal = fade(ctx, Id::new("traffic-symbols"), over, 0.10);
        let paint = ui.painter();
        for (i, (hint, cmd, color)) in [
            ("Cerrar", SC_CLOSE, Color32::from_rgb(255, 95, 87)),
            ("Minimizar", SC_MINIMIZE, Color32::from_rgb(255, 189, 46)),
            if max {
                ("Restaurar", SC_RESTORE, Color32::from_rgb(40, 200, 64))
            } else {
                ("Maximizar", SC_MAXIMIZE, Color32::from_rgb(40, 200, 64))
            },
        ]
        .into_iter()
        .enumerate()
        {
            let c = pos2(23. + BUTTON * i as f32, y);
            let id = Id::new(("traffic", i));
            let resp = ui
                .interact(
                    Rect::from_center_size(c, vec2(BUTTON, 23.)),
                    id,
                    Sense::click(),
                )
                .on_hover_text(hint);
            let pressed = fade(
                ctx,
                id.with("press"),
                resp.is_pointer_button_down_on(),
                0.07,
            );
            paint.circle(
                c,
                6.6 - pressed * 0.4,
                color.lerp_to_gamma(Color32::BLACK, pressed * 0.25),
                Stroke::new(0.7_f32, Color32::from_black_alpha(35)),
            );
            if reveal > 0. {
                let ink = color
                    .lerp_to_gamma(Color32::BLACK, 0.68)
                    .gamma_multiply(reveal);
                let stroke = Stroke::new(1.3_f32, ink);
                match i {
                    0 => {
                        for d in [-2.7, 2.7] {
                            paint.line_segment([c - vec2(d, 2.7), c + vec2(d, 2.7)], stroke);
                        }
                    }
                    1 => {
                        paint.line_segment([c - vec2(3.6, 0.), c + vec2(3.6, 0.)], stroke);
                    }
                    _ => {
                        for sign in [-1., 1.] {
                            let tip = if max { 0.6 } else { 3.4 };
                            let tail = if max { 3.8 } else { -1. };
                            paint.add(Shape::convex_polygon(
                                vec![
                                    c + vec2(tip, tip) * sign,
                                    c + vec2(tip, tail) * sign,
                                    c + vec2(tail, tip) * sign,
                                ],
                                ink,
                                Stroke::NONE,
                            ));
                        }
                    }
                }
            }
            if resp.clicked() {
                return Some(cmd);
            }
        }
        None
    }
}
fn hit(x: f32, y: f32, w: f32, h: f32, max: bool) -> u32 {
    if !max {
        // The outermost pixels are cut away, so extend diagonal grips along the arc.
        if (x.min(w - x) < 13. && y.min(h - y) < 13.) && x.min(w - x) + y.min(h - y) < 20. {
            return match (x < w / 2., y < h / 2.) {
                (true, true) => HTTOPLEFT,
                (false, true) => HTTOPRIGHT,
                (true, false) => HTBOTTOMLEFT,
                (false, false) => HTBOTTOMRIGHT,
            };
        }
        let edge = match (x < 5., x >= w - 5., y < 5., y >= h - 5.) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, _, _, _) => HTLEFT,
            (_, true, _, _) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            (_, _, _, true) => HTBOTTOM,
            _ => HTCLIENT,
        };
        if edge != HTCLIENT {
            return edge;
        }
    }
    if y >= HEIGHT || CONTROLS.with_borrow(|v| v.iter().any(|r| r.contains(pos2(x, y)))) {
        HTCLIENT
    } else {
        HTCAPTION
    }
}
unsafe extern "system" fn frame_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    unsafe {
        match msg {
            WM_NCCALCSIZE if lp != 0 => {
                // Both forms of WM_NCCALCSIZE start with the proposed window RECT.
                // Maximized windows extend past the work area by the resize border.
                if IsZoomed(hwnd) != 0 {
                    let rect = lp as *mut RECT;
                    let original = *rect;
                    DefSubclassProc(hwnd, msg, wp, lp);
                    (*rect).top = original.top + (original.bottom - (*rect).bottom).max(0);
                }
                return 0;
            }
            WM_NCHITTEST => {
                let mut r = RECT::default();
                let mut point = windows_sys::Win32::Foundation::POINT {
                    x: lp as i16 as i32,
                    y: (lp >> 16) as i16 as i32,
                };
                if GetClientRect(hwnd, &mut r) != 0
                    && windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) != 0
                {
                    let scale = SCALE.get();
                    return hit(
                        point.x as f32 / scale,
                        point.y as f32 / scale,
                        r.right as f32 / scale,
                        r.bottom as f32 / scale,
                        IsZoomed(hwnd) != 0,
                    ) as isize;
                }
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}
#[test]
fn caption_regions() {
    let at = |x, y, max| hit(x, y, 900., 600., max);
    assert_eq!(at(300., 16., false), HTCAPTION);
    control(Rect::from_min_size(pos2(10., 10.), vec2(40., 40.)));
    assert_eq!(at(16., 16., false), HTCLIENT);
    assert_eq!(at(899., 1., false), HTTOPRIGHT);
    assert_eq!(at(899., 1., true), HTCAPTION);
    assert_eq!(at(780., 16., false), HTCAPTION);
    assert_eq!(at(300., 56., false), HTCLIENT);
    assert_eq!(at(2., 599., false), HTBOTTOMLEFT);
}
