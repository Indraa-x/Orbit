//! Frame deadlines use the window's current monitor and a one-shot timer.
//! The message queue remains live while waiting. No global timer changes.
use std::time::{Duration, Instant};
use windows::{
    core::PCWSTR,
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

#[link(name = "kernel32")]
extern "system" {
    fn CreateWaitableTimerExW(
        attr: *const std::ffi::c_void,
        name: *const u16,
        flags: u32,
        access: u32,
    ) -> HANDLE;
    fn SetWaitableTimer(
        timer: HANDLE,
        due: *const i64,
        period: i32,
        callback: *const std::ffi::c_void,
        ctx: *const std::ffi::c_void,
        resume: BOOL,
    ) -> BOOL;
}
pub struct Pacer {
    timer: HANDLE,
    next: Option<Instant>,
    period: Duration,
    monitor: HMONITOR,
}
impl Drop for Pacer {
    fn drop(&mut self) {
        if !self.timer.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.timer);
            }
        }
    }
}
impl Pacer {
    pub fn new() -> Self {
        // CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_MODIFY_STATE | SYNCHRONIZE.
        let timer =
            unsafe { CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 2, 0x100002) };
        Self {
            timer,
            next: None,
            period: Duration::from_secs_f64(1. / 60.),
            monitor: Default::default(),
        }
    }
    pub fn display(&mut self, hwnd: HWND, force: bool) {
        unsafe {
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if !force && self.monitor == mon {
                return;
            }
            self.monitor = mon;
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            let mut mode = DEVMODEW::default();
            mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            if GetMonitorInfoW(mon, &mut info.monitorInfo).as_bool()
                && EnumDisplaySettingsW(
                    PCWSTR(info.szDevice.as_ptr()),
                    ENUM_CURRENT_SETTINGS,
                    &mut mode,
                )
                .as_bool()
                && (24..=1000).contains(&mode.dmDisplayFrequency)
            {
                self.period = Duration::from_secs_f64(1. / mode.dmDisplayFrequency as f64);
            }
            self.idle();
        }
    }
    pub fn period_seconds(&self) -> f32 {
        self.period.as_secs_f32()
    }
    pub fn idle(&mut self) {
        self.next = None;
    }
    pub fn submitted(&mut self, start: Instant) {
        // Anchor to a common timeline. If a frame missed its slot, do not
        // build up a backlog of frames or wait an extra period.
        let due = self.next.unwrap_or(start);
        self.next = Some(
            if start.saturating_duration_since(due) > self.period / 2 {
                start
            } else {
                due
            } + self.period,
        );
    }
    pub fn early(&self) -> bool {
        self.next.is_some_and(|deadline| Instant::now() < deadline)
    }
    pub fn wait(&self) -> bool {
        let Some(next) = self.next else { return false };
        let Some(left) = next.checked_duration_since(Instant::now()) else {
            return false;
        };
        let ticks = -((left.as_nanos() / 100).max(1) as i64);
        let ms = left.as_millis() as u32 + 1;
        unsafe {
            if !self.timer.is_invalid()
                && SetWaitableTimer(
                    self.timer,
                    &ticks,
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                    BOOL(0),
                )
                .as_bool()
            {
                let _ = MsgWaitForMultipleObjects(Some(&[self.timer]), false, ms + 8, QS_ALLINPUT);
            } else {
                let _ = MsgWaitForMultipleObjects(None, false, ms, QS_ALLINPUT);
            }
        }
        true
    }
}

// Restrict the scheduling hint to this thread and to live animations.
// No process-wide priority, affinity, power plan or timer resolution changes.
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThread() -> HANDLE;
    fn GetThreadPriority(thread: HANDLE) -> i32;
    fn SetThreadPriority(thread: HANDLE, value: i32) -> BOOL;
}
pub struct UiPriority {
    base: i32,
    raised: bool,
}
impl UiPriority {
    pub fn new() -> Self {
        Self {
            base: unsafe { GetThreadPriority(GetCurrentThread()) },
            raised: false,
        }
    }
    pub fn frame(&mut self, on: bool) {
        if self.base != 0 || self.raised == on {
            return;
        }
        unsafe {
            if SetThreadPriority(GetCurrentThread(), if on { 1 } else { self.base }).as_bool() {
                self.raised = on;
            }
        }
    }
}
impl Drop for UiPriority {
    fn drop(&mut self) {
        self.frame(false)
    }
}
