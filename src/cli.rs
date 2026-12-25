//! ターミナルから使う診断用コマンド。

use crate::device::{self, DeviceId};
use crate::ffi::CFRunLoopRun;
use crate::raw;
use crate::remap::{trusted, Remapper};

const HELP: &str = "\
bb700-tuner - BSTBB700 のスクロール方向と進む・戻るボタンを変更する

オプションなしで起動すると、メニューバーアプリになります。設定はメニューから変更します。

診断用のオプション(何も変更しません):
  --list             接続中の HID デバイスを一覧表示する
  --monitor          スクロールの発生元と量を表示する(全体の許可が必要)
  --raw              対象デバイスの生の HID 信号を表示する(入力監視の許可が必要)
  --device VID:PID   --monitor と --raw の対象(16 進、既定 0411:0416 = BSTBB700)
  --help             このヘルプ";

pub fn run() -> Result<(), String> {
    let mut target = DeviceId::BSTBB700;
    let mut mode = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--device" => {
                target = args
                    .next()
                    .and_then(|s| DeviceId::parse(&s))
                    .ok_or("--device には 0411:0416 のように VID:PID を指定してください")?;
            }
            "--list" | "--monitor" | "--raw" => mode = Some(a),
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(format!("不明なオプション: {a}\n\n{HELP}")),
        }
    }
    match mode.as_deref() {
        Some("--list") => {
            for (id, name) in device::list() {
                println!("{id}  {name}{}", if id == target { "  ← 対象" } else { "" });
            }
            Ok(())
        }
        Some("--raw") => raw::run(target),
        Some(_) => monitor(target),
        None => Err(format!("--monitor か --raw を指定してください\n\n{HELP}")),
    }
}

fn monitor(target: DeviceId) -> Result<(), String> {
    if !trusted(true) {
        return Err("このターミナルに、Mac 全体を対象とする「システムとアプリの保護の上書き」(27.3 より前は「アクセシビリティ」)の許可が必要です".into());
    }
    let mut r = Remapper::new(target);
    r.monitor = true;
    unsafe {
        // プロセス終了まで生存させる
        Remapper::start(Box::into_raw(Box::new(r)))?;
        eprintln!("スクロールを表示中。対象: {target}(Ctrl+C で終了)");
        CFRunLoopRun();
    }
    Ok(())
}
