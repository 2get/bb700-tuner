//! 特定のマウス(既定: BSTBB700)のスクロール方向とボタンだけを変更する。

mod buttons;
mod cli;
mod device;
mod ffi;
mod menu;
mod raw;
mod remap;
mod scroll;

fn main() {
    let result = if std::env::args().len() > 1 { cli::run() } else { menu::run() };
    if let Err(e) = result {
        eprintln!("エラー: {e}");
        std::process::exit(1);
    }
}
