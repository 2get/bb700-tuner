//! スクロールイベントの反転。

use crate::ffi::*;

/// (行単位, 固定小数点, ピクセル単位, HID イベント側) のフィールド番号
struct Axis {
    line: u32,
    fixed: u32,
    point: u32,
    hid: u32,
}

const VERTICAL: Axis = Axis { line: 11, fixed: 93, point: 96, hid: (6 << 16) | 1 };
const HORIZONTAL: Axis = Axis { line: 12, fixed: 94, point: 97, hid: 6 << 16 };

unsafe fn flip_axis(event: CGEventRef, hid: *mut std::ffi::c_void, axis: &Axis) {
    let line = CGEventGetIntegerValueField(event, axis.line);
    let fixed = CGEventGetDoubleValueField(event, axis.fixed);
    let point = CGEventGetIntegerValueField(event, axis.point);
    // line を書くと fixed / point が自動で再計算されるため、
    // 先に全部読んでから line を最初に書き、残りを上書きする。
    CGEventSetIntegerValueField(event, axis.line, -line);
    CGEventSetDoubleValueField(event, axis.fixed, -fixed);
    CGEventSetIntegerValueField(event, axis.point, -point);
    if !hid.is_null() {
        IOHIDEventSetFloatValue(hid, axis.hid, -IOHIDEventGetFloatValue(hid, axis.hid));
    }
}

/// # Safety
/// `event` は有効なスクロールイベント、`hid` は null か対応する HID イベントであること。
pub unsafe fn flip(event: CGEventRef, hid: *mut std::ffi::c_void, vertical: bool, horizontal: bool) {
    if vertical {
        flip_axis(event, hid, &VERTICAL);
    }
    if horizontal {
        flip_axis(event, hid, &HORIZONTAL);
    }
}

/// (縦, 横) の行単位の移動量
pub unsafe fn deltas(event: CGEventRef) -> (f64, f64) {
    (
        CGEventGetDoubleValueField(event, VERTICAL.fixed),
        CGEventGetDoubleValueField(event, HORIZONTAL.fixed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};

    unsafe fn values(e: CGEventRef, a: &Axis) -> (i64, f64, i64) {
        (
            CGEventGetIntegerValueField(e, a.line),
            CGEventGetDoubleValueField(e, a.fixed),
            CGEventGetIntegerValueField(e, a.point),
        )
    }

    fn check(vertical: bool, horizontal: bool) {
        unsafe {
            let e = CGEventCreateScrollWheelEvent2(null(), 1, 2, 3, -5, 0);
            assert!(!e.is_null());
            // 加速後の実イベントのように、比例しない値を入れておく
            CGEventSetDoubleValueField(e, VERTICAL.fixed, 2.5);
            CGEventSetIntegerValueField(e, VERTICAL.point, 27);
            let (v, h) = (values(e, &VERTICAL), values(e, &HORIZONTAL));
            assert_eq!(v, (3, 2.5, 27));
            assert_eq!(h.0, -5);
            flip(e, null_mut(), vertical, horizontal);
            let neg = |x: (i64, f64, i64), on| if on { (-x.0, -x.1, -x.2) } else { x };
            assert_eq!(values(e, &VERTICAL), neg(v, vertical));
            assert_eq!(values(e, &HORIZONTAL), neg(h, horizontal));
            CFRelease(e);
        }
    }

    #[test]
    fn flips_vertical_only() {
        check(true, false);
    }

    #[test]
    fn flips_both() {
        check(true, true);
    }

    #[test]
    fn flips_horizontal_only() {
        check(false, true);
    }
}
