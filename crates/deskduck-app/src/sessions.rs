//! Pure session row helpers and the `Sessions` tab view displaying live
//! Windows audio sessions, cached `.exe` icons, live `Iosevka` dB levels,
//! roles (`TARGET` / `TRIGGER`), and soft amber duck-trigger highlighting.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use deskduck_audio::{AudioSessionSnapshot, SILENCE_FLOOR_DB, SessionState};
use deskduck_core::{AppSettings, ProcessName};
use iced::widget::{Space, column, container, image, row, rule, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::app_icons::AppIconCache;
use crate::theme::{
    self, FONT_MONO, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, SessionRowHighlight, TEXT_SM, TEXT_XS,
};

const ICON_COL_WIDTH: f32 = 18.0;
const PID_COL_WIDTH: f32 = 50.0;
const STATE_COL_WIDTH: f32 = 56.0;
const LEVEL_COL_WIDTH: f32 = 56.0;
const ROLE_COL_WIDTH: f32 = 62.0;

/// Role badge for a session row (`TARGET` takes precedence over `TRIGGER`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Returns the displayed Role column label, showing `"DUCKING"` when a row is actively ducking.
pub(crate) const fn role_display_label(
    role: SessionRole,
    highlight: SessionRowHighlight,
) -> &'static str {
    match highlight {
        SessionRowHighlight::CausingDuck => "DUCKING",
        SessionRowHighlight::Normal => role.label(),
    }
}

/// View-model row for one live Windows audio session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionRow<'a> {
    pub(crate) process_name: &'a str,
    pub(crate) pid: u32,
    pub(crate) state: SessionState,
    pub(crate) level_text: String,
    pub(crate) role: SessionRole,
    pub(crate) exe_path: Option<&'a Path>,
    pub(crate) is_causing_duck: bool,
}

/// Read-only state borrowed by [`view_sessions`].
pub(crate) struct SessionsViewState<'a> {
    pub(crate) sessions: &'a [AudioSessionSnapshot],
    pub(crate) settings: &'a AppSettings,
    pub(crate) active_triggers: &'a HashSet<ProcessName>,
    pub(crate) icon_cache: &'a AppIconCache,
}

/// Formats a peak level in dBFS with a `-60 dB` silence floor and no `-0 dB` artifact.
pub(crate) fn format_level_db(peak_db: f64) -> String {
    if !peak_db.is_finite() {
        return format!("{SILENCE_FLOOR_DB:.0} dB");
    }
    let rounded = peak_db.clamp(SILENCE_FLOOR_DB, 0.0).round();
    let normalized = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{normalized:.0} dB")
}

/// Applies fresh 10 Hz meter readings `(session_id, peak_db)` onto tracked sessions in place.
pub(crate) fn apply_meter_updates(sessions: &mut [AudioSessionSnapshot], levels: &[(String, f64)]) {
    apply_meter_updates_by(
        sessions,
        levels,
        |s| s.session_id.as_str(),
        |s, db| s.peak_db = db,
    );
}

fn apply_meter_updates_by<T>(
    sessions: &mut [T],
    levels: &[(String, f64)],
    id_of: impl Fn(&T) -> &str,
    set_db: impl Fn(&mut T, f64),
) {
    if levels.is_empty() || sessions.is_empty() {
        return;
    }
    let map: HashMap<&str, f64> = levels.iter().map(|(id, db)| (id.as_str(), *db)).collect();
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
            process_name: &s.process_name,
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
    process_name: &'a ProcessName,
    pid: u32,
    state: SessionState,
    peak_db: f64,
    exe_path: Option<&'a Path>,
    is_system_sounds: bool,
}

fn build_session_rows_from_iter<'a>(
    sessions: impl IntoIterator<Item = SessionRowInput<'a>>,
    settings: &AppSettings,
    active_triggers: &HashSet<ProcessName>,
) -> Vec<SessionRow<'a>> {
    let configured_triggers: HashSet<&ProcessName> = settings.trigger_processes.iter().collect();

    sessions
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

            let is_causing_duck = !s.is_system_sounds
                && s.state == SessionState::Active
                && active_triggers.contains(s.process_name);

            SessionRow {
                process_name: s.process_name.as_str(),
                pid: s.pid,
                state: s.state,
                level_text: format_level_db(s.peak_db),
                role,
                exe_path: s.exe_path,
                is_causing_duck,
            }
        })
        .collect()
}

/// Renders the `Sessions` tab with live audio sessions and adaptive meter levels.
pub(crate) fn view_sessions<'a>(state: &SessionsViewState<'a>) -> Element<'a, Message> {
    let rows = build_session_rows(state.sessions, state.settings, state.active_triggers);

    let caption =
        text("Live Windows audio sessions. Highlighted rows are currently ducking the target.")
            .size(TEXT_XS)
            .style(theme::muted_text);

    let header = container(
        row![
            Space::new().width(ICON_COL_WIDTH),
            text("Application")
                .font(FONT_UI_BOLD)
                .size(TEXT_XS)
                .style(theme::muted_text)
                .width(Length::Fill),
            text("PID")
                .font(FONT_UI_BOLD)
                .size(TEXT_XS)
                .style(theme::muted_text)
                .width(PID_COL_WIDTH),
            text("State")
                .font(FONT_UI_BOLD)
                .size(TEXT_XS)
                .style(theme::muted_text)
                .width(STATE_COL_WIDTH),
            text("Level")
                .font(FONT_UI_BOLD)
                .size(TEXT_XS)
                .style(theme::muted_text)
                .width(LEVEL_COL_WIDTH),
            text("Role")
                .font(FONT_UI_BOLD)
                .size(TEXT_XS)
                .style(theme::muted_text)
                .width(ROLE_COL_WIDTH),
        ]
        .spacing(SP_1)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([SP_1, SP_2])
    .style(theme::table_header_container);

    let list_content: Element<'a, Message> = if rows.is_empty() {
        container(
            text("No active audio sessions on the default output device. Start playing audio in any app to see it here.")
                .size(TEXT_SM)
                .style(theme::muted_text),
        )
        .width(Length::Fill)
        .padding(SP_4)
        .into()
    } else {
        let mut list = column![].spacing(SP_1).width(Length::Fill);
        for item in rows {
            list = list.push(view_session_row(item, state.icon_cache));
        }
        list.into()
    };

    let list_box = container(
        column![
            header,
            rule::horizontal(1).style(theme::rule_style),
            scrollable(list_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::app_scrollable),
        ]
        .spacing(SP_1)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(SP_2)
    .style(theme::list_box_container);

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

fn view_session_row<'a>(item: SessionRow<'a>, icon_cache: &AppIconCache) -> Element<'a, Message> {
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

    let state_text = match item.state {
        SessionState::Active => text("Active")
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .width(STATE_COL_WIDTH),
        SessionState::Inactive => text("Inactive")
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .style(theme::muted_text)
            .width(STATE_COL_WIDTH),
        SessionState::Expired => text("Expired")
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .style(theme::faint_text)
            .width(STATE_COL_WIDTH),
    };

    let highlight = if item.is_causing_duck {
        SessionRowHighlight::CausingDuck
    } else {
        SessionRowHighlight::Normal
    };

    let level_widget = if item.is_causing_duck {
        text(item.level_text)
            .font(FONT_MONO)
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .style(theme::accent_text)
            .width(LEVEL_COL_WIDTH)
    } else {
        text(item.level_text)
            .font(FONT_MONO)
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .width(LEVEL_COL_WIDTH)
    };

    let role_label = role_display_label(item.role, highlight);
    let role_widget = match (highlight, item.role) {
        (SessionRowHighlight::CausingDuck, _) | (_, SessionRole::Trigger) => text(role_label)
            .font(FONT_UI_BOLD)
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .style(theme::accent_text)
            .width(ROLE_COL_WIDTH),
        (SessionRowHighlight::Normal, SessionRole::Target) => text(role_label)
            .font(FONT_UI_BOLD)
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .style(theme::success_text)
            .width(ROLE_COL_WIDTH),
        (SessionRowHighlight::Normal, SessionRole::None) => text("")
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .style(theme::faint_text)
            .width(ROLE_COL_WIDTH),
    };

    container(
        row![
            icon_cell,
            text(item.process_name).size(TEXT_SM).width(Length::Fill),
            text(item.pid.to_string())
                .font(FONT_MONO)
                .size(TEXT_XS)
                .wrapping(text::Wrapping::None)
                .style(theme::muted_text)
                .width(PID_COL_WIDTH),
            state_text,
            level_widget,
            role_widget,
        ]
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
        SessionRole, SessionRowInput, apply_meter_updates_by, build_session_rows_from_iter,
        format_level_db, role_display_label,
    };
    use crate::theme::SessionRowHighlight;

    fn proc_name(raw: &str) -> ProcessName {
        ProcessName::new(raw).expect("valid test process name")
    }

    #[test]
    fn format_level_db_floors_clamps_and_avoids_negative_zero() {
        assert_eq!(format_level_db(-60.0), "-60 dB", "exact floor");
        assert_eq!(format_level_db(-95.0), "-60 dB", "below floor clamps");
        assert_eq!(format_level_db(-12.6), "-13 dB", "rounds to nearest int");
        assert_eq!(format_level_db(-0.4), "0 dB", "never renders -0 dB");
        assert_eq!(format_level_db(0.0), "0 dB", "exact 0 dB");
        assert_eq!(format_level_db(5.0), "0 dB", "above 0 clamps");
        assert_eq!(format_level_db(f64::NAN), "-60 dB", "NaN falls back");
        assert_eq!(
            format_level_db(f64::NEG_INFINITY),
            "-60 dB",
            "-inf falls back"
        );
    }

    #[test]
    fn apply_meter_updates_updates_matching_ids_only() {
        struct FakeSession {
            id: String,
            db: f64,
        }

        let mut sessions = vec![
            FakeSession {
                id: "s1".to_owned(),
                db: -60.0,
            },
            FakeSession {
                id: "s2".to_owned(),
                db: -42.0,
            },
        ];
        let levels = vec![("s1".to_owned(), -18.5), ("unknown".to_owned(), -5.0)];

        apply_meter_updates_by(&mut sessions, &levels, |s| s.id.as_str(), |s, db| s.db = db);

        assert!(
            (sessions[0].db - (-18.5)).abs() < f64::EPSILON,
            "s1 should be updated"
        );
        assert!(
            (sessions[1].db - (-42.0)).abs() < f64::EPSILON,
            "s2 should remain unchanged"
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

        let inputs = [
            SessionRowInput {
                process_name: &spotify,
                pid: 100,
                state: SessionState::Active,
                peak_db: -14.2,
                exe_path: Some(Path::new(r"C:\Spotify.exe")),
                is_system_sounds: false,
            },
            SessionRowInput {
                process_name: &fl,
                pid: 200,
                state: SessionState::Active,
                peak_db: -6.0,
                exe_path: None,
                is_system_sounds: false,
            },
            SessionRowInput {
                process_name: &chrome,
                pid: 300,
                state: SessionState::Inactive,
                peak_db: -60.0,
                exe_path: None,
                is_system_sounds: false,
            },
            SessionRowInput {
                process_name: &sys,
                pid: 0,
                state: SessionState::Active,
                peak_db: -20.0,
                exe_path: None,
                is_system_sounds: true,
            },
            SessionRowInput {
                process_name: &expired,
                pid: 400,
                state: SessionState::Expired,
                peak_db: -60.0,
                exe_path: None,
                is_system_sounds: false,
            },
        ];

        let rows = build_session_rows_from_iter(inputs, &settings, &active_triggers);
        assert_eq!(rows.len(), 4, "expired session must be omitted");

        // Target takes precedence over Trigger.
        assert_eq!(rows[0].role, SessionRole::Target, "Spotify is TARGET");
        assert!(!rows[0].is_causing_duck, "target is not causing duck");
        assert_eq!(rows[0].level_text, "-14 dB", "rounded level");

        // Trigger currently in active_triggers is highlighted (case-insensitive).
        assert_eq!(rows[1].role, SessionRole::Trigger, "FL64 is TRIGGER");
        assert!(rows[1].is_causing_duck, "FL64 is causing duck");
        assert_eq!(rows[1].level_text, "-6 dB", "exact level");

        // Unconfigured app has no role and no highlight.
        assert_eq!(rows[2].role, SessionRole::None, "chrome has no role");
        assert!(!rows[2].is_causing_duck, "chrome is not causing duck");

        // System sounds never get a role or highlight.
        assert_eq!(rows[3].role, SessionRole::None, "system sounds has no role");
        assert!(!rows[3].is_causing_duck, "system sounds never causes duck");
    }

    #[test]
    fn role_display_label_shows_ducking_for_active_duck_trigger() {
        assert_eq!(
            role_display_label(SessionRole::Trigger, SessionRowHighlight::CausingDuck),
            "DUCKING",
            "active ducking trigger must display DUCKING text cue"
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
