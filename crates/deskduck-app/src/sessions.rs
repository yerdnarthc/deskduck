//! Pure session row helpers and the `Sessions` tab view displaying live
//! Windows audio sessions, cached `.exe` icons, live `Iosevka` dB levels,
//! roles and distinct highlights for the trigger and the lowered music app.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use deskduck_audio::{
    AudioSessionSnapshot, SILENCE_FLOOR_DB, SessionState, TargetSessionVolume, TargetVolume,
};
use deskduck_core::{AppSettings, DuckState, ProcessName, TriggerMode};
use iced::advanced::widget::{
    self, Operation,
    operation::scrollable::{AbsoluteOffset, RelativeOffset, Scrollable},
};
use iced::keyboard::key::Named;
use iced::widget::{Space, button, column, container, image, row, rule, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::app_icons::AppIconCache;
use crate::compact_name::{Name, details};
use crate::controls::release_hint;
use crate::theme::{
    self, FONT_MONO, FONT_MONO_BOLD, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, SessionRowHighlight,
    TEXT_BASE, TEXT_SM, TEXT_XS,
};
use crate::tray::Tab;

const SESSION_LIST: &str = "session-list";

/// Page by the actual list viewport, leaving one row of context.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SessionScroll {
    First,
    Last,
    Previous,
    Next,
}

impl SessionScroll {
    pub(crate) fn from_key(key: Named) -> Option<Self> {
        match key {
            Named::Home => Some(Self::First),
            Named::End => Some(Self::Last),
            Named::PageUp => Some(Self::Previous),
            Named::PageDown => Some(Self::Next),
            _ => None,
        }
    }

    pub(crate) fn task(self) -> iced::Task<Message> {
        widget::operate(self)
    }
}

impl Operation<Message> for SessionScroll {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        visit(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: iced::Rectangle,
        content: iced::Rectangle,
        _: iced::Vector,
        state: &mut dyn Scrollable,
    ) {
        if id != Some(&widget::Id::new(SESSION_LIST)) {
            return;
        }
        match self {
            Self::First => state.snap_to(RelativeOffset::START.into()),
            Self::Last => state.snap_to(RelativeOffset::END.into()),
            Self::Previous | Self::Next => {
                let page = (bounds.height - 30.0).max(bounds.height * 0.5);
                let y = if matches!(self, Self::Next) {
                    page
                } else {
                    -page
                };
                state.scroll_by(AbsoluteOffset { x: 0.0, y }, bounds, content);
            }
        }
    }
}

const ICON_COL_WIDTH: f32 = 18.0;
const PID_COL_WIDTH: f32 = 50.0;
const STATE_COL_WIDTH: f32 = 56.0;
const LEVEL_COL_WIDTH: f32 = 56.0;
const ROLE_COL_WIDTH: f32 = 62.0;

/// Role badge for a session row (`TARGET` takes precedence over `TRIGGER`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SessionRole {
    Target,
    Trigger,
    None,
}

impl SessionRole {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Target => "TARGET",
            Self::Trigger => "TRIGGER",
            Self::None => "",
        }
    }
}

/// The source keeps its TRIGGER role. Only the music app can be DUCKED.
pub(crate) const fn role_display_label(
    role: SessionRole,
    highlight: SessionRowHighlight,
) -> &'static str {
    match (role, highlight) {
        (SessionRole::Target, SessionRowHighlight::DuckedTarget) => "DUCKED",
        _ => role.label(),
    }
}

/// View-model row for one live Windows audio session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionRow<'a> {
    session_id: &'a str,
    pub(crate) label: &'a str,
    pub(crate) process_name: &'a str,
    pub(crate) pid: u32,
    pub(crate) state: SessionState,
    pub(crate) level_text: Option<String>,
    pub(crate) role: SessionRole,
    pub(crate) exe_path: Option<&'a Path>,
    pub(crate) is_causing_duck: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionLayout {
    Standard,
    Compact,
    Details,
}

impl SessionLayout {
    pub(crate) fn for_width(width: f32) -> Self {
        if width < 460.0 {
            // At 460 px the fixed columns leave about 150 px for the app.
            Self::Compact
        } else {
            Self::Standard
        }
    }
}

/// Read-only state borrowed by [`view_sessions`].
pub(crate) struct SessionsViewState<'a> {
    pub(crate) layout: SessionLayout,
    pub(crate) sessions: &'a [AudioSessionSnapshot],
    pub(crate) settings: &'a AppSettings,
    pub(crate) target_volume: TargetVolume,
    pub(crate) session_volumes: &'a [TargetSessionVolume],
    pub(crate) duck_state: DuckState,
    pub(crate) reason: &'a str,
    pub(crate) active_triggers: &'a HashSet<ProcessName>,
    pub(crate) icon_cache: &'a AppIconCache,
}

/// Formats a peak level in dBFS with a `-60 dB` silence floor and no `-0 dB` artifact.
pub(crate) fn format_level_db(peak_db: Option<f64>) -> Option<String> {
    let peak_db = peak_db.filter(|db| db.is_finite())?;
    let rounded = peak_db.clamp(SILENCE_FLOOR_DB, 0.0).round();
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    Some(format!("{normalized:.0} dB"))
}

/// Applies fresh 10 Hz meter readings `(session_id, peak_db)` onto tracked sessions in place.
pub(crate) fn apply_meter_updates(
    sessions: &mut [AudioSessionSnapshot],
    levels: &[(String, Option<f64>)],
) {
    apply_meter_updates_by(
        sessions,
        levels,
        |s| s.session_id.as_str(),
        |s, db| s.peak_db = db,
    );
}

fn apply_meter_updates_by<T>(
    sessions: &mut [T],
    levels: &[(String, Option<f64>)],
    id_of: impl Fn(&T) -> &str,
    set_db: impl Fn(&mut T, Option<f64>),
) {
    if levels.is_empty() || sessions.is_empty() {
        return;
    }
    let map: HashMap<&str, Option<f64>> =
        levels.iter().map(|(id, db)| (id.as_str(), *db)).collect();
    for session in sessions {
        if let Some(&db) = map.get(id_of(session)) {
            set_db(session, db);
        }
    }
}

/// Builds display rows for the `Sessions` tab from live WASAPI snapshots.
pub(crate) fn build_session_rows<'a>(
    sessions: &'a [AudioSessionSnapshot],
    settings: &AppSettings,
    active_triggers: &HashSet<ProcessName>,
) -> Vec<SessionRow<'a>> {
    build_session_rows_from_iter(
        sessions.iter().map(|s| SessionRowInput {
            session_id: &s.session_id,
            process_name: &s.process_name,
            display_name: &s.display_name,
            pid: s.pid,
            state: s.state,
            peak_db: s.peak_db,
            exe_path: s.exe_path.as_deref(),
            is_system_sounds: s.is_system_sounds,
        }),
        settings,
        active_triggers,
    )
}

struct SessionRowInput<'a> {
    session_id: &'a str,
    process_name: &'a ProcessName,
    display_name: &'a str,
    pid: u32,
    state: SessionState,
    peak_db: Option<f64>,
    exe_path: Option<&'a Path>,
    is_system_sounds: bool,
}

fn build_session_rows_from_iter<'a>(
    sessions: impl IntoIterator<Item = SessionRowInput<'a>>,
    settings: &AppSettings,
    active_triggers: &HashSet<ProcessName>,
) -> Vec<SessionRow<'a>> {
    let configured_triggers: HashSet<&ProcessName> = settings.trigger_processes.iter().collect();

    let sessions: Vec<_> = sessions.into_iter().collect();
    // Level detection uses the maximum active reading per process. Compare
    // before rounding and respect the engine's release band for latched apps.
    let mut peaks = HashMap::<&ProcessName, f64>::new();
    if settings.trigger_mode == TriggerMode::Level {
        for session in &sessions {
            if session.state == SessionState::Active
                && !session.is_system_sounds
                && active_triggers.contains(session.process_name)
                && let Some(db) = session.peak_db
                && db.is_finite()
                && db >= settings.release_threshold_db()
            {
                peaks
                    .entry(session.process_name)
                    .and_modify(|v| *v = v.max(db))
                    .or_insert(db);
            }
        }
    }
    let mut rows: Vec<_> = sessions
        .into_iter()
        .filter(|s| s.state != SessionState::Expired)
        .map(|s| {
            let role = if s.is_system_sounds {
                SessionRole::None
            } else if s.process_name == &settings.target_process_name {
                SessionRole::Target
            } else if configured_triggers.contains(s.process_name) {
                SessionRole::Trigger
            } else {
                SessionRole::None
            };

            let is_causing_duck = role == SessionRole::Trigger
                && s.state == SessionState::Active
                && active_triggers.contains(s.process_name)
                && (settings.trigger_mode == TriggerMode::Activity
                    || s.peak_db
                        .is_some_and(|db| peaks.get(s.process_name) == Some(&db)));

            SessionRow {
                session_id: s.session_id,
                label: crate::controls::app_label(s.process_name.as_str(), s.display_name),
                process_name: s.process_name.as_str(),
                pid: s.pid,
                state: s.state,
                level_text: format_level_db(s.peak_db),
                role,
                exe_path: s.exe_path,
                is_causing_duck,
            }
        })
        .collect();
    // Keep the worker's session ID order for ties, independent of live readings.
    rows.sort_by_cached_key(|row| (row.role, row.label.to_lowercase(), row.pid));
    rows
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reduction {
    None,
    Triggered,
    Recovering,
}

impl Reduction {
    fn highlight(self, item: &SessionRow<'_>, lowered_from: Option<f32>) -> SessionRowHighlight {
        match (self, item.role) {
            (Self::Triggered | Self::Recovering, SessionRole::Target) if lowered_from.is_some() => {
                SessionRowHighlight::DuckedTarget
            }
            (Self::Triggered, SessionRole::Trigger) if item.is_causing_duck => {
                SessionRowHighlight::CausingDuck
            }
            _ => SessionRowHighlight::Normal,
        }
    }
}

struct PlaybackFeedback {
    status: String,
    volume: Option<String>,
    reduction: Reduction,
}

fn playback_feedback(state: &SessionsViewState<'_>) -> PlaybackFeedback {
    let settings = state.settings;
    let unavailable = |status: &str| PlaybackFeedback {
        status: status.to_owned(),
        volume: None,
        reduction: Reduction::None,
    };
    let volume = match state.target_volume {
        TargetVolume::Measured(value) => Some(format!("{:.0}%", value * 100.0)),
        TargetVolume::Mixed => Some("Mixed".to_owned()),
        TargetVolume::Checking => return unavailable("Checking audio session"),
        TargetVolume::NoSession => return unavailable("No session. Start playback."),
        TargetVolume::Unavailable if state.session_volumes.is_empty() => {
            return unavailable("Check audio output");
        }
        TargetVolume::Unavailable => None,
    };
    let mut lowered = state
        .session_volumes
        .iter()
        .filter_map(|reading| reading.lowered_from);
    let lowered_from = lowered.next();
    let same_baseline = lowered_from.is_some_and(|first| {
        lowered
            .all(|other| ((other * 100.0).round() - (first * 100.0).round()).abs() < f32::EPSILON)
    });
    let mut reduction = Reduction::None;
    let mode = if settings.enabled {
        state.duck_state
    } else {
        DuckState::Disabled
    };
    let status = match mode {
        DuckState::Disabled => "Auto ducking off".to_owned(),
        _ if state.reason == "manual test" => "Test in progress".to_owned(),
        DuckState::Ducking | DuckState::Ducked => {
            if let Some(normal) = lowered_from
                && !state.active_triggers.is_empty()
            {
                reduction = Reduction::Triggered;
                if same_baseline
                    && matches!(state.target_volume, TargetVolume::Measured(_))
                    && state
                        .session_volumes
                        .iter()
                        .all(|s| s.lowered_from.is_some())
                {
                    format!("Lowered from {:.0}%", normal * 100.0)
                } else {
                    "Music volume lowered".to_owned()
                }
            } else {
                "Trigger active".to_owned()
            }
        }
        DuckState::Holding | DuckState::Releasing => {
            if lowered_from.is_some() {
                reduction = Reduction::Recovering;
            }
            if mode == DuckState::Holding {
                "Holding"
            } else {
                "Release in progress"
            }
            .to_owned()
        }
        DuckState::Normal if volume.is_none() => "Check audio output".to_owned(),
        DuckState::Normal if settings.configured_trigger_apps().next().is_none() => {
            "Choose trigger apps".to_owned()
        }
        DuckState::Normal => "Waiting for a trigger".to_owned(),
    };
    PlaybackFeedback {
        status,
        volume,
        reduction,
    }
}

fn missing_triggers<'a, 's>(
    settings: &'a AppSettings,
    sessions: impl Iterator<Item = (&'s ProcessName, SessionState)>,
) -> Vec<&'a str> {
    let present: HashSet<_> = sessions
        .filter_map(|(name, state)| (state != SessionState::Expired).then_some(name))
        .collect();
    settings
        .configured_trigger_apps()
        .filter(|name| !present.contains(*name))
        .map(ProcessName::as_str)
        .collect()
}

fn detection_details(settings: &AppSettings) -> String {
    match settings.trigger_mode {
        TriggerMode::Activity => "Active sessions trigger ducking even when silent.".to_owned(),
        TriggerMode::Level => format!(
            "Triggers at {} dB or louder.\n{}.",
            settings.threshold_db,
            release_hint(settings)
        ),
    }
}

fn detection_rule(settings: &AppSettings) -> Element<'static, Message> {
    let (heading, hint) = match settings.trigger_mode {
        TriggerMode::Activity => (
            row![text("Session activity").font(FONT_UI_BOLD).size(TEXT_BASE)],
            "Includes silent sessions".to_owned(),
        ),
        TriggerMode::Level => (
            row![
                text("Audio level").font(FONT_UI_BOLD).size(TEXT_BASE),
                text(format!("{} dB", settings.threshold_db))
                    .font(FONT_MONO_BOLD)
                    .size(TEXT_BASE),
            ]
            .spacing(SP_2)
            .align_y(Alignment::Center),
            release_hint(settings),
        ),
    };
    details(
        column![heading, text(hint).size(TEXT_XS).style(theme::muted_text)]
            .spacing(SP_1)
            .width(Length::Fill),
        detection_details(settings),
    )
}

fn view_feedback<'a>(
    settings: &AppSettings,
    feedback: PlaybackFeedback,
    missing: &[&str],
) -> Element<'a, Message> {
    let target = settings.target_process_name.as_str().to_owned();
    let mut music = row![details(Name::Title(target.clone()).view(), target)]
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .spacing(SP_2);
    if let Some(volume) = feedback.volume {
        music = music.push(
            text(volume)
                .font(FONT_MONO_BOLD)
                .size(TEXT_BASE)
                .style(theme::accent_text),
        );
    }
    let playback = column![
        music,
        text(feedback.status).size(TEXT_XS).style(theme::muted_text),
    ]
    .spacing(SP_1)
    .width(Length::Fill);
    let summary = row![playback, detection_rule(settings)].spacing(SP_4);
    let mut caption = column![summary].spacing(SP_2);
    if !missing.is_empty() || settings.configured_trigger_apps().next().is_none() {
        let mut hint = row![].spacing(SP_2).align_y(Alignment::Center);
        if !missing.is_empty() {
            let names = missing.join(", ");
            hint = hint
                .push(
                    text("No trigger session")
                        .size(TEXT_XS)
                        .style(theme::muted_text),
                )
                .push(details(Name::App(names.clone()).view(), names));
        }
        caption = caption.push(
            hint.push(
                button(text("Edit triggers").size(TEXT_XS))
                    .padding([SP_1, SP_2])
                    .style(theme::secondary_button)
                    .on_press(Message::SelectTab(Tab::Controls)),
            ),
        );
    }
    caption.into()
}

/// Renders the `Sessions` tab with live audio sessions and adaptive meter levels.
pub(crate) fn view_sessions<'a>(state: &SessionsViewState<'a>) -> Element<'a, Message> {
    let missing = missing_triggers(
        state.settings,
        state
            .sessions
            .iter()
            .filter(|s| !s.is_system_sounds)
            .map(|s| (&s.process_name, s.state)),
    );
    let feedback = playback_feedback(state);
    let reduction = feedback.reduction;
    let rows = build_session_rows(state.sessions, state.settings, state.active_triggers);
    let caption = view_feedback(state.settings, feedback, &missing);

    let title = |label: &'static str, width: Length| {
        text(label)
            .font(FONT_UI_BOLD)
            .size(TEXT_XS)
            .style(theme::muted_text)
            .width(width)
    };
    let mut header = row![
        Space::new().width(ICON_COL_WIDTH),
        title("App", Length::Fill)
    ];
    if state.layout == SessionLayout::Standard {
        header = header.push(title("PID", PID_COL_WIDTH.into()));
    }
    let header = container(
        header
            .push(title("State", STATE_COL_WIDTH.into()))
            .push(title("Level", LEVEL_COL_WIDTH.into()))
            .push(title("Role", ROLE_COL_WIDTH.into()))
            .spacing(SP_1)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([SP_1, SP_2]);

    let list_content: Element<'a, Message> = if rows.is_empty() {
        container(
            text("No audio sessions on this output. Play audio in an app to see it here.")
                .size(TEXT_SM)
                .style(theme::muted_text),
        )
        .width(Length::Fill)
        .padding(SP_4)
        .into()
    } else {
        let mut list = column![].spacing(SP_1).width(Length::Fill);
        for item in rows {
            let volume = state
                .session_volumes
                .iter()
                .find(|reading| reading.session_id == item.session_id);
            list = list.push(view_session_row(
                item,
                state.layout,
                state.icon_cache,
                reduction,
                volume,
            ));
        }
        list.into()
    };

    let list_box = column![
        header,
        rule::horizontal(1).style(theme::rule_style),
        scrollable(list_content)
            .id(SESSION_LIST)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_scrollable),
    ]
    .spacing(SP_1)
    .width(Length::Fill)
    .height(Length::Fill);

    let content = column![caption, list_box]
        .spacing(SP_2)
        .width(Length::Fill)
        .height(Length::Fill);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([SP_3, SP_4])
        .into()
}

fn view_level(label: Option<String>, highlight: SessionRowHighlight) -> Element<'static, Message> {
    let unavailable = label.is_none();
    let level_widget = text(label.unwrap_or_else(|| "N/A".to_owned()))
        .font(FONT_MONO)
        .size(TEXT_XS)
        .wrapping(text::Wrapping::None)
        .width(LEVEL_COL_WIDTH);
    let level_widget = match highlight {
        SessionRowHighlight::CausingDuck => level_widget.style(theme::accent_text),
        SessionRowHighlight::DuckedTarget => level_widget.style(theme::success_text),
        SessionRowHighlight::Normal => level_widget,
    };

    if unavailable {
        details(
            level_widget.color(highlight.secondary_text()),
            "Level unavailable".to_owned(),
        )
    } else {
        level_widget.into()
    }
}

fn view_session_row<'a>(
    item: SessionRow<'a>,
    layout: SessionLayout,
    icon_cache: &AppIconCache,
    reduction: Reduction,
    volume: Option<&TargetSessionVolume>,
) -> Element<'a, Message> {
    let icon_widget: Element<'a, Message> = item
        .exe_path
        .and_then(|path| icon_cache.get(path))
        .map_or_else(
            || Space::new().width(16.0).height(16.0).into(),
            |handle| image(handle).width(16.0).height(16.0).into(),
        );

    let icon_cell = container(icon_widget)
        .width(ICON_COL_WIDTH)
        .align_y(Alignment::Center);

    let highlight = reduction.highlight(&item, volume.and_then(|reading| reading.lowered_from));
    let secondary = highlight.secondary_text();
    let state_text = match item.state {
        SessionState::Active => text("Active")
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .width(STATE_COL_WIDTH),
        SessionState::Inactive => text("Inactive")
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .color(secondary)
            .width(STATE_COL_WIDTH),
        SessionState::Expired => text("Expired")
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .style(theme::faint_text)
            .width(STATE_COL_WIDTH),
    };

    let unavailable = item.level_text.is_none();
    let level_widget = view_level(item.level_text, highlight);

    let role_widget = text(role_display_label(item.role, highlight))
        .font(FONT_UI_BOLD)
        .size(TEXT_XS)
        .wrapping(text::Wrapping::None)
        .width(ROLE_COL_WIDTH);
    let role_widget = match item.role {
        SessionRole::Trigger => role_widget.style(theme::accent_text),
        SessionRole::Target => role_widget.style(theme::success_text),
        SessionRole::None => role_widget,
    };

    let process = if item.label == item.process_name {
        format!("PID {}", item.pid)
    } else {
        format!("{}\nPID {}", item.process_name, item.pid)
    };
    let process = if unavailable {
        format!("{process}\nLevel unavailable")
    } else {
        process
    };
    let process = if let Some(reading) = volume {
        let label = reading.volume.map_or_else(
            || "Volume unavailable".to_owned(),
            |value| format!("Volume {:.0}%", value * 100.0),
        );
        format!("{process}\n{label}")
    } else {
        process
    };
    let app: Element<'a, Message> = if layout == SessionLayout::Details {
        column![
            text(item.label)
                .size(TEXT_SM)
                .wrapping(text::Wrapping::WordOrGlyph),
            text(process)
                .size(TEXT_XS)
                .color(secondary)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .width(Length::Fill)
        .into()
    } else {
        details(
            Name::App(item.label.to_owned()).view(),
            format!("{}\n{process}", item.label),
        )
    };
    let mut line = row![icon_cell, app];
    if layout == SessionLayout::Standard {
        line = line.push(
            text(item.pid.to_string())
                .font(FONT_MONO)
                .size(TEXT_XS)
                .wrapping(text::Wrapping::None)
                .color(secondary)
                .width(PID_COL_WIDTH),
        );
    }
    container(
        line.push(state_text)
            .push(level_widget)
            .push(role_widget)
            .spacing(SP_1)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([SP_1, SP_2])
    .style(theme::session_row_container(highlight))
    .into()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::Path;

    use deskduck_audio::SessionState;
    use deskduck_core::{AppSettings, ProcessName};

    use super::{
        Reduction, SessionRole, SessionRowInput, apply_meter_updates_by,
        build_session_rows_from_iter, format_level_db, role_display_label,
    };
    use crate::theme::SessionRowHighlight;

    fn proc_name(raw: &str) -> ProcessName {
        ProcessName::new(raw).expect("valid test process name")
    }

    #[test]
    fn ducking_needs_a_measured_drop_for_the_current_music_app() {
        use super::{AppIconCache, DuckState, SessionsViewState, TargetVolume, playback_feedback};

        let settings = AppSettings {
            enabled: true,
            target_process_name: proc_name("Music"),
            trigger_processes: vec![proc_name("Call")],
            pending_restore_target: Some(proc_name("music")),
            pending_restore_volume: Some(0.8),
            ..AppSettings::default()
        };
        let triggers = HashSet::from([proc_name("Call")]);
        let mut state = SessionsViewState {
            layout: super::SessionLayout::Standard,
            sessions: &[],
            settings: &settings,
            target_volume: TargetVolume::Checking,
            session_volumes: &[],
            duck_state: DuckState::Ducked,
            reason: "",
            active_triggers: &triggers,
            icon_cache: &AppIconCache::default(),
        };
        for reading in [
            TargetVolume::Checking,
            TargetVolume::NoSession,
            TargetVolume::Unavailable,
        ] {
            state.target_volume = reading;
            let feedback = playback_feedback(&state);
            assert_eq!(feedback.reduction, Reduction::None);
            assert!(feedback.volume.is_none());
        }
        for volume in [0.8, 0.799, 1.0] {
            state.target_volume = TargetVolume::Measured(volume);
            assert_eq!(playback_feedback(&state).reduction, Reduction::None);
        }
        let lowered = [super::TargetSessionVolume {
            session_id: "music".to_owned(),
            volume: Some(0.2),
            lowered_from: Some(0.8),
        }];
        state.session_volumes = &lowered;
        state.target_volume = TargetVolume::Measured(0.2);
        let feedback = playback_feedback(&state);
        assert_eq!(feedback.reduction, Reduction::Triggered);
        assert_eq!(feedback.status, "Lowered from 80%");
        assert_eq!(feedback.volume.as_deref(), Some("20%"));

        let mixed = [
            lowered[0].clone(),
            super::TargetSessionVolume {
                session_id: "other-music-session".to_owned(),
                volume: Some(0.45),
                lowered_from: None,
            },
        ];
        state.target_volume = TargetVolume::Mixed;
        state.session_volumes = &mixed;
        let feedback = playback_feedback(&state);
        assert_eq!(feedback.volume.as_deref(), Some("Mixed"));
        assert_eq!(feedback.status, "Music volume lowered");
        assert_eq!(feedback.reduction, Reduction::Triggered);
        state.target_volume = TargetVolume::Measured(0.2);
        state.session_volumes = &lowered;

        state.reason = "manual test";
        assert_eq!(playback_feedback(&state).reduction, Reduction::None);
        state.reason = "";
        for phase in [DuckState::Holding, DuckState::Releasing] {
            state.duck_state = phase;
            assert_eq!(playback_feedback(&state).reduction, Reduction::Recovering);
            state.target_volume = TargetVolume::Measured(0.8);
            state.session_volumes = &[];
            assert_eq!(playback_feedback(&state).reduction, Reduction::None);
            state.target_volume = TargetVolume::Measured(0.2);
            state.session_volumes = &lowered;
        }
        for phase in [DuckState::Normal, DuckState::Disabled] {
            state.duck_state = phase;
            assert_eq!(playback_feedback(&state).reduction, Reduction::None);
        }
        state.duck_state = DuckState::Ducking;
        let idle = HashSet::new();
        state.active_triggers = &idle;
        assert_eq!(playback_feedback(&state).reduction, Reduction::None);
    }

    #[test]
    fn sessions_ask_for_triggers_when_only_the_music_app_is_configured() {
        use super::{
            AppIconCache, DuckState, SessionLayout, SessionsViewState, TargetVolume,
            playback_feedback,
        };
        let music_only = AppSettings {
            enabled: true,
            target_process_name: proc_name("Music"),
            trigger_processes: vec![proc_name("music")],
            ..AppSettings::default()
        };
        let with_trigger = AppSettings {
            trigger_processes: vec![proc_name("music"), proc_name("Call")],
            ..music_only.clone()
        };
        let mut state = SessionsViewState {
            settings: &music_only,
            layout: SessionLayout::Standard,
            sessions: &[],
            session_volumes: &[],
            target_volume: TargetVolume::Measured(0.8),
            duck_state: DuckState::Normal,
            reason: "",
            active_triggers: &HashSet::new(),
            icon_cache: &AppIconCache::default(),
        };
        assert_eq!(playback_feedback(&state).status, "Choose trigger apps");
        state.settings = &with_trigger;
        assert_eq!(playback_feedback(&state).status, "Waiting for a trigger");
    }

    #[test]
    fn missing_triggers_include_expired_but_not_idle_or_target_sessions() {
        let settings = AppSettings {
            target_process_name: proc_name("Music"),
            trigger_processes: ["Music", "Meeting", "Browser", "Studio", "Game"]
                .map(proc_name)
                .to_vec(),
            ..AppSettings::default()
        };
        let sessions = [
            (&proc_name("meeting"), SessionState::Inactive),
            (&proc_name("Browser"), SessionState::Active),
            (&proc_name("Studio"), SessionState::Expired),
        ];
        assert_eq!(
            super::missing_triggers(&settings, sessions.into_iter()),
            ["Studio", "Game"]
        );
    }

    #[test]
    fn detection_rule_tracks_the_controls_threshold_and_release_condition() {
        let mut settings = AppSettings {
            trigger_mode: super::TriggerMode::Activity,
            threshold_db: -48.0,
            ..AppSettings::default()
        };
        assert!(super::detection_details(&settings).contains("silent"));
        settings.trigger_mode = super::TriggerMode::Level;
        assert_eq!(
            super::detection_details(&settings),
            "Triggers at -48 dB or louder.\nReleases below -51 dB."
        );
        settings.threshold_db = -60.0;
        assert!(super::detection_details(&settings).contains("Releases when inactive"));
    }

    #[test]
    fn format_level_db_floors_clamps_and_avoids_negative_zero() {
        assert_eq!(
            format_level_db(Some(-60.0)).as_deref(),
            Some("-60 dB"),
            "exact floor"
        );
        assert_eq!(
            format_level_db(Some(-95.0)).as_deref(),
            Some("-60 dB"),
            "below floor clamps"
        );
        assert_eq!(
            format_level_db(Some(-12.6)).as_deref(),
            Some("-13 dB"),
            "rounds to nearest int"
        );
        assert_eq!(
            format_level_db(Some(-0.4)).as_deref(),
            Some("0 dB"),
            "never renders -0 dB"
        );
        assert_eq!(
            format_level_db(Some(0.0)).as_deref(),
            Some("0 dB"),
            "exact 0 dB"
        );
        assert_eq!(
            format_level_db(Some(5.0)).as_deref(),
            Some("0 dB"),
            "above 0 clamps"
        );
        for missing in [None, Some(f64::NAN), Some(f64::NEG_INFINITY)] {
            assert_eq!(format_level_db(missing), None);
        }
    }

    #[test]
    fn apply_meter_updates_updates_matching_ids_only() {
        let mut sessions = [("s1", Some(-60.0)), ("s2", Some(-42.0))];
        for reading in [None, Some(-18.5)] {
            let levels = [
                ("s1".to_owned(), reading),
                ("unknown".to_owned(), Some(-5.0)),
            ];
            apply_meter_updates_by(&mut sessions, &levels, |s| s.0, |s, db| s.1 = db);
            assert_eq!(sessions, [("s1", reading), ("s2", Some(-42.0))]);
        }
    }

    #[test]
    fn trigger_highlight_tracks_the_unrounded_peak_per_app_and_detection_mode() {
        use super::TriggerMode;
        let call = proc_name("Call");
        let chat = proc_name("Chat");
        let active = HashSet::from([call.clone(), chat.clone()]);
        let mut settings = AppSettings {
            trigger_mode: TriggerMode::Level,
            threshold_db: -48.0,
            trigger_processes: vec![call.clone(), chat.clone()],
            ..AppSettings::default()
        };
        let highlighted = |settings: &AppSettings, peak| {
            let input = |pid, process_name, state, peak_db| SessionRowInput {
                session_id: "",
                process_name,
                pid,
                state,
                peak_db,
                display_name: "",
                exe_path: None,
                is_system_sounds: false,
            };
            let sessions = [
                input(1, &call, SessionState::Active, peak),
                input(2, &call, SessionState::Active, Some(-50.4)),
                input(3, &call, SessionState::Inactive, Some(-5.0)),
                input(4, &call, SessionState::Active, None),
                input(5, &chat, SessionState::Active, Some(-51.0)),
            ];
            build_session_rows_from_iter(sessions, settings, &active)
                .into_iter()
                .filter(|row| row.is_causing_duck)
                .map(|row| row.pid)
                .collect::<Vec<_>>()
        };
        assert_eq!(highlighted(&settings, Some(-50.1)), [1, 5]);
        assert_eq!(highlighted(&settings, Some(-50.4)), [1, 2, 5]);
        assert_eq!(highlighted(&settings, None), [2, 5]);
        settings.threshold_db = -45.0;
        assert_eq!(highlighted(&settings, Some(-50.1)), Vec::<u32>::new());
        settings.trigger_mode = TriggerMode::Activity;
        assert_eq!(highlighted(&settings, None), [1, 2, 4, 5]);
    }

    #[test]
    fn narrow_sessions_reclaim_the_pid_column() {
        use super::SessionLayout;
        assert_eq!(SessionLayout::for_width(380.0), SessionLayout::Compact);
        assert_eq!(SessionLayout::for_width(459.9), SessionLayout::Compact);
        assert_eq!(SessionLayout::for_width(460.0), SessionLayout::Standard);
        assert_eq!(SessionLayout::for_width(520.0), SessionLayout::Standard);
    }

    #[test]
    fn duplicate_sessions_keep_pid_order_regardless_of_activity() {
        let webview = proc_name("msedgewebview2");
        let music = proc_name("Music");
        let settings = AppSettings {
            target_process_name: music.clone(),
            ..AppSettings::default()
        };
        let input = |pid, state| SessionRowInput {
            session_id: "",
            process_name: &music,
            display_name: " Music Player ",
            pid,
            state,
            peak_db: Some(-12.0),
            exe_path: None,
            is_system_sounds: false,
        };
        let other = SessionRowInput {
            session_id: "",
            process_name: &webview,
            display_name: "",
            ..input(1, SessionState::Active)
        };
        let rows = build_session_rows_from_iter(
            [
                other,
                input(9, SessionState::Active),
                input(3, SessionState::Inactive),
            ],
            &settings,
            &HashSet::new(),
        );
        assert_eq!(
            rows.iter().map(|r| (r.label, r.pid)).collect::<Vec<_>>(),
            [("Music Player", 3), ("Music Player", 9), ("WebView2", 1)]
        );
    }

    #[test]
    fn build_session_rows_assigns_roles_highlights_and_filters_expired() {
        let settings = AppSettings {
            target_process_name: proc_name("Spotify"),
            trigger_processes: vec![proc_name("FL64"), proc_name("Spotify")],
            ..AppSettings::default()
        };

        let active_triggers = HashSet::from([proc_name("fl64")]);
        let spotify = proc_name("Spotify");
        let fl = proc_name("FL64");
        let chrome = proc_name("chrome");
        let sys = proc_name("SystemSounds");
        let expired = proc_name("OldApp");

        let session = |process_name, pid, state, peak_db| SessionRowInput {
            session_id: "",
            process_name,
            display_name: "",
            pid,
            state,
            peak_db: Some(peak_db),
            exe_path: None,
            is_system_sounds: false,
        };
        let inputs = [
            SessionRowInput {
                exe_path: Some(Path::new(r"C:\Spotify.exe")),
                ..session(&spotify, 100, SessionState::Active, -14.2)
            },
            session(&fl, 200, SessionState::Active, -6.0),
            session(&chrome, 300, SessionState::Inactive, -60.0),
            SessionRowInput {
                is_system_sounds: true,
                ..session(&sys, 0, SessionState::Active, -20.0)
            },
            session(&expired, 400, SessionState::Expired, -60.0),
        ];

        let rows =
            build_session_rows_from_iter(inputs.into_iter().rev(), &settings, &active_triggers);
        assert_eq!(
            rows.iter().map(|row| row.role).collect::<Vec<_>>(),
            [
                SessionRole::Target,
                SessionRole::Trigger,
                SessionRole::None,
                SessionRole::None
            ]
        );
        assert_eq!(rows[0].level_text.as_deref(), Some("-14 dB"));

        for (phase, target, trigger) in [
            (
                Reduction::None,
                SessionRowHighlight::Normal,
                SessionRowHighlight::Normal,
            ),
            (
                Reduction::Triggered,
                SessionRowHighlight::DuckedTarget,
                SessionRowHighlight::CausingDuck,
            ),
            (
                Reduction::Recovering,
                SessionRowHighlight::DuckedTarget,
                SessionRowHighlight::Normal,
            ),
        ] {
            assert_eq!(phase.highlight(&rows[0], Some(0.8)), target);
            assert_eq!(phase.highlight(&rows[1], Some(0.8)), trigger);
            assert_eq!(
                phase.highlight(&rows[2], Some(0.8)),
                SessionRowHighlight::Normal
            );
            assert_eq!(
                phase.highlight(&rows[3], Some(0.8)),
                SessionRowHighlight::Normal
            );
        }

        assert_eq!(
            Reduction::Triggered.highlight(&rows[0], None),
            SessionRowHighlight::Normal,
            "unconfirmed target sessions must not be labeled ducked"
        );
    }

    #[test]
    fn only_the_reduced_target_is_labeled_ducked() {
        assert_eq!(
            role_display_label(SessionRole::Trigger, SessionRowHighlight::CausingDuck),
            "TRIGGER"
        );
        assert_eq!(
            role_display_label(SessionRole::Target, SessionRowHighlight::DuckedTarget),
            "DUCKED"
        );
        assert_eq!(
            role_display_label(SessionRole::Trigger, SessionRowHighlight::Normal),
            "TRIGGER",
            "idle trigger must display TRIGGER"
        );
        assert_eq!(
            role_display_label(SessionRole::Target, SessionRowHighlight::Normal),
            "TARGET",
            "target must display TARGET"
        );
        assert_eq!(
            role_display_label(SessionRole::None, SessionRowHighlight::Normal),
            "",
            "unconfigured app has empty role"
        );
    }
}
