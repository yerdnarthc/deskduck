//! Topic navigation and reference content for the Help tab.

use iced::widget::{Id, Space, button, checkbox, column, container, row, rule, scrollable, text};
use iced::{Alignment, Element, Length, padding};

use crate::app::Message;
use crate::focus_canvas::{self, Activation};
use crate::theme::{
    self, FONT_MONO, FONT_UI, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, TEXT_SM, TEXT_XL, TEXT_XS,
};
use crate::updater::CURRENT_VERSION;

/// Current update-check status displayed in the Help/Updates panel.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) enum UpdateCheckStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(String),
    Error(String),
}

/// View state for the Help tab, including update preferences and manual check feedback.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HelpViewState<'a> {
    pub(crate) active: HelpTopic,
    pub(crate) check_for_updates: bool,
    pub(crate) update_status: &'a UpdateCheckStatus,
}

const PROSE_MAX_WIDTH: f32 = 640.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HelpTopic {
    #[default]
    Setup,
    Detection,
    Troubleshooting,
    Shortcuts,
}

enum Entry {
    Paragraph(&'static str),
    Definition(&'static str, &'static str),
    Step(&'static str, &'static str),
}

use Entry::{Definition, Paragraph, Step};

type Section = (&'static str, &'static [Entry]);

impl HelpTopic {
    const ALL: [Self; 4] = [
        Self::Setup,
        Self::Detection,
        Self::Troubleshooting,
        Self::Shortcuts,
    ];

    pub(crate) fn from_shortcut(key: &str) -> Option<Self> {
        match key {
            "1" => Some(Self::Setup),
            "2" => Some(Self::Detection),
            "3" => Some(Self::Troubleshooting),
            "4" => Some(Self::Shortcuts),
            _ => None,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Setup => "Setup",
            Self::Detection => "Detection & timing",
            Self::Troubleshooting => "Troubleshooting",
            Self::Shortcuts => "Shortcuts & tray",
        }
    }

    const fn sections(self) -> &'static [Section] {
        match self {
            Self::Setup => SETUP,
            Self::Detection => DETECTION,
            Self::Troubleshooting => TROUBLESHOOTING,
            Self::Shortcuts => SHORTCUTS,
        }
    }
}

const SETUP: &[Section] = &[(
    "Quick setup",
    &[
        Step(
            "1.",
            "Open Controls. Under Music app, choose Pick app or type a process name and press Enter to apply it.",
        ),
        Step(
            "2.",
            "Start playback in your music app. In Trigger apps, check the apps that should lower your music.",
        ),
        Step(
            "3.",
            "Turn on Auto ducking. When the music is at its normal volume, choose Test Duck on Controls to hear it lower and return.",
        ),
    ],
)];

const DETECTION: &[Section] = &[
    (
        "Detection modes",
        &[
            Definition(
                "Session activity",
                "An active Windows audio session from a checked trigger can lower your music even if the session is silent.",
            ),
            Definition(
                "Audio level",
                "A checked trigger lowers your music when it reaches the threshold. Use the Level column in Sessions to choose a threshold from -60 dB to 0 dB in 3 dB steps.",
            ),
            Definition(
                "Release example",
                "At -48 dB, the trigger stays active until its level falls below -51 dB or its session goes inactive.",
            ),
            Definition(
                "Meter floor",
                "With a threshold of -57 or -60 dB, the session must go inactive before the trigger clears.",
            ),
        ],
    ),
    (
        "Volume and timing",
        &[
            Definition(
                "Duck to",
                "How low the music drops as a percentage of its normal volume. The range is 1% to 100%, with a default of 25%.",
            ),
            Definition("Attack", "How fast the music drops."),
            Definition("Hold", "How long MuscDuck waits after triggers go quiet."),
            Definition("Release", "How fast the music comes back up."),
        ],
    ),
];

const TROUBLESHOOTING: &[Section] = &[
    (
        "Common problems",
        &[
            Definition(
                "Can't run Test Duck?",
                "Turn on Auto ducking, apply any edit to the Music app name, and start playback. If Controls says Check audio output, make sure the music is playing through the output in the header. If MuscDuck is checking audio or the music is already lowered, wait for normal volume and try again.",
            ),
            Definition(
                "Music still quiet?",
                "An active trigger can keep it lowered. HOLDING means MuscDuck is waiting to restore the volume. RELEASING means the volume is coming back up. To stop ducking, turn off Auto ducking.",
            ),
            Definition(
                "Trigger app missing?",
                "No session in Controls or No trigger session in Sessions means the app has no audio session on this output. Play audio in the trigger app and check its output. In Sessions, choose Edit triggers if the wrong app is selected.",
            ),
            Definition(
                "Meter shows N/A?",
                "The level is unavailable. A reading of -60 dB is a measured level at the display floor.",
            ),
        ],
    ),
    (
        "Volume safety",
        &[
            Paragraph(
                "MuscDuck only changes the target app's Windows audio session. System master volume and other apps are never touched.",
            ),
            Paragraph(
                "Before ducking, MuscDuck records the target's volume and restores it when triggers stop, when you turn MuscDuck off, or when you exit or shut down Windows.",
            ),
            Paragraph(
                "If the target closes mid-duck, MuscDuck saves the pending volume to settings.json and restores it the next time the app opens. Manual volume changes you make are left alone.",
            ),
        ],
    ),
    (
        "Reading the status",
        &[Paragraph(
            "READY means normal volume. DUCKING means the volume is dropping. DUCKED means the volume is lowered. HOLDING means waiting to restore. RELEASING means restoring volume. DISABLED means Auto ducking is off.",
        )],
    ),
    (
        "Sessions and Log",
        &[
            Paragraph(
                "Sessions lists the music app first, then triggers, then other apps. Each row is a Windows audio session.",
            ),
            Paragraph(
                "During ducking, amber marks each trigger app’s loudest active session in Audio level mode, or all its active sessions in Session activity mode. A music session turns green and reads DUCKED when its measured volume is below its own starting level. Mixed means the music sessions have different volumes. Hover over a music session or open details to see its volume.",
            ),
            Paragraph(
                "Opening Sessions enables 10 Hz meter polling. In Session activity mode, polling stops when you leave Sessions or close to the tray.",
            ),
            Paragraph(
                "Log keeps the last 300 timestamped events, with Auto-scroll and Clear controls.",
            ),
            Paragraph(
                "On the decibel (dB) scale, 0 dB is full scale. Higher thresholds like -12 dB need louder audio. Lower thresholds like -48 dB react to quieter audio.",
            ),
        ],
    ),
];

const SHORTCUTS: &[Section] = &[
    (
        "Keyboard and pointer",
        &[
            Definition("Switch tabs", "Press Ctrl+Tab or Ctrl+Shift+Tab."),
            Definition(
                "Switch Help topics",
                "Tab or Shift+Tab to a topic, then press Enter or Space. Ctrl+1 through Ctrl+4 open topics directly.",
            ),
            Definition(
                "Read a Help topic",
                "Use Page Up and Page Down to scroll, or Home and End to jump to the top or bottom.",
            ),
            Definition(
                "Toggle Auto ducking",
                "Use Tab or Shift+Tab to focus the switch, then press Space.",
            ),
            Definition(
                "Adjust Controls",
                "Tab reaches the music app field and timing knobs. Use the arrow keys to adjust a focused knob.",
            ),
            Definition(
                "Inspect Sessions",
                "Hover over a name or press Ctrl+I for full names and process IDs. Press Esc to collapse details. Use Page Up and Page Down to scroll, or Home and End to jump to the first or last row.",
            ),
            Definition("See full names", "Hover over the output or a trigger."),
        ],
    ),
    (
        "System tray",
        &[
            Paragraph(
                "Closing the window hides MuscDuck to the system tray. Double-click the tray icon or launch MuscDuck again to reopen the window.",
            ),
            Paragraph(
                "Right-click the tray icon to toggle Auto ducking, run Test Duck, open Sessions, Log, or Help directly, or exit MuscDuck.",
            ),
        ],
    ),
];

pub(crate) fn help_scroll_id() -> Id {
    Id::new("help-scrollable")
}

pub(crate) fn view_help<'a>(state: &HelpViewState<'a>) -> Element<'a, Message> {
    let topics = row(HelpTopic::ALL.map(|topic| topic_button(topic, state.active)))
        .spacing(SP_1)
        .width(Length::Fill)
        .wrap();
    let navigation = container(topics).width(Length::Fill).padding([SP_2, SP_4]);

    let doc = column(
        state
            .active
            .sections()
            .iter()
            .map(|&(title, entries)| section(title, entries)),
    )
    .spacing(SP_4)
    .width(Length::Fill);
    let body = scrollable(
        container(doc)
            .max_width(PROSE_MAX_WIDTH)
            .padding([SP_3, SP_4]),
    )
    .id(help_scroll_id())
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::app_scrollable);

    let updates = view_updates_bar(state);

    column![
        navigation,
        rule::horizontal(1).style(theme::rule_style),
        body,
        rule::horizontal(1).style(theme::rule_style),
        updates,
    ]
    .height(Length::Fill)
    .into()
}

fn view_updates_bar<'a>(state: &HelpViewState<'a>) -> Element<'a, Message> {
    let toggle = checkbox(state.check_for_updates)
        .label("Check for updates")
        .font(FONT_UI)
        .text_size(TEXT_SM)
        .size(16.0)
        .on_toggle(Message::ToggleCheckForUpdates)
        .style(theme::app_checkbox);
    let toggle = focus_canvas::action(
        toggle.into(),
        Message::ToggleCheckForUpdates(!state.check_for_updates),
        Activation::EnterOrSpace,
        0.0,
    );

    let checking = matches!(state.update_status, UpdateCheckStatus::Checking);
    let mut check_btn = button(
        text(if checking { "Checking..." } else { "Check now" })
            .font(FONT_UI_BOLD)
            .size(TEXT_SM),
    )
    .padding([SP_1, SP_3])
    .style(theme::secondary_button);
    if !checking {
        check_btn = check_btn.on_press(Message::CheckForUpdatesNow);
    }
    let check_btn = focus_canvas::action(
        check_btn.into(),
        Message::CheckForUpdatesNow,
        Activation::EnterOrSpace,
        0.0,
    );

    let version_label = text(format!("v{CURRENT_VERSION}"))
        .font(FONT_MONO)
        .size(TEXT_XS)
        .style(theme::muted_text);

    let controls_row = row![
        toggle,
        check_btn,
        Space::new().width(Length::Fill),
        version_label,
    ]
    .spacing(SP_3)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .wrap();

    let status_line: Option<Element<'a, Message>> = match state.update_status {
        UpdateCheckStatus::Idle if !state.check_for_updates => Some(
            text("Automatic update checks disabled")
                .size(TEXT_XS)
                .style(theme::muted_text)
                .into(),
        ),
        UpdateCheckStatus::Idle => None,
        UpdateCheckStatus::Checking => Some(
            text("Checking for updates...")
                .size(TEXT_XS)
                .style(theme::muted_text)
                .into(),
        ),
        UpdateCheckStatus::UpToDate => Some(
            text(format!("Up to date (v{CURRENT_VERSION})"))
                .size(TEXT_XS)
                .style(theme::success_text)
                .into(),
        ),
        UpdateCheckStatus::Available(version) => Some(
            text(format!("Update available: v{version}"))
                .size(TEXT_XS)
                .style(theme::accent_text)
                .into(),
        ),
        UpdateCheckStatus::Error(err) => Some(
            text(format!("Update check failed: {err}"))
                .size(TEXT_XS)
                .style(theme::danger_text)
                .into(),
        ),
    };

    let mut content = column![controls_row].spacing(SP_1).width(Length::Fill);
    if let Some(status) = status_line {
        content = content.push(status);
    }

    container(content)
        .width(Length::Fill)
        .padding([SP_2, SP_4])
        .into()
}

fn topic_button(topic: HelpTopic, active: HelpTopic) -> Element<'static, Message> {
    let message = Message::SelectHelpTopic(topic);
    let control = button(text(topic.label()).font(FONT_UI_BOLD).size(TEXT_SM))
        .padding(SP_2)
        .style(move |theme, status| {
            if topic == active {
                let mut style = theme::secondary_button(theme, status);
                style.text_color = theme::ACCENT;
                if status == button::Status::Hovered {
                    style.background = Some(theme::SURFACE_RAISED.into());
                }
                style
            } else {
                theme::dropdown_row_button(theme, status)
            }
        })
        .on_press(message.clone());
    focus_canvas::action(control.into(), message, Activation::EnterOrSpace, 0.0)
}

fn section(title: &'static str, entries: &[Entry]) -> Element<'static, Message> {
    let mut content = column![].spacing(SP_3).width(Length::Fill);
    for entry in entries {
        let item: Element<'static, Message> = match *entry {
            Paragraph(body) => body_text(body).into(),
            Definition(label, body) => column![
                text(label).font(FONT_UI_BOLD).size(TEXT_SM),
                container(body_text(body)).padding(padding::left(SP_2)),
            ]
            .spacing(SP_1)
            .into(),
            Step(number, body) => row![
                body_text(number).font(FONT_UI_BOLD).width(SP_4),
                body_text(body).width(Length::Fill),
            ]
            .spacing(SP_1)
            .into(),
        };
        content = content.push(item);
    }
    column![
        text(title).font(FONT_UI_BOLD).size(TEXT_XL),
        container(content).padding(padding::left(SP_3)),
    ]
    .spacing(SP_2)
    .width(Length::Fill)
    .into()
}

fn body_text(body: &'static str) -> text::Text<'static> {
    text(body)
        .size(TEXT_SM)
        .line_height(text::LineHeight::Relative(1.35))
}

#[cfg(test)]
mod tests {
    use super::{Definition, HelpTopic, Paragraph, Step};

    #[test]
    fn help_copy_uses_plain_punctuation() {
        fn check(value: &str) {
            assert!(
                !value.contains('—') && !value.contains("->"),
                "Help copy must use plain punctuation: {value}"
            );
        }

        for topic in HelpTopic::ALL {
            check(topic.label());
            for &(heading, entries) in topic.sections() {
                check(heading);
                for entry in entries {
                    match entry {
                        Paragraph(body) => check(body),
                        Definition(label, body) | Step(label, body) => {
                            check(label);
                            check(body);
                        }
                    }
                }
            }
        }
    }
}
