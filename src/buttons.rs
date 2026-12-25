//! 進む・戻るボタンの割り当て。
//!
//! BSTBB700 の「戻る/進む」は Ctrl+←/→ のキー入力として届く。macOS のデバイス別キー置き換え
//! (`hidutil` の UserKeyMapping と同じもの)をこのマウスだけに設定するので、
//! 許可は要らず、キー入力を受け取る必要もない。

use crate::device::DeviceId;
use crate::ffi::*;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{ns_string, NSArray, NSDictionary, NSNumber, NSObjectProtocol, NSString};
use std::ptr::null;

const KEYBOARD: u64 = 0x7_0000_0000;
const LEFT_CTRL: u64 = 0xe0;
const LEFT_OPT: u64 = 0xe2;
const LEFT_CMD: u64 = 0xe3;
const RIGHT: u64 = 0x4f;
const LEFT: u64 = 0x50;
const DOWN: u64 = 0x51;
const UP: u64 = 0x52;

/// 2 つのボタンは同じ左 Ctrl を送るので、修飾キーは必ず共通になる。
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    modifier: u64,
    back: u64,
    forward: u64,
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "browser", name: "戻る・進む (⌘[ / ⌘])", modifier: LEFT_CMD, back: 0x2f, forward: 0x30 },
    Preset { id: "none", name: "変更しない: 操作スペースの切り替え (⌃← / ⌃→)", modifier: LEFT_CTRL, back: LEFT, forward: RIGHT },
    Preset { id: "mission", name: "Mission Control・アプリのウインドウ (⌃↑ / ⌃↓)", modifier: LEFT_CTRL, back: UP, forward: DOWN },
    Preset { id: "clipboard", name: "コピー・ペースト (⌘C / ⌘V)", modifier: LEFT_CMD, back: 0x06, forward: 0x19 },
    Preset { id: "ends", name: "先頭・末尾へ移動 (⌘↑ / ⌘↓)", modifier: LEFT_CMD, back: UP, forward: DOWN },
    Preset { id: "word", name: "前後の単語へ移動 (⌥← / ⌥→)", modifier: LEFT_OPT, back: LEFT, forward: RIGHT },
];

pub const DEFAULT: &str = "browser";

pub fn preset(id: &str) -> &'static Preset {
    PRESETS.iter().find(|p| p.id == id).unwrap_or(&PRESETS[0])
}

impl Preset {
    /// (元のキー, 置き換え先)。同じキーになるものは含めない。
    fn pairs(&self) -> Vec<(u64, u64)> {
        [(LEFT_CTRL, self.modifier), (LEFT, self.back), (RIGHT, self.forward)]
            .into_iter()
            .filter(|(from, to)| from != to)
            .collect()
    }
}

fn mapping(pairs: &[(u64, u64)]) -> Retained<NSArray<NSDictionary<NSString, NSNumber>>> {
    let entries: Vec<_> = pairs
        .iter()
        .map(|(from, to)| {
            NSDictionary::from_retained_objects(
                &[
                    ns_string!("HIDKeyboardModifierMappingSrc"),
                    ns_string!("HIDKeyboardModifierMappingDst"),
                ],
                &[
                    NSNumber::numberWithLongLong((KEYBOARD | from) as i64),
                    NSNumber::numberWithLongLong((KEYBOARD | to) as i64),
                ],
            )
        })
        .collect();
    NSArray::from_retained_slice(&entries)
}

/// 対象デバイスの各サービスに `f` を適用する。
unsafe fn for_each_service(target: DeviceId, mut f: impl FnMut(CFTypeRef)) {
    let client = IOHIDEventSystemClientCreateSimpleClient(null());
    if client.is_null() {
        return;
    }
    let services = IOHIDEventSystemClientCopyServices(client);
    if !services.is_null() {
        for i in 0..CFArrayGetCount(services) {
            let service = CFArrayGetValueAtIndex(services, i);
            let id = |key: &NSString| {
                let v = IOHIDServiceClientCopyProperty(service, (key as *const NSString).cast());
                // SAFETY: Copy の戻り値なので所有権を引き取る。
                Retained::from_raw(v.cast_mut().cast::<AnyObject>())
                    .and_then(|v| v.downcast::<NSNumber>().ok())
                    .map(|n| n.longLongValue())
            };
            if id(ns_string!("VendorID")) == Some(target.vendor.into())
                && id(ns_string!("ProductID")) == Some(target.product.into())
            {
                f(service);
            }
        }
        CFRelease(services);
    }
    CFRelease(client);
}

/// 現在の設定と違うときだけ書き込む。抜き差しで設定は消えるため、接続のたびに呼ぶ。
/// 書き込みに失敗したら false。
pub fn apply(target: DeviceId, preset: Option<&Preset>) -> bool {
    let pairs = preset.map(Preset::pairs).unwrap_or_default();
    let want = mapping(&pairs);
    let key: CFTypeRef = (ns_string!("UserKeyMapping") as *const NSString).cast();
    let mut ok = true;
    unsafe {
        for_each_service(target, |service| {
            let now = Retained::from_raw(IOHIDServiceClientCopyProperty(service, key).cast_mut().cast::<AnyObject>())
                .and_then(|v| v.downcast::<NSArray>().ok());
            let same = match &now {
                Some(now) => now.isEqual(Some(&want)),
                None => pairs.is_empty(),
            };
            if !same {
                ok &= IOHIDServiceClientSetProperty(service, key, Retained::as_ptr(&want).cast()) != 0;
            }
        });
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_consistent() {
        assert_eq!(preset(DEFAULT).id, DEFAULT);
        assert_eq!(preset("存在しない").id, DEFAULT);
        assert!(preset("none").pairs().is_empty());
        assert_eq!(preset("browser").pairs(), [(0xe0, 0xe3), (0x50, 0x2f), (0x4f, 0x30)]);
        assert_eq!(preset("word").pairs(), [(0xe0, 0xe2)]);
        let mut ids: Vec<_> = PRESETS.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PRESETS.len());
    }

    /// 実機が必要: cargo test -- --ignored
    #[test]
    #[ignore]
    fn applies_to_real_device() {
        let count = || {
            let mut counts = Vec::new();
            let key: CFTypeRef = (ns_string!("UserKeyMapping") as *const NSString).cast();
            unsafe {
                for_each_service(DeviceId::BSTBB700, |s| {
                    let v = Retained::from_raw(IOHIDServiceClientCopyProperty(s, key).cast_mut().cast::<AnyObject>())
                        .and_then(|v| v.downcast::<NSArray>().ok());
                    counts.push(v.map_or(0, |v| v.count()));
                });
            }
            counts
        };
        assert!(apply(DeviceId::BSTBB700, Some(preset("browser"))));
        let set = count();
        assert!(apply(DeviceId::BSTBB700, None));
        assert!(!set.is_empty(), "BSTBB700 が接続されていません");
        assert!(set.iter().all(|n| *n == 3), "{set:?}");
        assert!(count().iter().all(|n| *n == 0));
    }
}
