//! Headless-first `iced::daemon` shell wired to `deskduck-audio`, the system
//! tray, single-instance handoff, and Windows session-end shutdown.

use std::sync::{Arc, Mutex, OnceLock};

use deskduck_audio::{AudioEvent, MeterDemand};
use deskduck_core::{AppSettings, DuckState};
use iced::futures::Stream;
use iced::futures::channel::mpsc::UnboundedReceiver;
use iced::futures::stream;
use iced::widget::{button, column, container, row, text};
use iced::{Element, Length, Size, Subscription, Task, window};
use windows::Win32::Foundation::HWND;

use crate::shutdown::ShutdownCoordinator;
use crate::tray::{
    EnabledState, Tab, TrayAction, TrayController, decode_embedded_icon, status_label,
};

static DAEMON_RX: OnceLock<Mutex<Option<UnboundedReceiver<DaemonEvent>>>> = OnceLock::new();

/// Events pushed from OS-level threads/callbacks into the `iced::daemon` loop.
#[derive(Debug, Clone)]
pub(crate) enum DaemonEvent {
    ShowWindow,
    TrayAction(TrayAction),
    Audio(AudioEvent),
    SessionEnding,
}

/// Messages handled by [`DeskDuckApp::update`].
#[derive(Debug, Clone)]
pub(crate) enum Message {
    Daemon(DaemonEvent),
    WindowCloseRequested(window::Id),
    WindowClosed(window::Id),
    SelectTab(Tab),
    ToggleEnabled,
    TestDuck,
}

/// Initial runtime dependencies handed to [`DeskDuckApp::boot`].
pub(crate) struct BootConfig {
    pub(crate) settings: AppSettings,
    pub(crate) coordinator: Arc<ShutdownCoordinator>,
    pub(crate) session_hwnd: HWND,
}

/// Registers the single-consumer daemon event receiver before starting `iced::daemon`.
pub(crate) fn install_daemon_receiver(rx: UnboundedReceiver<DaemonEvent>) {
    let _ = DAEMON_RX.set(Mutex::new(Some(rx)));
}

/// Headless-first `iced::daemon` application state.
pub(crate) struct DeskDuckApp {
    settings: AppSettings,
    duck_state: DuckState,
    reason: String,
    current_volume: f32,
    device_name: String,
    active_tab: Tab,
    main_window: Option<window::Id>,
    tray: Option<TrayController>,
    coordinator: Arc<ShutdownCoordinator>,
    icon_rgba: Arc<(Vec<u8>, u32, u32)>,
}

impl DeskDuckApp {
    pub(crate) fn boot(config: BootConfig) -> (Self, Task<Message>) {
        let icon_rgba = Arc::new(decode_embedded_icon());
        let initial_state = if config.settings.enabled {
            DuckState::Normal
        } else {
            DuckState::Disabled
        };
        let initial_enabled = EnabledState::from(config.settings.enabled);

        let tray = TrayController::new(
            initial_enabled,
            initial_state,
            "",
            &icon_rgba,
            config.session_hwnd,
        )
        .ok();

        let (id, open_task) = window::open(main_window_settings(&icon_rgba));

        let app = Self {
            settings: config.settings,
            duck_state: initial_state,
            reason: String::new(),
            current_volume: 1.0,
            device_name: String::new(),
            active_tab: Tab::Controls,
            main_window: Some(id),
            tray,
            coordinator: config.coordinator,
            icon_rgba,
        };

        (app, open_task.discard())
    }

    #[expect(
        clippy::unused_self,
        reason = "iced::daemon::title requires fn(&State, window::Id) -> String"
    )]
    pub(crate) fn title(&self, _window: window::Id) -> String {
        "DeskDuck".to_owned()
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowCloseRequested(id) => {
                if let Some(tray) = self.tray.as_mut() {
                    self.main_window = None;
                    self.coordinator.set_meter_demand(MeterDemand::Idle);
                    tray.notify_hidden_to_tray();
                    window::close(id)
                } else {
                    self.exit_cleanly()
                }
            }
            Message::WindowClosed(id) => {
                if self.main_window == Some(id) {
                    self.main_window = None;
                    self.coordinator.set_meter_demand(MeterDemand::Idle);
                }
                Task::none()
            }
            Message::Daemon(DaemonEvent::ShowWindow) => self.open_or_focus_window(),
            Message::Daemon(DaemonEvent::TrayAction(action)) => match action {
                TrayAction::Open => self.open_or_focus_window(),
                TrayAction::ShowTab(tab) => {
                    self.active_tab = tab;
                    let task = self.open_or_focus_window();
                    self.sync_meter_demand();
                    task
                }
                TrayAction::ToggleEnabled => {
                    self.toggle_enabled();
                    Task::none()
                }
                TrayAction::TestDuck => {
                    self.coordinator.test_duck();
                    Task::none()
                }
                TrayAction::Exit => self.exit_cleanly(),
            },
            Message::Daemon(DaemonEvent::SessionEnding) => self.exit_cleanly(),
            Message::Daemon(DaemonEvent::Audio(event)) => {
                self.handle_audio_event(event);
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                self.sync_meter_demand();
                Task::none()
            }
            Message::ToggleEnabled => {
                self.toggle_enabled();
                Task::none()
            }
            Message::TestDuck => {
                self.coordinator.test_duck();
                Task::none()
            }
        }
    }

    #[expect(
        clippy::unused_self,
        reason = "iced::daemon::subscription requires fn(&State) -> Subscription<Message>"
    )]
    pub(crate) fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(daemon_event_stream).map(Message::Daemon),
            window::close_requests().map(Message::WindowCloseRequested),
            window::close_events().map(Message::WindowClosed),
        ])
    }

    pub(crate) fn view(&self, _window: window::Id) -> Element<'_, Message> {
        let tabs = row![
            tab_button("Controls", Tab::Controls, self.active_tab),
            tab_button("Sessions", Tab::Sessions, self.active_tab),
            tab_button("Log", Tab::Log, self.active_tab),
            tab_button("Help", Tab::Help, self.active_tab),
        ]
        .spacing(8);

        let status_line = if self.reason.trim().is_empty() {
            format!("Status: {}", status_label(self.duck_state))
        } else {
            format!(
                "Status: {} — {}",
                status_label(self.duck_state),
                self.reason
            )
        };

        let enabled_label = if self.settings.enabled {
            "Enabled: ON"
        } else {
            "Enabled: OFF"
        };

        let controls = row![
            button(text(enabled_label)).on_press(Message::ToggleEnabled),
            button(text("Test Duck")).on_press(Message::TestDuck),
        ]
        .spacing(8);

        let body = column![
            tabs,
            text(status_line).size(20),
            text(format!("Target: {}", self.settings.target_process_name)),
            text(format!(
                "Device: {}",
                if self.device_name.is_empty() {
                    "(detecting...)"
                } else {
                    self.device_name.as_str()
                }
            )),
            text(format!(
                "Target Volume: {:.0}%",
                self.current_volume * 100.0
            )),
            controls,
        ]
        .spacing(12)
        .padding(20);

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn handle_audio_event(&mut self, event: AudioEvent) {
        match event {
            AudioEvent::StateChanged {
                state,
                reason,
                current_volume,
                ..
            } => {
                self.duck_state = state;
                self.reason = reason;
                self.current_volume = current_volume;
                if let Some(tray) = self.tray.as_ref() {
                    tray.update_tooltip(self.duck_state, &self.reason);
                }
            }
            AudioEvent::SessionsChanged { device_name, .. } => {
                self.device_name = device_name;
            }
            AudioEvent::PersistSettings(updated) => {
                self.settings = updated;
                if let Some(tray) = self.tray.as_ref() {
                    tray.set_enabled(EnabledState::from(self.settings.enabled));
                }
            }
            AudioEvent::MetersUpdated { .. } | AudioEvent::Log(_) | _ => {}
        }
    }

    fn open_or_focus_window(&mut self) -> Task<Message> {
        if let Some(id) = self.main_window {
            Task::batch([window::minimize(id, false), window::gain_focus(id)])
        } else {
            let (id, open_task) = window::open(main_window_settings(&self.icon_rgba));
            self.main_window = Some(id);
            self.sync_meter_demand();
            open_task.discard()
        }
    }

    fn sync_meter_demand(&self) {
        let demand = if self.main_window.is_some() && self.active_tab == Tab::Sessions {
            MeterDemand::Active
        } else {
            MeterDemand::Idle
        };
        self.coordinator.set_meter_demand(demand);
    }

    fn toggle_enabled(&mut self) {
        self.settings.enabled = !self.settings.enabled;
        let _ = self.settings.save_default();
        self.coordinator.update_settings(self.settings.clone());
        if let Some(tray) = self.tray.as_ref() {
            tray.set_enabled(EnabledState::from(self.settings.enabled));
        }
    }

    fn exit_cleanly(&mut self) -> Task<Message> {
        // Drop tray icon immediately so no ghost icon lingers in the notification area.
        let _ = self.tray.take();
        self.coordinator.shutdown_audio();
        iced::exit()
    }
}

fn tab_button(label: &'static str, tab: Tab, active: Tab) -> Element<'static, Message> {
    let text_label = if tab == active {
        format!("[{label}]")
    } else {
        label.to_owned()
    };
    button(text(text_label))
        .on_press(Message::SelectTab(tab))
        .into()
}

fn main_window_settings(icon_rgba: &(Vec<u8>, u32, u32)) -> window::Settings {
    window::Settings {
        size: Size::new(560.0, 480.0),
        resizable: true,
        exit_on_close_request: false,
        icon: window::icon::from_rgba(icon_rgba.0.clone(), icon_rgba.1, icon_rgba.2).ok(),
        ..window::Settings::default()
    }
}

fn daemon_event_stream() -> impl Stream<Item = DaemonEvent> {
    let maybe_rx = DAEMON_RX
        .get()
        .and_then(|mutex| mutex.lock().ok())
        .and_then(|mut guard| guard.take());

    stream::unfold(maybe_rx, |state| async move {
        let mut rx = state?;
        let event = iced::futures::StreamExt::next(&mut rx).await?;
        Some((event, Some(rx)))
    })
}
