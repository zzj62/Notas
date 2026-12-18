use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{DeleteObject, ExtCreateRegion, RDH_RECTANGLES, RGNDATAHEADER, SetWindowRgn},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const RADIUS: f32 = 16.;
const MAX_RADIUS: usize = 96;
thread_local! {
    static PIXELS:Cell<i32>=const{Cell::new(16)};
    static SHAPE:Cell<Option<(i32,i32,i32)>>=const{Cell::new(None)};
    static ACTIVE:Cell<bool>=const{Cell::new(false)};
}
pub fn install(hwnd: HWND) {
    if unsafe { SetWindowSubclass(hwnd, Some(resize), 3, 0) } != 0 {
        ACTIVE.set(true);
        update(hwnd);
    }
}
pub fn scale(hwnd: HWND, scale: f32) {
    let px = (RADIUS * scale).round().clamp(1., MAX_RADIUS as f32) as i32;
    if ACTIVE.get() && PIXELS.replace(px) != px {
        update(hwnd)
    }
}
pub fn radius() -> Option<f32> {
    SHAPE
        .get()
        .and_then(|(_, _, r)| (r > 0).then_some(r as f32))
}

// The DWM surface starts one radius inside each side to keep acrylic out
// of the rounded cutouts. Feather the margins underneath the UI, never over text.
pub fn underlay(ui: &eframe::egui::Ui, light: bool) {
    use eframe::egui::*;
    let Some(px) = radius() else { return };
    let inset = px / ui.ctx().pixels_per_point();
    let bounds = ui.ctx().screen_rect();
    let tint = if light {
        Color32::from_gray(214)
    } else {
        Color32::from_rgb(70, 70, 72)
    };
    let mut mesh = Mesh::default();
    for right in [false, true] {
        let start = mesh.vertices.len() as u32;
        for i in 0..=9u32 {
            let t = i.saturating_sub(1) as f32 / 8.;
            let dx = if i == 0 { 0. } else { inset + 48. * t };
            let x = if right {
                bounds.right() - dx
            } else {
                bounds.left() + dx
            };
            let color = tint.gamma_multiply(1. - t * t * (3. - 2. * t));
            mesh.colored_vertex(pos2(x, bounds.top()), color);
            mesh.colored_vertex(pos2(x, bounds.bottom()), color);
            if i > 0 {
                let a = start + 2 * i - 2;
                mesh.add_triangle(a, a + 1, a + 2);
                mesh.add_triangle(a + 1, a + 2, a + 3);
            }
        }
    }
    ui.painter().add(mesh);
}

unsafe extern "system" fn resize(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_WINDOWPOSCHANGED {
        update(hwnd)
    }
    if msg == WM_NCDESTROY {
        SHAPE.set(None);
        ACTIVE.set(false);
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}
fn update(hwnd: HWND) {
    let mut rect = RECT::default();
    unsafe {
        if IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w < 2 || h < 2 {
            return;
        }
        let r = if IsZoomed(hwnd) != 0 {
            0
        } else {
            PIXELS.get().min(w / 2).min(h / 2)
        };
        // SetWindowRgn sends WM_WINDOWPOSCHANGED synchronously. Publish first,
        // and never rebuild the region for a move without a size change.
        let key = Some((w, h, r));
        if SHAPE.replace(key) == key {
            return;
        }
        if !apply(hwnd, w, h, r) {
            SHAPE.set(None);
        }
    }
}
// RGNDATA is a header followed by ordered, disjoint, half-open rectangles.
// Only the two arcs need scan lines. The rest of the window is one rectangle.
#[repr(C)]
struct Bands {
    header: RGNDATAHEADER,
    rows: [RECT; 2 * MAX_RADIUS + 1],
}
fn bands(w: i32, h: i32, r: i32) -> Bands {
    let count = (2 * r + 1) as usize;
    let mut data = Bands {
        header: RGNDATAHEADER {
            dwSize: size_of::<RGNDATAHEADER>() as u32,
            iType: RDH_RECTANGLES,
            nCount: count as u32,
            nRgnSize: (count * size_of::<RECT>()) as u32,
            rcBound: RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            },
        },
        rows: [RECT::default(); 2 * MAX_RADIUS + 1],
    };
    let radius = r as f32 + 0.5;
    for y in 0..r {
        let dy = (r - y) as f32 - 0.5;
        let x = (r as f32 - (radius * radius - dy * dy).max(0.).sqrt() - 0.5)
            .ceil()
            .max(0.) as i32;
        let line = RECT {
            left: x,
            top: y,
            right: w - x,
            bottom: y + 1,
        };
        data.rows[y as usize] = line;
        data.rows[(2 * r - y) as usize] = RECT {
            top: h - y - 1,
            bottom: h - y,
            ..line
        };
    }
    data.rows[r as usize] = RECT {
        left: 0,
        top: r,
        right: w,
        bottom: h - r,
    };
    data
}
fn apply(hwnd: HWND, w: i32, h: i32, r: i32) -> bool {
    unsafe {
        if r == 0 {
            return SetWindowRgn(hwnd, null_mut(), 1) != 0;
        }
        let data = bands(w, h, r);
        let region = ExtCreateRegion(
            std::ptr::null(),
            data.header.dwSize + data.header.nRgnSize,
            (&raw const data).cast(),
        );
        if region.is_null() {
            return false;
        }
        // Ownership transfers to USER32 only on success.
        if SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
            return false;
        }
        true
    }
}
#[test]
fn matching_arcs() {
    for r in [16, 20, 24, 32, 48, 96] {
        let front = bands(901, 651, r);

        for y in 0..r as usize {
            let a = front.rows[y];

            assert_eq!(a.left, front.rows[2 * r as usize - y].left);
            assert_eq!(a.left, 901 - a.right);
            for x in 0..r {
                let d = ((r - x) as f32 - 0.5).hypot((r - y as i32) as f32 - 0.5) - r as f32;
                if d < 0.5 {
                    assert!(x >= a.left)
                }
                if x >= a.left {
                    assert!(d <= 0.5001)
                }
            }
        }
    }
}
