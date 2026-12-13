//! Pure domain-to-UI helpers and the `Controls` tab view (status, Target
//! app selector, Trigger checklist, Detection mode, Duck amount, and timing).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use deskduck_audio::{AudioSessionSnapshot, SessionState, TargetVolume};
use deskduck_core::{AppSettings, DuckState, ProcessName, TriggerMode};
use iced::advanced::widget::{
    self,
    operation::{self, focusable, scrollable::RelativeOffset},
};
use iced::widget::{
    Space, button, checkbox, column, container, image, mouse_area, radio, row, scrollable, slider,
    text, text_input,
};
use iced::{Alignment, Element, Length, mouse};

use crate::app::Message;
use crate::app_icons::AppIconCache;
use crate::compact_name::{Name, details};
use crate::rotary_knob::{Timing, knob};
use crate::theme::{
    self, FONT_MONO_BOLD, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, StatusDotTone, TEXT_BASE, TEXT_SM,
    TEXT_XL, TEXT_XS,
};
use crate::tray::status_label;

const CONTROLS_SCROLL: &str = "controls-scroll";
const TARGET_INPUT: &str = "target-input";

// The target editor and timing controls are at opposite ends of the scroll area.
pub(crate) fn reveal_focus() -> iced::Task<Message> {
    // Keep the lookup and scroll in one widget operation. A separate async
    // task can miss the focus redraw and leave the control offscreen until input.
    widget::operate(operation::then(focusable::find_focused(), |id| {
        let offset = if id == widget::Id::new(TARGET_INPUT) {
            RelativeOffset::START
        } else {
            RelativeOffset::END
        };
        operation::scrollable::snap_to(widget::Id::new(CONTROLS_SCROLL), offset.into())
    }))
}

const DEFAULT_TARGET_NAME: &str = "Spotify";
const THRESHOLD_MIN_DB: i32 = -60;
const THRESHOLD_MAX_DB: i32 = 0;
const THRESHOLD_STEP_DB: i32 = 3;
const DUCK_MIN_PERCENT: u8 = 1;
const DUCK_MAX_PERCENT: u8 = 100;

/// Deduplicated audio application discovered from active/inactive WASAPI sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiscoveredApp {
    pub(crate) process_name: ProcessName,
    pub(crate) display_name: String,
    pub(crate) exe_path: Option<PathBuf>,
    pub(crate) has_active_session: bool,
}

impl DiscoveredApp {
    /// Human-readable label: `"Display Name (process)"` when distinct, else `"process"`.
    pub(crate) fn label(&self) -> String {
        let display = self.display_name.trim();
        let proc_name = self.process_name.as_str();
        if display.is_empty() || display.eq_ignore_ascii_case(proc_name) {
            proc_name.to_owned()
        } else {
            format!("{display} ({proc_name})")
        }
    }
}

/// One row in the trigger checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TriggerRow {
    pub(crate) process_name: ProcessName,
    pub(crate) label: String,
    pub(crate) exe_path: Option<PathBuf>,
    pub(crate) selected: bool,
    pub(crate) missing: bool,
}

/// Deduplicates `sessions` into sorted [`DiscoveredApp`] entries, excluding system sounds.
pub(crate) fn discover_apps(sessions: &[AudioSessionSnapshot]) -> Vec<DiscoveredApp> {
    discover_apps_from_iter(sessions.iter().map(|s| SessionInput {
        process_name: &s.process_name,
        display_name: &s.display_name,
        exe_path: s.exe_path.as_deref(),
        is_active: s.state == SessionState::Active,
        is_system_sounds: s.is_system_sounds,
    }))
}

struct SessionInput<'a> {
    process_name: &'a ProcessName,
    display_name: &'a str,
    exe_path: Option<&'a std::path::Path>,
    is_active: bool,
    is_system_sounds: bool,
}

fn discover_apps_from_iter<'a>(
    sessions: impl IntoIterator<Item = SessionInput<'a>>,
) -> Vec<DiscoveredApp> {
    let mut by_name: HashMap<ProcessName, DiscoveredApp> = HashMap::new();

    for session in sessions {
        if session.is_system_sounds {
            continue;
        }
        by_name
            .entry(session.process_name.clone())
            .and_modify(|entry| {
                if entry.display_name.trim().is_empty() && !session.display_name.trim().is_empty() {
                    session.display_name.clone_into(&mut entry.display_name);
                }
                if entry.exe_path.is_none()
                    && let Some(path) = session.exe_path
                {
                    entry.exe_path = Some(path.to_path_buf());
                }
                entry.has_active_session |= session.is_active;
            })
            .or_insert_with(|| DiscoveredApp {
                process_name: session.process_name.clone(),
                display_name: session.display_name.to_owned(),
                exe_path: session.exe_path.map(std::path::Path::to_path_buf),
                has_active_session: session.is_active,
            });
    }

    let mut apps: Vec<DiscoveredApp> = by_name.into_values().collect();
    apps.sort_by(|a, b| {
        a.process_name
            .as_str()
            .to_ascii_lowercase()
            .cmp(&b.process_name.as_str().to_ascii_lowercase())
    });
    apps
}

pub(crate) fn app_label<'a>(process: &'a str, display: &'a str) -> &'a str {
    let display = display.trim();
    if process.eq_ignore_ascii_case("msedgewebview2")
        && (display.is_empty() || display.eq_ignore_ascii_case(process))
    {
        "WebView2"
    } else if display.is_empty() {
        process
    } else {
        display
    }
}

/// Builds the sorted trigger checklist: configured triggers ∪ discovered apps,
/// excluding `settings.target_process_name`.
pub(crate) fn build_trigger_rows(
    settings: &AppSettings,
    discovered: &[DiscoveredApp],
) -> Vec<TriggerRow> {
    let discovered_map: HashMap<&ProcessName, &DiscoveredApp> = discovered
        .iter()
        .map(|app| (&app.process_name, app))
        .collect();
    let configured: HashSet<&ProcessName> = settings.trigger_processes.iter().collect();

    let mut seen: HashSet<&ProcessName> = HashSet::new();
    let mut names: Vec<ProcessName> = Vec::new();

    for name in settings
        .trigger_processes
        .iter()
        .chain(discovered.iter().map(|app| &app.process_name))
    {
        if name == &settings.target_process_name {
            continue;
        }
        if seen.insert(name) {
            names.push(name.clone());
        }
    }

    let mut rows: Vec<_> = names
        .into_iter()
        .map(|process_name| {
            let source = discovered_map.get(&process_name).copied();
            let process = process_name.as_str();
            let display = source.map_or("", |app| app.display_name.trim());
            let label = app_label(process, display).to_owned();
            let exe_path = source.and_then(|app| app.exe_path.clone());
            let selected = configured.contains(&process_name);
            TriggerRow {
                process_name,
                label,
                exe_path,
                selected,
                missing: source.is_none(),
            }
        })
        .collect();

    // Fall back to process identifiers when two Windows sessions share a friendly name.
    let mut counts = HashMap::new();
    for row in &rows {
        *counts.entry(row.label.to_lowercase()).or_insert(0) += 1;
    }
    for row in &mut rows {
        if counts[&row.label.to_lowercase()] > 1 {
            row.process_name.as_str().clone_into(&mut row.label);
        }
    }
    rows.sort_by_cached_key(|row| (!row.selected, row.label.to_lowercase()));
    rows
}

/// Normalizes a user-typed target process name, falling back to `"Spotify"` if blank.
pub(crate) fn commit_target_input(raw: &str) -> ProcessName {
    ProcessName::new(raw)
        .or_else(|| ProcessName::new(DEFAULT_TARGET_NAME))
        .unwrap_or_else(|| unreachable!("DEFAULT_TARGET_NAME is non-empty"))
}

/// Clamps `value` to `[-60, 0]` dB and snaps to the nearest `3` dB step.
pub(crate) fn snap_threshold_db(value: i32) -> i32 {
    let clamped = value.clamp(THRESHOLD_MIN_DB, THRESHOLD_MAX_DB);
    let offset = clamped - THRESHOLD_MIN_DB;
    let snapped_offset =
        ((offset + (THRESHOLD_STEP_DB / 2)) / THRESHOLD_STEP_DB) * THRESHOLD_STEP_DB;
    (THRESHOLD_MIN_DB + snapped_offset).clamp(THRESHOLD_MIN_DB, THRESHOLD_MAX_DB)
}

/// Converts a `0.01..=1.00` duck factor into a `1..=100` slider percentage.
pub(crate) fn duck_factor_to_percent(factor: f64) -> u8 {
    let rounded = (factor * 100.0).round();
    if !rounded.is_finite() {
        return 25;
    }
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "value is finite and clamped to 1.0..=100.0 before converting to u8"
    )]
    let pct = rounded.clamp(f64::from(DUCK_MIN_PERCENT), f64::from(DUCK_MAX_PERCENT)) as u8;
    pct
}

/// Converts a `1..=100` slider percentage into a `0.01..=1.00` duck factor.
pub(crate) fn percent_to_duck_factor(percent: u8) -> f64 {
    f64::from(percent.clamp(DUCK_MIN_PERCENT, DUCK_MAX_PERCENT)) / 100.0
}

/// Maps [`DuckState`] to the status indicator dot tone.
pub(crate) const fn status_dot_tone(state: DuckState) -> StatusDotTone {
    match state {
        DuckState::Ducking | DuckState::Ducked | DuckState::Holding | DuckState::Releasing => {
            StatusDotTone::Active
        }
        DuckState::Normal => StatusDotTone::Normal,
        DuckState::Disabled => StatusDotTone::Disabled,
    }
}

/// Inputs required to render the `Controls` tab.
pub(crate) struct ControlsViewState<'a> {
    pub(crate) settings: &'a AppSettings,
    pub(crate) duck_state: DuckState,
    pub(crate) active_triggers: &'a HashSet<ProcessName>,
    pub(crate) reason: &'a str,
    pub(crate) target_volume: TargetVolume,
    pub(crate) discovered_apps: &'a [DiscoveredApp],
    pub(crate) icon_cache: &'a AppIconCache,
    pub(crate) target_input: &'a str,
    pub(crate) target_picker_open: bool,
}

impl ControlsViewState<'_> {
    fn editing_target(&self) -> bool {
        self.target_input != self.settings.target_process_name.as_str()
    }

    fn status_hint(&self) -> String {
        if !self.settings.enabled || self.duck_state == DuckState::Disabled {
            return "Auto ducking off".to_owned();
        }
        if self.editing_target() {
            return "Apply the app name".to_owned();
        }
        match self.target_volume {
            TargetVolume::Checking => return "Checking audio".to_owned(),
            TargetVolume::NoSession => return "Start music playback".to_owned(),
            TargetVolume::Unavailable => return "Check audio output".to_owned(),
            TargetVolume::Measured(_) | TargetVolume::Mixed => {}
        }
        if self.reason == "manual test" {
            return "Test in progress".to_owned();
        }
        match self.duck_state {
            DuckState::Ducking | DuckState::Ducked => match self.active_triggers.iter().next() {
                None => "Adjusting volume".to_owned(),
                Some(name) if self.active_triggers.len() == 1 => {
                    format!("Triggered by {}", name.as_str())
                }
                Some(_) => format!("{} active triggers", self.active_triggers.len()),
            },
            DuckState::Holding => "Waiting to restore volume".to_owned(),
            DuckState::Releasing => "Restoring volume".to_owned(),
            DuckState::Normal if self.settings.configured_trigger_apps().next().is_none() => {
                "Select a trigger app".to_owned()
            }
            DuckState::Normal => "Waiting for a trigger".to_owned(),
            DuckState::Disabled => "Auto ducking off".to_owned(),
        }
    }

    fn test_blocker(&self) -> Option<&'static str> {
        if !self.settings.enabled || self.duck_state == DuckState::Disabled {
            return Some("Turn on Auto ducking to test.");
        }
        if self.editing_target() {
            return Some("Apply the app name to test.");
        }
        match self.target_volume {
            TargetVolume::Checking => Some("Checking the audio session..."),
            TargetVolume::NoSession => Some("Play music in the app to test."),
            TargetVolume::Unavailable => Some("Check your audio output."),
            TargetVolume::Measured(_) | TargetVolume::Mixed
                if self.duck_state != DuckState::Normal =>
            {
                Some("Wait for normal volume to test.")
            }
            TargetVolume::Measured(_) | TargetVolume::Mixed => None,
        }
    }
}

/// Renders the full `Controls` tab (status, Target picker, Trigger checklist,
/// Detection mode, Duck amount, and timing).
pub(crate) fn view_controls<'a>(state: &ControlsViewState<'a>) -> Element<'a, Message> {
    let content = column![
        view_status(state),
        view_target_section(state),
        view_trigger_section(state),
        iced::widget::rule::horizontal(1).style(theme::rule_style),
        view_loudness_section(state.settings)
    ]
    .spacing(SP_3)
    .padding([SP_3, SP_4]);
    scrollable(content)
        .id(CONTROLS_SCROLL)
        .height(Length::Fill)
        .style(theme::app_scrollable)
        .into()
}

fn view_status<'a>(state: &ControlsViewState<'a>) -> Element<'a, Message> {
    let dot = container(Space::new().width(SP_3).height(SP_3))
        .style(theme::status_dot_style(status_dot_tone(state.duck_state)));

    let state_text = text(status_label(state.duck_state))
        .font(FONT_UI_BOLD)
        .size(TEXT_XL);

    let left_status = row![dot, state_text]
        .spacing(SP_2)
        .align_y(Alignment::Center);

    let blocker = state.test_blocker();
    let hint = Name::Hint(state.status_hint()).view();
    let reason_text = if state.reason.is_empty() || state.reason == "manual test" {
        hint
    } else {
        details(hint, state.reason.to_owned())
    };
    let test = button(text("Test Duck").font(FONT_UI_BOLD).size(TEXT_SM))
        .padding([SP_2, SP_4])
        .style(theme::primary_button)
        .on_press_maybe(blocker.is_none().then_some(Message::TestDuck));
    let test: Element<'_, Message> = match blocker {
        Some(hint) => details(test, hint.to_owned()),
        None => test.into(),
    };

    row![
        column![
            left_status,
            row![Space::new().width(SP_3 + SP_2), reason_text]
        ]
        .spacing(SP_1)
        .width(Length::Fill),
        test,
    ]
    .spacing(SP_2)
    .align_y(Alignment::Center)
    .into()
}

fn view_volume(state: &ControlsViewState<'_>) -> Element<'static, Message> {
    let label = |s: &'static str| text(s).size(TEXT_SM).style(theme::muted_text);
    if state.editing_target() {
        return label("Not applied").into();
    }
    match state.target_volume {
        TargetVolume::Measured(value) => row![
            label("Current volume"),
            text(format!("{:.0}%", value * 100.0))
                .font(FONT_MONO_BOLD)
                .size(TEXT_BASE)
                .style(theme::accent_text),
        ]
        .spacing(SP_1)
        .align_y(Alignment::Center)
        .into(),
        TargetVolume::Mixed => label("Mixed volumes").into(),
        TargetVolume::Checking => label("Checking...").into(),
        TargetVolume::NoSession => label("No audio session").into(),
        TargetVolume::Unavailable => label("Volume unavailable").into(),
    }
}

fn view_target_section<'a>(state: &ControlsViewState<'a>) -> Element<'a, Message> {
    let header = row![
        text("Music app").font(FONT_UI_BOLD).size(TEXT_BASE),
        view_volume(state)
    ]
    .spacing(SP_4)
    .align_y(Alignment::Center);
    let picker_label = if state.target_picker_open {
        "Hide apps"
    } else {
        "Pick app"
    };

    let input_row = row![
        text_input("Process name, e.g. Spotify", state.target_input)
            .id(TARGET_INPUT)
            .on_input(Message::TargetInputChanged)
            .on_submit(Message::TargetInputSubmitted)
            .padding([SP_2, SP_3])
            .size(TEXT_BASE)
            .style(theme::app_text_input)
            .width(Length::Fill),
        button(text("Apply").size(TEXT_SM))
            .padding([SP_2, SP_3])
            .style(theme::secondary_button)
            .on_press(Message::TargetInputSubmitted),
        button(text(picker_label).size(TEXT_SM))
            .padding([SP_2, SP_3])
            .style(theme::secondary_button)
            .on_press(Message::ToggleTargetPicker),
    ]
    .spacing(SP_2)
    .align_y(Alignment::Center);

    let mut col = column![header, input_row].spacing(SP_2);

    if state.target_picker_open {
        let picker_content: Element<'_, Message> = if state.discovered_apps.is_empty() {
            container(
                text("No active audio apps detected yet. Type any process name above and press Enter.")
                    .size(TEXT_XS)
                    .style(theme::muted_text),
            )
            .padding(SP_2)
            .into()
        } else {
            let mut list = column![].spacing(SP_1);
            for app in state.discovered_apps {
                let mut row_content = row![].spacing(SP_2).align_y(Alignment::Center);
                if let Some(handle) = app
                    .exe_path
                    .as_deref()
                    .and_then(|p| state.icon_cache.get(p))
                {
                    row_content = row_content.push(image(handle).width(16.0).height(16.0));
                }
                row_content = row_content.push(
                    text(app.label())
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .size(TEXT_SM),
                );

                let item_btn = button(row_content)
                    .width(Length::Fill)
                    .padding([SP_1, SP_2])
                    .style(theme::dropdown_row_button)
                    .on_press(Message::PickTargetApp(app.process_name.clone()));
                list = list.push(item_btn);
            }
            list.into()
        };

        col = col.push(
            container(picker_content)
                .width(Length::Fill)
                .padding(SP_1)
                .style(theme::list_box_container),
        );
    }

    col.into()
}

fn view_trigger_checklist<'a>(state: &ControlsViewState<'a>) -> Element<'a, Message> {
    let trigger_rows = build_trigger_rows(state.settings, state.discovered_apps);

    let checklist_content: Element<'_, Message> = if trigger_rows.is_empty() {
        container(
            text("No trigger apps yet. Play audio in another app to see it listed here.")
                .size(TEXT_XS)
                .style(theme::muted_text),
        )
        .padding(SP_2)
        .into()
    } else {
        let mut list = column![].spacing(SP_1);
        let mut choices = trigger_rows.into_iter().map(|item| {
            let proc_name = item.process_name;
            let cb_name = proc_name.clone();
            let check = checkbox(item.selected)
                .on_toggle(move |_| Message::ToggleTrigger(cb_name.clone()))
                .size(16.0)
                .style(theme::app_checkbox);

            let mut label_row = row![].spacing(SP_2).align_y(Alignment::Center);
            if let Some(handle) = item
                .exe_path
                .as_deref()
                .and_then(|p| state.icon_cache.get(p))
            {
                label_row = label_row.push(image(handle).width(16.0).height(16.0));
            }
            let identifier = if item.label.eq_ignore_ascii_case(proc_name.as_str()) {
                proc_name.as_str().to_owned()
            } else {
                format!("{} ({})", item.label, proc_name.as_str())
            };
            let mut caption = column![Name::App(item.label).view()];
            if item.missing {
                caption = caption.push(text("No session").size(TEXT_XS).style(theme::muted_text));
            }
            label_row = label_row.push(caption.width(Length::Fill));

            let item_row = row![check, label_row.width(Length::Fill)]
                .spacing(SP_2)
                .align_y(Alignment::Center);

            let choice = mouse_area(
                container(item_row)
                    .width(Length::Fill)
                    .padding([SP_1, SP_2]),
            )
            .on_press(Message::ToggleTrigger(proc_name))
            .interaction(mouse::Interaction::Pointer);
            details(choice, identifier)
        });
        while let Some(left) = choices.next() {
            let right: Element<'_, Message> = match choices.next() {
                Some(item) => item,
                None => Space::new().width(Length::Fill).into(),
            };
            list = list.push(row![left, right].spacing(SP_2).align_y(Alignment::Center));
        }
        list.into()
    };

    container(checklist_content)
        .width(Length::Fill)
        .padding(SP_1)
        .style(theme::list_box_container)
        .into()
}

pub(crate) fn release_hint(settings: &AppSettings) -> String {
    let cutoff = settings.release_threshold_db();
    // A level reading must be strictly below the cutoff to clear the trigger.
    if cutoff <= deskduck_audio::SILENCE_FLOOR_DB {
        "Releases when inactive".to_owned()
    } else {
        format!("Releases below {cutoff} dB")
    }
}

fn view_trigger_section<'a>(state: &ControlsViewState<'a>) -> Element<'a, Message> {
    let header = text("Trigger apps").font(FONT_UI_BOLD).size(TEXT_BASE);
    let activity_radio = radio(
        "Session activity",
        TriggerMode::Activity,
        Some(state.settings.trigger_mode),
        Message::SetTriggerMode,
    )
    .size(16.0)
    .text_size(TEXT_SM)
    .style(theme::app_radio);

    let level_radio = radio(
        "Audio level",
        TriggerMode::Level,
        Some(state.settings.trigger_mode),
        Message::SetTriggerMode,
    )
    .size(16.0)
    .text_size(TEXT_SM)
    .style(theme::app_radio);

    let modes = row![activity_radio, level_radio].spacing(SP_4);
    let mut col = column![
        column![header, view_trigger_checklist(state)].spacing(SP_2),
        modes
    ]
    .spacing(SP_2);
    if state.settings.trigger_mode == TriggerMode::Level {
        #[expect(
            clippy::as_conversions,
            clippy::cast_possible_truncation,
            reason = "threshold_db is normalized to -60.0..=0.0 before rounding to i32"
        )]
        let current_db = snap_threshold_db(state.settings.threshold_db.round() as i32);
        let threshold_label = row![
            text("Threshold:").size(TEXT_SM),
            text(format!("{} dB", state.settings.threshold_db))
                .font(FONT_MONO_BOLD)
                .size(TEXT_SM)
                .style(theme::accent_text),
            Space::new().width(Length::Fill),
            text(release_hint(state.settings))
                .size(TEXT_XS)
                .style(theme::muted_text),
        ]
        .spacing(SP_2)
        .align_y(Alignment::Center);

        let threshold_slider = slider(
            THRESHOLD_MIN_DB..=THRESHOLD_MAX_DB,
            current_db,
            Message::SetThresholdDb,
        )
        .on_release(Message::PersistSettings)
        .step(THRESHOLD_STEP_DB)
        .style(theme::app_slider);

        col = col.push(threshold_label).push(threshold_slider);
    }

    col.into()
}

fn view_loudness_section(settings: &AppSettings) -> Element<'_, Message> {
    let duck_pct = duck_factor_to_percent(settings.duck_factor);
    let label_row = row![
        text("Duck to").font(FONT_UI_BOLD).size(TEXT_BASE),
        text(format!("{duck_pct}%"))
            .font(FONT_MONO_BOLD)
            .size(TEXT_SM)
            .style(theme::accent_text),
        text("of normal volume")
            .size(TEXT_SM)
            .style(theme::muted_text),
    ]
    .spacing(SP_1)
    .align_y(Alignment::Center);

    let duck_slider = slider(
        DUCK_MIN_PERCENT..=DUCK_MAX_PERCENT,
        duck_pct,
        Message::SetDuckPercent,
    )
    .on_release(Message::PersistSettings)
    .step(1u8)
    .style(theme::app_slider);

    let timings = row![
        knob(Timing::Attack, settings.attack_milliseconds),
        knob(Timing::Hold, settings.hold_milliseconds),
        knob(Timing::Release, settings.release_milliseconds),
    ];

    let hint = text("Shift-drag for fine control. Double-click to reset.")
        .size(TEXT_XS)
        .style(theme::muted_text)
        .width(Length::Fill)
        .center();

    column![label_row, duck_slider, timings, hint]
        .spacing(SP_1)
        .into()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use deskduck_core::{AppSettings, DuckState, ProcessName};

    use super::{
        DiscoveredApp, SessionInput, build_trigger_rows, commit_target_input,
        discover_apps_from_iter, duck_factor_to_percent, percent_to_duck_factor, snap_threshold_db,
        status_dot_tone,
    };
    use crate::theme::StatusDotTone;

    #[test]
    fn status_keeps_trigger_names_separate_from_diagnostics_and_test_guidance() {
        use super::{AppIconCache, ControlsViewState, TargetVolume};
        let settings = AppSettings {
            enabled: true,
            ..AppSettings::default()
        };
        let one = std::collections::HashSet::from([ProcessName::new("brave").expect("valid")]);
        let mut view = ControlsViewState {
            settings: &settings,
            duck_state: DuckState::Ducked,
            reason: "brave (-7 dB ≥ -48 dB)",
            active_triggers: &one,
            target_volume: TargetVolume::Measured(0.05),
            discovered_apps: &[],
            icon_cache: &AppIconCache::default(),
            target_input: settings.target_process_name.as_str(),
            target_picker_open: false,
        };
        assert_eq!(view.status_hint(), "Triggered by brave");
        assert_eq!(view.test_blocker(), Some("Wait for normal volume to test."));
        let mut two = one.clone();
        two.insert(ProcessName::new("Studio").expect("valid"));
        view.active_triggers = &two;
        assert_eq!(view.status_hint(), "2 active triggers");
        view.target_volume = TargetVolume::NoSession;
        assert_eq!(view.status_hint(), "Start music playback");
        view.target_volume = TargetVolume::Measured(0.05);
        view.duck_state = DuckState::Holding;
        assert_eq!(view.status_hint(), "Waiting to restore volume");
        view.duck_state = DuckState::Releasing;
        assert_eq!(view.status_hint(), "Restoring volume");
        view.reason = "manual test";
        assert_eq!(view.status_hint(), "Test in progress");

        let music_only = AppSettings {
            trigger_processes: vec![
                ProcessName::new(settings.target_process_name.as_str().to_ascii_lowercase())
                    .expect("valid"),
            ],
            ..settings.clone()
        };
        view.settings = &music_only;
        view.duck_state = DuckState::Normal;
        view.reason = "";
        assert_eq!(view.status_hint(), "Select a trigger app");
        let with_trigger = AppSettings {
            trigger_processes: vec![
                music_only.target_process_name.clone(),
                ProcessName::new("Call").expect("valid"),
            ],
            ..settings.clone()
        };
        view.settings = &with_trigger;
        assert_eq!(view.status_hint(), "Waiting for a trigger");
    }

    #[test]
    fn preview_requires_an_applied_target_with_a_confirmed_session_and_idle_engine() {
        use super::{AppIconCache, ControlsViewState, TargetVolume};
        let settings = AppSettings::default();
        let mut view = ControlsViewState {
            settings: &settings,
            duck_state: DuckState::Normal,
            reason: "",
            active_triggers: &std::collections::HashSet::new(),
            target_volume: TargetVolume::Checking,
            discovered_apps: &[],
            icon_cache: &AppIconCache::default(),
            target_input: settings.target_process_name.as_str(),
            target_picker_open: false,
        };
        assert!(view.test_blocker().is_some());
        view.target_volume = TargetVolume::NoSession;
        assert_eq!(view.test_blocker(), Some("Play music in the app to test."));
        view.target_volume = TargetVolume::Unavailable;
        assert!(view.test_blocker().is_some());
        view.target_volume = TargetVolume::Measured(0.60);
        assert_eq!(view.test_blocker(), None);
        view.target_input = "AnotherPlayer";
        assert!(view.test_blocker().is_some());
        view.target_input = settings.target_process_name.as_str();
        for state in [
            DuckState::Ducking,
            DuckState::Ducked,
            DuckState::Holding,
            DuckState::Releasing,
            DuckState::Disabled,
        ] {
            view.duck_state = state;
            assert!(view.test_blocker().is_some(), "{state:?}");
        }
        view.duck_state = DuckState::Normal;
        let disabled = AppSettings {
            enabled: false,
            ..settings.clone()
        };
        view.settings = &disabled;
        assert_eq!(view.test_blocker(), Some("Turn on Auto ducking to test."));
    }

    #[test]
    fn discover_apps_filters_system_sounds_dedups_merges_and_sorts() {
        let chrome = ProcessName::new("chrome").expect("valid");
        let system = ProcessName::new("System").expect("valid");
        let audacity = ProcessName::new("Audacity").expect("valid");
        let chrome_path = Path::new("C:\\chrome.exe");

        let apps = discover_apps_from_iter([
            SessionInput {
                process_name: &chrome,
                display_name: "",
                exe_path: None,
                is_active: false,
                is_system_sounds: false,
            },
            SessionInput {
                process_name: &chrome,
                display_name: "Google Chrome",
                exe_path: Some(chrome_path),
                is_active: true,
                is_system_sounds: false,
            },
            SessionInput {
                process_name: &system,
                display_name: "System Sounds",
                exe_path: None,
                is_active: true,
                is_system_sounds: true,
            },
            SessionInput {
                process_name: &audacity,
                display_name: "Audacity",
                exe_path: None,
                is_active: false,
                is_system_sounds: false,
            },
        ]);
        assert_eq!(apps.len(), 2, "system sounds excluded and chrome deduped");
        assert_eq!(apps[0].process_name.as_str(), "Audacity");
        assert_eq!(apps[0].label(), "Audacity");
        assert_eq!(apps[1].process_name.as_str(), "chrome");
        assert_eq!(apps[1].label(), "Google Chrome (chrome)");
        assert_eq!(apps[1].exe_path.as_deref(), Some(chrome_path));
        assert!(
            apps[1].has_active_session,
            "active state should OR across merged sessions"
        );
    }

    #[test]
    fn commit_target_input_normalizes_and_defaults_blank_to_spotify() {
        assert_eq!(commit_target_input("  Spotify.exe  ").as_str(), "Spotify");
        assert_eq!(commit_target_input("foobar2000.EXE").as_str(), "foobar2000");
        assert_eq!(commit_target_input("   ").as_str(), "Spotify");
    }

    #[test]
    fn build_trigger_rows_unions_configured_and_discovered_excluding_target() {
        let settings = AppSettings {
            target_process_name: ProcessName::new("Spotify").expect("valid"),
            trigger_processes: vec![
                ProcessName::new("FL64").expect("valid"),
                ProcessName::new("Spotify").expect("valid"),
            ],
            ..AppSettings::default()
        };

        let discovered = vec![
            DiscoveredApp {
                process_name: ProcessName::new("chrome").expect("valid"),
                display_name: "Google Chrome".to_owned(),
                exe_path: Some(PathBuf::from("C:\\chrome.exe")),
                has_active_session: true,
            },
            DiscoveredApp {
                process_name: ProcessName::new("spotify").expect("valid"),
                display_name: "Spotify".to_owned(),
                exe_path: Some(PathBuf::from("C:\\spotify.exe")),
                has_active_session: true,
            },
        ];

        let rows = build_trigger_rows(&settings, &discovered);
        assert_eq!(rows.len(), 2, "target app must be excluded");
        assert_eq!(rows[0].process_name.as_str(), "FL64");
        assert!(rows[0].selected && rows[0].missing);
        assert_eq!(rows[1].process_name.as_str(), "chrome");
        assert_eq!(rows[1].label, "Google Chrome");
        assert!(!rows[1].selected && !rows[1].missing);
    }

    #[test]
    fn trigger_names_distinguish_idle_sessions_and_duplicate_display_names() {
        let app = |process: &str, display: &str| DiscoveredApp {
            process_name: ProcessName::new(process).expect("valid"),
            display_name: display.to_owned(),
            exe_path: None,
            has_active_session: false,
        };
        let apps = [
            app("msedgewebview2", "msedgewebview2"),
            app("alpha", "Browser"),
            app("beta", "Browser"),
        ];
        let settings = AppSettings {
            trigger_processes: vec![apps[0].process_name.clone()],
            ..AppSettings::default()
        };
        let rows = build_trigger_rows(&settings, &apps);
        assert!(rows[0].selected && !rows[0].missing);
        assert_eq!(rows[0].label, "WebView2");
        assert_eq!(rows[1].label, "alpha");
        assert_eq!(rows[2].label, "beta");
    }

    #[test]
    fn release_hint_respects_the_meter_floor_and_saved_threshold() {
        for (threshold_db, hint) in [
            (-48.0, "Releases below -51 dB"),
            (-24.5, "Releases below -27.5 dB"),
            (-54.0, "Releases below -57 dB"),
            (-57.0, "Releases when inactive"),
            (-60.0, "Releases when inactive"),
        ] {
            let settings = AppSettings {
                threshold_db,
                ..AppSettings::default()
            };
            assert_eq!(super::release_hint(&settings), hint);
        }
    }

    #[test]
    fn snap_threshold_db_clamps_and_snaps_to_3db_steps() {
        assert_eq!(snap_threshold_db(-90), -60);
        assert_eq!(snap_threshold_db(10), 0);
        assert_eq!(snap_threshold_db(-30), -30);
        assert_eq!(snap_threshold_db(-29), -30);
        assert_eq!(snap_threshold_db(-28), -27);
    }

    #[test]
    fn duck_percent_round_trips_within_bounds() {
        assert_eq!(duck_factor_to_percent(0.25), 25);
        assert_eq!(duck_factor_to_percent(0.0), 1);
        assert_eq!(duck_factor_to_percent(1.5), 100);
        assert!((percent_to_duck_factor(25) - 0.25).abs() < f64::EPSILON);
        assert!((percent_to_duck_factor(0) - 0.01).abs() < f64::EPSILON);
    }

    #[test]
    fn status_dot_tone_maps_all_duck_states() {
        assert_eq!(status_dot_tone(DuckState::Ducking), StatusDotTone::Active);
        assert_eq!(status_dot_tone(DuckState::Ducked), StatusDotTone::Active);
        assert_eq!(status_dot_tone(DuckState::Holding), StatusDotTone::Active);
        assert_eq!(status_dot_tone(DuckState::Releasing), StatusDotTone::Active);
        assert_eq!(status_dot_tone(DuckState::Normal), StatusDotTone::Normal);
        assert_eq!(
            status_dot_tone(DuckState::Disabled),
            StatusDotTone::Disabled
        );
    }
}
