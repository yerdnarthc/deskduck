#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_icons;
mod compact_name;
mod controls;
mod dark_mode;
mod focus_canvas;
mod help;
mod log_view;
mod page_scroll;
mod power_switch;
mod rotary_knob;
mod session_end;
mod sessions;
mod shutdown;
mod single_instance;
mod theme;
mod tray;
mod updater;

use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use futures_executor::ThreadPool;
use iced::futures::channel::mpsc;
use muscduck_core::AppSettings;
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, TrayIconEvent};

use crate::app::{BootConfig, DaemonEvent, MuscDuckApp, install_daemon_receiver};
use crate::session_end::SessionEndWatcher;
use crate::shutdown::ShutdownCoordinator;
use crate::single_instance::SingleInstance;
use crate::tray::parse_menu_action;
use crate::updater::{AutoCheckState, UpdateChecker};

/// Bounded 2-thread executor for `iced::daemon` so a tray app does not spawn
/// one worker thread per logical CPU core.
struct TrayExecutor(ThreadPool);

impl iced::Executor for TrayExecutor {
    fn new() -> Result<Self, iced::futures::io::Error> {
        ThreadPool::builder().pool_size(2).create().map(Self)
    }

    fn spawn(&self, future: impl Future<Output = ()> + Send + 'static) {
        self.0.spawn_ok(future);
    }

    fn block_on<T>(&self, future: impl Future<Output = T>) -> T {
        futures_executor::block_on(future)
    }
}

fn main() -> ExitCode {
    let (daemon_tx, daemon_rx) = mpsc::unbounded::<DaemonEvent>();

    // Single-instance guard MUST run before anything observable (audio, tray, window) exists.
    let single_instance = match SingleInstance::try_acquire({
        let tx = daemon_tx.clone();
        move || {
            let _ = tx.unbounded_send(DaemonEvent::ShowWindow);
        }
    }) {
        Ok(Some(guard)) => guard,
        Ok(None) => return ExitCode::SUCCESS,
        Err(_) => return ExitCode::FAILURE,
    };

    // Opt native Win32 tray menus into Windows dark mode before creating any menu.
    dark_mode::enable_dark_menus();

    let settings = AppSettings::load_default();

    let updater = UpdateChecker::spawn(
        AutoCheckState::from(settings.check_for_updates),
        daemon_tx.clone(),
    );

    let Ok(coordinator) = ShutdownCoordinator::start(settings.clone(), daemon_tx.clone()) else {
        updater.shutdown();
        drop(single_instance);
        return ExitCode::FAILURE;
    };
    let coordinator = Arc::new(coordinator);

    let Ok(session_watcher) = SessionEndWatcher::spawn({
        let coord = Arc::clone(&coordinator);
        let tx = daemon_tx.clone();
        move || {
            coord.shutdown_audio();
            let _ = tx.unbounded_send(DaemonEvent::SessionEnding);
        }
    }) else {
        coordinator.shutdown_audio();
        drop(single_instance);
        return ExitCode::FAILURE;
    };

    let _ = session_end::register_application_restart();

    TrayIconEvent::set_event_handler(Some({
        let tx = daemon_tx.clone();
        move |event| {
            if matches!(
                event,
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                let _ = tx.unbounded_send(DaemonEvent::ShowWindow);
            }
        }
    }));

    MenuEvent::set_event_handler(Some(Arc::new({
        let tx = daemon_tx;
        move |event: MenuEvent| {
            if let Some(action) = parse_menu_action(&event.id) {
                let _ = tx.unbounded_send(DaemonEvent::TrayAction(action));
            }
        }
    })));

    install_daemon_receiver(daemon_rx);

    let boot_config = Mutex::new(Some(BootConfig {
        settings,
        coordinator: Arc::clone(&coordinator),
        updater,
        session_hwnd: session_watcher.hwnd(),
    }));

    let run_result = iced::daemon(
        move || {
            let config = boot_config
                .lock()
                .ok()
                .and_then(|mut guard| guard.take())
                .unwrap_or_else(|| unreachable!("iced::daemon boot runs once"));
            MuscDuckApp::boot(config)
        },
        MuscDuckApp::update,
        MuscDuckApp::view,
    )
    .title(MuscDuckApp::title)
    .theme(MuscDuckApp::theme)
    .subscription(MuscDuckApp::subscription)
    .executor::<TrayExecutor>()
    .font(theme::JOST_MEDIUM)
    .font(theme::JOST_BOLD)
    .font(theme::IOSEVKA_REGULAR)
    .font(theme::IOSEVKA_BOLD)
    .default_font(theme::FONT_UI)
    .run();

    TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
    MenuEvent::set_event_handler(None);
    coordinator.shutdown_audio();
    drop(session_watcher);
    drop(single_instance);

    if run_result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
