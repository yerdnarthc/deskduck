//! Keyboard support for the native toggler.

use iced::Element;

use crate::app::Message;
use crate::focus_canvas::{self, Activation};
use crate::theme::SP_1;

pub(crate) fn focusable(toggle: Element<'static, Message>) -> Element<'static, Message> {
    focus_canvas::action(toggle, Message::ToggleEnabled, Activation::Space, SP_1)
}
