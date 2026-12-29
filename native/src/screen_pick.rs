// reads a colour from anywhere on the desktop. freezes the screen, shows a loupe, one click takes the pixel
pub enum Pick {
    Color([u8; 3], bool),
    Cancel,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub back: [u8; 3],
    pub line: [u8; 3],
    pub text: [u8; 3],
    pub faint: [u8; 3],
    pub value: fn([u8; 3]) -> f32,
}

#[cfg(target_os = "windows")]
pub use imp::ScreenPick;
#[cfg(not(target_os = "windows"))]
pub use stub::ScreenPick;

#[cfg(target_os = "windows")]
mod imp {
    use super::{Look, Pick};
    use crate::tray::{CreateWindowExW, DispatchMessageW, GetMessageW, Msg, RegisterClassW, SetTimer, WndClass};
    use std::ptr::null;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{mpsc, Arc};

    const WM_DESTROY: u32 = 0x0002;
    const WM_PAINT: u32 = 0x000F;
    const WM_CLOSE: u32 = 0x0010;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_MOUSEACTIVATE: u32 = 0x0021;
    const WM_DISPLAYCHANGE: u32 = 0x007E;
    const WM_TIMER: u32 = 0x0113;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_HOTKEY: u32 = 0x0312;
    const USERDATA: i32 = -21;
    const SRCCOPY: u32 = 0x00CC_0020;
    const CAPTUREBLT: u32 = 0x4000_0000;
    const N: i32 = 5;

    #[repr(C)]
    #[derive(Clone, Copy, Default, PartialEq)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default, PartialEq)]
    struct Area {
        l: i32,
        t: i32,
        r: i32,
        b: i32,
    }

    #[repr(C)]
    struct PaintInfo {
        dc: isize,
        erase: i32,
        area: Area,
        restore: i32,
        update: i32,
        reserved: [u8; 32],
    }

    #[repr(C)]
    struct TrackMouse {
        size: u32,
        flags: u32,
        hwnd: isize,
        time: u32,
    }

    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Area,
        work: Area,
        flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetThreadDpiAwarenessContext(context: isize) -> isize;
        fn GetSystemMetrics(index: i32) -> i32;
        fn GetDpiForWindow(hwnd: isize) -> u32;
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
        fn DestroyWindow(hwnd: isize) -> i32;
        fn DefWindowProcW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        fn ShowWindow(hwnd: isize, how: i32) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn GetWindowRect(hwnd: isize, area: *mut Area) -> i32;
        fn SetWindowRgn(hwnd: isize, region: isize, redraw: i32) -> i32;
        fn LoadCursorW(module: isize, name: usize) -> isize;
        fn PostMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn PostQuitMessage(code: i32);
        fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        fn TrackMouseEvent(track: *mut TrackMouse) -> i32;
        fn InvalidateRect(hwnd: isize, area: *const Area, erase: i32) -> i32;
        fn BeginPaint(hwnd: isize, info: *mut PaintInfo) -> isize;
        fn EndPaint(hwnd: isize, info: *const PaintInfo) -> i32;
        fn FillRect(dc: isize, area: *const Area, brush: isize) -> i32;
        fn FrameRect(dc: isize, area: *const Area, brush: isize) -> i32;
        fn MonitorFromPoint(at: Point, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn CreateCompatibleBitmap(dc: isize, w: i32, h: i32) -> isize;
        fn SelectObject(dc: isize, object: isize) -> isize;
        fn DeleteObject(object: isize) -> i32;
        fn DeleteDC(dc: isize) -> i32;
        fn BitBlt(dc: isize, x: i32, y: i32, w: i32, h: i32, from: isize, fx: i32, fy: i32, op: u32) -> i32;
        fn StretchBlt(dc: isize, x: i32, y: i32, w: i32, h: i32, from: isize, fx: i32, fy: i32, fw: i32, fh: i32, op: u32) -> i32;
        fn SetStretchBltMode(dc: isize, mode: i32) -> i32;
        fn GetPixel(dc: isize, x: i32, y: i32) -> u32;
        fn CreateSolidBrush(color: u32) -> isize;
        fn CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> isize;
        fn CombineRgn(to: isize, a: isize, b: isize, how: i32) -> i32;
        fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32, under: u32, strike: u32, set: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: *const u16) -> isize;
        fn SetTextColor(dc: isize, color: u32) -> u32;
        fn SetBkMode(dc: isize, mode: i32) -> i32;
        fn TextOutW(dc: isize, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn rgb(c: [u8; 3]) -> u32 {
        c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16
    }

    struct Screen {
        shot: isize,
        org: Point,
        size: Point,
        // our own window, the app reads its images itself there
        hole: isize,
        hole_at: Area,
        look: Look,
        at: Option<Point>,
        drawn: Area,
        tell: Box<dyn Fn(Pick)>,
    }

    impl Screen {
        fn color(&self, p: Point) -> [u8; 3] {
            let c = unsafe { GetPixel(self.shot, p.x, p.y) };
            [c as u8, (c >> 8) as u8, (c >> 16) as u8]
        }

        unsafe fn loupe(&self, hwnd: isize) -> Area {
            let Some(at) = self.at else { return Area::default() };
            let s = GetDpiForWindow(hwnd) as f32 / 96.0;
            let px = |v: f32| (v * s).round() as i32;
            let grid = px(10.0) * (2 * N + 1);
            let (w, h, off) = (grid + px(12.0), grid + px(54.0), px(20.0));
            let mut m = MonitorInfo { size: size_of::<MonitorInfo>() as u32, monitor: Area::default(), work: Area::default(), flags: 0 };
            GetMonitorInfoW(MonitorFromPoint(Point { x: at.x + self.org.x, y: at.y + self.org.y }, 2), &mut m);
            let l = if at.x + off + w > m.monitor.r - self.org.x { at.x - off - w } else { at.x + off };
            let t = if at.y + off + h > m.monitor.b - self.org.y { at.y - off - h } else { at.y + off };
            Area { l, t, r: l + w, b: t + h }
        }

        unsafe fn paint(&self, hwnd: isize, dc: isize, clip: Area) {
            let (w, h) = (clip.r - clip.l, clip.b - clip.t);
            if w <= 0 || h <= 0 {
                return;
            }
            let back = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(back, bmp);
            BitBlt(back, 0, 0, w, h, self.shot, clip.l, clip.t, SRCCOPY);
            if let Some(at) = self.at {
                self.paint_loupe(hwnd, back, at, Point { x: clip.l, y: clip.t });
            }
            BitBlt(dc, clip.l, clip.t, w, h, back, 0, 0, SRCCOPY);
            SelectObject(back, old);
            DeleteObject(bmp);
            DeleteDC(back);
        }

        unsafe fn paint_loupe(&self, hwnd: isize, dc: isize, at: Point, org: Point) {
            let s = GetDpiForWindow(hwnd) as f32 / 96.0;
            let px = |v: f32| (v * s).round() as i32;
            let a = self.loupe(hwnd);
            let a = Area { l: a.l - org.x, t: a.t - org.y, r: a.r - org.x, b: a.b - org.y };
            let fill = |r: Area, c: [u8; 3], solid: bool| {
                let b = CreateSolidBrush(rgb(c));
                if solid { FillRect(dc, &r, b) } else { FrameRect(dc, &r, b) };
                DeleteObject(b);
            };
            fill(a, self.look.back, true);
            fill(a, self.look.line, false);
            let (cell, side) = (px(10.0), 2 * N + 1);
            let (x, y) = (a.l + px(6.0), a.t + px(6.0));
            SetStretchBltMode(dc, 3);
            StretchBlt(dc, x, y, cell * side, cell * side, self.shot, at.x - N, at.y - N, side, side, SRCCOPY);
            let c = Area { l: x + N * cell, t: y + N * cell, r: x + (N + 1) * cell, b: y + (N + 1) * cell };
            let grow = |k: i32| Area { l: c.l - k, t: c.t - k, r: c.r + k, b: c.b + k };
            fill(grow(1), [0; 3], false);
            fill(grow(2), [255; 3], false);
            fill(grow(3), [255; 3], false);
            let col = self.color(at);
            let y = y + cell * side + px(7.0);
            fill(Area { l: x, t: y, r: x + px(28.0), b: y + px(34.0) }, col, true);
            SetBkMode(dc, 1);
            let line = |text: String, face: &str, size: f32, dy: f32, c: [u8; 3]| {
                let font = CreateFontW(-px(size), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr());
                let old = SelectObject(dc, font);
                SetTextColor(dc, rgb(c));
                let t = wide(&text);
                TextOutW(dc, x + px(34.0), y + px(dy), t.as_ptr(), t.len() as i32 - 1);
                SelectObject(dc, old);
                DeleteObject(font);
            };
            line(hex(col), "Consolas", 12.5, 0.0, self.look.text);
            line(format!("Value {}%", ((self.look.value)(col) * 100.0).round()), "Segoe UI", 11.0, 18.0, self.look.faint);
        }
    }

    fn hex(c: [u8; 3]) -> String {
        format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
    }

    unsafe extern "system" fn proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
        let s = GetWindowLongPtrW(hwnd, USERDATA) as *mut Screen;
        if s.is_null() {
            return DefWindowProcW(hwnd, msg, w_param, l_param);
        }
        let s = &mut *s;
        match msg {
            WM_ERASEBKGND => return 1,
            WM_MOUSEACTIVATE => return 3,
            WM_PAINT => {
                let mut info: PaintInfo = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut info);
                s.paint(hwnd, dc, info.area);
                EndPaint(hwnd, &info);
                return 0;
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                if msg == WM_MOUSEMOVE {
                    let mut t = TrackMouse { size: size_of::<TrackMouse>() as u32, flags: 2, hwnd, time: 0 };
                    TrackMouseEvent(&mut t);
                }
                s.at = (msg == WM_MOUSEMOVE).then_some(Point { x: l_param as i16 as i32, y: (l_param >> 16) as i16 as i32 });
                let now = s.loupe(hwnd);
                for r in [s.drawn, now] {
                    if r != Area::default() {
                        InvalidateRect(hwnd, &r, 0);
                    }
                }
                s.drawn = now;
                return 0;
            }
            WM_LBUTTONUP => {
                let c = s.color(Point { x: l_param as i16 as i32, y: (l_param >> 16) as i16 as i32 });
                let shift = w_param & 4 != 0;
                (s.tell)(Pick::Color(c, shift));
                DestroyWindow(hwnd);
                return 0;
            }
            WM_TIMER => {
                let mut now = Area::default();
                GetWindowRect(s.hole, &mut now);
                if now == s.hole_at && IsWindowVisible(s.hole) != 0 {
                    return 0;
                }
                (s.tell)(Pick::Cancel);
                DestroyWindow(hwnd);
                return 0;
            }
            WM_RBUTTONUP | WM_HOTKEY | WM_DISPLAYCHANGE => {
                (s.tell)(Pick::Cancel);
                DestroyWindow(hwnd);
                return 0;
            }
            WM_DESTROY => {
                UnregisterHotKey(hwnd, 1);
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, w_param, l_param)
    }

    pub struct ScreenPick {
        picks: mpsc::Receiver<Pick>,
        window: Arc<AtomicIsize>,
        stop: Arc<AtomicBool>,
    }

    impl ScreenPick {
        pub fn start(hole: isize, look: Look, wake: impl Fn() + Send + 'static) -> Self {
            let (tx, picks) = mpsc::channel();
            let (window, stop) = (Arc::new(AtomicIsize::new(0)), Arc::new(AtomicBool::new(false)));
            let (w, st) = (window.clone(), stop.clone());
            std::thread::spawn(move || unsafe {
                let tell = Box::new(move |p| {
                    let _ = tx.send(p);
                    wake();
                });
                run(hole, look, tell, &w, &st);
            });
            Self { picks, window, stop }
        }

        // none while the user is still looking, cancel also when the window could not be made
        pub fn take(&self) -> Option<Pick> {
            match self.picks.try_recv() {
                Ok(p) => Some(p),
                Err(mpsc::TryRecvError::Disconnected) => Some(Pick::Cancel),
                Err(mpsc::TryRecvError::Empty) => None,
            }
        }
    }

    impl Drop for ScreenPick {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let w = self.window.load(Ordering::SeqCst);
            if w != 0 {
                unsafe { PostMessageW(w, WM_CLOSE, 0, 0) };
            }
        }
    }

    unsafe fn run(hole: isize, look: Look, tell: Box<dyn Fn(Pick)>, window: &AtomicIsize, stop: &AtomicBool) {
        const TOPMOST_TOOL_NOACTIVATE: u32 = 0x8 | 0x80 | 0x0800_0000;
        const POPUP: u32 = 0x8000_0000;
        const CROSS: usize = 32515;
        const ESCAPE: u32 = 0x1B;
        SetThreadDpiAwarenessContext(-4);
        let [x, y, w, h] = [76, 77, 78, 79].map(|i| GetSystemMetrics(i));
        let screen = GetDC(0);
        let shot = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(shot, bmp);
        BitBlt(shot, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(0, screen);

        let name = wide("RefboardEyedropper");
        let module = GetModuleHandleW(null());
        let class = WndClass { style: 0, proc_: proc, class_extra: 0, window_extra: 0, instance: module, icon: 0, cursor: LoadCursorW(0, CROSS), background: 0, menu_name: null(), class_name: name.as_ptr() };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(TOPMOST_TOOL_NOACTIVATE, name.as_ptr(), name.as_ptr(), POPUP, x, y, w, h, 0, 0, module, 0);
        let mut hole_at = Area::default();
        let mut s = Screen { shot, org: Point { x, y }, size: Point { x: w, y: h }, hole, hole_at, look, at: None, drawn: Area::default(), tell };
        if hwnd != 0 {
            if hole != 0 {
                GetWindowRect(hole, &mut hole_at);
                s.hole_at = hole_at;
                let all = CreateRectRgn(0, 0, s.size.x, s.size.y);
                let cut = CreateRectRgn(hole_at.l - x, hole_at.t - y, hole_at.r - x, hole_at.b - y);
                CombineRgn(all, all, cut, 4);
                DeleteObject(cut);
                SetWindowRgn(hwnd, all, 0);
                SetTimer(hwnd, 1, 100, 0);
            }
            SetWindowLongPtrW(hwnd, USERDATA, &mut s as *mut Screen as isize);
            RegisterHotKey(hwnd, 1, 0, ESCAPE);
            window.store(hwnd, Ordering::SeqCst);
            if stop.load(Ordering::SeqCst) {
                DestroyWindow(hwnd);
            } else {
                ShowWindow(hwnd, 4);
            }
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
            window.store(0, Ordering::SeqCst);
        } else {
            (s.tell)(Pick::Cancel);
        }
        SelectObject(shot, old);
        DeleteObject(bmp);
        DeleteDC(shot);
    }
}

#[cfg(not(target_os = "windows"))]
mod stub {
    use super::{Look, Pick};

    pub struct ScreenPick;

    impl ScreenPick {
        pub fn start(_hole: isize, _look: Look, _wake: impl Fn() + Send + 'static) -> Self {
            Self
        }
        pub fn take(&self) -> Option<Pick> {
            None
        }
    }
}
