use raw_window_handle::{RawWindowHandle, Win32WindowHandle, WindowHandle};
use std::{num::NonZeroIsize, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::ClientToScreen,
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

// On Windows 10, an acrylic accent on the main HWND also paints the invisible
// resize borders. Keep the accent behind the client area, below the editor.
fn acrylic() -> HWND {
    // SAFETY: both windows are created and destroyed on the GUI thread. The
    // subclass owns the background HWND until the main window is destroyed.
    unsafe {
        let layer = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT,
            windows_sys::w!("STATIC"),
            null_mut(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        let Some(id) = NonZeroIsize::new(layer as isize) else {
            return null_mut();
        };
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(id));
        if window_vibrancy::apply_acrylic(WindowHandle::borrow_raw(raw), Some((251, 250, 247, 28)))
            .is_err()
        {
            DestroyWindow(layer);
            return null_mut();
        }
        layer
    }
}

// Each DWM acrylic HWND samples only its own rectangle. Use one continuous
// surface; independent strips would reveal the joins over high contrast text.
pub fn install(hwnd: HWND) {
    let layer = acrylic();
    unsafe {
        if !layer.is_null() && SetWindowSubclass(hwnd, Some(follow), 1, layer as usize) == 0 {
            DestroyWindow(layer);
        }
    }
}

unsafe extern "system" fn follow(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    let layer = data as HWND;
    unsafe {
        if msg == WM_NCDESTROY {
            DestroyWindow(layer);
        } else if msg == WM_WINDOWPOSCHANGED {
            let mut r = RECT::default();
            let mut origin = POINT::default();
            let inset = crate::corners::radius().unwrap_or_default() as i32;
            if IsIconic(hwnd) != 0
                || IsWindowVisible(hwnd) == 0
                || GetClientRect(hwnd, &mut r) == 0
                || r.right <= 2 * inset
                || ClientToScreen(hwnd, &mut origin) == 0
            {
                ShowWindow(layer, SW_HIDE);
            } else {
                SetWindowPos(
                    layer,
                    hwnd,
                    origin.x + inset,
                    origin.y,
                    r.right - 2 * inset,
                    r.bottom,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
                );
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}
