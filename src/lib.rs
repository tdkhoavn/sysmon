//! "Giám sát hệ thống": the app's UI. Its domain (Samples, the History
//! Window, Alert Rules, settings) is the `sysmon-core` crate; the words are
//! `GLOSSARY.md`'s.

mod monitor;
mod strings;
mod views;

use nsh_core::desktop::QuitMode;
use nsh_core::element::desktop::window as app_window;
use nsh_core::element::desktop::{MenuItem, quit, set_quit_mode, set_tray, tray};
use nsh_core::prelude::*;

pub use monitor::{AppConfig, Monitor, SourceFactory};

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import from
/// `sysmon/native`.
#[native_module("sysmon/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
    registry.register::<DemoApp>();
}

/// The app on this machine.
#[component]
pub fn App() -> impl IntoElement {
    monitor_app(AppConfig::system())
}

/// The app on a made-up machine, never touching the user's settings: for
/// tests and screenshots.
#[component]
pub fn DemoApp() -> impl IntoElement {
    monitor_app(AppConfig::demo())
}

/// The window, the tray icon, and the sampling behind them. Closing the
/// window keeps the app in the tray (ADR 0002); "Thoát" quits.
pub fn monitor_app(config: AppConfig) -> impl IntoElement {
    set_quit_mode(QuitMode::Explicit);
    let m = monitor::start(&config);
    let open = signal(!config.start_hidden);

    effect(move || {
        let (cpu, memory) = m.with_latest(|s| s.map_or((0.0, 0.0), |s| (s.cpu.usage_percent, s.memory.usage_percent())));
        set_tray(
            tray()
                .tooltip(strings::APP_NAME)
                .title([nsh_core::desktop::TrayTitleRun::new(format!("CPU {}", sysmon_core::units::percent(cpu)))])
                .menu([
                    MenuItem::new(strings::TRAY_OPEN).on_select(move || open.set(true)),
                    MenuItem::new(strings::tray_summary(cpu, memory)).disabled(true),
                    MenuItem::separator(),
                    MenuItem::new(strings::TRAY_QUIT).on_select(quit),
                ])
                .on_click(move |_| open.set(true)),
        );
    });

    app_window()
        .id("main")
        .title(strings::APP_NAME)
        .default_size(size(px(1000.0), px(700.0)))
        .open(open)
        .on_open_change(move |e| open.set(e.open))
        .content(views::main_view)
}
