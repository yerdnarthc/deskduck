//! Keyboard support for the native toggler. Pointer events pass through to iced.
use iced::advanced::widget::operation::Focusable;
use iced::keyboard::{Key, key::Named};
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke};
use iced::widget::{container, stack};
use iced::{Element, Event, Point, Rectangle, Renderer, Theme, keyboard, mouse};

use crate::app::Message;
use crate::focus_canvas::Focus;
use crate::theme::{ACCENT, SP_1};

pub(crate) fn focusable(toggle: Element<'static, Message>) -> Element<'static, Message> {
    // No scroll target ID. Focusing the persistent header must leave the tab in place.
    stack![
        container(toggle).padding(SP_1),
        crate::focus_canvas::canvas(None, FocusRing)
    ]
    .into()
}

struct FocusRing;

impl canvas::Program<Message> for FocusRing {
    type State = Focus;

    fn update(
        &self,
        state: &mut Focus,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let redraw = *state == Focus::Keyboard;
                *state = if cursor.is_over(bounds.shrink(SP_1)) {
                    Focus::Pointer
                } else {
                    Focus::None
                };
                redraw.then(Action::request_redraw)
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Space),
                repeat: false,
                modifiers,
                ..
            }) if state.is_focused() && modifiers.is_empty() => {
                Some(Action::publish(Message::ToggleEnabled).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Focus,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        if *state != Focus::Keyboard {
            return vec![];
        }
        let mut frame = Frame::new(renderer, bounds.size());
        // Include the stroke in tiny-skia's damage region when focus moves.
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), iced::Color::TRANSPARENT);
        let outline =
            Path::rounded_rectangle(Point::new(1.0, 1.0), bounds.shrink(1.0).size(), 6.0.into());
        frame.stroke(
            &outline,
            Stroke::default().with_color(ACCENT).with_width(1.5),
        );
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{
        Modifiers,
        key::{NativeCode, Physical},
    };
    use iced::widget::canvas::Program;

    #[test]
    fn clicking_a_tabbed_switch_clears_the_ring_but_keeps_focus() {
        let mut state = Focus::default();
        state.focus();
        assert_eq!(state, Focus::Keyboard);
        let bounds = Rectangle::with_size(iced::Size::new(200.0, 40.0));
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        for x in [32.0, 140.0] {
            let cursor = mouse::Cursor::Available(Point::new(x, 20.0));
            let redraw = FocusRing.update(&mut state, &press, bounds, cursor);
            assert!(redraw.is_some());
            assert_eq!(state, Focus::Pointer);
            assert!(state.is_focused());
            state.focus();
        }
        let _ = FocusRing.update(&mut state, &press, bounds, mouse::Cursor::Unavailable);
        assert!(!state.is_focused());
    }

    #[test]
    fn space_toggles_once_only_with_focus_and_no_modifiers() {
        let mut state = Focus::default();
        let press = |state: &mut Focus, modifiers, repeat| {
            let event = Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Space),
                modified_key: Key::Named(Named::Space),
                physical_key: Physical::Unidentified(NativeCode::Unidentified),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat,
            });
            FocusRing
                .update(
                    state,
                    &event,
                    Rectangle::default(),
                    mouse::Cursor::Unavailable,
                )
                .and_then(|action| action.into_inner().0)
        };
        assert!(press(&mut state, Modifiers::empty(), false).is_none());
        state.focus();
        assert!(matches!(
            press(&mut state, Modifiers::empty(), false),
            Some(Message::ToggleEnabled)
        ));
        assert!(press(&mut state, Modifiers::empty(), true).is_none());
        assert!(press(&mut state, Modifiers::CTRL, false).is_none());
        state.unfocus();
        assert!(press(&mut state, Modifiers::empty(), false).is_none());
    }
}
