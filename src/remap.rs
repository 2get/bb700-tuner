//! スクロールイベントの受け取りと反転。

use crate::device::{self, DeviceId};
use crate::ffi::*;
use crate::scroll;
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::fs::File;
use std::ptr::null;

/// 対象デバイスのスクロールを反転する本体。メインスレッド専用。
pub struct Remapper {
    pub target: DeviceId,
    pub vertical: bool,
    pub horizontal: bool,
    /// 変更せず、表示だけする
    pub monitor: bool,
    /// registry ID → デバイス。抜き差しで ID が変わっても新規に引き直される。
    cache: HashMap<u64, DeviceId>,
    tap: Option<CFTypeRef>,
}

impl Remapper {
    pub fn new(target: DeviceId) -> Self {
        Self { target, vertical: false, horizontal: false, monitor: false, cache: HashMap::new(), tap: None }
    }

    pub fn running(&self) -> bool {
        self.tap.is_some()
    }

    /// イベントの受け取りを始める。
    ///
    /// # Safety
    /// `this` は有効で、`stop` するかプロセスが終わるまで解放しないこと。
    pub unsafe fn start(this: *mut Self) -> Result<(), String> {
        if (*this).running() {
            return Ok(());
        }
        let options = if (*this).monitor { TAP_LISTEN_ONLY } else { TAP_ACTIVE };
        let port = CGEventTapCreate(SESSION_TAP, HEAD_INSERT, options, 1 << SCROLL_WHEEL, on_event, this.cast());
        if port.is_null() {
            return Err("スクロールを受け取れませんでした。許可を確認してください".into());
        }
        let source = CFMachPortCreateRunLoopSource(null(), port, 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
        CFRelease(source);
        (*this).tap = Some(port);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(port) = self.tap.take() {
            unsafe {
                CGEventTapEnable(port, false);
                // run loop source も一緒に無効になる
                CFMachPortInvalidate(port);
                CFRelease(port);
            }
        }
    }

    fn device(&mut self, sender: u64) -> Option<DeviceId> {
        if let Some(d) = self.cache.get(&sender) {
            return Some(*d);
        }
        let d = device::lookup(sender)?;
        self.cache.insert(sender, d);
        Some(d)
    }

    unsafe fn handle(&mut self, event: CGEventRef) {
        let hid = CGEventCopyIOHIDEvent(event);
        // HID イベントが無いもの(他アプリが合成したスクロール等)は対象外
        let dev = if hid.is_null() { None } else { self.device(IOHIDEventGetSenderID(hid)) };
        if self.monitor {
            let name = dev.map_or("不明".into(), |d| d.to_string());
            let (v, h) = scroll::deltas(event);
            println!("{name}  縦 {v:+.2}  横 {h:+.2}{}", if dev == Some(self.target) { "  ← 対象" } else { "" });
        } else if dev == Some(self.target) {
            scroll::flip(event, hid, self.vertical, self.horizontal);
        }
        if !hid.is_null() {
            CFRelease(hid);
        }
    }
}

extern "C" fn on_event(_: *mut c_void, kind: u32, event: CGEventRef, info: *mut c_void) -> CGEventRef {
    let app = unsafe { &mut *info.cast::<Remapper>() };
    match kind {
        SCROLL_WHEEL => unsafe { app.handle(event) },
        // macOS に止められたら再開する
        TAP_DISABLED_BY_TIMEOUT | TAP_DISABLED_BY_USER => {
            if let Some(port) = app.tap {
                unsafe { CGEventTapEnable(port, true) };
            }
        }
        _ => {}
    }
    event
}

/// macOS 27.3 以降にだけある CFStringRef 定数を読む。
unsafe fn optional_constant(name: &std::ffi::CStr) -> Option<CFTypeRef> {
    /// RTLD_DEFAULT
    const DEFAULT: *mut c_void = -2isize as *mut c_void;
    extern "C" {
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    let p = dlsym(DEFAULT, name.as_ptr()).cast::<CFTypeRef>();
    (!p.is_null()).then(|| *p)
}

/// Mac 全体を対象とする許可があるか。`prompt` なら許可を求める画面も出す。
///
/// 27.3 以降はアプリを個別に選ぶ許可があり、`AXIsProcessTrusted` はそれだけでも true を返す。
/// しかし個別の許可ではイベントタップを作れてもスクロールが届かないので、全体の許可を確認する。
pub fn trusted(prompt: bool) -> bool {
    unsafe {
        let mut keys = vec![kAXTrustedCheckOptionPrompt];
        let mut values = vec![if prompt { kCFBooleanTrue } else { kCFBooleanFalse }];
        if let (Some(k), Some(v)) = (
            optional_constant(c"kAXTrustedCheckOptionTargetBundleIdentifier"),
            optional_constant(c"kAXTrustedCheckTargetAllApplications"),
        ) {
            keys.push(k);
            values.push(v);
        }
        let opts = CFDictionaryCreate(
            null(),
            keys.as_ptr(),
            values.as_ptr(),
            keys.len() as isize,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        let ok = AXIsProcessTrustedWithOptions(opts) != 0;
        CFRelease(opts);
        ok
    }
}

/// 二重起動すると反転が打ち消し合うので、1 つだけに制限する。
pub fn single_instance() -> Result<File, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME が未設定です")?;
    let dir = format!("{home}/Library/Application Support/bb700-tuner");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{dir}: {e}"))?;
    let file = File::create(format!("{dir}/lock")).map_err(|e| format!("lock: {e}"))?;
    file.try_lock().map_err(|_| "すでに起動しています")?;
    Ok(file)
}
