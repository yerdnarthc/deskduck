//! Single-line labels for Windows names. Let iced measure the actual font and
//! keep the full identifier available even when only a short name fits.
use std::time::Duration;

use iced::advanced::{
    Layout, Widget, layout, renderer,
    widget::{Tree, tree},
};
use iced::widget::{container, text, text_input, tooltip};
use iced::{Element, Length, Rectangle, Renderer, Size, Theme, mouse};

use crate::app::Message;
use crate::theme::{self, FONT_UI_BOLD, SP_1, SP_2, TEXT_BASE, TEXT_SM, TEXT_XS};

pub(crate) fn details<'a>(
    content: impl Into<Element<'a, Message>>,
    full: String,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(
            text(full)
                .size(TEXT_SM)
                .wrapping(text::Wrapping::WordOrGlyph),
        )
        .max_width(300),
        tooltip::Position::Bottom,
    )
    .delay(Duration::from_millis(400))
    .gap(SP_1)
    .padding(SP_2)
    .style(|palette| container::Style {
        background: Some(theme::SURFACE.into()),
        ..theme::list_box_container(palette)
    })
    .into()
}

pub(crate) enum Name {
    Output(String),
    App(String),
    Hint(String),
    Title(String),
}

impl Name {
    pub(crate) fn view<'a>(self) -> Element<'a, Message> {
        Element::new(self)
    }
}

fn fit(name: &str, short: &str, mut fits: impl FnMut(&str) -> bool) -> String {
    if fits(name) {
        return name.to_owned();
    }
    if short != name && fits(short) {
        return short.to_owned();
    }
    // Use iced's grapheme boundaries so shortening never splits a visible character.
    let value = text_input::Value::new(short);
    let (mut low, mut high) = (0, value.len());
    while low + 1 < high {
        let mid = low.midpoint(high);
        if fits(&format!("{}...", value.until(mid))) {
            low = mid;
        } else {
            high = mid;
        }
    }
    format!("{}...", value.until(low))
}

#[derive(Default)]
struct State {
    paragraph: text::State<<Renderer as iced::advanced::text::Renderer>::Paragraph>,
    source: String,
    width: f32,
}

impl Widget<Message, Theme, Renderer> for Name {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        let width = limits.max().width;
        let (name, short, size) = match &*self {
            Self::Output(name) => (
                name.as_str(),
                name.split_once(" (")
                    .map_or(name.as_str(), |(kind, _)| kind),
                TEXT_XS,
            ),
            Self::Title(name) => (name.as_str(), name.as_str(), TEXT_BASE),
            Self::App(name) | Self::Hint(name) => (name.as_str(), name.as_str(), TEXT_SM),
        };
        // Audio updates rebuild the view frequently. Only remeasure on resize or rename.
        if state.source != name || state.width.to_bits() != width.to_bits() {
            let format = text::Format {
                size: Some(size.into()),
                font: matches!(self, Self::Title(_)).then_some(FONT_UI_BOLD),
                wrapping: text::Wrapping::None,
                ..Default::default()
            };
            let measure = layout::Limits::new(Size::ZERO, Size::INFINITE);
            let mut layout = |label: &str| {
                text::layout(&mut state.paragraph, renderer, &measure, label, format)
                    .size()
                    .width
            };
            let label = fit(name, short, |candidate| layout(candidate) <= width);
            layout(&label);
            name.clone_into(&mut state.source);
            state.width = width;
        }
        // Measure titles in the space left by the reading, then keep the
        // reading next to the visible label even when the window is wide.
        if matches!(self, Self::Title(_)) {
            return layout::Node::new(state.paragraph.min_bounds());
        }
        layout::Node::new(limits.resolve(
            Length::Fill,
            Length::Shrink,
            state.paragraph.min_bounds(),
        ))
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let color = match self {
            Self::Output(_) | Self::Hint(_) => theme::TEXT_MUTED,
            Self::App(_) | Self::Title(_) => theme::TEXT_PRIMARY,
        };
        text::draw(
            renderer,
            style,
            layout.bounds(),
            tree.state.downcast_ref::<State>().paragraph.raw(),
            text::Style { color: Some(color) },
            viewport,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn prefer_full_output_then_device_kind_then_a_grapheme_safe_prefix() {
        let name = "Headset (USB Audio Device)";
        assert_eq!(fit(name, "Headset", |_| true), name);
        assert_eq!(fit(name, "Headset", |s| s.len() <= 8), "Headset");
        let label = "A\u{301}udio Device";
        assert_eq!(fit(label, label, |s| s.chars().count() <= 5), "A\u{301}...");
        assert_eq!(fit(label, label, |s| s.chars().count() <= 4), "...");
    }
}
