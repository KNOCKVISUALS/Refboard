use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HotKey {
    Show,
    Paste,
    ClickThrough,
    Eyedropper,
}

impl HotKey {
    pub const ALL: [Self; 4] = [Self::Show, Self::Paste, Self::ClickThrough, Self::Eyedropper];
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, PartialEq)]
pub enum TrayEvent {
    Key(HotKey),
    KeysTaken(Vec<HotKey>),
    Shown,
    Open(Vec<PathBuf>),
    Quit,
    SessionEnd,
}

#[cfg(target_os = "windows")]
pub use imp::{claim, release, Tray};
#[cfg(target_os = "windows")]
pub(crate) use imp::{CreateWindowExW, DispatchMessageW, GetMessageW, Msg, RegisterClassW, SetTimer, WndClass};
#[cfg(not(target_os = "windows"))]
pub use stub::{claim, release, Tray};

#[cfg(target_os = "windows")]
mod imp {
    use super::{HotKey, TrayEvent};
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
    use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    const WM_NULL: u32 = 0x0000;
    const WM_DESTROY: u32 = 0x0002;
    const WM_SIZE: u32 = 0x0005;
    const WM_CLOSE: u32 = 0x0010;
    const WM_QUERYENDSESSION: u32 = 0x0011;
    const WM_ENDSESSION: u32 = 0x0016;
    const WM_COPYDATA: u32 = 0x004A;
    const WM_TIMER: u32 = 0x0113;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_HOTKEY: u32 = 0x0312;
    const NIN_SELECT: u32 = 0x0400;
    const NIN_KEYSELECT: u32 = 0x0401;
    const NIN_BALLOONUSERCLICK: u32 = 0x0405;
    const MSG_ICON: u32 = 0x8001;
    const MSG_SYNC: u32 = 0x8002;
    const MSG_STOP: u32 = 0x8003;
    const MSG_KEYS: u32 = 0x8004;

    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const CMD_SHOW: usize = 1;
    const CMD_QUIT: usize = 2;
    const FILES: usize = 0x5246_4231;
    const CLASS: &str = "RefboardTray";

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    pub(crate) struct Msg {
        pub(crate) hwnd: isize,
        pub(crate) message: u32,
        pub(crate) w_param: usize,
        pub(crate) l_param: isize,
        pub(crate) time: u32,
        pub(crate) pt: [i32; 2],
        pub(crate) private: u32,
    }

    #[repr(C)]
    pub(crate) struct WndClass {
        pub(crate) style: u32,
        pub(crate) proc_: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        pub(crate) class_extra: i32,
        pub(crate) window_extra: i32,
        pub(crate) instance: isize,
        pub(crate) icon: isize,
        pub(crate) cursor: isize,
        pub(crate) background: isize,
        pub(crate) menu_name: *const u16,
        pub(crate) class_name: *const u16,
    }

    #[repr(C)]
    struct NotifyIcon {
        size: u32,
        hwnd: isize,
        id: u32,
        flags: u32,
        callback: u32,
        icon: isize,
        tip: [u16; 128],
        state: u32,
        state_mask: u32,
        info: [u16; 256],
        version: u32,
        info_title: [u16; 64],
        info_flags: u32,
        guid: [u32; 4],
        balloon_icon: isize,
    }

    #[repr(C)]
    struct CopyData {
        kind: usize,
        bytes: u32,
        data: *const u16,
    }

    #[link(name = "user32")]
    extern "system" {
        pub(crate) fn RegisterClassW(class: *const WndClass) -> u16;
        pub(crate) fn CreateWindowExW(
            ex: u32,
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
            param: isize,
        ) -> isize;
        fn DefWindowProcW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn DestroyWindow(hwnd: isize) -> i32;
        fn PostQuitMessage(code: i32);
        pub(crate) fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        pub(crate) fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn SendMessageTimeoutW(
            hwnd: isize,
            msg: u32,
            w_param: usize,
            l_param: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn AllowSetForegroundWindow(pid: u32) -> i32;
        fn RegisterWindowMessageW(name: *const u16) -> u32;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        pub(crate) fn SetTimer(hwnd: isize, id: usize, ms: u32, func: isize) -> usize;
        fn KillTimer(hwnd: isize, id: usize) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
        fn IsZoomed(hwnd: isize) -> i32;
        fn GetClientRect(hwnd: isize, rect: *mut [i32; 4]) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn GetCursorPos(at: *mut Point) -> i32;
        fn ScreenToClient(hwnd: isize, at: *mut Point) -> i32;
        fn WindowFromPoint(at: Point) -> isize;
        fn GetForegroundWindow() -> isize;
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        fn CreatePopupMenu() -> isize;
        fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
        fn SetMenuDefaultItem(menu: isize, item: u32, by_position: u32) -> i32;
        fn TrackPopupMenuEx(menu: isize, flags: u32, x: i32, y: i32, hwnd: isize, params: isize) -> i32;
        fn DestroyMenu(menu: isize) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn LoadImageW(module: isize, name: usize, kind: u32, w: i32, h: i32, flags: u32) -> isize;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIcon) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn CreateMutexW(security: isize, owner: i32, name: *const u16) -> isize;
        fn CloseHandle(handle: isize) -> i32;
        fn GetLastError() -> u32;
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain([0]).collect()
    }

    struct Shared {
        main: isize,
        wake: Box<dyn Fn() + Send + Sync>,
        inbox: Mutex<Vec<TrayEvent>>,
        window: AtomicIsize,
        wanted: AtomicBool,
        added: AtomicBool,
        leaving: AtomicBool,
        hidden: AtomicBool,
        gone: Mutex<bool>,
        gone_signal: Condvar,
        taskbar_created: AtomicU32,
        keys: Mutex<Vec<(HotKey, u32, u32)>>,
    }

    static SHARED: Mutex<Option<Arc<Shared>>> = Mutex::new(None);

    fn shared() -> Option<Arc<Shared>> {
        SHARED.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    impl Shared {
        fn tell(&self, e: TrayEvent) {
            self.inbox.lock().unwrap_or_else(|p| p.into_inner()).push(e);
            (self.wake)();
            self.poke();
        }

        // a hidden window never gets a paint, but a size message still wakes it up
        fn poke(&self) {
            unsafe {
                if IsWindowVisible(self.main) != 0 {
                    return;
                }
                let mut r = [0; 4];
                GetClientRect(self.main, &mut r);
                if r[2] <= 0 || r[3] <= 0 {
                    r = [0, 0, 320, 240];
                }
                let kind = if IsZoomed(self.main) != 0 { 2 } else { 0 };
                PostMessageW(self.main, WM_SIZE, kind, ((r[3] as isize & 0xFFFF) << 16) | (r[2] as isize & 0xFFFF));
            }
        }

        fn bring_back(&self) {
            self.hidden.store(false, Ordering::SeqCst);
            unsafe {
                ShowWindow(self.main, if IsIconic(self.main) != 0 { SW_RESTORE } else { SW_SHOW });
                SetForegroundWindow(self.main);
            }
        }

        // winit skips a move to the spot it saw last, so without this a click with a still hand is lost
        fn nudge_pointer(&self) {
            const WM_MOUSEMOVE: u32 = 0x0200;
            let mut at = Point { x: 0, y: 0 };
            unsafe {
                if GetCursorPos(&mut at) == 0 || WindowFromPoint(at) != self.main {
                    return;
                }
                ScreenToClient(self.main, &mut at);
                for x in [at.x + 1, at.x] {
                    PostMessageW(self.main, WM_MOUSEMOVE, 0, ((at.y as isize & 0xFFFF) << 16) | (x as isize & 0xFFFF));
                }
            }
        }

        fn show_main(&self) {
            self.bring_back();
            self.tell(TrayEvent::Shown);
        }

        fn register_keys(&self, hwnd: isize) {
            const NO_REPEAT: u32 = 0x4000;
            let keys = self.keys.lock().unwrap_or_else(|p| p.into_inner()).clone();
            let mut taken = Vec::new();
            unsafe {
                for id in 0..HotKey::ALL.len() {
                    UnregisterHotKey(hwnd, id as i32);
                }
                for (k, mods, vk) in keys {
                    if RegisterHotKey(hwnd, k as i32, mods | NO_REPEAT, vk) == 0 {
                        taken.push(k);
                    }
                }
            }
            self.tell(TrayEvent::KeysTaken(taken));
        }

        fn key_pressed(&self, k: HotKey) {
            const GWL_EXSTYLE: i32 = -20;
            const TOPMOST: isize = 0x8;
            let (up, seen) = unsafe {
                let up = IsWindowVisible(self.main) != 0 && IsIconic(self.main) == 0;
                (up, GetForegroundWindow() == self.main || GetWindowLongPtrW(self.main, GWL_EXSTYLE) & TOPMOST != 0)
            };
            match k {
                // pinned over photoshop it has no focus, but one press should still hide it
                HotKey::Show if !(up && seen) => self.show_main(),
                HotKey::ClickThrough if !up => {
                    self.show_main();
                    self.tell(TrayEvent::Key(k));
                }
                _ => self.tell(TrayEvent::Key(k)),
            }
        }

        fn icon_data(&self) -> NotifyIcon {
            let mut d: NotifyIcon = unsafe { std::mem::zeroed() };
            d.size = std::mem::size_of::<NotifyIcon>() as u32;
            d.hwnd = self.window.load(Ordering::SeqCst);
            d.id = 1;
            d
        }

        fn sync_icon(&self) {
            const ADD: u32 = 0;
            const DELETE: u32 = 2;
            const SET_VERSION: u32 = 4;
            const MESSAGE_ICON_TIP_SHOWTIP: u32 = 0x01 | 0x02 | 0x04 | 0x80;
            const SM_CXSMICON: i32 = 49;
            let want = self.wanted.load(Ordering::SeqCst);
            if want == self.added.load(Ordering::SeqCst) {
                return;
            }
            let mut d = self.icon_data();
            unsafe {
                if !want {
                    Shell_NotifyIconW(DELETE, &d);
                    self.added.store(false, Ordering::SeqCst);
                    return;
                }
                let px = GetSystemMetrics(SM_CXSMICON);
                d.flags = MESSAGE_ICON_TIP_SHOWTIP;
                d.callback = MSG_ICON;
                d.icon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1, 1, px, px, 0x8000);
                for (to, c) in d.tip.iter_mut().zip(wide("Refboard")) {
                    *to = c;
                }
                let ok = Shell_NotifyIconW(ADD, &d) != 0;
                if ok {
                    d.version = 4;
                    Shell_NotifyIconW(SET_VERSION, &d);
                }
                self.added.store(ok, Ordering::SeqCst);
            }
        }

        fn menu(&self, hwnd: isize, x: i32, y: i32) {
            const SEPARATOR: u32 = 0x800;
            const RETURN_CMD_NO_NOTIFY: u32 = 0x0100 | 0x0080;
            unsafe {
                let menu = CreatePopupMenu();
                AppendMenuW(menu, 0, CMD_SHOW, wide("Show Refboard").as_ptr());
                AppendMenuW(menu, SEPARATOR, 0, std::ptr::null());
                AppendMenuW(menu, 0, CMD_QUIT, wide("Quit Refboard").as_ptr());
                SetMenuDefaultItem(menu, CMD_SHOW as u32, 0);
                SetForegroundWindow(hwnd);
                let cmd = TrackPopupMenuEx(menu, RETURN_CMD_NO_NOTIFY, x, y, hwnd, 0) as usize;
                // without this the menu sticks around when you click away
                PostMessageW(hwnd, WM_NULL, 0, 0);
                DestroyMenu(menu);
                match cmd {
                    CMD_SHOW => self.show_main(),
                    CMD_QUIT => self.tell(TrayEvent::Quit),
                    _ => {}
                }
            }
        }

        fn wait_gone(&self, limit: Duration) {
            let end = Instant::now() + limit;
            let mut gone = self.gone.lock().unwrap_or_else(|p| p.into_inner());
            while !*gone {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                gone = match self.gone_signal.wait_timeout(gone, left) {
                    Ok((g, _)) => g,
                    Err(p) => p.into_inner().0,
                };
            }
        }

        fn set_gone(&self) {
            *self.gone.lock().unwrap_or_else(|p| p.into_inner()) = true;
            self.gone_signal.notify_all();
        }
    }

    unsafe extern "system" fn window_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
        let Some(s) = shared() else { return DefWindowProcW(hwnd, msg, w_param, l_param) };
        match msg {
            MSG_ICON => {
                let (x, y) = (w_param as u16 as i16 as i32, (w_param >> 16) as u16 as i16 as i32);
                match l_param as u32 & 0xFFFF {
                    NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => s.show_main(),
                    WM_CONTEXTMENU => s.menu(hwnd, x, y),
                    _ => {}
                }
                0
            }
            MSG_SYNC => {
                s.sync_icon();
                if s.hidden.load(Ordering::SeqCst) {
                    SetTimer(hwnd, 1, 80, 0);
                }
                0
            }
            // small heartbeat while hidden, or imports and saves would just sit there
            WM_TIMER => {
                KillTimer(hwnd, 1);
                if s.hidden.load(Ordering::SeqCst) {
                    s.poke();
                    SetTimer(hwnd, 1, 3000, 0);
                }
                0
            }
            MSG_KEYS => {
                s.register_keys(hwnd);
                0
            }
            WM_HOTKEY => {
                if let Some(k) = HotKey::ALL.get(w_param) {
                    s.key_pressed(*k);
                }
                0
            }
            MSG_STOP => {
                s.keys.lock().unwrap_or_else(|p| p.into_inner()).clear();
                for id in 0..HotKey::ALL.len() {
                    UnregisterHotKey(hwnd, id as i32);
                }
                s.wanted.store(false, Ordering::SeqCst);
                s.sync_icon();
                DestroyWindow(hwnd);
                0
            }
            WM_COPYDATA => {
                let d = &*(l_param as *const CopyData);
                if d.kind != FILES || s.leaving.load(Ordering::SeqCst) {
                    return 0;
                }
                let text = if d.data.is_null() || d.bytes < 2 {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(d.data, d.bytes as usize / 2)
                };
                let files: Vec<PathBuf> = text.split(|c| *c == 0).filter(|p| !p.is_empty()).map(|p| OsString::from_wide(p).into()).collect();
                if !files.is_empty() {
                    s.tell(TrayEvent::Open(files));
                }
                PostMessageW(hwnd, MSG_ICON, 0, NIN_SELECT as isize);
                1
            }
            WM_QUERYENDSESSION => 1,
            WM_ENDSESSION => {
                if w_param != 0 {
                    s.tell(TrayEvent::SessionEnd);
                    s.wait_gone(Duration::from_secs(4));
                }
                0
            }
            WM_CLOSE => {
                s.tell(TrayEvent::SessionEnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            // explorer restarted and forgot our icon
            m if m != 0 && m == s.taskbar_created.load(Ordering::SeqCst) => {
                s.added.store(false, Ordering::SeqCst);
                s.sync_icon();
                0
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }

    pub struct Tray {
        shared: Arc<Shared>,
    }

    impl Tray {
        pub fn start(main: isize, data_dir: &Path, icon: bool, wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
            if main == 0 {
                return None;
            }
            let s = Arc::new(Shared {
                main,
                wake: Box::new(wake),
                inbox: Mutex::new(Vec::new()),
                window: AtomicIsize::new(0),
                wanted: AtomicBool::new(icon),
                added: AtomicBool::new(false),
                leaving: AtomicBool::new(false),
                hidden: AtomicBool::new(false),
                gone: Mutex::new(false),
                gone_signal: Condvar::new(),
                taskbar_created: AtomicU32::new(0),
                keys: Mutex::new(Vec::new()),
            });
            *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.clone());
            let (tx, rx) = mpsc::channel();
            let (own, title) = (s.clone(), wide(&key(data_dir)));
            std::thread::spawn(move || unsafe {
                let (class, instance) = (wide(CLASS), GetModuleHandleW(std::ptr::null()));
                RegisterClassW(&WndClass {
                    style: 0,
                    proc_: window_proc,
                    class_extra: 0,
                    window_extra: 0,
                    instance,
                    icon: 0,
                    cursor: 0,
                    background: 0,
                    menu_name: std::ptr::null(),
                    class_name: class.as_ptr(),
                });
                own.taskbar_created.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::SeqCst);
                const POPUP: u32 = 0x8000_0000;
                let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), POPUP, 0, 0, 0, 0, 0, 0, instance, 0);
                own.window.store(hwnd, Ordering::SeqCst);
                if hwnd != 0 {
                    own.sync_icon();
                }
                let _ = tx.send(hwnd != 0);
                if hwnd != 0 {
                    let mut msg = std::mem::zeroed::<Msg>();
                    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                        DispatchMessageW(&msg);
                    }
                }
                own.set_gone();
            });
            rx.recv().unwrap_or(false).then_some(Self { shared: s })
        }

        pub fn set_icon(&self, on: bool) {
            self.shared.wanted.store(on, Ordering::SeqCst);
            unsafe {
                PostMessageW(self.shared.window.load(Ordering::SeqCst), MSG_SYNC, 0, 0);
            }
        }

        pub fn set_keys(&self, keys: Vec<(HotKey, u32, u32)>) {
            *self.shared.keys.lock().unwrap_or_else(|p| p.into_inner()) = keys;
            unsafe {
                PostMessageW(self.shared.window.load(Ordering::SeqCst), MSG_KEYS, 0, 0);
            }
        }

        pub fn has_icon(&self) -> bool {
            self.shared.added.load(Ordering::SeqCst)
        }

        pub fn take(&self) -> Vec<TrayEvent> {
            std::mem::take(&mut *self.shared.inbox.lock().unwrap_or_else(|p| p.into_inner()))
        }

        pub fn hide(&self) {
            self.shared.hidden.store(true, Ordering::SeqCst);
            unsafe {
                ShowWindow(self.shared.main, SW_HIDE);
                PostMessageW(self.shared.window.load(Ordering::SeqCst), MSG_SYNC, 0, 0);
            }
        }

        pub fn show(&self) {
            self.shared.bring_back();
        }

        pub fn waker(&self) -> Box<dyn Fn() + Send> {
            let s = self.shared.clone();
            Box::new(move || {
                (s.wake)();
                s.poke();
            })
        }

        pub fn nudge_pointer(&self) {
            self.shared.nudge_pointer();
        }

        pub fn poke(&self) {
            self.shared.poke();
        }

        pub fn say(&self, title: &str, text: &str) {
            const MODIFY: u32 = 1;
            const INFO: u32 = 0x10;
            let mut d = self.shared.icon_data();
            d.flags = INFO;
            let put = |to: &mut [u16], s: &str| {
                let room = to.len() - 1;
                for (to, c) in to[..room].iter_mut().zip(OsStr::new(s).encode_wide()) {
                    *to = c;
                }
            };
            put(&mut d.info_title, title);
            put(&mut d.info, text);
            unsafe {
                Shell_NotifyIconW(MODIFY, &d);
            }
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            self.shared.leaving.store(true, Ordering::SeqCst);
            self.shared.wanted.store(false, Ordering::SeqCst);
            self.shared.sync_icon();
            unsafe {
                PostMessageW(self.shared.window.load(Ordering::SeqCst), MSG_STOP, 0, 0);
            }
            self.shared.set_gone();
        }
    }

    fn key(dir: &Path) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for c in dir.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\').bytes() {
            h = (h ^ c as u64).wrapping_mul(0x0100_0000_01b3);
        }
        format!("Refboard-{h:016x}")
    }

    static CLAIM: OnceLock<Mutex<isize>> = OnceLock::new();

    pub fn claim(data_dir: &Path, files: &[PathBuf]) -> bool {
        const ALREADY_EXISTS: u32 = 183;
        let name = key(data_dir);
        let (mutex, class, title) = (wide(&format!("Local\\{name}")), wide(CLASS), wide(&name));
        let mut text: Vec<u16> = Vec::new();
        for f in files {
            text.extend(std::path::absolute(f).unwrap_or_else(|_| f.clone()).as_os_str().encode_wide());
            text.push(0);
        }
        let end = Instant::now() + Duration::from_secs(6);
        loop {
            unsafe {
                let h = CreateMutexW(0, 0, mutex.as_ptr());
                let taken = GetLastError() == ALREADY_EXISTS;
                if h == 0 || !taken {
                    let _ = CLAIM.set(Mutex::new(h));
                    return true;
                }
                CloseHandle(h);
                let other = FindWindowW(class.as_ptr(), title.as_ptr());
                if other != 0 {
                    let mut pid = 0;
                    GetWindowThreadProcessId(other, &mut pid);
                    AllowSetForegroundWindow(pid);
                    let d = CopyData { kind: FILES, bytes: (text.len() * 2) as u32, data: text.as_ptr() };
                    let mut taken_over = 0;
                    SendMessageTimeoutW(other, WM_COPYDATA, 0, &d as *const _ as isize, 2, 3000, &mut taken_over);
                    if taken_over == 1 {
                        return false;
                    }
                }
            }
            if Instant::now() >= end {
                return true;
            }
            // the other one is probably still closing
            std::thread::sleep(Duration::from_millis(60));
        }
    }

    pub fn release() {
        if let Some(m) = CLAIM.get() {
            let mut h = m.lock().unwrap_or_else(|e| e.into_inner());
            if *h != 0 {
                unsafe { CloseHandle(*h) };
                *h = 0;
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn one_copy_per_library_and_the_name_ignores_case_and_slashes() {
            assert_eq!(key(Path::new("C:\\Users\\A\\boards")), key(Path::new("c:/users/a/boards/")));
            assert_ne!(key(Path::new("C:\\a")), key(Path::new("C:\\b")));
        }

        #[test]
        fn the_icon_record_has_the_size_windows_expects() {
            assert_eq!(std::mem::size_of::<NotifyIcon>(), if cfg!(target_pointer_width = "64") { 976 } else { 956 });
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod stub {
    use super::{HotKey, TrayEvent};
    use std::path::{Path, PathBuf};

    pub struct Tray;

    impl Tray {
        pub fn start(_main: isize, _data_dir: &Path, _icon: bool, _wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
            None
        }
        pub fn set_icon(&self, _on: bool) {}
        pub fn set_keys(&self, _keys: Vec<(HotKey, u32, u32)>) {}
        pub fn has_icon(&self) -> bool {
            false
        }
        pub fn take(&self) -> Vec<TrayEvent> {
            Vec::new()
        }
        pub fn hide(&self) {}
        pub fn show(&self) {}
        pub fn waker(&self) -> Box<dyn Fn() + Send> {
            Box::new(|| {})
        }
        pub fn nudge_pointer(&self) {}

        pub fn poke(&self) {}
        pub fn say(&self, _title: &str, _text: &str) {}
    }

    pub fn claim(_data_dir: &Path, _files: &[PathBuf]) -> bool {
        true
    }

    pub fn release() {}
}
