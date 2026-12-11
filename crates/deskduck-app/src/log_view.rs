//! Pure log formatting/capping helpers and the `Log` tab view displaying
//! timestamped events in `Iosevka` (capped at 300 lines) with Auto-scroll
//! and Clear controls.

use std::collections::VecDeque;

use iced::widget::{Space, button, checkbox, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length};
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::app::Message;
use crate::theme::{self, FONT_MONO, FONT_UI_BOLD, SP_1, SP_2, SP_3, SP_4, TEXT_SM, TEXT_XS};

/// Maximum number of log lines retained in memory (matching `v1.0.1-beta`).
pub(crate) const MAX_LOG_LINES: usize = 300;

/// Read-only state borrowed by [`view_log`].
pub(crate) struct LogViewState<'a> {
    pub(crate) lines: &'a VecDeque<String>,
    pub(crate) auto_scroll: bool,
    pub(crate) scroll_id: &'a iced::widget::Id,
}

/// Returns the current local `(hour, minute, second)` from Windows.
pub(crate) fn local_time_hms() -> (u16, u16, u16) {
    // SAFETY: `GetLocalTime` is a thread-safe Win32 query with no preconditions or pointer arguments.
    let st = unsafe { GetLocalTime() };
    (st.wHour, st.wMinute, st.wSecond)
}

/// Formats a log message with a `[HH:MM:SS]` prefix matching `v1.0.1-beta`.
pub(crate) fn format_log_entry(hour: u16, minute: u16, second: u16, message: &str) -> String {
    format!("[{hour:02}:{minute:02}:{second:02}] {message}")
}

/// Appends `formatted_line` to `buffer`, evicting oldest lines so `buffer.len() <= cap`.
pub(crate) fn push_log_line(buffer: &mut VecDeque<String>, formatted_line: String, cap: usize) {
    if cap == 0 {
        buffer.clear();
        return;
    }
    buffer.push_back(formatted_line);
    while buffer.len() > cap {
        buffer.pop_front();
    }
}

/// Renders the `Log` tab with timestamped `Iosevka` lines, Auto-scroll checkbox, and Clear button.
pub(crate) fn view_log<'a>(state: &LogViewState<'a>) -> Element<'a, Message> {
    let log_content: Element<'a, Message> = if state.lines.is_empty() {
        container(
            text("No events logged yet. Audio state changes and device switches will appear here.")
                .size(TEXT_SM)
                .style(theme::muted_text),
        )
        .width(Length::Fill)
        .padding(SP_4)
        .into()
    } else {
        let mut lines_col = column![].spacing(SP_1).width(Length::Fill);
        for line in state.lines {
            lines_col = lines_col.push(
                text(line.as_str())
                    .font(FONT_MONO)
                    .size(TEXT_XS)
                    .line_height(text::LineHeight::Relative(1.3)),
            );
        }
        lines_col.into()
    };

    let log_box = container(
        scrollable(log_content)
            .id(state.scroll_id.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_scrollable),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(SP_2)
    .style(theme::list_box_container);

    let auto_scroll_checkbox = checkbox(state.auto_scroll)
        .label("Auto-scroll")
        .size(16.0)
        .text_size(TEXT_SM)
        .on_toggle(Message::ToggleLogAutoScroll)
        .style(theme::app_checkbox);

    let clear_button = button(text("Clear").font(FONT_UI_BOLD).size(TEXT_SM))
        .padding([SP_2, SP_3])
        .style(theme::secondary_button)
        .on_press_maybe((!state.lines.is_empty()).then_some(Message::ClearLog));

    let toolbar = row![
        auto_scroll_checkbox,
        Space::new().width(Length::Fill),
        clear_button
    ]
    .spacing(SP_2)
    .align_y(Alignment::Center);

    let content = column![log_box, toolbar]
        .spacing(SP_2)
        .width(Length::Fill)
        .height(Length::Fill);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([SP_3, SP_4])
        .into()
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::{MAX_LOG_LINES, format_log_entry, push_log_line};

    #[test]
    fn format_log_entry_zero_pads_timestamp() {
        assert_eq!(
            format_log_entry(9, 5, 3, "Ducking started"),
            "[09:05:03] Ducking started",
            "single-digit h/m/s must be zero-padded"
        );
        assert_eq!(
            format_log_entry(23, 59, 59, "Restored"),
            "[23:59:59] Restored",
            "two-digit h/m/s preserved"
        );
    }

    #[test]
    fn push_log_line_enforces_fifo_cap() {
        let mut buf = VecDeque::new();
        for i in 0..=MAX_LOG_LINES + 5 {
            push_log_line(&mut buf, format!("line {i}"), MAX_LOG_LINES);
        }
        assert_eq!(buf.len(), MAX_LOG_LINES, "buffer must stay capped at 300");
        assert_eq!(
            buf.front().map(String::as_str),
            Some("line 6"),
            "oldest lines must be evicted FIFO"
        );
        assert_eq!(
            buf.back().map(String::as_str),
            Some("line 305"),
            "newest line must remain at back"
        );
    }
}
