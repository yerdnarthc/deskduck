use iced::keyboard::{
    self, Key,
    key::{Named, NativeCode, Physical},
};
use iced::widget::canvas::Program;
use iced::{Event, Point, Rectangle, mouse};

use super::{Focus, RotaryKnob, State, Timing};
use crate::app::Message;
use iced::advanced::widget::operation::Focusable;

const PRESS: Event = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
const RELEASE: Event = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));

fn moved(y: f32) -> Event {
    Event::Mouse(mouse::Event::CursorMoved {
        position: Point::new(50.0, y),
    })
}

fn key(name: Named) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(name),
        modified_key: Key::Named(name),
        physical_key: Physical::Unidentified(NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::default(),
        text: None,
        repeat: false,
    })
}

fn send(knob: &RotaryKnob, state: &mut State, event: &Event, y: f32) -> Option<Message> {
    let bounds = Rectangle::with_size(iced::Size::new(100.0, 120.0));
    let cursor = mouse::Cursor::Available(Point::new(50.0, y));
    knob.update(state, event, bounds, cursor)?.into_inner().0
}

#[test]
fn pointer_settings_clear_tab_outlines_without_losing_knob_focus() {
    for timing in [Timing::Attack, Timing::Hold, Timing::Release] {
        let knob = RotaryKnob::new(timing, 0);
        let mut state = State::default();
        state.focus();
        assert_eq!(state.focus, Focus::Keyboard);
        send(&knob, &mut state, &PRESS, 50.0);
        send(&knob, &mut state, &moved(30.0), 30.0);
        assert_eq!(state.focus, Focus::Pointer);
        send(&knob, &mut state, &RELEASE, 30.0);
        assert!(state.is_focused());
        state.focus();
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
        });
        send(&knob, &mut state, &wheel, 50.0);
        assert_eq!(state.focus, Focus::Pointer);
        state.unfocus();
        assert!(!state.is_focused());
    }
}

#[test]
fn only_the_focused_knob_handles_navigation_keys() {
    let knob = RotaryKnob::new(Timing::Attack, 100);
    let mut state = State::default();
    assert!(send(&knob, &mut state, &key(Named::End), 50.0).is_none());
    send(&knob, &mut state, &PRESS, 50.0);
    send(&knob, &mut state, &RELEASE, 50.0);
    for (name, expected) in [
        (Named::ArrowRight, 105),
        (Named::ArrowUp, 105),
        (Named::ArrowLeft, 95),
        (Named::ArrowDown, 95),
        (Named::PageUp, 600),
        (Named::PageDown, 0),
        (Named::Home, 0),
        (Named::End, 5000),
    ] {
        assert!(
            matches!(send(&knob, &mut state, &key(name), -10.0), Some(Message::SetTiming(Timing::Attack, ms)) if ms == expected),
            "{name:?}"
        );
    }
    send(&knob, &mut state, &PRESS, -10.0);
    assert!(send(&knob, &mut state, &key(Named::End), 50.0).is_none());
}

#[test]
fn home_and_end_correct_off_grid_settings_that_round_to_the_endpoint() {
    for (saved, key_name, expected) in [(1, Named::Home, 0), (4999, Named::End, 5000)] {
        let knob = RotaryKnob::new(Timing::Attack, saved);
        let mut state = State::default();
        send(&knob, &mut state, &PRESS, 50.0);
        send(&knob, &mut state, &RELEASE, 50.0);
        let message = send(&knob, &mut state, &key(key_name), 50.0);
        assert!(
            matches!(message, Some(Message::SetTiming(Timing::Attack, ms)) if ms == expected),
            "{key_name:?} from {saved} ms"
        );
    }
}

#[test]
fn double_click_restores_each_default_without_starting_another_drag() {
    for (timing, expected) in [
        (Timing::Attack, 100),
        (Timing::Hold, 400),
        (Timing::Release, 800),
    ] {
        let knob = RotaryKnob::new(timing, 0);
        let mut state = State::default();
        send(&knob, &mut state, &PRESS, 20.0);
        send(&knob, &mut state, &RELEASE, 20.0);
        assert!(
            matches!(send(&knob, &mut state, &PRESS, 20.0), Some(Message::SetTiming(kind, ms)) if kind == timing && ms == expected)
        );
        assert!(send(&knob, &mut state, &moved(3.0), 3.0).is_none());
    }
}

#[test]
fn shift_drag_snaps_to_even_steps_and_finishes_on_focus_loss() {
    let knob = RotaryKnob::new(Timing::Release, 800);
    let mut state = State::default();
    send(
        &knob,
        &mut state,
        &Event::Keyboard(keyboard::Event::ModifiersChanged(
            keyboard::Modifiers::SHIFT,
        )),
        50.0,
    );
    send(&knob, &mut state, &PRESS, 50.0);
    assert!(matches!(
        send(&knob, &mut state, &moved(48.0), 48.0),
        Some(Message::DragTiming(Timing::Release, 820))
    ));
    assert!(matches!(
        send(
            &knob,
            &mut state,
            &Event::Window(iced::window::Event::Unfocused),
            48.0
        ),
        Some(Message::PersistSettings)
    ));
    assert!(send(&knob, &mut state, &moved(30.0), 30.0).is_none());
}

#[test]
fn dragging_outside_the_dial_applies_live_then_persists_on_release() {
    let mut state = State::default();
    let knob = RotaryKnob::new(Timing::Hold, 0);
    send(&knob, &mut state, &PRESS, 50.0);
    assert!(matches!(
        send(&knob, &mut state, &moved(-150.0), -150.0),
        Some(Message::DragTiming(Timing::Hold, 10_000))
    ));
    assert!(matches!(
        send(&knob, &mut state, &RELEASE, -150.0),
        Some(Message::PersistSettings)
    ));
    assert!(send(&knob, &mut state, &moved(10.0), 10.0).is_none());
}

#[test]
fn wheel_moves_two_steps_over_the_knob_and_leaves_page_scrolling_alone_elsewhere() {
    let knob = RotaryKnob::new(Timing::Attack, 102);
    let mut state = State::default();
    let wheel = Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: 3.0 },
    });
    let bounds = Rectangle::with_size(iced::Size::new(100.0, 120.0));
    let outside = mouse::Cursor::Available(Point::new(50.0, -5.0));
    assert!(knob.update(&mut state, &wheel, bounds, outside).is_none());
    assert!(matches!(
        send(&knob, &mut state, &wheel, 40.0),
        Some(Message::SetTiming(Timing::Attack, 110))
    ));
    let down = Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -1.0 },
    });
    let release = RotaryKnob::new(Timing::Release, 10);
    assert!(matches!(
        send(&release, &mut state, &down, 40.0),
        Some(Message::SetTiming(Timing::Release, 0))
    ));
}
