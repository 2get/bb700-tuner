//! macOS フレームワークの最小限の FFI 宣言。
#![allow(non_upper_case_globals)]

use std::ffi::{c_char, c_void};

pub type CFTypeRef = *const c_void;
pub type CGEventRef = *mut c_void;
pub type TapCallback =
    extern "C" fn(proxy: *mut c_void, kind: u32, event: CGEventRef, info: *mut c_void) -> CGEventRef;

pub const SCROLL_WHEEL: u32 = 22;
pub const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
pub const TAP_DISABLED_BY_USER: u32 = 0xFFFF_FFFF;

pub const SESSION_TAP: u32 = 1;
pub const HEAD_INSERT: u32 = 0;
pub const TAP_ACTIVE: u32 = 0;
pub const TAP_LISTEN_ONLY: u32 = 1;

pub const UTF8: u32 = 0x0800_0100;
pub const NUMBER_SINT64: isize = 4;
/// kIORegistryIterateRecursively | kIORegistryIterateParents
pub const SEARCH_PARENTS: u32 = 1 | 2;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub static kCFRunLoopCommonModes: CFTypeRef;
    pub static kCFRunLoopDefaultMode: CFTypeRef;
    pub fn CFNumberCreate(a: CFTypeRef, kind: isize, value: *const c_void) -> CFTypeRef;
    pub static kCFBooleanTrue: CFTypeRef;
    pub static kCFBooleanFalse: CFTypeRef;
    pub fn CFDictionarySetValue(d: CFTypeRef, k: CFTypeRef, v: CFTypeRef);
    pub fn CFArrayGetCount(a: CFTypeRef) -> isize;
    pub fn CFArrayGetValueAtIndex(a: CFTypeRef, i: isize) -> CFTypeRef;
    pub static kCFTypeDictionaryKeyCallBacks: c_void;
    pub static kCFTypeDictionaryValueCallBacks: c_void;
    pub fn CFRelease(cf: CFTypeRef);
    pub fn CFGetTypeID(cf: CFTypeRef) -> usize;
    pub fn CFNumberGetTypeID() -> usize;
    pub fn CFStringGetTypeID() -> usize;
    pub fn CFNumberGetValue(n: CFTypeRef, kind: isize, out: *mut c_void) -> u8;
    pub fn CFStringCreateWithCString(a: CFTypeRef, s: *const c_char, enc: u32) -> CFTypeRef;
    pub fn CFStringGetCString(s: CFTypeRef, buf: *mut c_char, len: isize, enc: u32) -> u8;
    pub fn CFDictionaryCreate(
        a: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        n: isize,
        kcb: *const c_void,
        vcb: *const c_void,
    ) -> CFTypeRef;
    pub fn CFMachPortCreateRunLoopSource(a: CFTypeRef, port: CFTypeRef, order: isize) -> CFTypeRef;
    pub fn CFMachPortInvalidate(port: CFTypeRef);
    pub fn CFRunLoopGetCurrent() -> CFTypeRef;
    pub fn CFRunLoopAddSource(rl: CFTypeRef, src: CFTypeRef, mode: CFTypeRef);
    pub fn CFRunLoopRun();
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    pub static kAXTrustedCheckOptionPrompt: CFTypeRef;
    pub fn AXIsProcessTrustedWithOptions(options: CFTypeRef) -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    pub fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        mask: u64,
        cb: TapCallback,
        info: *mut c_void,
    ) -> CFTypeRef;
    pub fn CGEventTapEnable(tap: CFTypeRef, enable: bool);
    pub fn CGEventGetIntegerValueField(e: CGEventRef, field: u32) -> i64;
    pub fn CGEventSetIntegerValueField(e: CGEventRef, field: u32, v: i64);
    pub fn CGEventGetDoubleValueField(e: CGEventRef, field: u32) -> f64;
    pub fn CGEventSetDoubleValueField(e: CGEventRef, field: u32, v: f64);
    #[cfg(test)]
    pub fn CGEventCreateScrollWheelEvent2(
        src: CFTypeRef,
        units: u32,
        count: u32,
        w1: i32,
        w2: i32,
        w3: i32,
    ) -> CGEventRef;
    /// 非公開 API: 元になった HID イベントを取り出す(+1 retain)。
    pub fn CGEventCopyIOHIDEvent(e: CGEventRef) -> *mut c_void;
}

pub type ValueCallback = extern "C" fn(*mut c_void, i32, *mut c_void, CFTypeRef);
pub type ReportCallback =
    extern "C" fn(*mut c_void, i32, *mut c_void, u32, u32, *const u8, isize);

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    pub fn IOHIDEventSystemClientCreateSimpleClient(a: CFTypeRef) -> CFTypeRef;
    pub fn IOHIDEventSystemClientCopyServices(client: CFTypeRef) -> CFTypeRef;
    pub fn IOHIDServiceClientCopyProperty(service: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
    pub fn IOHIDServiceClientSetProperty(service: CFTypeRef, key: CFTypeRef, v: CFTypeRef) -> u8;
    pub fn IONotificationPortCreate(port: u32) -> *mut c_void;
    pub fn IONotificationPortGetRunLoopSource(port: *mut c_void) -> CFTypeRef;
    /// matching は消費(release)される。
    pub fn IOServiceAddMatchingNotification(
        port: *mut c_void,
        kind: *const c_char,
        matching: CFTypeRef,
        cb: extern "C" fn(*mut c_void, u32),
        ctx: *mut c_void,
        it: *mut u32,
    ) -> i32;
    pub fn IOHIDRequestAccess(kind: u32) -> u8;
    pub fn IOHIDManagerCreate(a: CFTypeRef, options: u32) -> CFTypeRef;
    pub fn IOHIDManagerSetDeviceMatching(m: CFTypeRef, matching: CFTypeRef);
    pub fn IOHIDManagerRegisterInputValueCallback(m: CFTypeRef, cb: ValueCallback, ctx: *mut c_void);
    pub fn IOHIDManagerRegisterInputReportCallback(m: CFTypeRef, cb: ReportCallback, ctx: *mut c_void);
    pub fn IOHIDManagerScheduleWithRunLoop(m: CFTypeRef, rl: CFTypeRef, mode: CFTypeRef);
    pub fn IOHIDManagerOpen(m: CFTypeRef, options: u32) -> i32;
    pub fn IOHIDValueGetElement(v: CFTypeRef) -> CFTypeRef;
    pub fn IOHIDValueGetLength(v: CFTypeRef) -> isize;
    pub fn IOHIDValueGetIntegerValue(v: CFTypeRef) -> isize;
    pub fn IOHIDElementGetUsagePage(e: CFTypeRef) -> u32;
    pub fn IOHIDElementGetUsage(e: CFTypeRef) -> u32;
    /// 非公開 API: イベントを発生させた HID サービスの registry ID。
    pub fn IOHIDEventGetSenderID(e: *mut c_void) -> u64;
    /// 非公開 API
    pub fn IOHIDEventGetFloatValue(e: *mut c_void, field: u32) -> f64;
    /// 非公開 API
    pub fn IOHIDEventSetFloatValue(e: *mut c_void, field: u32, v: f64);
    pub fn IORegistryEntryIDMatching(id: u64) -> CFTypeRef;
    pub fn IOServiceMatching(name: *const c_char) -> CFTypeRef;
    /// matching は消費(release)される。
    pub fn IOServiceGetMatchingService(port: u32, matching: CFTypeRef) -> u32;
    pub fn IOServiceGetMatchingServices(port: u32, matching: CFTypeRef, it: *mut u32) -> i32;
    pub fn IOIteratorNext(it: u32) -> u32;
    pub fn IOObjectRelease(o: u32) -> i32;
    pub fn IORegistryEntrySearchCFProperty(
        entry: u32,
        plane: *const c_char,
        key: CFTypeRef,
        a: CFTypeRef,
        options: u32,
    ) -> CFTypeRef;
}
