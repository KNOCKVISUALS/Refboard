//! Window integration: true OS-level opacity, click-through, and the global hotkey that brings the
//! window back from click-through. The macOS half is in `mac.rs`.

/// Global hotkeys tried in order; the first one no other program owns is used.
/// Only registered while click-through is active.
#[cfg(not(target_os = "macos"))]
pub const RELEASE_KEYS: &[(u32, &str)] = &[
    (0x77, "Ctrl+Shift+F8"),
    (0x78, "Ctrl+Shift+F9"),
    (0x7A, "Ctrl+Shift+F11"),
];
#[cfg(target_os = "macos")]
pub const RELEASE_KEYS: &[(u32, &str)] = &[
    (0x64, "Cmd+Shift+F8"),
    (0x65, "Cmd+Shift+F9"),
    (0x67, "Cmd+Shift+F11"),
];

/// Radius Windows 11 rounds top-level windows with, and the one we round them with on a Mac.
pub const WINDOW_RADIUS: u8 = if cfg!(target_os = "macos") { 10 } else { 8 };

/// Wording that differs between the two: key names, mostly.
pub const fn on_mac(windows: &'static str, mac: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { windows }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::RELEASE_KEYS;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc};

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TRANSPARENT: isize = 0x0000_0020;
    const WS_EX_LAYERED: isize = 0x0008_0000;
    const LWA_ALPHA: u32 = 0x0000_0002;
    const MOD_CONTROL_SHIFT_NOREPEAT: u32 = 0x0002 | 0x0004 | 0x4000;
    const WM_HOTKEY: u32 = 0x0312;
    const WM_QUIT: u32 = 0x0012;

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: [i32; 2],
        private: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, data: *mut i32, flags: u32) -> i32;
        fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
        fn SetLayeredWindowAttributes(hwnd: isize, cr_key: u32, b_alpha: u8, dw_flags: u32) -> i32;
        fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn PeekMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
        fn PostThreadMessageW(thread: u32, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn LoadImageW(module: isize, name: usize, kind: u32, w: i32, h: i32, flags: u32) -> isize;
        fn SendMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn GetClipboardSequenceNumber() -> u32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const u32, size: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    /// Goes up whenever any app changes the clipboard.
    pub fn clipboard_seq() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    /// "Animation effects" in Windows' accessibility settings.
    pub fn animations_enabled() -> bool {
        const GET_CLIENT_AREA_ANIMATION: u32 = 0x1042;
        let mut on = 1;
        unsafe { SystemParametersInfoW(GET_CLIENT_AREA_ANIMATION, 0, &mut on, 0) == 0 || on != 0 }
    }

    pub fn set_window_opacity(hwnd: isize, opacity: f32) {
        if hwnd == 0 {
            return;
        }
        let alpha = (opacity.clamp(0.15, 1.0) * 255.0).round() as u8;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if (ex & WS_EX_LAYERED) == 0 {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED);
            }
            SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
        }
    }

    /// Ask Windows 11 to round (or square) the window. False where unsupported (Windows 10).
    pub fn set_rounded_corners(hwnd: isize, round: bool) -> bool {
        const CORNER_PREFERENCE: u32 = 33;
        const BORDER_COLOR: u32 = 34;
        const COLOR_NONE: u32 = 0xFFFF_FFFE;
        if hwnd == 0 {
            return false;
        }
        let pref: u32 = if round { 2 } else { 1 };
        unsafe {
            // We paint our own themed outline, so the system one would only double it.
            DwmSetWindowAttribute(hwnd, BORDER_COLOR, &COLOR_NONE, 4);
            DwmSetWindowAttribute(hwnd, CORNER_PREFERENCE, &pref, 4) >= 0
        }
    }

    /// Title bar, Alt+Tab and taskbar icons, each at the size drawn for it, from the resources
    /// that build.rs puts in the executable.
    pub fn set_window_icons(hwnd: isize) {
        const ICON_GROUP: usize = 1;
        const IMAGE_ICON: u32 = 1;
        const WM_SETICON: u32 = 0x0080;
        const SM_CXICON: i32 = 11;
        const SM_CXSMICON: i32 = 49;
        if hwnd == 0 {
            return;
        }
        unsafe {
            for (slot, metric) in [(0, SM_CXSMICON), (1, SM_CXICON)] {
                let px = GetSystemMetrics(metric);
                let icon = LoadImageW(GetModuleHandleW(std::ptr::null()), ICON_GROUP, IMAGE_ICON, px, px, 0);
                if icon != 0 {
                    SendMessageW(hwnd, WM_SETICON, slot, icon);
                }
            }
        }
    }

    /// Returns true when the style word had to be corrected.
    pub fn sync_window_style(hwnd: isize, opacity: f32, click_through: bool) -> bool {
        if hwnd == 0 {
            return false;
        }
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let mut want = ex & !WS_EX_TRANSPARENT;
            if click_through {
                want |= WS_EX_TRANSPARENT | WS_EX_LAYERED;
            }
            if opacity < 0.999 {
                want |= WS_EX_LAYERED;
            }
            if want != ex {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want);
                if want & WS_EX_LAYERED != 0 {
                    set_window_opacity(hwnd, opacity);
                }
            }
            want != ex
        }
    }

    pub struct ReleaseHotkey {
        thread: u32,
        pub label: &'static str,
        fired: Arc<AtomicBool>,
    }

    impl ReleaseHotkey {
        pub fn register(on_fire: impl Fn() + Send + 'static) -> Option<Self> {
            let fired = Arc::new(AtomicBool::new(false));
            let flag = fired.clone();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || unsafe {
                let mut msg = std::mem::zeroed::<Msg>();
                // Force the thread's message queue into existence before anyone posts to it.
                PeekMessageW(&mut msg, 0, 0, 0, 0);
                let found = RELEASE_KEYS
                    .iter()
                    .find(|(vk, _)| RegisterHotKey(0, 1, MOD_CONTROL_SHIFT_NOREPEAT, *vk) != 0);
                let _ = tx.send(found.map(|(_, label)| (GetCurrentThreadId(), *label)));
                if found.is_none() {
                    return;
                }
                while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    if msg.message == WM_HOTKEY {
                        flag.store(true, Ordering::SeqCst);
                        on_fire();
                    }
                }
                UnregisterHotKey(0, 1);
            });
            let (thread, label) = rx.recv().ok().flatten()?;
            Some(Self { thread, label, fired })
        }

        pub fn fired(&self) -> bool {
            self.fired.load(Ordering::SeqCst)
        }
    }

    impl Drop for ReleaseHotkey {
        fn drop(&mut self) {
            unsafe {
                PostThreadMessageW(self.thread, WM_QUIT, 0, 0);
            }
        }
    }
}

#[cfg(target_os = "macos")]
use crate::mac as imp;

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod imp {
    pub fn clipboard_seq() -> u32 {
        0
    }
    pub fn animations_enabled() -> bool {
        true
    }
    pub fn set_window_opacity(_hwnd: isize, _opacity: f32) {}
    pub fn set_window_icons(_hwnd: isize) {}
    pub fn set_rounded_corners(_hwnd: isize, _round: bool) -> bool {
        false
    }
    pub fn sync_window_style(_hwnd: isize, _opacity: f32, _click_through: bool) -> bool {
        false
    }

    pub struct ReleaseHotkey {
        pub label: &'static str,
    }
    impl ReleaseHotkey {
        pub fn register(_on_fire: impl Fn() + Send + 'static) -> Option<Self> {
            None
        }
        pub fn fired(&self) -> bool {
            false
        }
    }
}

pub use imp::{animations_enabled, clipboard_seq, set_rounded_corners, set_window_icons, set_window_opacity, ReleaseHotkey};
/// Re-assert our extended styles. winit rewrites the whole style word whenever it changes a
/// window flag (pin, maximize), which would silently drop opacity and click-through.
pub use imp::sync_window_style;

/// The window's handle, or on a Mac the address of its view. 0 where there is none.
pub fn extract_hwnd(frame: &eframe::Frame) -> isize {
    #[cfg(target_os = "windows")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(wh) = frame.window_handle() {
            if let RawWindowHandle::Win32(h) = wh.as_raw() {
                return h.hwnd.get();
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(wh) = frame.window_handle() {
            if let RawWindowHandle::AppKit(h) = wh.as_raw() {
                return h.ns_view.as_ptr() as isize;
            }
        }
    }
    let _ = frame;
    0
}
