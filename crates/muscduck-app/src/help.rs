//! Topic navigation and reference content for the Help tab.

use iced::widget::{Id, button, column, container, row, rule, scrollable, text};
use iced::{Element, Length, padding};

use crate::app::Message;
use crate::focus_canvas::{self, Activation};
use crate::theme::{self, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, TEXT_SM, TEXT_XL};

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

pub(crate) fn view_help(active: HelpTopic) -> Element<'static, Message> {
    let topics = row(HelpTopic::ALL.map(|topic| topic_button(topic, active)))
        .spacing(SP_1)
        .width(Length::Fill)
        .wrap();
    let navigation = container(topics).width(Length::Fill).padding([SP_2, SP_4]);

    let doc = column(
        active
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

    column![
        navigation,
        rule::horizontal(1).style(theme::rule_style),
        body
    ]
    .height(Length::Fill)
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
