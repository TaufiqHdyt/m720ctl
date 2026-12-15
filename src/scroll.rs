//! Process discrete wheel events and rewrite Shift + wheel to horizontal scroll.

use core_graphics::event::{CGEvent, CGEventFlags, EventField};

use crate::config::Config;
use crate::natural;
use crate::tilt::{self, Horizontal};

const LINE_V: u32 = EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1;
const LINE_H: u32 = EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_2;
const FIXED_V: u32 = EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_1;
const FIXED_H: u32 = EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_2;
const POINT_V: u32 = EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_1;
const POINT_H: u32 = EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2;

/// Normalize discrete wheel events, handling native horizontal scroll before
/// the Shift rewrite so sideways wheel tilt can trigger actions.
pub fn process(event: &CGEvent, cfg: &Config) -> Horizontal {
    // Trackpad and Magic Mouse scrolling pass through without further reads.
    if event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_IS_CONTINUOUS) != 0 {
        return Horizontal::Pass;
    }

    let line = event.get_integer_value_field(LINE_V);
    let inverted = event.get_integer_value_field(natural::DIRECTION_INVERTED) != 0;
    let flip = inverted != cfg.natural_scroll;
    // Check for tilt only when the vertical line delta is zero. Otherwise
    // defer the horizontal read until we need to reverse both axes.
    let line_h = if line == 0 {
        event.get_integer_value_field(LINE_H)
    } else {
        0
    };
    if line_h != 0 {
        let shift = cfg.tilt_enabled && event.get_flags().contains(CGEventFlags::CGEventFlagShift);
        let verdict = tilt::classify(
            line_h,
            inverted,
            shift,
            cfg.tilt_enabled,
            cfg.horizontal_only_with_shift,
        );
        if verdict != Horizontal::Pass {
            return verdict;
        }
    } else if cfg.shift_scroll_horizontal {
        let flags = event.get_flags();
        if wants_rewrite(flags, cfg.shift_only) && rewrite(event, flags, line, flip, cfg) {
            return Horizontal::Pass;
        }
    }

    if flip {
        let horizontal = if line == 0 {
            line_h
        } else {
            event.get_integer_value_field(LINE_H)
        };
        natural::flip(event, line, horizontal, cfg.natural_scroll);
    }
    Horizontal::Pass
}

fn wants_rewrite(flags: CGEventFlags, shift_only: bool) -> bool {
    let others = CGEventFlags::CGEventFlagControl
        | CGEventFlags::CGEventFlagAlternate
        | CGEventFlags::CGEventFlagCommand;
    flags.contains(CGEventFlags::CGEventFlagShift) && !(shift_only && flags.intersects(others))
}

/// Rewrite `event` in place if it is a Shift + wheel scroll. Returns true if
/// the event was changed.
fn rewrite(event: &CGEvent, flags: CGEventFlags, line: i64, flip: bool, cfg: &Config) -> bool {
    // Move the signed 16.16 value directly, including fractional lines.
    let fixed = event.get_integer_value_field(FIXED_V);
    let point = event.get_integer_value_field(POINT_V);
    if line == 0 && fixed == 0 && point == 0 {
        // Nothing vertical to move (e.g. already horizontal); leave it alone.
        return false;
    }

    // Apply scroll direction and horizontal inversion in the same rewrite.
    let sign = if flip != cfg.invert_horizontal { -1 } else { 1 };
    // Write the line delta first: CoreGraphics may derive the other two
    // representations from it, so the explicit values below must come after.
    event.set_integer_value_field(LINE_V, 0);
    event.set_integer_value_field(LINE_H, sign * line);
    event.set_integer_value_field(FIXED_V, 0);
    event.set_integer_value_field(FIXED_H, sign * fixed);
    event.set_integer_value_field(POINT_V, 0);
    event.set_integer_value_field(POINT_H, sign * point);
    if flip {
        event.set_integer_value_field(natural::DIRECTION_INVERTED, cfg.natural_scroll as i64);
    }

    // Clear Shift so apps that natively turn Shift+scroll sideways don't
    // swap the axes back.
    event.set_flags(flags - CGEventFlags::CGEventFlagShift);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_graphics::event::ScrollEventUnit;
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

    fn wheel_event(lines: i32) -> CGEvent {
        let src = CGEventSource::new(CGEventSourceStateID::Private).unwrap();
        CGEvent::new_scroll_event(src, ScrollEventUnit::LINE, 1, lines, 0, 0).unwrap()
    }

    #[test]
    fn modifier_rules() {
        let shift = CGEventFlags::CGEventFlagShift;
        let cmd_shift = shift | CGEventFlags::CGEventFlagCommand;
        assert!(wants_rewrite(shift, true));
        assert!(!wants_rewrite(CGEventFlags::CGEventFlagNull, true));
        assert!(!wants_rewrite(cmd_shift, true));
        assert!(wants_rewrite(cmd_shift, false));
    }

    #[test]
    fn moves_vertical_to_horizontal() {
        let cfg = Config::default();
        let ev = wheel_event(-3);
        ev.set_flags(CGEventFlags::CGEventFlagShift);
        let (line, fixed, point) = (
            ev.get_integer_value_field(LINE_V),
            ev.get_double_value_field(FIXED_V),
            ev.get_integer_value_field(POINT_V),
        );
        assert_eq!(line, -3);
        assert!(fixed != 0.0 && point != 0, "fixed={fixed} point={point}");

        assert_eq!(process(&ev, &cfg), Horizontal::Pass);
        assert_eq!(ev.get_integer_value_field(LINE_V), 0);
        assert_eq!(ev.get_integer_value_field(LINE_H), line);
        assert_eq!(ev.get_double_value_field(FIXED_V), 0.0);
        assert_eq!(ev.get_double_value_field(FIXED_H), fixed);
        assert_eq!(ev.get_integer_value_field(POINT_V), 0);
        assert_eq!(ev.get_integer_value_field(POINT_H), point);
        assert!(!ev.get_flags().contains(CGEventFlags::CGEventFlagShift));
    }

    #[test]
    fn invert_and_passthrough() {
        let inv = Config {
            invert_horizontal: true,
            ..Config::default()
        };
        let ev = wheel_event(2);
        ev.set_flags(CGEventFlags::CGEventFlagShift);
        assert_eq!(process(&ev, &inv), Horizontal::Pass);
        assert_eq!(ev.get_integer_value_field(LINE_H), -2);

        // No Shift: untouched.
        let ev = wheel_event(2);
        assert_eq!(process(&ev, &Config::default()), Horizontal::Pass);
        assert_eq!(ev.get_integer_value_field(LINE_V), 2);

        let off = Config {
            shift_scroll_horizontal: false,
            ..Config::default()
        };
        ev.set_flags(CGEventFlags::CGEventFlagShift);
        assert_eq!(process(&ev, &off), Horizontal::Pass);
        assert_eq!(ev.get_integer_value_field(LINE_V), 2);
        assert_eq!(ev.get_flags(), CGEventFlags::CGEventFlagShift);
    }

    #[test]
    fn combines_direction_flip_with_shift_rewrite() {
        for invert_horizontal in [false, true] {
            let cfg = Config {
                invert_horizontal,
                ..Config::default()
            };
            let ev = wheel_event(0);
            // A discrete wheel can carry vertical pixel and fixed-point deltas
            // even when its line delta is zero.
            ev.set_double_value_field(FIXED_V, 0.5);
            ev.set_integer_value_field(POINT_V, 3);
            ev.set_integer_value_field(natural::DIRECTION_INVERTED, 1);
            ev.set_flags(CGEventFlags::CGEventFlagShift);

            assert_eq!(process(&ev, &cfg), Horizontal::Pass);
            let sign = if invert_horizontal { 1 } else { -1 };
            assert_eq!(ev.get_integer_value_field(LINE_H), 0);
            assert_eq!(ev.get_double_value_field(FIXED_H), sign as f64 * 0.5);
            assert_eq!(ev.get_integer_value_field(POINT_H), sign * 3);
            assert_eq!(ev.get_double_value_field(FIXED_V), 0.0);
            assert_eq!(ev.get_integer_value_field(POINT_V), 0);
            assert_eq!(ev.get_integer_value_field(natural::DIRECTION_INVERTED), 0);
            assert!(!ev.get_flags().contains(CGEventFlags::CGEventFlagShift));
        }
    }
}
