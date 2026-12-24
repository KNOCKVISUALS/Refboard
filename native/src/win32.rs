//! True OS-level window opacity on Windows via WS_EX_LAYERED + SetLayeredWindowAttributes.

#[cfg(target_os = "windows")]
pub fn set_window_opacity(hwnd_raw: isize, opacity: f32) {
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_LAYERED: isize = 0x0008_0000;
    const LWA_ALPHA: u32 = 0x0000_0002;

    #[link(name = "user32")]
    extern "system" {
        fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
        fn SetLayeredWindowAttributes(
            hwnd: isize,
            cr_key: u32,
            b_alpha: u8,
            dw_flags: u32,
        ) -> i32;
    }

    if hwnd_raw == 0 {
        return;
    }
    let alpha = (opacity.clamp(0.15, 1.0) * 255.0).round() as u8;
    unsafe {
        let ex = GetWindowLongPtrW(hwnd_raw, GWL_EXSTYLE);
        if (ex & WS_EX_LAYERED) == 0 {
            SetWindowLongPtrW(hwnd_raw, GWL_EXSTYLE, ex | WS_EX_LAYERED);
        }
        SetLayeredWindowAttributes(hwnd_raw, 0, alpha, LWA_ALPHA);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_window_opacity(_hwnd_raw: isize, _opacity: f32) {}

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
    let _ = frame;
    0
}
