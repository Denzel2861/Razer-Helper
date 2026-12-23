//! OS wake (resume from sleep/hibernate) and session unlock listener on Windows.
//!
//! Uses a lightweight hidden window thread (like `tray.rs`) to receive:
//! - `WM_POWERBROADCAST` (`PBT_APMRESUMEAUTOMATIC` / `PBT_APMRESUMESUSPEND`)
//! - `WM_WTSSESSION_CHANGE` (`WTS_SESSION_UNLOCK`)
//!
//! When either fires, the main loop re-applies the active performance profile and lighting
//! (with a short settle delay and debounce guard, matching G-Helper's wake/unlock behaviour).

use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Default)]
struct Signals {
    woke: AtomicBool,
    unlocked: AtomicBool,
}

pub struct SysEvents {
    signals: Arc<Signals>,
    #[cfg(windows)]
    hwnd: isize,
}

impl SysEvents {
    pub fn take_wake(&self) -> bool {
        self.signals.woke.swap(false, Ordering::SeqCst)
    }

    pub fn take_unlock(&self) -> bool {
        self.signals.unlocked.swap(false, Ordering::SeqCst)
    }
}

#[cfg(not(windows))]
impl SysEvents {
    pub fn start(_ctx: egui::Context) -> Option<Self> {
        None
    }
}

#[cfg(windows)]
mod win {
    use super::{egui, Arc, Ordering, Signals, SysEvents};
    use std::ffi::c_void;
    use std::sync::Mutex;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: isize,
            menu: isize,
            instance: isize,
            param: *const c_void,
        ) -> isize;
        fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn PostQuitMessage(code: i32);
    }

    #[link(name = "wtsapi32")]
    extern "system" {
        fn WTSRegisterSessionNotification(hwnd: isize, flags: u32) -> i32;
        fn WTSUnRegisterSessionNotification(hwnd: isize) -> i32;
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        wnd_proc: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        class_extra: i32,
        window_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
    }

    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_POWERBROADCAST: u32 = 0x0218;
    const WM_WTSSESSION_CHANGE: u32 = 0x02B1;

    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
    const WTS_SESSION_UNLOCK: usize = 0x8;
    const NOTIFY_FOR_THIS_SESSION: u32 = 0;

    struct Shared {
        signals: Arc<Signals>,
        ctx: egui::Context,
    }

    static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_POWERBROADCAST => {
                if wparam == PBT_APMRESUMEAUTOMATIC || wparam == PBT_APMRESUMESUSPEND {
                    if let Some(s) = SHARED.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                        s.signals.woke.store(true, Ordering::SeqCst);
                        s.ctx.request_repaint();
                    }
                }
                1
            }
            WM_WTSSESSION_CHANGE => {
                if wparam == WTS_SESSION_UNLOCK {
                    if let Some(s) = SHARED.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                        s.signals.unlocked.store(true, Ordering::SeqCst);
                        s.ctx.request_repaint();
                    }
                }
                0
            }
            WM_DESTROY => {
                WTSUnRegisterSessionNotification(hwnd);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    impl SysEvents {
        pub fn start(ctx: egui::Context) -> Option<Self> {
            let signals = Arc::new(Signals::default());
            let thread_signals = Arc::clone(&signals);
            let (tx, rx) = std::sync::mpsc::channel::<isize>();

            std::thread::Builder::new()
                .name("sys_events".into())
                .spawn(move || unsafe {
                    let instance = GetModuleHandleW(std::ptr::null());
                    let mine = Arc::clone(&thread_signals);
                    *SHARED.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some(Shared { signals: thread_signals, ctx });

                    let class_name = wide("CPUnityRHelperSysEvents");
                    let class = WndClassW {
                        style: 0,
                        wnd_proc,
                        class_extra: 0,
                        window_extra: 0,
                        instance,
                        icon: 0,
                        cursor: 0,
                        background: 0,
                        menu_name: std::ptr::null(),
                        class_name: class_name.as_ptr(),
                    };
                    RegisterClassW(&class);
                    // Top-level invisible window (NOT HWND_MESSAGE) so WM_POWERBROADCAST is delivered!
                    let hwnd = CreateWindowExW(
                        0,
                        class_name.as_ptr(),
                        class_name.as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        instance,
                        std::ptr::null(),
                    );
                    if hwnd == 0 {
                        let _ = tx.send(0);
                        return;
                    }
                    WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
                    let _ = tx.send(hwnd);

                    let mut msg = Msg {
                        hwnd: 0,
                        message: 0,
                        wparam: 0,
                        lparam: 0,
                        time: 0,
                        pt: Point { x: 0, y: 0 },
                    };
                    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }

                    let mut guard = SHARED.lock().unwrap_or_else(|e| e.into_inner());
                    if guard.as_ref().is_some_and(|s| Arc::ptr_eq(&s.signals, &mine)) {
                        *guard = None;
                    }
                })
                .ok()?;

            let hwnd = rx.recv_timeout(std::time::Duration::from_secs(2)).ok()?;
            (hwnd != 0).then_some(Self { signals, hwnd })
        }
    }

    impl Drop for SysEvents {
        fn drop(&mut self) {
            unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
        }
    }
}
