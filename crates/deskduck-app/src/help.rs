//! `Help` tab view rendering `Jost` reference documentation for `DeskDuck`.

use iced::widget::{column, container, rule, scrollable, text};
use iced::{Element, Length};

use crate::app::Message;
use crate::theme::{self, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, TEXT_BASE, TEXT_SM, TEXT_XL};

const PROSE_MAX_WIDTH: f32 = 640.0;

/// Renders the `Help` tab with structured `Jost` documentation.
pub(crate) fn view_help() -> Element<'static, Message> {
    let doc = column![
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
        section(
            "1. Quick setup",
            vec![
                "DeskDuck keeps your background music at full volume until one of your chosen trigger apps makes sound, then smoothly dips the music and brings it back when things go quiet.",
                "1) Under WHAT TO DUCK, pick your music app (usually Spotify) or type any process name with or without .exe.",
                "2) Under WHEN TO DUCK, check the trigger apps that should dip your music (for example, your DAW, game engine, or browser).",
                "3) Flip the Enabled switch on. Use Test Duck anytime to preview a dip-and-restore cycle.",
            ],
        ),
        section(
            "2. Detection modes: Activity vs. Level",
            vec![
                "Session activity: dips your music whenever any checked trigger app has an ACTIVE Windows audio session, regardless of loudness. This is the most efficient mode — when the Sessions tab is closed, DeskDuck performs zero background meter polling (0% CPU idle).",
                "Audio level: dips only while a checked trigger app's peak level exceeds your dBFS threshold slider (-60 dB to 0 dB, in 3 dB steps). A built-in 3 dB release hysteresis prevents flickering when audio hovers near the threshold. Open the Sessions tab to watch live dB levels and dial in the right threshold.",
            ],
        ),
        section(
            "3. Settings & status",
            vec![
                "Duck to (1%–100%): target volume as a percentage of your music app's normal volume. 25% is the default; 1% is near-silent.",
                "Attack / Hold / Release: controls how quickly the music dips (Attack), how long DeskDuck waits after triggers go quiet (Hold), and how smoothly the music fades back up (Release).",
                "Status badges: NORMAL (untouched), DUCKING / DUCKED (trigger active, music lowered), HOLDING / RELEASING (returning to normal), and DISABLED (master switch off).",
            ],
        ),
        section(
            "4. Volume safety",
            vec![
                "DeskDuck only adjusts the target app's individual Windows audio session — it never touches your system master volume or other applications.",
                "Before ducking, DeskDuck records your target app's current volume and restores it automatically when triggers stop, when you disable DeskDuck, when you exit, or when Windows logs out or shuts down.",
                "If your target app closes mid-duck, DeskDuck saves the pending restore volume to settings.json and restores it safely the next time the app returns, while respecting manual volume adjustments you make yourself.",
            ],
        ),
        section(
            "5. System tray & window behavior",
            vec![
                "Closing the DeskDuck window hides it to the Windows system tray and destroys the window surface so DeskDuck sits quietly in the background with minimal memory.",
                "Double-click the tray icon — or launch DeskDuck again — to reopen and focus the window. Right-click the tray icon to toggle Enabled, run Test Duck, jump directly to Sessions, Log, or Help, or choose Exit DeskDuck to restore volume and quit.",
            ],
        ),
        section(
            "6. Behind the scenes & glossary",
            vec![
                "Sessions tab: lists live Windows audio sessions with app icons, PID, state, live dB level (-60 dB floor), and role (TARGET or TRIGGER). Rows currently causing a duck are highlighted in soft amber. Opening Sessions turns on 10 Hz meter polling; leaving the tab or closing to tray turns it back off automatically in Activity mode.",
                "Log tab: shows up to 300 timestamped events with Auto-scroll and Clear controls.",
                "dB (decibel): loudness scale where 0 dB is full scale and -60 dB is silence. Higher thresholds (e.g. -12 dB) require louder sound; lower thresholds (e.g. -48 dB) trigger on quieter sound.",
            ],
        ),
    ]
    .spacing(SP_4)
    .width(Length::Fill);

    let constrained = container(doc)
        .max_width(PROSE_MAX_WIDTH)
        .padding([SP_3, SP_4]);

    scrollable(constrained)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_scrollable)
        .into()
}

fn section(heading: &'static str, paragraphs: Vec<&'static str>) -> Element<'static, Message> {
    let mut col = column![text(heading).font(FONT_UI_BOLD).size(TEXT_BASE)].spacing(SP_2);
    for body in paragraphs {
        col = col.push(
            text(body)
                .size(TEXT_SM)
                .line_height(text::LineHeight::Relative(1.35)),
        );
    }
    col.width(Length::Fill).into()
}
