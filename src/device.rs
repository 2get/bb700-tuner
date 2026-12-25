//! HID デバイスの識別。

use crate::ffi::*;
use std::ffi::{c_char, CStr, CString};
use std::ptr::null;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceId {
    pub vendor: u16,
    pub product: u16,
}

impl DeviceId {
    /// Buffalo BSTBB700
    pub const BSTBB700: Self = Self { vendor: 0x0411, product: 0x0416 };

    /// "0411:0416" 形式(16 進)を読む。
    pub fn parse(s: &str) -> Option<Self> {
        let (v, p) = s.split_once(':')?;
        let hex = |s: &str| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok();
        Some(Self { vendor: hex(v)?, product: hex(p)? })
    }
}

impl std::fmt::Display for DeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:04x}:{:04x}", self.vendor, self.product)
    }
}

/// サービス自身または親をたどってプロパティを取得する。戻り値は要 release。
unsafe fn property(service: u32, key: &str) -> Option<CFTypeRef> {
    let ckey = CString::new(key).unwrap();
    let cfkey = CFStringCreateWithCString(null(), ckey.as_ptr(), UTF8);
    let v = IORegistryEntrySearchCFProperty(
        service,
        c"IOService".as_ptr(),
        cfkey,
        null(),
        SEARCH_PARENTS,
    );
    CFRelease(cfkey);
    (!v.is_null()).then_some(v)
}

unsafe fn u16_property(service: u32, key: &str) -> Option<u16> {
    let v = property(service, key)?;
    let mut n = 0i64;
    let ok = CFGetTypeID(v) == CFNumberGetTypeID()
        && CFNumberGetValue(v, NUMBER_SINT64, (&raw mut n).cast()) != 0;
    CFRelease(v);
    if ok { u16::try_from(n).ok() } else { None }
}

unsafe fn string_property(service: u32, key: &str) -> Option<String> {
    let v = property(service, key)?;
    let mut buf = [0 as c_char; 256];
    let ok = CFGetTypeID(v) == CFStringGetTypeID()
        && CFStringGetCString(v, buf.as_mut_ptr(), buf.len() as isize, UTF8) != 0;
    CFRelease(v);
    ok.then(|| CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
}

unsafe fn device_id(service: u32) -> Option<DeviceId> {
    Some(DeviceId {
        vendor: u16_property(service, "VendorID")?,
        product: u16_property(service, "ProductID")?,
    })
}

/// registry ID から VID:PID を調べる。
pub fn lookup(registry_id: u64) -> Option<DeviceId> {
    unsafe {
        let service = IOServiceGetMatchingService(0, IORegistryEntryIDMatching(registry_id));
        if service == 0 {
            return None;
        }
        let id = device_id(service);
        IOObjectRelease(service);
        id
    }
}

/// 接続中の HID デバイス一覧(重複なし、VID が 0 の内蔵センサー類は除く)。
pub fn list() -> Vec<(DeviceId, String)> {
    let mut out = Vec::new();
    unsafe {
        let mut it = 0;
        if IOServiceGetMatchingServices(0, IOServiceMatching(c"IOHIDDevice".as_ptr()), &mut it) != 0 {
            return out;
        }
        loop {
            let service = IOIteratorNext(it);
            if service == 0 {
                break;
            }
            if let Some(id) = device_id(service).filter(|d| d.vendor != 0) {
                out.push((id, string_property(service, "Product").unwrap_or_default()));
            }
            IOObjectRelease(service);
        }
        IOObjectRelease(it);
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ids() {
        assert_eq!(DeviceId::parse("0411:0416"), Some(DeviceId::BSTBB700));
        assert_eq!(DeviceId::parse("0x411:0x416"), Some(DeviceId::BSTBB700));
        assert_eq!(DeviceId::parse("0411"), None);
        assert_eq!(DeviceId::parse("xyz:1"), None);
    }

    #[test]
    fn unknown_registry_id_is_none() {
        assert_eq!(lookup(u64::MAX), None);
    }
}
