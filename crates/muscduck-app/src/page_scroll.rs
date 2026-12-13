//! Keyboard scrolling that leaves a little context from the previous page.

use iced::advanced::widget::{
    self, Operation,
    operation::scrollable::{AbsoluteOffset, RelativeOffset, Scrollable},
};
use iced::keyboard::key::Named;

use crate::app::Message;

/// Page by the actual list viewport, leaving one row of context.
#[derive(Debug, Clone, Copy)]
pub(crate) enum PageScroll {
    First,
    Last,
    Previous,
    Next,
}

impl PageScroll {
    pub(crate) fn from_key(key: Named) -> Option<Self> {
        match key {
            Named::Home => Some(Self::First),
            Named::End => Some(Self::Last),
            Named::PageUp => Some(Self::Previous),
            Named::PageDown => Some(Self::Next),
            _ => None,
        }
    }

    pub(crate) fn task(self, target: widget::Id) -> iced::Task<Message> {
        widget::operate(ScrollPage {
            direction: self,
            target,
        })
    }
}

struct ScrollPage {
    direction: PageScroll,
    target: widget::Id,
}

impl Operation<Message> for ScrollPage {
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
        if id != Some(&self.target) {
            return;
        }
        match self.direction {
            PageScroll::First => state.snap_to(RelativeOffset::START.into()),
            PageScroll::Last => state.snap_to(RelativeOffset::END.into()),
            PageScroll::Previous | PageScroll::Next => {
                let page = (bounds.height - 30.0).max(bounds.height * 0.5);
                let y = if matches!(self.direction, PageScroll::Next) {
                    page
                } else {
                    -page
                };
                state.scroll_by(AbsoluteOffset { x: 0.0, y }, bounds, content);
            }
        }
    }
}
