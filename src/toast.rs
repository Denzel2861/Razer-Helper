//! Transient G-Helper-style on-screen toast notification.
//!
//! Renders an in-app floating pill at the top-center of the window when visible, and also shows
//! a brief, click-through topmost Windows OSD popup near the bottom-center of the screen when
//! triggered from a global hotkey (so you see the new mode even when CPUnity is in the tray).

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};
use std::time::{Duration, Instant};

const TOAST_HOLD: Duration = Duration::from_millis(1600);
const TOAST_FADE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
pub struct Toast {
    title: String,
    subtitle: String,
    shown_at: Instant,
}

impl Toast {
    pub fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        let title = title.into();
        let subtitle = subtitle.into();
        Self { title, subtitle, shown_at: Instant::now() }
    }

    pub fn is_expired(&self) -> bool {
        self.shown_at.elapsed() >= TOAST_HOLD + TOAST_FADE
    }

    pub fn alpha(&self) -> f32 {
        let elapsed = self.shown_at.elapsed();
        if elapsed <= TOAST_HOLD {
            1.0
        } else {
            let fade = (elapsed - TOAST_HOLD).as_secs_f32() / TOAST_FADE.as_secs_f32();
            (1.0 - fade).clamp(0.0, 1.0)
        }
    }

    /// Renders the toast as an egui floating pill at the bottom-center of the viewport.
    pub fn render(&self, ctx: &egui::Context) {
        let alpha = self.alpha();
        if alpha <= 0.01 {
            return;
        }
        let accent = crate::theme::accent();
        let bg = Color32::from_rgba_unmultiplied(18, 20, 24, (238.0 * alpha) as u8);
        let border = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            (230.0 * alpha) as u8,
        );
        let text_col = Color32::from_rgba_unmultiplied(245, 245, 248, (255.0 * alpha) as u8);
        let sub_col = Color32::from_rgba_unmultiplied(175, 180, 190, (230.0 * alpha) as u8);

        egui::Area::new(egui::Id::new("ghelper_mode_toast"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -56.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.5, border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(18, 10))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.title).strong().size(16.0).color(text_col),
                                )
                                .selectable(false),
                            );
                            if !self.subtitle.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&self.subtitle).small().color(sub_col),
                                    )
                                    .selectable(false),
                                );
                            }
                        });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

/// Shows a lightweight borderless topmost Windows OSD banner near the bottom-center of the
/// primary monitor (used when a global hotkey fires while the main window is hidden/minimized).
#[cfg(windows)]
pub fn show_system_osd(text: String, accent_rgb: [u8; 3]) {
    win_osd::show(text, accent_rgb);
}

#[cfg(not(windows))]
pub fn show_system_osd(_text: String, _accent_rgb: [u8; 3]) {}

#[cfg(windows)]
mod win_osd {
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
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn DestroyWindow(hwnd: isize) -> i32;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn UpdateWindow(hwnd: isize) -> i32;
        fn SetTimer(hwnd: isize, id: usize, elapse: u32, func: isize) -> usize;
        fn KillTimer(hwnd: isize, id: usize) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn BeginPaint(hwnd: isize, ps: *mut PaintStruct) -> isize;
        fn EndPaint(hwnd: isize, ps: *const PaintStruct) -> i32;
        fn FillRect(hdc: isize, rect: *const Rect, brush: isize) -> i32;
        fn FrameRect(hdc: isize, rect: *const Rect, brush: isize) -> i32;
        fn DrawTextW(hdc: isize, text: *const u16, count: i32, rect: *mut Rect, format: u32)
            -> i32;
        fn SetLayeredWindowAttributes(hwnd: isize, key: u32, alpha: u8, flags: u32) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: u32) -> isize;
        fn DeleteObject(obj: isize) -> i32;
        fn SetBkMode(hdc: isize, mode: i32) -> i32;
        fn SetTextColor(hdc: isize, color: u32) -> u32;
        fn CreateFontW(
            height: i32,
            width: i32,
            esc: i32,
            orient: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike: u32,
            charset: u32,
            out_prec: u32,
            clip_prec: u32,
            quality: u32,
            pitch: u32,
            face: *const u16,
        ) -> isize;
        fn SelectObject(hdc: isize, obj: isize) -> isize;
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct PaintStruct {
        hdc: isize,
        erase: i32,
        rc_paint: Rect,
        restore: i32,
        inc_update: i32,
        reserved: [u8; 32],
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

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const SW_SHOWNOACTIVATE: i32 = 4;
    const LWA_ALPHA: u32 = 2;
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    const WM_PAINT: u32 = 0x000F;
    const WM_TIMER: u32 = 0x0113;
    const WM_DESTROY: u32 = 0x0002;
    const TRANSPARENT: i32 = 1;
    const DT_CENTER: u32 = 0x0001;
    const DT_VCENTER: u32 = 0x0004;
    const DT_SINGLELINE: u32 = 0x0020;

    static OSD_DATA: Mutex<(String, [u8; 3])> = Mutex::new((String::new(), [0, 120, 60]));

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_PAINT => {
                let mut ps = PaintStruct {
                    hdc: 0,
                    erase: 0,
                    rc_paint: Rect { left: 0, top: 0, right: 0, bottom: 0 },
                    restore: 0,
                    inc_update: 0,
                    reserved: [0; 32],
                };
                let hdc = BeginPaint(hwnd, &mut ps);
                let (text, accent) =
                    OSD_DATA.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let mut rect = Rect { left: 0, top: 0, right: 320, bottom: 56 };
                let bg_brush = CreateSolidBrush(rgb(20, 22, 26));
                FillRect(hdc, &rect, bg_brush);
                DeleteObject(bg_brush);

                let border_brush = CreateSolidBrush(rgb(accent[0], accent[1], accent[2]));
                FrameRect(hdc, &rect, border_brush);
                DeleteObject(border_brush);

                let face = wide("Segoe UI");
                let font = CreateFontW(22, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
                let old = SelectObject(hdc, font);
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, rgb(245, 246, 250));
                let wtext = wide(&text);
                DrawTextW(
                    hdc,
                    wtext.as_ptr(),
                    (wtext.len().saturating_sub(1)) as i32,
                    &mut rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                SelectObject(hdc, old);
                DeleteObject(font);
                EndPaint(hwnd, &ps);
                0
            }
            WM_TIMER => {
                KillTimer(hwnd, 1);
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn show(text: String, accent: [u8; 3]) {
        *OSD_DATA.lock().unwrap_or_else(|e| e.into_inner()) = (text, accent);
        let _ = std::thread::Builder::new().name("osd_toast".into()).spawn(move || unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class_name = wide("CPUnityRHelperOSD");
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

            let w = 320;
            let h = 56;
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            let x = (sw - w) / 2;
            let y = sh - h - 96;

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP,
                x,
                y,
                w,
                h,
                0,
                0,
                instance,
                std::ptr::null(),
            );
            if hwnd == 0 {
                return;
            }
            SetLayeredWindowAttributes(hwnd, 0, 236, LWA_ALPHA);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            UpdateWindow(hwnd);
            SetTimer(hwnd, 1, 1800, 0);

            let mut msg = Msg {
                hwnd: 0,
                message: 0,
                wparam: 0,
                lparam: 0,
                time: 0,
                pt: Point { x: 0, y: 0 },
            };
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        });
    }
}
