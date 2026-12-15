//! Natural scrolling for the mouse wheel, independent of the system setting.
//!
//! macOS has one "Natural scrolling" switch for trackpad and mouse. When it's
//! on, the window server negates scroll deltas before our tap sees them and
//! marks the event with field 137, which is exactly what
//! `-[NSEvent isDirectionInvertedFromDevice]` reads for scroll events
//! (confirmed by disassembling AppKit). We flip discrete (mouse wheel) events
//! to the configured direction and leave continuous ones (trackpad, Magic
//! Mouse) on the system setting.

use core_graphics::event::{CGEvent, EventField};

/// CGEvent field: scroll deltas were inverted from the device direction.
pub const DIRECTION_INVERTED: u32 = 137;

const VERTICAL: [u32; 3] = [
    EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1,
    EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_1,
    EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_1,
];
const HORIZONTAL: [u32; 3] = [
    EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_2,
    EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_2,
    EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2,
];

/// Flip a discrete wheel event whose direction differs from `natural`.
pub fn flip(event: &CGEvent, line_v: i64, line_h: i64, natural: bool) {
    flip_axis(event, VERTICAL, line_v);
    flip_axis(event, HORIZONTAL, line_h);
    // Keep isDirectionInvertedFromDevice truthful for apps that read it.
    event.set_integer_value_field(DIRECTION_INVERTED, natural as i64);
}

fn flip_axis(event: &CGEvent, [line_field, fixed_field, point_field]: [u32; 3], line: i64) {
    // Keep the signed 16.16 delta in its native representation. Read both
    // values before changing the line delta, which can regenerate them.
    let fixed = event.get_integer_value_field(fixed_field);
    let point = event.get_integer_value_field(point_field);
    // Most wheel events have no horizontal component. A zero line delta
    // alone does not rule out fractional or pixel movement.
    if line == 0 && fixed == 0 && point == 0 {
        return;
    }
    event.set_integer_value_field(line_field, -line);
    event.set_integer_value_field(fixed_field, -fixed);
    event.set_integer_value_field(point_field, -point);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Config, scroll, tilt::Horizontal};
    use core_graphics::event::ScrollEventUnit;
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

    fn wheel_event(v: i32, h: i32) -> CGEvent {
        let src = CGEventSource::new(CGEventSourceStateID::Private).unwrap();
        CGEvent::new_scroll_event(src, ScrollEventUnit::LINE, 2, v, h, 0).unwrap()
    }

    fn deltas(ev: &CGEvent, fields: [u32; 3]) -> [i64; 3] {
        fields.map(|field| ev.get_integer_value_field(field))
    }

    #[test]
    fn negates_all_deltas_and_marks_event() {
        let ev = wheel_event(-3, 2);
        ev.set_integer_value_field(DIRECTION_INVERTED, 1); // as if system natural on
        let vertical = deltas(&ev, VERTICAL);
        let horizontal = deltas(&ev, HORIZONTAL);
        assert!(vertical.iter().chain(&horizontal).all(|v| *v != 0));

        let cfg = Config::default();
        // A second pass should leave the already normalized event alone.
        for _ in 0..2 {
            assert_eq!(scroll::process(&ev, &cfg), Horizontal::Pass);
            assert_eq!(deltas(&ev, VERTICAL), vertical.map(|v| -v));
            assert_eq!(deltas(&ev, HORIZONTAL), horizontal.map(|v| -v));
            assert_eq!(ev.get_integer_value_field(DIRECTION_INVERTED), 0);
        }
    }

    #[test]
    fn flips_sub_line_motion_and_preserves_independent_deltas() {
        let cfg = Config {
            natural_scroll: true,
            ..Config::default()
        };
        let [_, fixed_v, point_v] = VERTICAL;
        let [line_h, fixed_h, point_h] = HORIZONTAL;
        for (fixed, point) in [(-0.25, 0), (0.0, 3), (0.0, 0)] {
            let ev = wheel_event(2, 0);
            ev.set_double_value_field(fixed_v, 1.5);
            ev.set_integer_value_field(point_v, 7);
            ev.set_double_value_field(fixed_h, fixed);
            ev.set_integer_value_field(point_h, point);

            assert_eq!(scroll::process(&ev, &cfg), Horizontal::Pass);
            assert_eq!(ev.get_double_value_field(fixed_v), -1.5);
            assert_eq!(ev.get_integer_value_field(point_v), -7);
            assert_eq!(ev.get_integer_value_field(line_h), 0);
            assert_eq!(ev.get_double_value_field(fixed_h), -fixed);
            assert_eq!(ev.get_integer_value_field(point_h), -point);
            assert_eq!(ev.get_integer_value_field(DIRECTION_INVERTED), 1);
        }
    }

    #[test]
    fn normalizes_native_horizontal_scroll_when_allowed() {
        let cfg = Config {
            tilt_enabled: false,
            horizontal_only_with_shift: false,
            ..Config::default()
        };
        let ev = wheel_event(0, -1);
        ev.set_integer_value_field(DIRECTION_INVERTED, 1);
        let horizontal = deltas(&ev, HORIZONTAL);

        assert_eq!(scroll::process(&ev, &cfg), Horizontal::Pass);
        assert_eq!(deltas(&ev, VERTICAL), [0; 3]);
        assert_eq!(deltas(&ev, HORIZONTAL), horizontal.map(|v| -v));
        assert_eq!(ev.get_integer_value_field(DIRECTION_INVERTED), 0);
    }

    #[test]
    fn leaves_matching_and_continuous_events() {
        let cfg = Config::default();
        let ev = wheel_event(-3, 0);
        ev.set_integer_value_field(DIRECTION_INVERTED, 0);
        assert_eq!(scroll::process(&ev, &cfg), Horizontal::Pass);
        assert_eq!(
            ev.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1),
            -3
        );

        let ev = wheel_event(0, 3);
        ev.set_integer_value_field(DIRECTION_INVERTED, 1);
        ev.set_integer_value_field(EventField::SCROLL_WHEEL_EVENT_IS_CONTINUOUS, 1);
        let flags = core_graphics::event::CGEventFlags::CGEventFlagShift;
        ev.set_flags(flags);
        let horizontal = deltas(&ev, HORIZONTAL);
        assert_eq!(scroll::process(&ev, &cfg), Horizontal::Pass);
        assert_eq!(deltas(&ev, HORIZONTAL), horizontal);
        assert_eq!(deltas(&ev, VERTICAL), [0; 3]);
        assert_eq!(ev.get_integer_value_field(DIRECTION_INVERTED), 1);
        assert_eq!(ev.get_flags(), flags);
    }
}
