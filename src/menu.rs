//! メニューバーアプリ。

use crate::buttons::{self, PRESETS};
use crate::device::{self, DeviceId};
use crate::remap::{single_instance, trusted, Remapper};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::cell::Cell;
use std::ffi::c_void;

const ENABLED: &str = "enabled";
const VERTICAL: &str = "flipVertical";
const HORIZONTAL: &str = "flipHorizontal";
const BUTTONS: &str = "buttonPreset";

/// 許可の変更を確認する間隔(秒)
const CHECK_INTERVAL: f64 = 5.0;
/// 通知の取りこぼしに備えて、すべてを設定し直す間隔(CHECK_INTERVAL の何回ごとか)
const FULL_SYNC_EVERY: u32 = 12;

const PERMISSION: &str = "\
スクロールの向きを変えるには、macOS の「システムとアプリの保護の上書き」で、\
Mac 全体の制御を BB700 Tuner に許可する必要があります。アプリを個別に選ぶ許可では動きません。\
一覧の BB700 Tuner を開き、「このMac全体とすべてのアプリを制御」をオンにしてください。\n\n\
これは、画面や入力の監視、他のアプリの操作もできる強い権限です。\
BB700 Tuner が受け取るのはスクロールだけで、記録や送信はしません。\n\n\
進む・戻るボタンの変更だけなら、この許可は不要です。\n\n\
設定場所: システム設定 > プライバシーとセキュリティ > システムとアプリの保護の上書き\
(macOS 27.3 より前は「アクセシビリティ」など)";

fn flag(key: &str, default: bool) -> bool {
    let (d, key) = (NSUserDefaults::standardUserDefaults(), NSString::from_str(key));
    if d.objectForKey(&key).is_some() { d.boolForKey(&key) } else { default }
}

fn set_flag(key: &str, value: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(value, &NSString::from_str(key));
}

fn text(key: &str, default: &str) -> String {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&NSString::from_str(key))
        .map_or(default.into(), |s| s.to_string())
}

fn set_text(key: &str, value: &NSString) {
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(value), &NSString::from_str(key));
    }
}

fn enabled() -> bool {
    flag(ENABLED, true)
}

struct Ivars {
    /// イベントタップにも渡すため、プロセス終了まで解放しない。
    remapper: *mut Remapper,
    status: Retained<NSStatusItem>,
    /// スクロールの反転が必要か(設定がオンか)
    want_scroll: Cell<bool>,
    ticks: Cell<u32>,
}

define_class!(
    // SAFETY: NSObject のサブクラス化に特別な条件はなく、Drop も実装していない。
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Controller;

    unsafe impl NSObjectProtocol for Controller {}

    unsafe impl NSMenuDelegate for Controller {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            self.sync();
            self.build(menu);
        }
    }

    impl Controller {
        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            let v = self.ivars();
            v.ticks.set(v.ticks.get().wrapping_add(1));
            // SAFETY: sync と同じ。
            let running = unsafe { (*v.remapper).running() };
            if v.ticks.get() % FULL_SYNC_EVERY == 0 || (v.want_scroll.get() && trusted(false) != running) {
                self.sync();
            }
        }

        #[unsafe(method(resync:))]
        fn resync(&self, _: &AnyObject) {
            self.sync();
        }

        #[unsafe(method(toggleEnabled:))]
        fn toggle_enabled(&self, _: &NSMenuItem) {
            set_flag(ENABLED, !enabled());
            self.sync();
        }

        #[unsafe(method(toggleVertical:))]
        fn toggle_vertical(&self, _: &NSMenuItem) {
            self.toggle_scroll(VERTICAL);
        }

        #[unsafe(method(toggleHorizontal:))]
        fn toggle_horizontal(&self, _: &NSMenuItem) {
            self.toggle_scroll(HORIZONTAL);
        }

        #[unsafe(method(setButtons:))]
        fn set_buttons(&self, item: &NSMenuItem) {
            if let Some(id) = item.representedObject().and_then(|o| o.downcast::<NSString>().ok()) {
                set_text(BUTTONS, &id);
                self.sync();
            }
        }

        #[unsafe(method(willTerminate:))]
        fn will_terminate(&self, _: &NSNotification) {
            // 終了したらマウスを元の動作に戻す
            buttons::apply(DeviceId::BSTBB700, None);
        }

        #[unsafe(method(toggleLogin:))]
        fn toggle_login(&self, _: &NSMenuItem) {
            let result = unsafe {
                let service = SMAppService::mainAppService();
                match service.status() {
                    SMAppServiceStatus::Enabled => service.unregisterAndReturnError(),
                    SMAppServiceStatus::RequiresApproval => {
                        SMAppService::openSystemSettingsLoginItems();
                        Ok(())
                    }
                    _ => service.registerAndReturnError(),
                }
            };
            if let Err(e) = result {
                alert(self.mtm(), "ログイン時の起動を変更できませんでした", &e.localizedDescription().to_string());
            }
        }

        #[unsafe(method(askPermission:))]
        fn ask_permission(&self, _: &NSMenuItem) {
            if explain_permission(self.mtm()) {
                request_permission();
            }
        }
    }
);

impl Controller {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let status = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let remapper = Box::into_raw(Box::new(Remapper::new(DeviceId::BSTBB700)));
        let this = Self::alloc(mtm).set_ivars(Ivars { remapper, status, want_scroll: Cell::new(false), ticks: Cell::new(0) });
        unsafe { msg_send![super(this), init] }
    }

    fn toggle_scroll(&self, key: &str) {
        let on = !flag(key, false);
        if on && !trusted(false) {
            if !explain_permission(self.mtm()) {
                return;
            }
            request_permission();
        }
        set_flag(key, on);
        self.sync();
    }

    /// 接続直後はまだ設定を受け付けないことがあるので、少し間を空けて何度か設定する。
    fn device_arrived(&self) {
        for delay in [0.2, 1.0, 3.0] {
            // SAFETY: resync: は Controller が実装している。
            unsafe {
                NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                    delay, self, sel!(resync:), None, false,
                );
            }
        }
    }

    /// 保存された設定と許可の状態を反映し、アイコンを更新する。
    fn sync(&self) {
        let on = enabled();
        let buttons_ok =
            buttons::apply(DeviceId::BSTBB700, on.then(|| buttons::preset(&text(BUTTONS, buttons::DEFAULT))));

        let (vertical, horizontal) = (flag(VERTICAL, false), flag(HORIZONTAL, false));
        let want_scroll = on && (vertical || horizontal);
        self.ivars().want_scroll.set(want_scroll);
        let p = self.ivars().remapper;
        // SAFETY: メインスレッドでのみ触り、イベント処理と同時には実行されない。remapper は解放されない。
        let scroll_ok = unsafe {
            (*p).vertical = vertical;
            (*p).horizontal = horizontal;
            if want_scroll && trusted(false) {
                Remapper::start(p).is_ok()
            } else {
                (*p).stop();
                !want_scroll
            }
        };

        let Some(button) = self.ivars().status.button(self.mtm()) else { return };
        let (symbol, label) = if !scroll_ok {
            (ns_string!("exclamationmark.triangle"), ns_string!("BB700 Tuner: スクロールの反転に許可が必要"))
        } else if !buttons_ok {
            (ns_string!("exclamationmark.triangle"), ns_string!("BB700 Tuner: ボタンの設定に失敗"))
        } else {
            (ns_string!("computermouse"), ns_string!("BB700 Tuner"))
        };
        // 同じ画像なら差し替えない(何度も呼ばれるため)
        if button.toolTip().as_deref() != Some(label) {
            button.setImage(NSImage::imageWithSystemSymbolName_accessibilityDescription(symbol, Some(label)).as_deref());
            button.setToolTip(Some(label));
        }
        button.setAppearsDisabled(!on);
    }

    fn item(&self, title: &str, action: Option<objc2::runtime::Sel>, on: bool) -> Retained<NSMenuItem> {
        let item = NSMenuItem::new(self.mtm());
        item.setTitle(&NSString::from_str(title));
        // SAFETY: action は Controller が実装するセレクタだけを渡す。
        unsafe {
            item.setAction(action);
            if action.is_some() {
                item.setTarget(Some(self));
            }
        }
        item.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
        item
    }

    fn button_menu(&self) -> Retained<NSMenuItem> {
        let sub = NSMenu::new(self.mtm());
        let current = buttons::preset(&text(BUTTONS, buttons::DEFAULT)).id;
        for p in PRESETS {
            let item = self.item(p.name, Some(sel!(setButtons:)), p.id == current);
            // SAFETY: NSString を入れ、set_buttons でも NSString として取り出す。
            unsafe { item.setRepresentedObject(Some(&NSString::from_str(p.id))) };
            sub.addItem(&item);
        }
        let item = self.item("戻る・進むボタン", None, false);
        item.setSubmenu(Some(&sub));
        item
    }

    fn build(&self, menu: &NSMenu) {
        let mtm = self.mtm();
        menu.removeAllItems();
        let connected = device::list().iter().any(|(id, _)| *id == DeviceId::BSTBB700);
        menu.addItem(&self.item(if connected { "BSTBB700: 接続中" } else { "BSTBB700: 未接続" }, None, false));
        menu.addItem(&self.item("有効", Some(sel!(toggleEnabled:)), enabled()));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&self.button_menu());
        let (vertical, horizontal) = (flag(VERTICAL, false), flag(HORIZONTAL, false));
        menu.addItem(&self.item("縦スクロールを反転", Some(sel!(toggleVertical:)), vertical));
        menu.addItem(&self.item("横スクロールを反転", Some(sel!(toggleHorizontal:)), horizontal));
        if (vertical || horizontal) && !trusted(false) {
            menu.addItem(&self.item("⚠️ スクロールの反転には許可が必要…", Some(sel!(askPermission:)), false));
        }
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let login = unsafe { SMAppService::mainAppService().status() };
        let title = if login == SMAppServiceStatus::RequiresApproval {
            "ログイン時に起動(システム設定で許可…)"
        } else {
            "ログイン時に起動"
        };
        menu.addItem(&self.item(title, Some(sel!(toggleLogin:)), login == SMAppServiceStatus::Enabled));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&self.item(concat!("BB700 Tuner ", env!("CARGO_PKG_VERSION")), None, false));
        let quit = NSMenuItem::new(mtm);
        quit.setTitle(ns_string!("終了"));
        // SAFETY: terminate: は NSApplication のメソッド。
        unsafe {
            quit.setTarget(Some(&NSApplication::sharedApplication(mtm)));
            quit.setAction(Some(sel!(terminate:)));
        }
        quit.setKeyEquivalent(ns_string!("q"));
        menu.addItem(&quit);
    }
}

/// 許可が必要な理由を説明する。続けるなら true。
fn explain_permission(mtm: MainThreadMarker) -> bool {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(ns_string!("スクロールの反転には、強い権限が必要です"));
    alert.setInformativeText(&NSString::from_str(PERMISSION));
    alert.addButtonWithTitle(ns_string!("許可に進む"));
    alert.addButtonWithTitle(ns_string!("キャンセル"));
    alert.runModal() == NSAlertFirstButtonReturn
}

/// 許可を求め、設定画面も開く。
///
/// 個別のアプリへの許可がすでにあると、macOS は許可を求める画面を出さないことがある。
/// 求めておけば設定画面の一覧にこのアプリが載るので、両方行う。
fn request_permission() {
    trusted(true);
    // 27.3 以降は「システムとアプリの保護の上書き」、それより前は「アクセシビリティ」等が開く
    let url = ns_string!("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
    if let Some(url) = NSURL::URLWithString(url) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

fn alert(mtm: MainThreadMarker, title: &str, detail: &str) {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(detail));
    alert.runModal();
}

/// マウスが接続されたときに、メインスレッドで呼ばれる。
extern "C" fn on_device(ctx: *mut c_void, it: u32) {
    device::drain(it);
    // SAFETY: run で渡した Controller。
    unsafe { &*ctx.cast::<Controller>() }.device_arrived();
}

pub fn run() -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("メインスレッドで起動してください")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let _lock = match single_instance() {
        Ok(lock) => lock,
        Err(e) => {
            alert(mtm, "BB700 Tuner を起動できません", &e);
            return Err(e);
        }
    };

    let controller = Controller::new(mtm);
    let menu = NSMenu::new(mtm);
    menu.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    controller.ivars().status.setMenu(Some(&menu));
    controller.sync();
    let target: &AnyObject = &controller;
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            target,
            sel!(willTerminate:),
            Some(NSApplicationWillTerminateNotification),
            None,
        );
    }
    unsafe {
        // スリープから復帰したときも設定し直す
        NSWorkspace::sharedWorkspace().notificationCenter().addObserver_selector_name_object(
            target,
            sel!(resync:),
            Some(NSWorkspaceDidWakeNotification),
            None,
        );
        // controller は app.run() が終わるまで生きている
        let ctx = Retained::as_ptr(&controller).cast_mut().cast();
        if let Err(e) = device::watch(DeviceId::BSTBB700, on_device, ctx) {
            eprintln!("エラー: {e}");
        }
    }
    // 許可の変更は通知されないので、定期的に確認する
    let timer = unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            CHECK_INTERVAL, target, sel!(tick:), None, true,
        )
    };
    timer.setTolerance(2.0);
    app.run();
    Ok(())
}
