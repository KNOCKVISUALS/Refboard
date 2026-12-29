use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Imp, NSObject, Sel};
use objc2::{class, ffi, msg_send, sel, ClassType};
use std::ffi::{c_char, c_void, CStr, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::win32::{RELEASE_KEYS, WINDOW_RADIUS};

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

pub fn clipboard_seq() -> u32 {
    autoreleasepool(|_| unsafe {
        let board: *mut AnyObject = msg_send![class!(NSPasteboard), generalPasteboard];
        if board.is_null() {
            return 0;
        }
        let n: isize = msg_send![board, changeCount];
        n as u32
    })
}

pub fn animations_enabled() -> bool {
    autoreleasepool(|_| unsafe {
        let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let reduce: bool = msg_send![ws, accessibilityDisplayShouldReduceMotion];
        !reduce
    })
}

unsafe fn window(view: isize) -> Option<*mut AnyObject> {
    if view == 0 {
        return None;
    }
    let w: *mut AnyObject = msg_send![view as *mut AnyObject, window];
    (!w.is_null()).then_some(w)
}

pub fn set_window_opacity(view: isize, opacity: f32) {
    unsafe {
        if let Some(w) = window(view) {
            let _: () = msg_send![w, setAlphaValue: opacity.clamp(0.15, 1.0) as f64];
        }
    }
}

pub fn set_window_icons(_view: isize) {}

pub fn set_rounded_corners(view: isize, round: bool) -> bool {
    unsafe {
        let Some(w) = window(view) else { return false };
        let view = view as *mut AnyObject;
        let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![w, setOpaque: false];
        let _: () = msg_send![w, setBackgroundColor: clear];
        let _: () = msg_send![view, setWantsLayer: true];
        let layer: *mut AnyObject = msg_send![view, layer];
        if layer.is_null() {
            return false;
        }
        let _: () = msg_send![layer, setCornerRadius: if round { WINDOW_RADIUS as f64 } else { 0.0 }];
        let _: () = msg_send![layer, setMasksToBounds: true];
        let _: () = msg_send![w, invalidateShadow];
    }
    true
}

pub fn sync_window_style(view: isize, _opacity: f32, click_through: bool) -> bool {
    unsafe {
        let Some(w) = window(view) else { return false };
        let ignores: bool = msg_send![w, ignoresMouseEvents];
        if ignores != click_through {
            let _: () = msg_send![w, setIgnoresMouseEvents: click_through];
        }
        ignores != click_through
    }
}

#[repr(C)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        count: usize,
        types: *const EventTypeSpec,
        data: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn RemoveEventHandler(handler: *mut c_void) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
}

struct Shared {
    fired: AtomicBool,
    on_fire: Box<dyn Fn() + Send>,
}

extern "C" fn hotkey_pressed(_call: *mut c_void, _event: *mut c_void, data: *mut c_void) -> i32 {
    let shared = unsafe { &*(data as *const Shared) };
    shared.fired.store(true, Ordering::SeqCst);
    (shared.on_fire)();
    0
}

pub struct ReleaseHotkey {
    pub label: &'static str,
    key: *mut c_void,
    handler: *mut c_void,
    shared: Box<Shared>,
}

impl ReleaseHotkey {
    pub fn register(on_fire: impl Fn() + Send + 'static) -> Option<Self> {
        const COMMAND_SHIFT: u32 = 0x100 | 0x200;
        const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
        const HOTKEY_PRESSED: u32 = 5;
        let shared = Box::new(Shared { fired: AtomicBool::new(false), on_fire: Box::new(on_fire) });
        unsafe {
            let target = GetApplicationEventTarget();
            let what = EventTypeSpec { class: KEYBOARD, kind: HOTKEY_PRESSED };
            let mut handler = std::ptr::null_mut();
            let data = &*shared as *const Shared as *mut c_void;
            if InstallEventHandler(target, hotkey_pressed, 1, &what, data, &mut handler) != 0 {
                return None;
            }
            let id = EventHotKeyId { signature: u32::from_be_bytes(*b"RfBd"), id: 1 };
            for (code, label) in RELEASE_KEYS {
                let mut key = std::ptr::null_mut();
                if RegisterEventHotKey(*code, COMMAND_SHIFT, id, target, 0, &mut key) == 0 {
                    return Some(Self { label, key, handler, shared });
                }
            }
            RemoveEventHandler(handler);
        }
        None
    }

    pub fn fired(&self) -> bool {
        self.shared.fired.load(Ordering::SeqCst)
    }
}

impl Drop for ReleaseHotkey {
    fn drop(&mut self) {
        unsafe {
            UnregisterEventHotKey(self.key);
            RemoveEventHandler(self.handler);
        }
    }
}

static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

pub fn take_opened() -> Vec<PathBuf> {
    std::mem::take(&mut *OPENED.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn on_opened(wake: impl Fn() + Send + Sync + 'static) {
    let _ = WAKE.set(Box::new(wake));
}

pub fn listen_for_files() {
    autoreleasepool(|_| unsafe {
        let Some(mut b) = ClassBuilder::new(c"RefboardLaunch", NSObject::class()) else { return };
        b.add_method(sel!(willFinishLaunching:), will_finish_launching as extern "C-unwind" fn(_, _, _));
        let observer: *mut AnyObject = msg_send![b.register(), new];
        let name: *mut AnyObject =
            msg_send![class!(NSString), stringWithUTF8String: c"NSApplicationWillFinishLaunchingNotification".as_ptr()];
        let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
        let none = std::ptr::null_mut::<AnyObject>();
        let _: () = msg_send![center, addObserver: observer, selector: sel!(willFinishLaunching:), name: name, object: none];
    });
}

extern "C-unwind" fn will_finish_launching(_this: *mut AnyObject, _cmd: Sel, _note: *mut AnyObject) {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![app, delegate];
        if delegate.is_null() {
            return;
        }
        let class: *const AnyClass = msg_send![delegate, class];
        let f: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject) = open_urls;
        let imp: Imp = std::mem::transmute(f);
        let added: Bool = ffi::class_addMethod(class as *mut AnyClass, sel!(application:openURLs:), imp, c"v@:@@".as_ptr());
        if added.as_bool() {
            let _: *mut AnyObject = msg_send![delegate, retain];
            let _: () = msg_send![app, setDelegate: std::ptr::null_mut::<AnyObject>()];
            let _: () = msg_send![app, setDelegate: delegate];
            let _: () = msg_send![delegate, release];
        }
    }
}

extern "C-unwind" fn open_urls(_this: *mut AnyObject, _cmd: Sel, _app: *mut AnyObject, urls: *mut AnyObject) {
    let mut files = Vec::new();
    unsafe {
        let n: usize = msg_send![urls, count];
        for i in 0..n {
            let url: *mut AnyObject = msg_send![urls, objectAtIndex: i];
            let is_file: bool = msg_send![url, isFileURL];
            if !is_file {
                continue;
            }
            let path: *const c_char = msg_send![url, fileSystemRepresentation];
            if !path.is_null() {
                files.push(PathBuf::from(OsStr::from_bytes(CStr::from_ptr(path).to_bytes())));
            }
        }
    }
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).extend(files);
    if let Some(wake) = WAKE.get() {
        wake();
    }
}
