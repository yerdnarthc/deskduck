//! Let iced's Tab operations visit the canvas alongside the target text input.
//! Canvas implements all the widget behavior except focus traversal.

use iced::advanced::widget::{Id, Operation, Tree, operation::Focusable, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, renderer};
use iced::widget::canvas::Canvas;
use iced::{Element, Event, Fill, Length, Rectangle, Renderer, Size, Theme, mouse};

use super::{Message, RotaryKnob, State};

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
        self.last_click = None;
    }
}

pub(super) fn canvas(id: &'static str, knob: RotaryKnob) -> Element<'static, Message> {
    Element::new(FocusableCanvas {
        id: Id::new(id),
        canvas: Canvas::new(knob).width(Fill).height(Fill),
    })
}

struct FocusableCanvas {
    id: Id,
    canvas: Canvas<RotaryKnob, Message>,
}

impl Widget<Message, Theme, Renderer> for FocusableCanvas {
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.focusable(
            Some(&self.id),
            layout.bounds(),
            tree.state.downcast_mut::<State>(),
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
    }
}
