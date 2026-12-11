//! `Help` tab view rendering `Jost` reference documentation for `DeskDuck`.

use iced::widget::{column, container, rule, scrollable, text};
use iced::{Element, Length};

use crate::app::Message;
use crate::theme::{self, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, TEXT_BASE, TEXT_SM, TEXT_XL};

const PROSE_MAX_WIDTH: f32 = 640.0;

const HELP_SECTIONS: &[(&str, &[&str])] = &[
    (
        "1. Quick setup",
        &[
            "DeskDuck leaves your music at full volume until a trigger app plays sound. When it does, DeskDuck lowers the music, holds it down while the trigger is active, and brings it back when things go quiet.",
            "1) Under WHAT TO DUCK, pick your music app (such as Spotify) or type any process name with or without .exe.",
            "2) Under WHEN TO DUCK, check the apps that should lower your music (for example, a DAW or a browser).",
            "3) Turn Enabled on. Click Test Duck anytime to preview a dip and restore.",
        ],
    ),
    (
        "2. Detection modes: Activity vs. Level",
        &[
            "Session activity: lowers your music whenever a checked trigger app has an ACTIVE Windows audio session, regardless of loudness. When the Sessions tab is closed, DeskDuck stops polling peak meters so idle CPU stays at 0%.",
            "Audio level: lowers your music only while a checked trigger app exceeds your dBFS threshold (-60 dB to 0 dB, in 3 dB steps). Release happens 3 dB below the threshold so volume does not flicker near the cutoff. Watch the Level column in the Sessions tab to pick a threshold.",
        ],
    ),
    (
        "3. Settings and status",
        &[
            "Duck to (1% to 100%): how low the music drops as a percentage of its normal volume. 25% is the default; 1% is nearly silent.",
            "Attack / Hold / Release: Attack sets how fast the music drops, Hold sets how long DeskDuck waits after triggers go quiet, and Release sets how fast the music comes back up.",
            "Status: NORMAL (untouched), DUCKING / DUCKED (trigger active, music lowered), HOLDING / RELEASING (returning to normal), and DISABLED (master switch off).",
        ],
    ),
    (
        "4. Volume safety",
        &[
            "DeskDuck only changes the target app's Windows audio session. System master volume and other apps are never touched.",
            "Before ducking, DeskDuck records the target's volume and restores it when triggers stop, when you turn DeskDuck off, or when you exit or shut down Windows.",
            "If the target closes mid-duck, DeskDuck saves the pending volume to settings.json and restores it the next time the app opens. Manual volume changes you make are left alone.",
        ],
    ),
    (
        "5. System tray and window behavior",
        &[
            "Closing the window hides DeskDuck to the system tray and destroys the window surface to keep memory low.",
            "Double-click the tray icon, or launch DeskDuck again, to bring the window back. Right-click the tray icon to toggle Enabled, run Test Duck, open Sessions, Log, or Help directly, or exit DeskDuck.",
        ],
    ),
    (
        "6. Sessions, Log, and terms",
        &[
            "Sessions: lists live Windows audio sessions with app icons, PID, state, live dB level (-60 dB floor), and role (TARGET or TRIGGER). Rows currently causing a duck are highlighted in amber. Opening Sessions enables 10 Hz meter polling; leaving the tab or closing to tray turns it off in Activity mode.",
            "Log: keeps the last 300 timestamped events, with Auto-scroll and Clear controls.",
            "dB (decibel): loudness scale where 0 dB is full scale and -60 dB is silence. Higher thresholds like -12 dB need louder audio; lower thresholds like -48 dB react to quieter audio.",
        ],
    ),
];

/// Renders the `Help` tab with structured `Jost` documentation.
pub(crate) fn view_help() -> Element<'static, Message> {
    let mut doc = column![
        column![
            text("DeskDuck User Guide")
                .font(FONT_UI_BOLD)
                .size(TEXT_XL)
                .style(theme::accent_text),
            text("Automatic background-music ducking for Windows.")
                .size(TEXT_SM)
                .style(theme::muted_text),
        ]
        .spacing(SP_1),
        rule::horizontal(1).style(theme::rule_style),
    ]
    .spacing(SP_4)
    .width(Length::Fill);

    for &(heading, paragraphs) in HELP_SECTIONS {
        doc = doc.push(section(heading, paragraphs));
    }

    let constrained = container(doc)
        .max_width(PROSE_MAX_WIDTH)
        .padding([SP_3, SP_4]);

    scrollable(constrained)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_scrollable)
        .into()
}

fn section(heading: &'static str, paragraphs: &[&'static str]) -> Element<'static, Message> {
    let mut col = column![text(heading).font(FONT_UI_BOLD).size(TEXT_BASE)].spacing(SP_2);
    for &body in paragraphs {
        col = col.push(
            text(body)
                .size(TEXT_SM)
                .line_height(text::LineHeight::Relative(1.35)),
        );
    }
    col.width(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::HELP_SECTIONS;

    #[test]
    fn help_copy_uses_plain_punctuation() {
        for &(heading, paragraphs) in HELP_SECTIONS {
            assert!(
                !heading.contains('—') && !heading.contains("->"),
                "Help heading must use plain punctuation: {heading}"
            );
            for &body in paragraphs {
                assert!(
                    !body.contains('—') && !body.contains("->"),
                    "Help paragraph must use plain punctuation: {body}"
                );
            }
        }
    }
}
