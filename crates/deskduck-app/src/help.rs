//! `Help` tab view rendering `Jost` reference documentation for `DeskDuck`.

use iced::widget::{column, container, scrollable, text};
use iced::{Element, Length};

use crate::app::Message;
use crate::theme::{self, FONT_UI_BOLD, SP_2, SP_3, SP_4, TEXT_BASE, TEXT_SM};

const PROSE_MAX_WIDTH: f32 = 640.0;

const HELP_SECTIONS: &[(&str, &[&str])] = &[
    (
        "Quick setup",
        &[
            "1. Open Controls. Under Music app, choose Pick app or type a process name and press Enter to apply it.",
            "2. Start playback in your music app. In Trigger apps, check the apps that should lower your music.",
            "3. Turn on Auto ducking. When the music is at its normal volume, choose Test Duck on Controls to hear it lower and return.",
            "Hover over the output or a trigger to see its full name. Use Ctrl+Tab or Ctrl+Shift+Tab to switch tabs. Press Tab or Shift+Tab to focus Auto ducking, then Space to switch it on or off. On Controls, Tab also reaches the music app and timing knobs. Use the arrow keys to adjust a focused knob.",
        ],
    ),
    (
        "Troubleshooting",
        &[
            "Can't run Test Duck? Turn on Auto ducking, apply any edit to the Music app name, and start playback. If Controls says Check audio output, make sure the music is playing through the output in the header. If DeskDuck is checking audio or the music is already lowered, wait for normal volume and try again.",
            "Music still quiet? An active trigger can keep it lowered. HOLDING means DeskDuck is waiting to restore the volume. RELEASING means the volume is coming back up. To stop ducking, turn off Auto ducking.",
            "Trigger app missing? No session in Controls or No trigger session in Sessions means the app has no audio session on this output. Play audio in the trigger app and check its output. In Sessions, choose Edit triggers if the wrong app is selected.",
            "Meter shows N/A? The level is unavailable. A reading of -60 dB is a measured level at the display floor.",
        ],
    ),
    (
        "Detection modes",
        &[
            "Session activity: lowers your music whenever a checked trigger app has an ACTIVE Windows audio session, regardless of loudness. When the Sessions tab is closed, DeskDuck stops polling peak meters so idle CPU stays at 0%.",
            "Audio level: lowers your music when a checked trigger app reaches your threshold (-60 dB to 0 dB, in 3 dB steps). At -48 dB, the trigger stays active until it falls below -51 dB. At -57 or -60 dB, the session must go inactive before the trigger clears. Watch the Level column in the Sessions tab to pick a threshold.",
        ],
    ),
    (
        "Settings and status",
        &[
            "Duck to (1% to 100%): how low the music drops as a percentage of its normal volume. 25% is the default; 1% is nearly silent.",
            "Attack / Hold / Release: Attack sets how fast the music drops, Hold sets how long DeskDuck waits after triggers go quiet, and Release sets how fast the music comes back up.",
            "Status: READY (normal volume), DUCKING (volume is dropping), DUCKED (volume is lowered), HOLDING (waiting to restore), RELEASING (restoring volume), and DISABLED (Auto ducking off).",
        ],
    ),
    (
        "Volume safety",
        &[
            "DeskDuck only changes the target app's Windows audio session. System master volume and other apps are never touched.",
            "Before ducking, DeskDuck records the target's volume and restores it when triggers stop, when you turn DeskDuck off, or when you exit or shut down Windows.",
            "If the target closes mid-duck, DeskDuck saves the pending volume to settings.json and restores it the next time the app opens. Manual volume changes you make are left alone.",
        ],
    ),
    (
        "System tray and window behavior",
        &[
            "Closing the window hides DeskDuck to the system tray and destroys the window surface to keep memory low.",
            "Double-click the tray icon, or launch DeskDuck again, to bring the window back. Right-click the tray icon to toggle Auto ducking, run Test Duck, open Sessions, Log, or Help directly, or exit DeskDuck.",
        ],
    ),
    (
        "Sessions, Log, and terms",
        &[
            "Sessions lists the music app first, then triggers, then other apps. Each row is a Windows audio session. Hover over a name or press Ctrl+I to see full names and process IDs. Press Esc to collapse details.",
            "Use Page Up and Page Down to scroll, or Home and End to jump to the first or last row.",
            "During ducking, amber marks each trigger app’s loudest active session in Audio level mode, or all its active sessions in Session activity mode. A music session turns green and reads DUCKED when its measured volume is below its own starting level. Mixed means the music sessions have different volumes. Hover over a music session or open details to see its volume.",
            "Opening Sessions enables 10 Hz meter polling; leaving the tab or closing to tray turns it off in Session activity mode.",
            "Log: keeps the last 300 timestamped events, with Auto-scroll and Clear controls.",
            "dB (decibel): level scale where 0 dB is full scale. Higher thresholds like -12 dB need louder audio; lower thresholds like -48 dB react to quieter audio.",
        ],
    ),
];

/// Renders the `Help` tab with structured `Jost` documentation.
pub(crate) fn view_help() -> Element<'static, Message> {
    let mut doc = column![].spacing(SP_4).width(Length::Fill);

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
