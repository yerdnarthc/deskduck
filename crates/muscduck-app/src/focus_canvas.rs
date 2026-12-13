//! Let iced's Tab operations visit the canvas alongside the target text input.
//! Canvas implements all the widget behavior except focus traversal.

use iced::advanced::widget::{Id, Operation, Tree, operation::Focusable, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, renderer};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::canvas::{self, Action, Canvas, Geometry};
use iced::widget::{container, stack};
use iced::{Border, Color, Element, Event, Fill, Length, Rectangle, Renderer, Size, Theme, mouse};

use crate::app::Message;
use crate::theme::ACCENT;

/// Pointer focus keeps keyboard commands and Tab order without a navigation ring.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Focus {
    #[default]
    None,
    Pointer,
    Keyboard,
}

impl Focusable for Focus {
    fn is_focused(&self) -> bool {
        *self != Self::None
    }

    fn focus(&mut self) {
        *self = Self::Keyboard;
    }

    fn unfocus(&mut self) {
        *self = Self::None;
    }
}

pub(crate) fn canvas<P: iced::widget::canvas::Program<Message> + 'static>(
    id: Option<&'static str>,
    program: P,
) -> Element<'static, Message>
where
    P::State: Focusable,
{
    Element::new(FocusableCanvas {
        id: id.map(Id::new),
        canvas: Canvas::new(program).width(Fill).height(Fill),
        show_outline: None,
    })
}

struct FocusableCanvas<P: iced::widget::canvas::Program<Message>> {
    id: Option<Id>,
    canvas: Canvas<P, Message>,
    show_outline: Option<fn(&P::State) -> bool>,
}

impl<P: iced::widget::canvas::Program<Message>> Widget<Message, Theme, Renderer>
    for FocusableCanvas<P>
where
    P::State: Focusable,
{
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.focusable(
            self.id.as_ref(),
            layout.bounds(),
            tree.state.downcast_mut::<P::State>(),
        );
    }

    fn tag(&self) -> tree::Tag {
        self.canvas.tag()
    }
    fn state(&self) -> tree::State {
        self.canvas.state()
    }
    fn size(&self) -> Size<Length> {
        self.canvas.size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.canvas.layout(tree, renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.canvas.update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.canvas
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.canvas
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
        if self
            .show_outline
            .is_some_and(|show| show(tree.state.downcast_ref::<P::State>()))
        {
            // A quad tracks damage for the whole border, including antialiased
            // edge pixels that tiny-skia can miss when clearing a canvas stroke.
            renderer::Renderer::fill_quad(
                renderer,
                renderer::Quad {
                    bounds: layout.bounds(),
                    border: Border {
                        color: ACCENT,
                        width: 1.5,
                        radius: 6.0.into(),
                    },
                    snap: true,
                    ..renderer::Quad::default()
                },
                Color::TRANSPARENT,
            );
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Activation {
    Space,
    EnterOrSpace,
}

pub(crate) fn action(
    control: Element<'static, Message>,
    message: Message,
    activation: Activation,
    inset: f32,
) -> Element<'static, Message> {
    let overlay = Element::new(FocusableCanvas {
        id: None,
        canvas: Canvas::new(ActionRing {
            message,
            activation,
            inset,
        })
        .width(Fill)
        .height(Fill),
        show_outline: Some(|focus| *focus == Focus::Keyboard),
    });
    stack![container(control).padding(inset), overlay].into()
}

struct ActionRing {
    message: Message,
    activation: Activation,
    inset: f32,
}

impl Activation {
    const fn accepts(self, key: Named) -> bool {
        matches!(key, Named::Space) || matches!((self, key), (Self::EnterOrSpace, Named::Enter))
    }
}

impl canvas::Program<Message> for ActionRing {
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
                *state = if cursor.is_over(bounds.shrink(self.inset)) {
                    Focus::Pointer
                } else {
                    Focus::None
                };
                redraw.then(Action::request_redraw)
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(key),
                repeat: false,
                modifiers,
                ..
            }) if state.is_focused() && modifiers.is_empty() && self.activation.accepts(*key) => {
                Some(Action::publish(self.message.clone()).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _: &Focus,
        _: &Renderer,
        _: &Theme,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::SP_1;
    use iced::Point;
    use iced::keyboard::{
        Modifiers,
        key::{NativeCode, Physical},
    };
    use iced::widget::canvas::Program;

    const fn switch_ring() -> ActionRing {
        ActionRing {
            message: Message::ToggleEnabled,
            activation: Activation::Space,
            inset: SP_1,
        }
    }

    #[test]
    fn clicking_a_tabbed_switch_clears_the_ring_but_keeps_focus() {
        let mut state = Focus::default();
        state.focus();
        assert_eq!(state, Focus::Keyboard);
        let bounds = Rectangle::with_size(iced::Size::new(200.0, 40.0));
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        for x in [32.0, 140.0] {
            let cursor = mouse::Cursor::Available(Point::new(x, 20.0));
            let redraw = switch_ring().update(&mut state, &press, bounds, cursor);
            assert!(redraw.is_some());
            assert_eq!(state, Focus::Pointer);
            assert!(state.is_focused());
            state.focus();
        }
        let _ = switch_ring().update(&mut state, &press, bounds, mouse::Cursor::Unavailable);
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
            switch_ring()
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
