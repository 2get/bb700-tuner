//! 診断用: 対象デバイスだけの HID 信号をそのまま表示する。

use crate::device::DeviceId;
use crate::ffi::*;
use std::ffi::{c_void, CString};
use std::ptr::{null, null_mut};

fn page_name(page: u32) -> &'static str {
    match page {
        0x01 => "ポインタ/システム",
        0x07 => "キーボード",
        0x09 => "マウスボタン",
        0x0c => "メディア/ブラウザ操作",
        0xff00.. => "メーカー独自",
        _ => "その他",
    }
}

extern "C" fn on_value(_: *mut c_void, _: i32, _: *mut c_void, value: CFTypeRef) {
    unsafe {
        let element = IOHIDValueGetElement(value);
        let (page, usage) = (IOHIDElementGetUsagePage(element), IOHIDElementGetUsage(element));
        // カーソル移動と、配列要素の「該当なし」は表示しない
        if (page == 1 && (usage == 0x30 || usage == 0x31)) || usage == u32::MAX || usage == 0 {
            return;
        }
        // 長いデータは整数として読めない。レポート側の表示に任せる
        if IOHIDValueGetLength(value) > 8 {
            return;
        }
        let v = IOHIDValueGetIntegerValue(value);
        // 移動のたびに届く「ホイール量 0」は表示しない
        if v == 0 && ((page == 1 && usage == 0x38) || (page == 0x0c && usage == 0x238)) {
            return;
        }
        println!("  信号  page 0x{page:02x} usage 0x{usage:02x} 値 {v}  ({})", page_name(page));
    }
}

extern "C" fn on_report(
    _: *mut c_void, _: i32, _: *mut c_void, _: u32, id: u32, data: *const u8, len: isize,
) {
    // ID 2 は移動・ホイール・通常ボタン。大量に出るので信号側だけ表示する
    if id == 2 || data.is_null() {
        return;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len.max(0) as usize) };
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    println!("レポート ID {id}: {}", hex.join(" "));
}

pub fn run(target: DeviceId) -> Result<(), String> {
    unsafe {
        // 1 = kIOHIDRequestTypeListenEvent
        if IOHIDRequestAccess(1) == 0 {
            eprintln!("「プライバシーとセキュリティ > 入力監視」でこのターミナルを許可し、ターミナルを再起動してから再実行してください。");
        }
        let mut keys = [null(); 2];
        let mut values = [null(); 2];
        for (i, (k, v)) in [("VendorID", target.vendor), ("ProductID", target.product)].into_iter().enumerate() {
            let k = CString::new(k).unwrap();
            let v = i64::from(v);
            keys[i] = CFStringCreateWithCString(null(), k.as_ptr(), UTF8);
            values[i] = CFNumberCreate(null(), NUMBER_SINT64, (&raw const v).cast());
        }
        let matching = CFDictionaryCreate(
            null(), keys.as_ptr(), values.as_ptr(), 2,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        let manager = IOHIDManagerCreate(null(), 0);
        IOHIDManagerSetDeviceMatching(manager, matching);
        IOHIDManagerRegisterInputValueCallback(manager, on_value, null_mut());
        IOHIDManagerRegisterInputReportCallback(manager, on_report, null_mut());
        IOHIDManagerScheduleWithRunLoop(manager, CFRunLoopGetCurrent(), kCFRunLoopDefaultMode);
        let status = IOHIDManagerOpen(manager, 0);
        if status != 0 {
            return Err(format!("デバイスを開けませんでした (0x{:08x})。入力監視の許可を確認してください", status as u32));
        }
        eprintln!("{target} の生の信号を表示中。ボタンを 1 つずつ押してください(Ctrl+C で終了)");
        CFRunLoopRun();
    }
    Ok(())
}
