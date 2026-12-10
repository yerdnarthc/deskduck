//! Headless-first `iced::daemon` shell wired to `deskduck-audio`, the system
//! tray, single-instance handoff, Windows session-end shutdown, Win11 DWM
//! titlebar tinting, and the Gruvbox Dark tabbed UI.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

use deskduck_audio::{AudioEvent, AudioSessionSnapshot, MeterDemand};
use deskduck_core::{AppSettings, DuckState, ProcessName, TriggerMode};
use iced::futures::Stream;
use iced::futures::channel::mpsc::UnboundedReceiver;
use iced::futures::stream;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::{Space, button, column, container, image, operation, row, text, tooltip};
use iced::window::raw_window_handle::RawWindowHandle;
use iced::{Alignment, Element, Length, Size, Subscription, Task, Theme, window};
use windows::Win32::Foundation::HWND;

use crate::app_icons::AppIconCache;
use crate::controls::{
    ControlsViewState, DiscoveredApp, commit_target_input, discover_apps, percent_to_duck_factor,
    snap_threshold_db, view_controls,
};
use crate::dark_mode;
use crate::shutdown::ShutdownCoordinator;
use crate::theme::{
    self, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, TEXT_BASE, TEXT_SM, TEXT_TITLE, TEXT_XS,
    TabHighlight,
};
use crate::tray::{EnabledState, Tab, TrayAction, TrayController, decode_embedded_icon};

const MAX_LOG_LINES: usize = 300;
const DEFAULT_WINDOW_WIDTH: f32 = 520.0;
const DEFAULT_WINDOW_HEIGHT: f32 = 720.0;
const MIN_WINDOW_WIDTH: f32 = 380.0;
const MIN_WINDOW_HEIGHT: f32 = 560.0;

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
    TargetInputChanged(String),
    TargetInputSubmitted,
    ToggleTargetPicker,
    PickTargetApp(ProcessName),
    ToggleTrigger(ProcessName),
    SetTriggerMode(TriggerMode),
    SetThresholdDb(i32),
    SetDuckPercent(u8),
    PersistSettings,
    CloseOverlays,
    FocusNext,
    FocusPrevious,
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
    sessions: Vec<AudioSessionSnapshot>,
    discovered_apps: Vec<DiscoveredApp>,
    log_lines: VecDeque<String>,
    icon_cache: AppIconCache,
    target_input: String,
    target_picker_open: bool,
    active_tab: Tab,
    main_window: Option<window::Id>,
    tray: Option<TrayController>,
    coordinator: Arc<ShutdownCoordinator>,
    icon_rgba: Arc<(Vec<u8>, u32, u32)>,
    logo_handle: image::Handle,
}

impl DeskDuckApp {
    pub(crate) fn boot(config: BootConfig) -> (Self, Task<Message>) {
        let icon_rgba = Arc::new(decode_embedded_icon());
        let logo_handle = image::Handle::from_rgba(icon_rgba.1, icon_rgba.2, icon_rgba.0.clone());
        let initial_state = if config.settings.enabled {
            DuckState::Normal
        } else {
            DuckState::Disabled
        };
        let initial_enabled = EnabledState::from(config.settings.enabled);
        let target_input = config.settings.target_process_name.as_str().to_owned();

        let tray = TrayController::new(
            initial_enabled,
            initial_state,
            "",
            &icon_rgba,
            config.session_hwnd,
        )
        .ok();

        let (id, open_task) = window::open(main_window_settings(&icon_rgba));
        let tint_task = open_task
            .then(|opened_id| window::run(opened_id, tint_iced_window))
            .discard();

        let app = Self {
            settings: config.settings,
            duck_state: initial_state,
            reason: String::new(),
            current_volume: 1.0,
            device_name: String::new(),
            sessions: Vec::new(),
            discovered_apps: Vec::new(),
            log_lines: VecDeque::new(),
            icon_cache: AppIconCache::default(),
            target_input,
            target_picker_open: false,
            active_tab: Tab::Controls,
            main_window: Some(id),
            tray,
            coordinator: config.coordinator,
            icon_rgba,
            logo_handle,
        };

        (app, tint_task)
    }

    #[expect(
        clippy::unused_self,
        reason = "iced::daemon::title requires fn(&State, window::Id) -> String"
    )]
    pub(crate) fn title(&self, _window: window::Id) -> String {
        "DeskDuck".to_owned()
    }

    #[expect(
        clippy::unused_self,
        reason = "iced::daemon::theme requires fn(&State, window::Id) -> Theme"
    )]
    pub(crate) fn theme(&self, _window: window::Id) -> Theme {
        theme::gruvbox_theme()
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowCloseRequested(id) => {
                if let Some(tray) = self.tray.as_mut() {
                    self.main_window = None;
                    self.target_picker_open = false;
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
                    self.target_picker_open = false;
                    self.coordinator.set_meter_demand(MeterDemand::Idle);
                }
                Task::none()
            }
            Message::Daemon(DaemonEvent::ShowWindow) => self.open_or_focus_window(),
            Message::Daemon(DaemonEvent::TrayAction(action)) => self.handle_tray_action(action),
            Message::Daemon(DaemonEvent::SessionEnding) => self.exit_cleanly(),
            Message::Daemon(DaemonEvent::Audio(event)) => {
                self.handle_audio_event(event);
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                self.target_picker_open = false;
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
            Message::TargetInputChanged(val) => {
                self.target_input = val;
                Task::none()
            }
            Message::TargetInputSubmitted => {
                let committed = commit_target_input(&self.target_input);
                self.commit_target_process(committed);
                Task::none()
            }
            Message::ToggleTargetPicker => {
                self.target_picker_open = !self.target_picker_open;
                Task::none()
            }
            Message::PickTargetApp(process_name) => {
                self.target_picker_open = false;
                self.commit_target_process(process_name);
                Task::none()
            }
            Message::ToggleTrigger(process_name) => {
                self.toggle_trigger(process_name);
                Task::none()
            }
            Message::SetTriggerMode(mode) => {
                if self.settings.trigger_mode != mode {
                    self.settings.trigger_mode = mode;
                    self.persist_and_apply_settings();
                }
                Task::none()
            }
            Message::SetThresholdDb(db) => {
                let snapped = f64::from(snap_threshold_db(db));
                if (self.settings.threshold_db - snapped).abs() > f64::EPSILON {
                    self.settings.threshold_db = snapped;
                    self.apply_settings_live();
                }
                Task::none()
            }
            Message::SetDuckPercent(pct) => {
                let factor = percent_to_duck_factor(pct);
                if (self.settings.duck_factor - factor).abs() > f64::EPSILON {
                    self.settings.duck_factor = factor;
                    self.apply_settings_live();
                }
                Task::none()
            }
            Message::PersistSettings => {
                self.persist_settings();
                Task::none()
            }
            Message::CloseOverlays => {
                self.target_picker_open = false;
                Task::none()
            }
            Message::FocusNext => operation::focus_next(),
            Message::FocusPrevious => operation::focus_previous(),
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
            keyboard::listen().filter_map(handle_keyboard_event),
        ])
    }

    pub(crate) fn view(&self, _window: window::Id) -> Element<'_, Message> {
        let header = self.view_header();
        let tab_bar = self.view_tab_bar();

        let body: Element<'_, Message> = match self.active_tab {
            Tab::Controls => {
                let view_state = ControlsViewState {
                    settings: &self.settings,
                    duck_state: self.duck_state,
                    reason: &self.reason,
                    current_volume: self.current_volume,
                    discovered_apps: &self.discovered_apps,
                    icon_cache: &self.icon_cache,
                    target_input: &self.target_input,
                    target_picker_open: self.target_picker_open,
                };
                view_controls(&view_state)
            }
            Tab::Sessions => view_placeholder_tab(
                "Audio Sessions",
                format!(
                    "{} active/tracked session(s). Full live Sessions view arrives in Issue #13.",
                    self.sessions.len()
                ),
            ),
            Tab::Log => view_placeholder_tab(
                "Event Log",
                format!(
                    "{} log entry(ies) buffered. Full Log view arrives in Issue #13.",
                    self.log_lines.len()
                ),
            ),
            Tab::Help => view_placeholder_tab(
                "Help",
                "Quick guide and keyboard reference arrive in Issue #13.".to_owned(),
            ),
        };

        let root = column![header, tab_bar, body]
            .width(Length::Fill)
            .height(Length::Fill);

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_header(&self) -> Element<'_, Message> {
        let logo = image(self.logo_handle.clone()).width(38.0).height(38.0);
        let device_subtitle = if self.device_name.trim().is_empty() {
            "Output: detecting...".to_owned()
        } else {
            format!("Output: {}", self.device_name)
        };

        let title_col = column![
            text("DeskDuck")
                .font(FONT_UI_BOLD)
                .size(TEXT_TITLE)
                .style(theme::accent_text),
            text(device_subtitle).size(TEXT_XS).style(theme::muted_text),
        ]
        .spacing(SP_1);

        let header_row = row![logo, title_col]
            .spacing(SP_3)
            .align_y(Alignment::Center);

        container(header_row)
            .width(Length::Fill)
            .padding([SP_3, SP_4])
            .style(theme::header_bar_container)
            .into()
    }

    fn view_tab_bar(&self) -> Element<'_, Message> {
        let sessions_label = format!("Sessions ({})", self.sessions.len());
        let log_label = format!("Log ({})", self.log_lines.len());

        let help_tab = tooltip(
            tab_button("?".to_owned(), Tab::Help, self.active_tab),
            container(text("Help — how to use DeskDuck").size(TEXT_XS))
                .padding([SP_1, SP_2])
                .style(theme::card_container),
            tooltip::Position::Bottom,
        );

        let tabs = row![
            tab_button("Controls".to_owned(), Tab::Controls, self.active_tab),
            tab_button(sessions_label, Tab::Sessions, self.active_tab),
            tab_button(log_label, Tab::Log, self.active_tab),
            Space::new().width(Length::Fill),
            help_tab,
        ]
        .spacing(SP_2)
        .align_y(Alignment::Center);

        container(tabs)
            .width(Length::Fill)
            .padding([SP_2, SP_4])
            .style(theme::header_bar_container)
            .into()
    }

    fn handle_tray_action(&mut self, action: TrayAction) -> Task<Message> {
        match action {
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
        }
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
            AudioEvent::SessionsChanged {
                device_name,
                sessions,
            } => {
                self.device_name = device_name;
                self.discovered_apps = discover_apps(&sessions);
                for app in &self.discovered_apps {
                    if let Some(path) = app.exe_path.as_deref() {
                        let _ = self.icon_cache.get_or_load(path);
                    }
                }
                self.sessions = sessions;
            }
            AudioEvent::PersistSettings(updated) => {
                let target_changed =
                    self.settings.target_process_name != updated.target_process_name;
                self.settings = updated;
                if target_changed {
                    self.target_input = self.settings.target_process_name.as_str().to_owned();
                }
                if let Some(tray) = self.tray.as_ref() {
                    tray.set_enabled(EnabledState::from(self.settings.enabled));
                }
            }
            AudioEvent::Log(line) => {
                self.log_lines.push_back(line);
                while self.log_lines.len() > MAX_LOG_LINES {
                    self.log_lines.pop_front();
                }
            }
            AudioEvent::MetersUpdated { .. } | _ => {}
        }
    }

    fn toggle_trigger(&mut self, process_name: ProcessName) {
        if let Some(pos) = self
            .settings
            .trigger_processes
            .iter()
            .position(|p| p == &process_name)
        {
            self.settings.trigger_processes.remove(pos);
        } else {
            self.settings.trigger_processes.push(process_name);
        }
        self.persist_and_apply_settings();
    }

    fn commit_target_process(&mut self, process_name: ProcessName) {
        self.target_input = process_name.as_str().to_owned();
        if self.settings.target_process_name != process_name {
            self.settings.target_process_name = process_name;
            self.persist_and_apply_settings();
        }
    }

    fn apply_settings_live(&mut self) {
        self.settings.normalize();
        self.coordinator.update_settings(self.settings.clone());
    }

    fn persist_settings(&mut self) {
        if let Err(err) = self.settings.save_default() {
            self.push_log(format!("Failed to save settings: {err}"));
        }
    }

    fn persist_and_apply_settings(&mut self) {
        self.apply_settings_live();
        self.persist_settings();
    }

    fn push_log(&mut self, line: String) {
        self.log_lines.push_back(line);
        while self.log_lines.len() > MAX_LOG_LINES {
            self.log_lines.pop_front();
        }
    }

    fn open_or_focus_window(&mut self) -> Task<Message> {
        if let Some(id) = self.main_window {
            Task::batch([window::minimize(id, false), window::gain_focus(id)])
        } else {
            let (id, open_task) = window::open(main_window_settings(&self.icon_rgba));
            self.main_window = Some(id);
            self.sync_meter_demand();
            open_task
                .then(|opened_id| window::run(opened_id, tint_iced_window))
                .discard()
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
        self.persist_and_apply_settings();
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

fn tab_button(label: String, tab: Tab, active: Tab) -> Element<'static, Message> {
    let highlight = if tab == active {
        TabHighlight::Active
    } else {
        TabHighlight::Inactive
    };
    button(text(label).font(FONT_UI_BOLD).size(TEXT_SM))
        .padding([SP_2, SP_3])
        .style(theme::tab_button(highlight))
        .on_press(Message::SelectTab(tab))
        .into()
}

fn view_placeholder_tab(title: &'static str, detail: String) -> Element<'static, Message> {
    let card = container(
        column![
            text(title).font(FONT_UI_BOLD).size(TEXT_BASE),
            text(detail).size(TEXT_SM).style(theme::muted_text),
        ]
        .spacing(SP_2),
    )
    .width(Length::Fill)
    .padding(SP_4)
    .style(theme::card_container);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([SP_3, SP_4])
        .into()
}

fn handle_keyboard_event(event: keyboard::Event) -> Option<Message> {
    let keyboard::Event::KeyPressed { key, modifiers, .. } = event else {
        return None;
    };
    match key {
        Key::Named(Named::Escape) => Some(Message::CloseOverlays),
        Key::Named(Named::Tab) => {
            if modifiers.contains(Modifiers::SHIFT) {
                Some(Message::FocusPrevious)
            } else {
                Some(Message::FocusNext)
            }
        }
        _ => None,
    }
}

fn tint_iced_window(window: &dyn window::Window) {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(win32) = handle.as_raw()
    {
        #[expect(
            clippy::as_conversions,
            reason = "Win32 HWND wraps an opaque pointer constructed from raw-window-handle NonZeroIsize"
        )]
        let hwnd = HWND(win32.hwnd.get() as *mut std::ffi::c_void);
        dark_mode::tint_window_chrome(hwnd);
    }
}

fn main_window_settings(icon_rgba: &(Vec<u8>, u32, u32)) -> window::Settings {
    window::Settings {
        size: Size::new(DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT),
        min_size: Some(Size::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)),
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
