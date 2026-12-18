//! Transparent OpenGL windows can bypass the swap interval on Windows 10.
use std::time::{Duration, Instant};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Default)]
pub struct Pacer {
    monitor: usize,
    interval: Duration,
    next: Option<Instant>,
    checked: Option<Instant>,
}
impl Pacer {
    pub fn reset(&mut self) {
        self.next = None;
    }
    pub fn wait(&mut self, hwnd: isize) {
        let monitor = unsafe { MonitorFromWindow(hwnd as _, MONITOR_DEFAULTTONEAREST) };
        if self.monitor != monitor as usize
            || self
                .checked
                .is_none_or(|t| t.elapsed() > Duration::from_secs(2))
        {
            self.monitor = monitor as usize;
            self.checked = Some(Instant::now());
            let interval = Duration::from_secs_f64(1. / frequency(monitor) as f64);
            if self.interval != interval {
                self.next = None;
                self.interval = interval;
            }
        }
        let now = Instant::now();
        let target = self.next.unwrap_or(now);
        // Keep deadlines anchored to avoid accumulating sleep jitter. Never
        // queue catch-up frames if layout or the graphics driver ran late.
        if target > now {
            std::thread::sleep(target - now);
        }
        let now = Instant::now();
        self.next = Some(
            if now.duration_since(target) > self.interval / 2 {
                now
            } else {
                target
            } + self.interval,
        );
    }
}
fn frequency(monitor: HMONITOR) -> u32 {
    unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let mut mode = DEVMODEW::default();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo) != 0
            && EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0
            && (24..=540).contains(&mode.dmDisplayFrequency)
        {
            mode.dmDisplayFrequency
        } else {
            60
        }
    }
}
