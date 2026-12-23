//! Global keyboard hotkeys on Windows (G-Helper style).
//!
//! Runs a tiny message-only thread that registers:
//! - `Ctrl + Shift + F5`       : cycle performance mode forward
//! - `Ctrl + Shift + Alt + F5` : cycle performance mode backward
//! - `Ctrl + Shift + F12`      : toggle CPUnity window visibility
//!
//! No external crates needed: uses `RegisterHotKey` / `UnregisterHotKey` directly from `user32.dll`.

use eframe::egui;
use std::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    CycleForward,
    CycleBackward,
    ToggleWindow,
}

pub struct HotkeyListener {
    rx: mpsc::Receiver<HotkeyEvent>,
    #[cfg(windows)]
    thread_id: u32,
}

impl HotkeyListener {
    pub fn poll(&self) -> Vec<HotkeyEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

#[cfg(not(windows))]
impl HotkeyListener {
    pub fn start(_ctx: egui::Context) -> Option<Self> {
        None
    }
}

#[cfg(windows)]
mod win {
    use super::{egui, mpsc, HotkeyEvent, HotkeyListener};

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(hwnd: isize, id: i32, fs_modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn PostThreadMessageW(thread_id: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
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

    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_NOREPEAT: u32 = 0x4000;

    const VK_F5: u32 = 0x74;
    const VK_F12: u32 = 0x7B;

    const WM_HOTKEY: u32 = 0x0312;
    const WM_QUIT: u32 = 0x0012;

    const ID_CYCLE_FWD: i32 = 1;
    const ID_CYCLE_BACK: i32 = 2;
    const ID_TOGGLE_WIN: i32 = 3;

    impl HotkeyListener {
        pub fn start(ctx: egui::Context) -> Option<Self> {
            let (tx, rx) = mpsc::channel();
            let (id_tx, id_rx) = mpsc::channel::<u32>();

            std::thread::Builder::new()
                .name("hotkeys".into())
                .spawn(move || unsafe {
                    let tid = GetCurrentThreadId();
                    let _ = RegisterHotKey(
                        0,
                        ID_CYCLE_FWD,
                        MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                        VK_F5,
                    );
                    let _ = RegisterHotKey(
                        0,
                        ID_CYCLE_BACK,
                        MOD_CONTROL | MOD_SHIFT | MOD_ALT | MOD_NOREPEAT,
                        VK_F5,
                    );
                    let _ = RegisterHotKey(
                        0,
                        ID_TOGGLE_WIN,
                        MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                        VK_F12,
                    );
                    let _ = id_tx.send(tid);

                    let mut msg = Msg {
                        hwnd: 0,
                        message: 0,
                        wparam: 0,
                        lparam: 0,
                        time: 0,
                        pt: Point { x: 0, y: 0 },
                    };
                    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                        if msg.message == WM_HOTKEY {
                            let ev = match msg.wparam as i32 {
                                ID_CYCLE_FWD => Some(HotkeyEvent::CycleForward),
                                ID_CYCLE_BACK => Some(HotkeyEvent::CycleBackward),
                                ID_TOGGLE_WIN => Some(HotkeyEvent::ToggleWindow),
                                _ => None,
                            };
                            if let Some(e) = ev {
                                let _ = tx.send(e);
                                ctx.request_repaint();
                            }
                        }
                    }

                    UnregisterHotKey(0, ID_CYCLE_FWD);
                    UnregisterHotKey(0, ID_CYCLE_BACK);
                    UnregisterHotKey(0, ID_TOGGLE_WIN);
                })
                .ok()?;

            let thread_id = id_rx.recv_timeout(std::time::Duration::from_secs(2)).ok()?;
            Some(Self { rx, thread_id })
        }
    }

    impl Drop for HotkeyListener {
        fn drop(&mut self) {
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
        }
    }
}
