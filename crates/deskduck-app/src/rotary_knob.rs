//! Rotary timing controls for Attack, Hold and Release.

use iced::advanced::widget::operation::Focusable;

use deskduck_core::AppSettings;
use iced::advanced::mouse::{Click, click};
use iced::keyboard::{Key, key::Named};
use iced::widget::canvas::{self, Action, Frame, Geometry, LineCap, Path, Stroke, path};
use iced::widget::{Space, column, stack, text};
use iced::{
    Alignment, Element, Event, Fill, Point, Radians, Rectangle, Renderer, Theme, keyboard, mouse,
    window,
};

use crate::app::Message;
use crate::focus_canvas::Focus;
use crate::theme::{
    ACCENT, BORDER_COLOR, FONT_MONO_BOLD, FONT_UI, SP_1, SP_2, TEXT_FAINT, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_XS,
};

const DIAMETER: f32 = 84.0;
// All three ranges have exactly 1,000 intervals.
const STEPS: u16 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timing {
    Attack,
    Hold,
    Release,
}

impl Timing {
    fn step(self) -> u32 {
        match self {
            Self::Attack => 5,
            Self::Hold | Self::Release => 10,
        }
    }

    pub(crate) fn setting(self, settings: &mut AppSettings) -> &mut u32 {
        match self {
            Self::Attack => &mut settings.attack_milliseconds,
            Self::Hold => &mut settings.hold_milliseconds,
            Self::Release => &mut settings.release_milliseconds,
        }
    }
}

pub(crate) fn knob(timing: Timing, ms: u32) -> Element<'static, Message> {
    let knob = RotaryKnob::new(timing, ms);
    let caption = match timing {
        Timing::Attack => "Attack",
        Timing::Hold => "Hold",
        Timing::Release => "Release",
    };
    let labels = column![
        Space::new().height(DIAMETER),
        text(format!("{ms} ms"))
            .size(TEXT_XS)
            .wrapping(text::Wrapping::None)
            .font(FONT_MONO_BOLD)
            .color(TEXT_PRIMARY),
        text(caption).size(TEXT_XS).font(FONT_UI).color(TEXT_MUTED),
    ]
    .padding([SP_2, SP_1])
    .align_x(Alignment::Center)
    .width(Fill);
    stack![labels, crate::focus_canvas::canvas(Some(caption), knob)].into()
}

struct RotaryKnob {
    timing: Timing,
    ms: u32,
    steps: u16,
}

impl RotaryKnob {
    fn new(timing: Timing, ms: u32) -> Self {
        Self {
            timing,
            ms,
            steps: snap(f64::from(ms) / f64::from(timing.step())),
        }
    }

    // Existing settings can be off-grid. Compare against what the engine is
    // using, even when the nearest step already looks like the requested one.
    fn changed_ms(&self, steps: f64) -> Option<u32> {
        let ms = u32::from(snap(steps)) * self.timing.step();
        (ms != self.ms).then_some(ms)
    }

    fn change(&self, steps: f64) -> Action<Message> {
        match self.changed_ms(steps) {
            Some(ms) => Action::publish(Message::SetTiming(self.timing, ms)).and_capture(),
            // A wheel event at the limit can still clear the keyboard outline.
            None => Action::request_redraw().and_capture(),
        }
    }
}

fn snap(steps: f64) -> u16 {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the rounded step index is bounded to 0..=1000 before conversion"
    )]
    let index = steps.clamp(0.0, f64::from(STEPS)).round_ties_even() as u16;
    index
}

#[derive(Default)]
struct State {
    drag: Option<Drag>,
    last_click: Option<Click>,
    focus: Focus,
    modifiers: keyboard::Modifiers,
}

impl State {
    fn finish_drag(&mut self) -> Option<Action<Message>> {
        let drag = self.drag.take()?;
        Some(if drag.changed {
            Action::publish(Message::PersistSettings)
        } else {
            Action::request_redraw()
        })
    }
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focus.is_focused()
    }

    fn focus(&mut self) {
        self.focus.focus();
    }

    fn unfocus(&mut self) {
        self.focus.unfocus();
        self.last_click = None;
    }
}

struct Drag {
    start_y: f32,
    start_steps: u16,
    changed: bool,
}

impl canvas::Program<Message> for RotaryKnob {
    type State = State;

    fn update(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(position) = cursor.position_over(bounds) else {
                    state.last_click = None;
                    return (std::mem::take(&mut state.focus) == Focus::Keyboard)
                        .then(Action::request_redraw);
                };
                state.focus = Focus::Pointer;
                let click = Click::new(position, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                if click.kind() == click::Kind::Double {
                    let ms = *self.timing.setting(&mut AppSettings::default());
                    return Some(
                        Action::publish(Message::SetTiming(self.timing, ms)).and_capture(),
                    );
                }
                state.drag = Some(Drag {
                    start_y: position.y,
                    start_steps: self.steps,
                    changed: false,
                });
                Some(Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let drag = state.drag.as_mut()?;
                let dy = drag.start_y - cursor.land().position()?.y;
                let pixels = if state.modifiers.shift() {
                    800.0
                } else {
                    200.0
                };
                let steps = f64::from(drag.start_steps) + f64::from(dy) * f64::from(STEPS) / pixels;
                let Some(ms) = self.changed_ms(steps) else {
                    return Some(Action::capture());
                };
                state.last_click = None;
                drag.changed = true;
                Some(Action::publish(Message::DragTiming(self.timing, ms)).and_capture())
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(name),
                ..
            }) if state.is_focused() => {
                let current = f64::from(self.steps);
                let page = f64::from(STEPS) / 10.0;
                Some(self.change(match name {
                    Named::ArrowUp | Named::ArrowRight => current + 1.0,
                    Named::ArrowDown | Named::ArrowLeft => current - 1.0,
                    Named::PageUp => current + page,
                    Named::PageDown => current - page,
                    Named::Home => 0.0,
                    Named::End => f64::from(STEPS),
                    _ => return None,
                }))
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
                None
            }
            Event::Window(window::Event::Unfocused) => {
                state.last_click = None;
                state.modifiers = keyboard::Modifiers::default();
                state.finish_drag()
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.finish_drag().map(Action::and_capture)
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                    *delta;
                if y == 0.0 {
                    return None;
                }
                if state.is_focused() {
                    state.focus = Focus::Pointer;
                }
                Some(self.change(f64::from(self.steps) + 2.0 * f64::from(y.signum())))
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.drag.is_some() || cursor.is_over(bounds) {
            mouse::Interaction::ResizingVertically
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        // tiny-skia 0.14 computes damage from path bounds without stroke width.
        // Include the full canvas so old focus and drag strokes clear completely.
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), iced::Color::TRANSPARENT);
        let center = Point::new(bounds.width / 2.0, SP_2 + DIAMETER / 2.0);
        let radius = DIAMETER.min(bounds.width) / 2.0 - 9.0;
        // Canvas angles start at 3 o'clock. Rotate the beta's ±135° sweep by -90°.
        let angle = |fraction: f32| (-225.0 + fraction * 270.0).to_radians();
        let point = |r: f32, a: f32| Point::new(center.x + r * a.cos(), center.y + r * a.sin());
        for i in 0..=10_u8 {
            let a = angle(f32::from(i) / 10.0);
            let (inner, width) = if i % 5 == 0 { (2.0, 1.6) } else { (4.0, 1.0) };
            frame.stroke(
                &Path::line(point(radius + inner, a), point(radius + 7.0, a)),
                Stroke::default().with_color(TEXT_FAINT).with_width(width),
            );
        }
        let arc = |end| {
            Path::new(|p| {
                p.arc(path::Arc {
                    center,
                    radius,
                    start_angle: Radians(angle(0.0)),
                    end_angle: Radians(end),
                });
            })
        };
        let stroke = Stroke::default().with_line_cap(LineCap::Round);
        let current = angle(f32::from(self.steps) / f32::from(STEPS));
        frame.stroke(
            &arc(angle(1.0)),
            stroke.with_color(BORDER_COLOR).with_width(6.0),
        );
        if self.steps > 0 {
            frame.stroke(
                &arc(current),
                stroke
                    .with_color(ACCENT)
                    .with_width(if state.drag.is_some() { 8.5 } else { 6.0 }),
            );
        }
        frame.stroke(
            &Path::line(center, point(radius - 9.0, current)),
            stroke.with_color(TEXT_PRIMARY).with_width(3.0),
        );
        frame.fill(&Path::circle(center, 4.0), TEXT_PRIMARY);
        if state.focus == Focus::Keyboard {
            let outline = Path::rounded_rectangle(
                Point::new(SP_1, SP_1),
                iced::Size::new(bounds.width - 2.0 * SP_1, bounds.height - 2.0 * SP_1),
                6.0.into(),
            );
            frame.stroke(
                &outline,
                Stroke::default().with_color(ACCENT).with_width(1.5),
            );
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests;
