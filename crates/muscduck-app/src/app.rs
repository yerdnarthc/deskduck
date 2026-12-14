//! Headless-first `iced::daemon` shell wired to `muscduck-audio`, the system
//! tray, single-instance handoff, Windows session-end shutdown, Win11 DWM
//! titlebar tinting, and the Gruvbox Dark tabbed UI.

use std::collections::{HashSet, VecDeque};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use iced::futures::Stream;
use iced::futures::channel::mpsc::UnboundedReceiver;
use iced::futures::stream;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::canvas::{
    self, Frame, Geometry, LineCap, Path as CanvasPath, Stroke, path as canvas_path,
};
use iced::widget::{
    Space, button, column, container, image, operation, row, scrollable, text, toggler,
};
use iced::window::raw_window_handle::RawWindowHandle;
use iced::{
    Alignment, Element, Length, Radians, Rectangle, Renderer, Size, Subscription, Task, Theme,
    mouse, widget, window,
};
use muscduck_audio::{
    AudioEvent, AudioSessionSnapshot, MeterDemand, SessionState, TargetSessionVolume, TargetVolume,
};
use muscduck_core::{
    AppSettings, DuckState, InstallMode, ProcessName, TriggerMode, UpdateManifest,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::{ProcessStatus::K32EmptyWorkingSet, Threading::GetCurrentProcess};

use crate::app_icons::AppIconCache;
use crate::compact_name::{Name, details};
use crate::controls::{
    ControlsViewState, DiscoveredApp, commit_target_input, discover_apps, percent_to_duck_factor,
    reveal_focus, snap_threshold_db, view_controls,
};
use crate::dark_mode;
use crate::focus_canvas::{self, Activation};
use crate::help::{HelpTopic, HelpViewState, UpdateCheckStatus, help_scroll_id, view_help};
use crate::log_view::{
    LogViewState, MAX_LOG_LINES, format_log_entry, local_time_hms, push_log_line, view_log,
};
use crate::page_scroll::PageScroll;
use crate::rotary_knob::Timing;
use crate::sessions::{
    SESSION_LIST, SessionLayout, SessionsViewState, apply_meter_updates, view_sessions,
};
use crate::shutdown::ShutdownCoordinator;
use crate::theme::{
    self, FONT_MONO_BOLD, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, TEXT_BASE, TEXT_SM, TEXT_XS,
    TabHighlight,
};
use crate::tray::{EnabledState, Tab, TrayAction, TrayController, decode_embedded_icon};
use crate::updater::{
    AutoCheckState, CheckSource, DownloadStart, PendingLaunch, UpdateChecker, UpdateEvent,
    open_url_in_browser, replace_portable_exe, spawn_silent_installer,
};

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
    Update(UpdateEvent),
    SessionEnding,
}

/// Messages handled by [`MuscDuckApp::update`].
#[derive(Debug, Clone)]
pub(crate) enum Message {
    Daemon(DaemonEvent),
    WindowCloseRequested(window::Id),
    WindowClosed(window::Id),
    WindowResized(window::Id, Size),
    ToggleSessionDetails,
    ScrollPage(PageScroll, widget::Id),
    SelectHelpTopic(HelpTopic),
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
    DragTiming(Timing, u32),
    SetTiming(Timing, u32),
    PersistSettings,
    ToggleLogAutoScroll(bool),
    ClearLog,
    ToggleCheckForUpdates(bool),
    CheckForUpdatesNow,
    InstallUpdate,
    OpenReleaseNotes,
    DismissUpdateBanner,
    CloseOverlays,
    FocusNext,
    FocusPrevious,
}

/// Whether the main UI window is currently open (avoids bare `bool` parameters).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowPresence {
    Open,
    Closed,
}

/// Computes whether live 10 Hz peak-meter polling is demanded by the UI.
pub(crate) const fn compute_meter_demand(window: WindowPresence, active_tab: Tab) -> MeterDemand {
    match (window, active_tab) {
        (WindowPresence::Open, Tab::Sessions) => MeterDemand::Active,
        _ => MeterDemand::Idle,
    }
}

/// Initial runtime dependencies handed to [`MuscDuckApp::boot`].
pub(crate) struct BootConfig {
    pub(crate) settings: AppSettings,
    pub(crate) coordinator: Arc<ShutdownCoordinator>,
    pub(crate) updater: UpdateChecker,
    pub(crate) pending_launch: Arc<Mutex<Option<PendingLaunch>>>,
    pub(crate) session_hwnd: HWND,
}

/// Registers the single-consumer daemon event receiver before starting `iced::daemon`.
pub(crate) fn install_daemon_receiver(rx: UnboundedReceiver<DaemonEvent>) {
    let _ = DAEMON_RX.set(Mutex::new(Some(rx)));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BannerVisibility {
    Visible,
    Dismissed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReleasePageAction {
    Install,
    Notes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum UpdateDownloadState {
    Idle,
    Downloading { downloaded: u64, total: Option<u64> },
    Verifying,
    Installing,
    Failed(String),
}

/// Headless-first `iced::daemon` application state.
pub(crate) struct MuscDuckApp {
    settings: AppSettings,
    duck_state: DuckState,
    reason: String,
    target_volume: TargetVolume,
    target_session_volumes: Vec<TargetSessionVolume>,
    device_name: String,
    sessions: Vec<AudioSessionSnapshot>,
    active_triggers: HashSet<ProcessName>,
    discovered_apps: Vec<DiscoveredApp>,
    log_lines: VecDeque<String>,
    log_auto_scroll: bool,
    log_scroll_id: widget::Id,
    icon_cache: AppIconCache,
    target_input: String,
    target_picker_open: bool,
    active_tab: Tab,
    help_topic: HelpTopic,
    meter_demand: MeterDemand,
    main_window: Option<window::Id>,
    window_width: f32,
    session_details: bool,
    tray: Option<TrayController>,
    coordinator: Arc<ShutdownCoordinator>,
    updater: UpdateChecker,
    pending_launch: Arc<Mutex<Option<PendingLaunch>>>,
    available_update: Option<UpdateManifest>,
    update_banner: BannerVisibility,
    update_status: UpdateCheckStatus,
    download_state: UpdateDownloadState,
    icon_rgba: Arc<(Vec<u8>, u32, u32)>,
    logo_handle: image::Handle,
    theme: Theme,
}

impl MuscDuckApp {
    fn select_help_topic(&mut self, topic: HelpTopic) -> Task<Message> {
        self.help_topic = topic;
        operation::snap_to(help_scroll_id(), scrollable::RelativeOffset::START)
    }

    fn select_tab(&mut self, tab: Tab) -> Task<Message> {
        self.active_tab = tab;
        self.target_picker_open = false;
        self.sync_meter_demand();
        self.snap_log_if_needed()
    }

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
            target_volume: TargetVolume::Checking,
            target_session_volumes: Vec::new(),
            device_name: String::new(),
            sessions: Vec::new(),
            active_triggers: HashSet::new(),
            discovered_apps: Vec::new(),
            log_lines: VecDeque::new(),
            log_auto_scroll: true,
            log_scroll_id: widget::Id::new("log-scrollable"),
            icon_cache: AppIconCache::default(),
            target_input,
            target_picker_open: false,
            active_tab: Tab::Controls,
            help_topic: HelpTopic::default(),
            meter_demand: MeterDemand::Idle,
            main_window: Some(id),
            window_width: DEFAULT_WINDOW_WIDTH,
            session_details: false,
            tray,
            coordinator: config.coordinator,
            updater: config.updater,
            pending_launch: config.pending_launch,
            available_update: None,
            update_banner: BannerVisibility::Visible,
            update_status: UpdateCheckStatus::Idle,
            download_state: UpdateDownloadState::Idle,
            icon_rgba,
            logo_handle,
            theme: theme::gruvbox_theme(),
        };

        (app, tint_task)
    }

    #[expect(
        clippy::unused_self,
        reason = "iced::daemon::title requires fn(&State, window::Id) -> String"
    )]
    pub(crate) fn title(&self, _window: window::Id) -> String {
        "MuscDuck".to_owned()
    }

    pub(crate) fn theme(&self, _window: window::Id) -> Theme {
        self.theme.clone()
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowCloseRequested(id) => self.handle_window_close_requested(id),
            Message::WindowResized(id, size) => self.handle_window_resize(id, size),
            Message::ScrollPage(scroll, id) => scroll.task(id),
            Message::SelectHelpTopic(topic) => self.select_help_topic(topic),
            Message::ToggleSessionDetails => {
                self.session_details = !self.session_details;
                Task::none()
            }
            Message::WindowClosed(id) => self.handle_window_closed(id),
            Message::Daemon(event) => self.handle_daemon_event(event),
            Message::SelectTab(tab) => self.select_tab(tab),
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
            Message::DragTiming(timing, ms) | Message::SetTiming(timing, ms) => {
                *timing.setting(&mut self.settings) = ms;
                self.apply_settings_live();
                if matches!(message, Message::SetTiming(..)) {
                    self.persist_settings();
                }
                Task::none()
            }
            Message::PersistSettings => {
                self.persist_settings();
                Task::none()
            }
            Message::ToggleLogAutoScroll(enabled) => {
                self.log_auto_scroll = enabled;
                self.snap_log_if_needed()
            }
            Message::ClearLog => {
                self.log_lines.clear();
                Task::none()
            }
            Message::ToggleCheckForUpdates(enabled) => {
                self.set_check_for_updates(AutoCheckState::from(enabled))
            }
            Message::CheckForUpdatesNow => self.trigger_manual_update_check(),
            Message::InstallUpdate => self.start_update_download(),
            Message::OpenReleaseNotes => self.open_update_release_page(ReleasePageAction::Notes),
            Message::DismissUpdateBanner => self.dismiss_update_banner(),
            Message::CloseOverlays => self.close_overlays(),
            Message::FocusNext => operation::focus_next().chain(reveal_focus()),
            Message::FocusPrevious => operation::focus_previous().chain(reveal_focus()),
        }
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(daemon_event_stream).map(Message::Daemon),
            window::close_requests().map(Message::WindowCloseRequested),
            window::resize_events().map(|(id, size)| Message::WindowResized(id, size)),
            window::close_events().map(Message::WindowClosed),
            keyboard::listen()
                .with(self.active_tab)
                .filter_map(handle_keyboard_event),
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
                    active_triggers: &self.active_triggers,
                    target_volume: self.target_volume,
                    discovered_apps: &self.discovered_apps,
                    icon_cache: &self.icon_cache,
                    target_input: &self.target_input,
                    target_picker_open: self.target_picker_open,
                };
                view_controls(&view_state)
            }
            Tab::Sessions => {
                let view_state = SessionsViewState {
                    session_volumes: &self.target_session_volumes,
                    layout: if self.session_details {
                        SessionLayout::Details
                    } else {
                        SessionLayout::for_width(self.window_width)
                    },
                    sessions: &self.sessions,
                    settings: &self.settings,
                    active_triggers: &self.active_triggers,
                    target_volume: self.target_volume,
                    duck_state: self.duck_state,
                    reason: &self.reason,
                    icon_cache: &self.icon_cache,
                };
                view_sessions(&view_state)
            }
            Tab::Log => {
                let view_state = LogViewState {
                    lines: &self.log_lines,
                    auto_scroll: self.log_auto_scroll,
                    scroll_id: &self.log_scroll_id,
                };
                view_log(&view_state)
            }
            Tab::Help => {
                let view_state = HelpViewState {
                    active: self.help_topic,
                    check_for_updates: self.settings.check_for_updates,
                    update_status: &self.update_status,
                };
                view_help(&view_state)
            }
        };

        let mut root = column![header, tab_bar]
            .width(Length::Fill)
            .height(Length::Fill);
        if let Some(manifest) = self
            .available_update
            .as_ref()
            .filter(|_| self.update_banner == BannerVisibility::Visible)
        {
            root = root.push(view_update_banner(
                manifest,
                &self.download_state,
                self.window_width,
            ));
        }
        root = root.push(body);

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_header(&self) -> Element<'_, Message> {
        let logo = image(self.logo_handle.clone()).width(32.0).height(32.0);
        let device = self.device_name.trim();
        let output = if device.is_empty() {
            Name::Output("Detecting output...".to_owned()).view()
        } else {
            details(Name::Output(device.to_owned()).view(), device.to_owned())
        };

        let identity = column![text("MuscDuck").font(FONT_UI_BOLD).size(TEXT_BASE), output]
            .width(Length::Fill);
        let power = toggler(self.settings.enabled)
            .label(if self.settings.enabled {
                "Auto ducking on"
            } else {
                "Auto ducking off"
            })
            .font(FONT_UI_BOLD)
            .text_size(TEXT_BASE)
            // Reserve both label widths so toggling cannot shift the switch or reflow the device.
            .width(192.0)
            .size(32.0)
            .spacing(SP_2)
            .on_toggle(|_| Message::ToggleEnabled)
            .style(theme::power_toggler);
        let power = crate::power_switch::focusable(power.into());
        let header_row = row![logo, identity, power]
            .spacing(SP_3)
            .align_y(Alignment::Center);
        container(header_row)
            .width(Length::Fill)
            .padding(iced::Padding::from([SP_1, SP_4]).right(SP_3))
            .style(theme::header_bar_container)
            .into()
    }

    fn view_tab_bar(&self) -> Element<'_, Message> {
        let active_sessions = self
            .sessions
            .iter()
            .filter(|s| s.state != SessionState::Expired)
            .count();
        let sessions_label = format!("Sessions ({active_sessions})");
        let log_label = format!("Log ({})", self.log_lines.len());

        let tabs = row![
            tab_button("Controls".to_owned(), Tab::Controls, self.active_tab),
            tab_button(sessions_label, Tab::Sessions, self.active_tab),
            tab_button(log_label, Tab::Log, self.active_tab),
            Space::new().width(Length::Fill),
            tab_button("Help".to_owned(), Tab::Help, self.active_tab),
        ]
        .spacing(SP_1)
        .align_y(Alignment::Center);
        container(tabs)
            .width(Length::Fill)
            .padding([SP_2, SP_4])
            .style(theme::header_bar_container)
            .into()
    }

    fn handle_window_close_requested(&mut self, id: window::Id) -> Task<Message> {
        if let Some(tray) = self.tray.as_mut() {
            tray.notify_hidden_to_tray();
            self.main_window = None;
            self.target_picker_open = false;
            self.sync_meter_demand();
            window::close(id)
        } else {
            self.exit_cleanly()
        }
    }

    fn handle_window_resize(&mut self, id: window::Id, size: Size) -> Task<Message> {
        if self.main_window == Some(id) {
            self.window_width = size.width;
        }
        Task::none()
    }

    fn handle_window_closed(&mut self, id: window::Id) -> Task<Message> {
        if self.main_window == Some(id) {
            self.main_window = None;
            self.target_picker_open = false;
            self.sync_meter_demand();
        }
        // A second launch can reopen the window before the close event arrives.
        if self.main_window.is_none() {
            trim_tray_working_set();
        }
        Task::none()
    }

    fn dismiss_update_banner(&mut self) -> Task<Message> {
        self.update_banner = BannerVisibility::Dismissed;
        Task::none()
    }

    fn close_overlays(&mut self) -> Task<Message> {
        self.session_details = false;
        self.target_picker_open = false;
        Task::none()
    }

    fn handle_daemon_event(&mut self, event: DaemonEvent) -> Task<Message> {
        match event {
            DaemonEvent::ShowWindow => self.open_or_focus_window(),
            DaemonEvent::TrayAction(action) => self.handle_tray_action(action),
            DaemonEvent::SessionEnding => self.exit_cleanly(),
            DaemonEvent::Audio(audio) => self.handle_audio_event(audio),
            DaemonEvent::Update(update) => self.handle_update_event(update),
        }
    }

    fn handle_tray_action(&mut self, action: TrayAction) -> Task<Message> {
        match action {
            TrayAction::Open => self.open_or_focus_window(),
            TrayAction::UpdateAvailable => {
                self.update_banner = BannerVisibility::Visible;
                self.open_or_focus_window()
            }
            TrayAction::ShowTab(tab) => {
                self.active_tab = tab;
                self.target_picker_open = false;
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

    fn set_check_for_updates(&mut self, state: AutoCheckState) -> Task<Message> {
        let enabled = state == AutoCheckState::Enabled;
        if self.settings.check_for_updates != enabled {
            self.settings.check_for_updates = enabled;
            self.persist_settings();
            self.updater.set_auto_check(state);
            self.push_log(if enabled {
                "updater: automatic update checks enabled"
            } else {
                "updater: automatic update checks disabled"
            });
        }
        Task::none()
    }

    fn trigger_manual_update_check(&mut self) -> Task<Message> {
        if !matches!(self.update_status, UpdateCheckStatus::Checking) {
            self.update_status = UpdateCheckStatus::Checking;
            self.updater.check_now();
            self.push_log("updater: checking for updates");
        }
        Task::none()
    }

    fn start_update_download(&mut self) -> Task<Message> {
        if matches!(
            self.download_state,
            UpdateDownloadState::Downloading { .. }
                | UpdateDownloadState::Verifying
                | UpdateDownloadState::Installing
        ) {
            return Task::none();
        }
        let Some(manifest) = self.available_update.clone() else {
            return Task::none();
        };
        let version = manifest.version.clone();
        if self.updater.start_download(manifest) == DownloadStart::Started {
            self.download_state = UpdateDownloadState::Downloading {
                downloaded: 0,
                total: None,
            };
            self.update_banner = BannerVisibility::Visible;
            self.push_log(&format!("updater: downloading update v{version}"));
            return self.snap_log_if_needed();
        }
        Task::none()
    }

    fn open_update_release_page(&mut self, action: ReleasePageAction) -> Task<Message> {
        let log_msg =
            self.available_update.as_ref().and_then(|manifest| {
                match open_url_in_browser(&manifest.release_url) {
                    Ok(()) if action == ReleasePageAction::Install => Some(format!(
                        "updater: opening release page for v{}",
                        manifest.version
                    )),
                    Ok(()) => None,
                    Err(err) => Some(format!("updater: failed to open release page: {err}")),
                }
            });
        if let Some(msg) = log_msg {
            self.push_log(&msg);
            return self.snap_log_if_needed();
        }
        Task::none()
    }

    fn handle_update_event(&mut self, event: UpdateEvent) -> Task<Message> {
        match event {
            UpdateEvent::Available { manifest, source } => {
                self.push_log(&format!("updater: update available v{}", manifest.version));
                let is_new_version = self.available_update.as_ref().map(|m| m.version.as_str())
                    != Some(manifest.version.as_str());
                if source == CheckSource::Manual || is_new_version {
                    self.update_banner = BannerVisibility::Visible;
                }
                if is_new_version {
                    self.download_state = UpdateDownloadState::Idle;
                }
                if let Some(tray) = self.tray.as_mut() {
                    tray.set_available_update(Some(&manifest.version));
                }
                self.update_status = UpdateCheckStatus::Available(manifest.version.clone());
                self.available_update = Some(*manifest);
            }
            UpdateEvent::UpToDate { source } => {
                self.available_update = None;
                self.download_state = UpdateDownloadState::Idle;
                if let Some(tray) = self.tray.as_mut() {
                    tray.set_available_update(None);
                }
                match source {
                    CheckSource::Manual => {
                        self.update_status = UpdateCheckStatus::UpToDate;
                        self.push_log("updater: up to date");
                    }
                    CheckSource::Background => {
                        self.update_status = UpdateCheckStatus::Idle;
                    }
                }
            }
            UpdateEvent::Failed {
                user_message,
                detail,
                source,
            } => {
                self.push_log(&format!("updater: check failed: {detail}"));
                if source == CheckSource::Manual {
                    self.update_status = UpdateCheckStatus::Error(user_message);
                }
            }
            UpdateEvent::DownloadProgress { downloaded, total } => {
                self.download_state = UpdateDownloadState::Downloading { downloaded, total };
            }
            UpdateEvent::DownloadVerifying => {
                self.download_state = UpdateDownloadState::Verifying;
                self.push_log("updater: verifying downloaded update");
            }
            UpdateEvent::DownloadReady {
                path,
                version,
                mode,
            } => {
                self.push_log(&format!(
                    "updater: verified update v{version} ({mode:?}) at {}",
                    path.display()
                ));
                return self.handoff_verified_update(&path, &version, mode);
            }
            UpdateEvent::DownloadFailed {
                user_message,
                detail,
            } => {
                self.push_log(&format!("updater: download failed: {detail}"));
                self.download_state = UpdateDownloadState::Failed(user_message);
                self.update_banner = BannerVisibility::Visible;
            }
        }
        self.snap_log_if_needed()
    }

    fn handoff_verified_update(
        &mut self,
        verified_path: &Path,
        version: &str,
        mode: InstallMode,
    ) -> Task<Message> {
        let release_url = self
            .available_update
            .as_ref()
            .map(|m| m.release_url.clone())
            .unwrap_or_default();

        match mode {
            InstallMode::Installed => {
                self.coordinator.shutdown_audio();
                match spawn_silent_installer(verified_path) {
                    Ok(()) => {
                        self.push_log(&format!(
                            "updater: launched silent installer for v{version}"
                        ));
                        self.download_state = UpdateDownloadState::Installing;
                        self.snap_log_if_needed()
                    }
                    Err(detail) => {
                        self.push_log(&format!("updater: {detail}"));
                        let opened =
                            !release_url.is_empty() && open_url_in_browser(&release_url).is_ok();
                        let msg = if opened {
                            "Could not launch installer. Opened release page."
                        } else {
                            "Could not launch installer. See Log for details."
                        };
                        self.download_state = UpdateDownloadState::Failed(msg.to_owned());
                        self.update_banner = BannerVisibility::Visible;
                        self.snap_log_if_needed()
                    }
                }
            }
            InstallMode::Portable => {
                let swap_result = std::env::current_exe()
                    .map_err(|err| format!("failed to resolve current executable: {err}"))
                    .and_then(|current_exe| replace_portable_exe(&current_exe, verified_path));
                match swap_result {
                    Ok(exe_path) => {
                        self.push_log(&format!("updater: relaunching portable build v{version}"));
                        if let Ok(mut guard) = self.pending_launch.lock() {
                            *guard = Some(PendingLaunch::Portable {
                                exe_path,
                                release_url,
                            });
                        }
                        self.exit_cleanly()
                    }
                    Err(detail) => {
                        self.push_log(&format!("updater: portable self-replace failed: {detail}"));
                        let opened = if release_url.is_empty() {
                            false
                        } else {
                            match open_url_in_browser(&release_url) {
                                Ok(()) => true,
                                Err(err) => {
                                    self.push_log(&format!(
                                        "updater: failed to open release page: {err}"
                                    ));
                                    false
                                }
                            }
                        };
                        let msg = if opened {
                            "Could not replace portable executable. Opened release page."
                        } else {
                            "Could not replace portable executable. See Log for details."
                        };
                        self.download_state = UpdateDownloadState::Failed(msg.to_owned());
                        self.update_banner = BannerVisibility::Visible;
                        self.snap_log_if_needed()
                    }
                }
            }
        }
    }

    fn handle_audio_event(&mut self, event: AudioEvent) -> Task<Message> {
        match event {
            AudioEvent::TargetVolumeChanged {
                target,
                volume,
                sessions,
            } => {
                if target == self.settings.target_process_name {
                    self.target_volume = volume;
                    self.target_session_volumes = sessions;
                }
            }
            AudioEvent::StateChanged {
                state,
                reason,
                active_triggers,
                ..
            } => {
                self.duck_state = state;
                self.reason = reason;
                self.active_triggers = active_triggers.into_iter().collect();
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
                self.sessions = sessions;
                self.sync_session_icons();
            }
            AudioEvent::MetersUpdated { levels } => {
                apply_meter_updates(&mut self.sessions, &levels);
            }
            AudioEvent::PersistSettings(updated) => {
                let target_changed =
                    self.settings.target_process_name != updated.target_process_name;
                self.settings = updated;
                if target_changed {
                    self.target_volume = TargetVolume::Checking;
                    self.target_session_volumes.clear();
                    self.target_input = self.settings.target_process_name.as_str().to_owned();
                }
                if let Some(tray) = self.tray.as_mut() {
                    tray.set_enabled(EnabledState::from(self.settings.enabled));
                }
            }
            AudioEvent::Log(line) => {
                self.push_log(&line);
                return self.snap_log_if_needed();
            }
            _ => {}
        }
        Task::none()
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
        if apply_target_selection(
            &mut self.settings.target_process_name,
            &mut self.target_input,
            process_name,
        ) {
            self.target_volume = TargetVolume::Checking;
            self.target_session_volumes.clear();
            self.persist_and_apply_settings();
        }
    }

    fn apply_settings_live(&mut self) {
        self.settings.normalize();
        self.coordinator.update_settings(self.settings.clone());
    }

    fn persist_settings(&mut self) {
        if let Err(err) = self.settings.save_default() {
            self.push_log(&format!("settings: failed to save ({err})"));
        }
    }

    fn persist_and_apply_settings(&mut self) {
        self.apply_settings_live();
        self.persist_settings();
    }

    fn push_log(&mut self, line: &str) {
        let (h, m, s) = local_time_hms();
        let formatted = format_log_entry(h, m, s, line);
        push_log_line(&mut self.log_lines, formatted, MAX_LOG_LINES);
    }

    fn snap_log_if_needed(&self) -> Task<Message> {
        if self.log_auto_scroll && self.main_window.is_some() && self.active_tab == Tab::Log {
            operation::snap_to(self.log_scroll_id.clone(), scrollable::RelativeOffset::END)
        } else {
            Task::none()
        }
    }

    fn open_or_focus_window(&mut self) -> Task<Message> {
        if let Some(id) = self.main_window {
            Task::batch([
                window::minimize(id, false),
                window::gain_focus(id),
                self.snap_log_if_needed(),
            ])
        } else {
            let (id, open_task) = window::open(main_window_settings(&self.icon_rgba));
            self.main_window = Some(id);
            self.window_width = DEFAULT_WINDOW_WIDTH;
            self.sync_session_icons();
            self.sync_meter_demand();
            open_task
                .then(|opened_id| window::run(opened_id, tint_iced_window))
                .discard()
                .chain(self.snap_log_if_needed())
        }
    }

    fn sync_session_icons(&mut self) {
        self.icon_cache
            .retain_paths(self.sessions.iter().filter_map(|s| s.exe_path.as_deref()));
        if self.main_window.is_some() {
            for session in &self.sessions {
                if let Some(path) = session.exe_path.as_deref() {
                    let _ = self.icon_cache.get_or_load(path);
                }
            }
        }
    }

    fn sync_meter_demand(&mut self) {
        let presence = if self.main_window.is_some() {
            WindowPresence::Open
        } else {
            WindowPresence::Closed
        };
        let next = compute_meter_demand(presence, self.active_tab);
        if next != self.meter_demand {
            self.meter_demand = next;
            self.coordinator.set_meter_demand(next);
        }
    }

    fn toggle_enabled(&mut self) {
        self.settings.enabled = !self.settings.enabled;
        self.persist_and_apply_settings();
        if let Some(tray) = self.tray.as_mut() {
            tray.set_enabled(EnabledState::from(self.settings.enabled));
        }
    }

    fn exit_cleanly(&mut self) -> Task<Message> {
        // Drop tray icon immediately so no ghost icon lingers in the notification area.
        let _ = self.tray.take();
        self.updater.shutdown();
        self.coordinator.shutdown_audio();
        iced::exit()
    }
}

/// Let Windows reclaim cold UI pages once after the last surface is gone.
fn trim_tray_working_set() {
    // SAFETY: The current process pseudo-handle needs no cleanup.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: The handle identifies this live process. Trimming is best effort
    // and does not invalidate any allocations.
    let _ = unsafe { K32EmptyWorkingSet(process) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UpdateBannerLayout {
    Inline,
    Stacked,
}

impl UpdateBannerLayout {
    const INLINE_MIN_WIDTH: f32 = 580.0;

    fn for_width(window_width: f32) -> Self {
        if window_width >= Self::INLINE_MIN_WIDTH {
            Self::Inline
        } else {
            Self::Stacked
        }
    }
}

fn download_progress_fraction(downloaded: u64, total: Option<u64>) -> f32 {
    let Some(total) = total.filter(|&t| t > 0) else {
        return 0.0;
    };
    let permille = (downloaded.saturating_mul(1000) / total).min(1000);
    f32::from(u16::try_from(permille).unwrap_or(1000)) / 1000.0
}

struct CircularProgress {
    fraction: f32,
}

impl canvas::Program<Message> for CircularProgress {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = frame.center();
        let radius = (bounds.width.min(bounds.height) * 0.5 - 1.5).max(1.0);
        let track = CanvasPath::circle(center, radius);
        frame.stroke(
            &track,
            Stroke::default()
                .with_color(theme::BORDER_COLOR)
                .with_width(2.2),
        );
        if self.fraction >= 0.999 {
            frame.stroke(
                &track,
                Stroke::default().with_color(theme::ACCENT).with_width(2.2),
            );
        } else if self.fraction > 0.0 {
            let sweep = self.fraction.clamp(0.0, 1.0) * TAU;
            let arc = CanvasPath::new(|p| {
                p.arc(canvas_path::Arc {
                    center,
                    radius,
                    start_angle: Radians(-FRAC_PI_2),
                    end_angle: Radians(-FRAC_PI_2 + sweep),
                });
            });
            frame.stroke(
                &arc,
                Stroke::default()
                    .with_color(theme::ACCENT)
                    .with_width(2.2)
                    .with_line_cap(LineCap::Round),
            );
        }
        vec![frame.into_geometry()]
    }
}

fn circular_progress(fraction: f32) -> Element<'static, Message> {
    iced::widget::canvas(CircularProgress {
        fraction: fraction.clamp(0.0, 1.0),
    })
    .width(16.0)
    .height(16.0)
    .into()
}

fn format_download_progress(downloaded: u64, total: Option<u64>) -> String {
    if let Some(total) = total.filter(|&t| t > 0) {
        let pct = downloaded.saturating_mul(100) / total;
        format!("{}%", pct.min(100))
    } else {
        let tenths_mb = downloaded.saturating_mul(10) / (1024 * 1024);
        format!("{}.{} MB", tenths_mb / 10, tenths_mb % 10)
    }
}

fn view_update_banner_heading<'a>(
    manifest: &'a UpdateManifest,
    download_state: &'a UpdateDownloadState,
) -> Element<'a, Message> {
    match download_state {
        UpdateDownloadState::Downloading { .. } => {
            let title = text("Downloading")
                .font(FONT_UI_BOLD)
                .size(TEXT_SM)
                .wrapping(text::Wrapping::None);
            let version = text(format!("v{}", manifest.version))
                .font(FONT_MONO_BOLD)
                .size(TEXT_SM)
                .style(theme::accent_text)
                .wrapping(text::Wrapping::None);
            row![title, version]
                .spacing(SP_2)
                .align_y(Alignment::Center)
                .into()
        }
        UpdateDownloadState::Verifying => {
            let title = text("Verifying")
                .font(FONT_UI_BOLD)
                .size(TEXT_SM)
                .wrapping(text::Wrapping::None);
            let version = text(format!("v{}...", manifest.version))
                .font(FONT_MONO_BOLD)
                .size(TEXT_SM)
                .style(theme::accent_text)
                .wrapping(text::Wrapping::None);
            row![title, version]
                .spacing(SP_2)
                .align_y(Alignment::Center)
                .into()
        }
        UpdateDownloadState::Installing => {
            let title = text("Installing")
                .font(FONT_UI_BOLD)
                .size(TEXT_SM)
                .wrapping(text::Wrapping::None);
            let version = text(format!("v{}...", manifest.version))
                .font(FONT_MONO_BOLD)
                .size(TEXT_SM)
                .style(theme::accent_text)
                .wrapping(text::Wrapping::None);
            row![title, version]
                .spacing(SP_2)
                .align_y(Alignment::Center)
                .into()
        }
        UpdateDownloadState::Idle | UpdateDownloadState::Failed(_) => {
            let title = text("Update available")
                .font(FONT_UI_BOLD)
                .size(TEXT_SM)
                .wrapping(text::Wrapping::None);
            let version = text(format!("v{}", manifest.version))
                .font(FONT_MONO_BOLD)
                .size(TEXT_SM)
                .style(theme::accent_text)
                .wrapping(text::Wrapping::None);
            row![title, version]
                .spacing(SP_2)
                .align_y(Alignment::Center)
                .into()
        }
    }
}

fn view_update_install_button(download_state: &UpdateDownloadState) -> Element<'static, Message> {
    match download_state {
        UpdateDownloadState::Downloading { downloaded, total } => button(
            row![
                circular_progress(download_progress_fraction(*downloaded, *total)),
                text(format_download_progress(*downloaded, *total))
                    .font(FONT_MONO_BOLD)
                    .size(TEXT_SM)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(SP_2)
            .align_y(Alignment::Center),
        )
        .padding([SP_1, SP_3])
        .style(theme::progress_button)
        .into(),
        UpdateDownloadState::Verifying => button(
            row![
                circular_progress(1.0),
                text("Verifying...")
                    .font(FONT_UI_BOLD)
                    .size(TEXT_SM)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(SP_2)
            .align_y(Alignment::Center),
        )
        .padding([SP_1, SP_3])
        .style(theme::progress_button)
        .into(),
        UpdateDownloadState::Installing => button(
            row![
                circular_progress(1.0),
                text("Installing...")
                    .font(FONT_UI_BOLD)
                    .size(TEXT_SM)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(SP_2)
            .align_y(Alignment::Center),
        )
        .padding([SP_1, SP_3])
        .style(theme::progress_button)
        .into(),
        UpdateDownloadState::Idle | UpdateDownloadState::Failed(_) => focus_canvas::action(
            button(
                text("Install Update")
                    .font(FONT_UI_BOLD)
                    .size(TEXT_SM)
                    .wrapping(text::Wrapping::None),
            )
            .padding([SP_1, SP_3])
            .style(theme::primary_button)
            .on_press(Message::InstallUpdate)
            .into(),
            Message::InstallUpdate,
            Activation::EnterOrSpace,
            0.0,
        ),
    }
}

fn view_update_banner<'a>(
    manifest: &'a UpdateManifest,
    download_state: &'a UpdateDownloadState,
    window_width: f32,
) -> Element<'a, Message> {
    let heading = view_update_banner_heading(manifest, download_state);
    let install = view_update_install_button(download_state);

    let notes = focus_canvas::action(
        button(
            text("Release Notes")
                .size(TEXT_SM)
                .wrapping(text::Wrapping::None),
        )
        .padding([SP_1, SP_2])
        .style(theme::dropdown_row_button)
        .on_press(Message::OpenReleaseNotes)
        .into(),
        Message::OpenReleaseNotes,
        Activation::EnterOrSpace,
        0.0,
    );

    let dismiss = focus_canvas::action(
        button(text("Dismiss").size(TEXT_XS).wrapping(text::Wrapping::None))
            .padding([SP_1, SP_2])
            .style(theme::ghost_button)
            .on_press(Message::DismissUpdateBanner)
            .into(),
        Message::DismissUpdateBanner,
        Activation::EnterOrSpace,
        0.0,
    );

    let main_row: Element<'a, Message> = match UpdateBannerLayout::for_width(window_width) {
        UpdateBannerLayout::Inline => row![
            heading,
            Space::new().width(Length::Fill),
            install,
            notes,
            dismiss,
        ]
        .spacing(SP_2)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into(),
        UpdateBannerLayout::Stacked => {
            let top_row = row![heading, Space::new().width(Length::Fill), dismiss]
                .spacing(SP_2)
                .align_y(Alignment::Center)
                .width(Length::Fill);
            let actions_row = row![install, notes]
                .spacing(SP_2)
                .align_y(Alignment::Center);
            column![top_row, actions_row]
                .spacing(SP_2)
                .width(Length::Fill)
                .into()
        }
    };

    let content: Element<'a, Message> = if let UpdateDownloadState::Failed(err) = download_state {
        column![
            main_row,
            text(err.as_str()).size(TEXT_XS).style(theme::danger_text),
        ]
        .spacing(SP_1)
        .width(Length::Fill)
        .into()
    } else {
        main_row
    };

    container(content)
        .width(Length::Fill)
        .padding([SP_2, SP_4])
        .style(theme::update_banner_container)
        .into()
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

fn apply_target_selection(
    current: &mut ProcessName,
    input: &mut String,
    selected: ProcessName,
) -> bool {
    let changed = *current != selected;
    if changed {
        *current = selected;
    }
    // Process identity ignores case, but the editor compares the displayed spelling.
    current.as_str().clone_into(input);
    changed
}

fn handle_keyboard_event((active, event): (Tab, keyboard::Event)) -> Option<Message> {
    let keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat,
        ..
    } = event
    else {
        return None;
    };
    match key {
        Key::Character(c) if active == Tab::Help && modifiers == Modifiers::CTRL && !repeat => {
            HelpTopic::from_shortcut(c.as_str()).map(Message::SelectHelpTopic)
        }
        Key::Character(c)
            if active == Tab::Sessions
                && modifiers == Modifiers::CTRL
                && !repeat
                && c.as_str().eq_ignore_ascii_case("i") =>
        {
            Some(Message::ToggleSessionDetails)
        }
        Key::Named(Named::Escape) => Some(Message::CloseOverlays),
        Key::Named(Named::Tab) => Some(tab_action(active, modifiers)),
        Key::Named(named) if modifiers.is_empty() => {
            let id = match active {
                Tab::Help => help_scroll_id(),
                Tab::Sessions => widget::Id::new(SESSION_LIST),
                _ => return None,
            };
            PageScroll::from_key(named).map(|scroll| Message::ScrollPage(scroll, id))
        }
        _ => None,
    }
}

fn tab_action(active: Tab, modifiers: Modifiers) -> Message {
    let reverse = modifiers.contains(Modifiers::SHIFT);
    if !modifiers.contains(Modifiers::CTRL) {
        return if reverse {
            Message::FocusPrevious
        } else {
            Message::FocusNext
        };
    }
    Message::SelectTab(match (active, reverse) {
        (Tab::Controls, false) | (Tab::Log, true) => Tab::Sessions,
        (Tab::Sessions, false) | (Tab::Help, true) => Tab::Log,
        (Tab::Log, false) | (Tab::Controls, true) => Tab::Help,
        (Tab::Help, false) | (Tab::Sessions, true) => Tab::Controls,
    })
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

#[cfg(test)]
mod tests {
    use muscduck_audio::MeterDemand;

    use super::{WindowPresence, compute_meter_demand};
    use crate::tray::Tab;

    #[test]
    fn applying_or_picking_the_same_target_restores_its_saved_spelling() {
        use super::{ProcessName, apply_target_selection, commit_target_input};
        let mut current = commit_target_input("Spotify");
        let mut input = "spotify".to_owned();
        let typed = commit_target_input(&input);
        let picked = ProcessName::new("SPOTIFY.exe").expect("valid picker name");
        for selection in [typed, picked] {
            assert!(!apply_target_selection(&mut current, &mut input, selection));
            assert_eq!(input, "Spotify");
            assert_eq!(current.as_str(), input);
        }
        assert!(apply_target_selection(
            &mut current,
            &mut input,
            commit_target_input("Music.exe")
        ));
        assert_eq!(current.as_str(), "Music");
        assert_eq!(input, "Music");
    }

    #[test]
    fn tab_shortcuts_wrap_in_navigation_order() {
        use super::{Message, Modifiers, tab_action};
        for (from, to) in [
            (Tab::Controls, Tab::Sessions),
            (Tab::Sessions, Tab::Log),
            (Tab::Log, Tab::Help),
            (Tab::Help, Tab::Controls),
        ] {
            assert!(
                matches!(tab_action(from, Modifiers::CTRL), Message::SelectTab(tab) if tab == to)
            );
            assert!(
                matches!(tab_action(to, Modifiers::CTRL | Modifiers::SHIFT), Message::SelectTab(tab) if tab == from)
            );
        }
        assert!(matches!(
            tab_action(Tab::Controls, Modifiers::empty()),
            Message::FocusNext
        ));
        assert!(matches!(
            tab_action(Tab::Controls, Modifiers::SHIFT),
            Message::FocusPrevious
        ));
    }

    #[test]
    fn meter_demand_is_active_only_when_window_open_on_sessions_tab() {
        assert_eq!(
            compute_meter_demand(WindowPresence::Open, Tab::Sessions),
            MeterDemand::Active,
            "open window on Sessions tab must enable 10 Hz meter polling"
        );
        for tab in [Tab::Controls, Tab::Log, Tab::Help] {
            assert_eq!(
                compute_meter_demand(WindowPresence::Open, tab),
                MeterDemand::Idle,
                "open window on {tab:?} must disable meter demand"
            );
        }
        for tab in [Tab::Controls, Tab::Sessions, Tab::Log, Tab::Help] {
            assert_eq!(
                compute_meter_demand(WindowPresence::Closed, tab),
                MeterDemand::Idle,
                "closed window on {tab:?} must disable meter demand"
            );
        }
    }

    #[test]
    fn update_banner_stacks_below_inline_width() {
        assert_eq!(
            super::UpdateBannerLayout::for_width(380.0),
            super::UpdateBannerLayout::Stacked
        );
        assert_eq!(
            super::UpdateBannerLayout::for_width(520.0),
            super::UpdateBannerLayout::Stacked
        );
        assert_eq!(
            super::UpdateBannerLayout::for_width(580.0),
            super::UpdateBannerLayout::Inline
        );
    }

    #[test]
    fn format_download_progress_renders_percent_or_megabytes() {
        assert_eq!(super::format_download_progress(50, Some(100)), "50%");
        assert_eq!(super::format_download_progress(150, Some(100)), "100%");
        assert_eq!(super::format_download_progress(1_572_864, None), "1.5 MB");
        assert_eq!(super::format_download_progress(0, Some(0)), "0.0 MB");
    }

    #[test]
    fn download_progress_fraction_clamps_to_unit_interval() {
        assert!((super::download_progress_fraction(0, Some(100)) - 0.0).abs() < f32::EPSILON);
        assert!((super::download_progress_fraction(50, Some(100)) - 0.5).abs() < f32::EPSILON);
        assert!((super::download_progress_fraction(200, Some(100)) - 1.0).abs() < f32::EPSILON);
        assert!((super::download_progress_fraction(50, None) - 0.0).abs() < f32::EPSILON);
    }
}
