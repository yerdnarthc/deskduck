//! Let iced's Tab operations visit the canvas alongside the target text input.
//! Canvas implements all the widget behavior except focus traversal.

use iced::advanced::widget::{Id, Operation, Tree, operation::Focusable, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, renderer};
use iced::widget::canvas::Canvas;
use iced::{Element, Event, Fill, Length, Rectangle, Renderer, Size, Theme, mouse};

use crate::app::Message;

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
    })
}

struct FocusableCanvas<P: iced::widget::canvas::Program<Message>> {
    id: Option<Id>,
    canvas: Canvas<P, Message>,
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
    }
}
