use folioink_picco_board::{
    input::Turn,
    touch::{Gesture, Touch, classify_swipe},
};

fn report(contacts: &[(u8, u8, u16, u16)]) -> Vec<u8> {
    let mut bytes = vec![0; 7 + contacts.len() * 10];
    let len = bytes.len() as u16;
    bytes[..2].copy_from_slice(&len.to_le_bytes());
    bytes[2] = 1;
    bytes[5] = contacts.len() as u8;
    for (record, &(id, event, x, y)) in bytes[7..].as_chunks_mut::<10>().0.iter_mut().zip(contacts)
    {
        record[1] = id | (event << 5);
        record[2..4].copy_from_slice(&x.to_le_bytes());
        record[4..6].copy_from_slice(&y.to_le_bytes());
    }
    bytes
}

#[test]
fn tap_coordinates_match_portrait_edges_and_explicit_lift() {
    for (raw_x, raw_y, x, y) in [(0, 0, 479, 799), (480, 800, 0, 0), (400, 600, 80, 200)] {
        let mut touch = Touch::default();
        assert_eq!(touch.report(&report(&[(3, 1, raw_x, raw_y)]), 10), None);
        assert_eq!(
            touch.report(&report(&[(3, 3, raw_x, raw_y)]), 100),
            Some(Gesture::Tap { x, y })
        );
        assert_eq!(touch.report(&report(&[]), 110), None);
    }
}

#[test]
fn horizontal_swipes_and_tap_slop_are_distinct() {
    let mut touch = Touch::default();
    touch.report(&report(&[(0, 1, 100, 400)]), 10);
    touch.report(&report(&[(0, 2, 300, 400)]), 100);
    assert_eq!(
        touch.report(&report(&[]), 150),
        Some(Gesture::Swipe(Turn::Next))
    );
    touch.report(&report(&[(0, 1, 300, 400)]), 200);
    touch.report(&report(&[(0, 2, 100, 400)]), 300);
    assert_eq!(
        touch.report(&report(&[]), 350),
        Some(Gesture::Swipe(Turn::Previous))
    );
    touch.report(&report(&[(0, 1, 100, 400)]), 400);
    touch.report(&report(&[(0, 2, 150, 400)]), 450);
    touch.report(&report(&[(0, 2, 100, 400)]), 500);
    assert_eq!(touch.report(&report(&[]), 550), None);
}

#[test]
fn malformed_multitouch_and_identity_changes_cancel_until_release() {
    let mut malformed = report(&[(0, 1, 100, 200)]);
    malformed[5] = 2;
    for invalid in [
        malformed,
        report(&[(0, 1, 481, 200)]),
        report(&[(0, 1, 100, 801)]),
        report(&[(0, 1, 100, 200), (1, 1, 200, 200)]),
        report(&[(0, 1, 100, 200), (0, 2, 200, 200)]),
        report(&[(1, 1, 100, 200)]),
        vec![0; 129],
        vec![1],
        vec![],
    ] {
        let mut touch = Touch::default();
        touch.report(&report(&[(0, 1, 100, 200)]), 10);
        assert_eq!(touch.report(&invalid, 50), None);
        assert_eq!(touch.report(&report(&[(0, 2, 100, 200)]), 70), None);
        assert_eq!(touch.report(&report(&[]), 100), None);
        touch.report(&report(&[(0, 1, 100, 200)]), 200);
        assert_eq!(
            touch.report(&report(&[]), 250),
            Some(Gesture::Tap { x: 380, y: 600 })
        );
    }
}

#[test]
fn stale_reset_and_long_holds_do_not_become_taps() {
    let mut touch = Touch::default();
    touch.report(&report(&[(0, 1, 100, 200)]), 100);
    touch.expire(3100);
    assert_eq!(touch.report(&report(&[]), 3101), None);
    touch.report(&report(&[(0, 1, 100, 200)]), 4000);
    assert_eq!(touch.report(&report(&[]), 5100), None);
    touch.report(&report(&[(0, 1, 100, 200)]), 6000);
    assert_eq!(touch.report(&report(&[]), 0), None);
    touch.report(&report(&[(0, 1, 100, 200)]), 10);
    touch.cancel();
    assert_eq!(touch.report(&report(&[]), 100), None);
}

#[test]
fn rotated_taps_and_swipes_use_the_display_view_axes() {
    use folioink_picco_board::orientation::Orientation;
    for orientation in [
        Orientation::Portrait,
        Orientation::Clockwise,
        Orientation::Inverted,
        Orientation::Counterclockwise,
    ] {
        let raw = |x, y| {
            let (px, py) = orientation.to_portrait(x, y).unwrap();
            ((480 - px) as u16, (800 - py) as u16)
        };
        let mut touch = Touch::default();
        touch.set_orientation(orientation);
        touch.report(&report(&[]), 0);
        let (x, y) = raw(31, 97);
        touch.report(&report(&[(0, 1, x, y)]), 10);
        assert_eq!(
            touch.report(&report(&[]), 100),
            Some(Gesture::Tap { x: 31, y: 97 })
        );
        let (x, y) = raw(200, 100);
        touch.report(&report(&[(0, 1, x, y)]), 200);
        let (x, y) = raw(80, 100);
        touch.report(&report(&[(0, 2, x, y)]), 300);
        assert_eq!(
            touch.report(&report(&[]), 400),
            Some(Gesture::Swipe(Turn::Next))
        );
        let (x, y) = raw(80, 100);
        touch.report(&report(&[(0, 1, x, y)]), 500);
        let (x, y) = raw(200, 100);
        touch.report(&report(&[(0, 2, x, y)]), 600);
        assert_eq!(
            touch.report(&report(&[]), 700),
            Some(Gesture::Swipe(Turn::Previous))
        );
    }
}
#[test]
fn orientation_changes_discard_the_contact_until_release() {
    use folioink_picco_board::orientation::Orientation;
    let mut touch = Touch::default();
    touch.report(&report(&[(0, 1, 100, 200)]), 10);
    touch.set_orientation(Orientation::Clockwise);
    assert_eq!(touch.report(&report(&[(0, 2, 100, 200)]), 50), None);
    assert_eq!(touch.report(&report(&[]), 100), None);
    touch.report(&report(&[(0, 1, 100, 200)]), 200);
    touch.set_orientation(Orientation::Clockwise);
    assert_eq!(
        touch.report(&report(&[]), 300),
        Some(Gesture::Tap { x: 199, y: 380 })
    );
}

#[test]
fn first_swipe_after_idle_startup_needs_no_empty_report_in_any_view() {
    use folioink_picco_board::orientation::Orientation;
    for orientation in [
        Orientation::Portrait,
        Orientation::Clockwise,
        Orientation::Inverted,
        Orientation::Counterclockwise,
    ] {
        let (width, height) = orientation.dimensions();
        let sample = |event, x, y| {
            let (px, py) = orientation.to_portrait(x, y).unwrap();
            report(&[(2, event, (480 - px) as u16, (800 - py) as u16)])
        };
        let mut touch = Touch::default();
        // Opening screen and first page each pause and resume input. When the
        // controller is idle it won't interrupt until an actual touch.
        for _ in 0..2 {
            touch.reset_view(orientation);
            touch.reset_view(orientation);
        }
        let down = sample(1, width / 2, height - 47);
        let mid = sample(2, width / 2 + 22, height - 93);
        let up = sample(2, width / 2 + 71, height - 225);
        assert_eq!(touch.report(&down, 2000), None);
        assert_eq!(touch.report(&mid, 2010), None);
        assert_eq!(touch.report(&up, 2020), None);
        assert_eq!(touch.report(&report(&[]), 2030), Some(Gesture::Home));
        assert_eq!(touch.report(&report(&[]), 2040), None);
    }
}

#[test]
fn resetting_a_view_never_revives_an_active_or_blocked_swipe() {
    use folioink_picco_board::orientation::Orientation;
    let down = report(&[(1, 1, 240, 25)]);
    let motion = report(&[(1, 2, 260, 210)]);
    let lift = report(&[]);
    for bad_report in [false, true] {
        let mut touch = Touch::default();
        assert_eq!(touch.report(&down, 0), None);
        assert_eq!(touch.report(&motion, 55), None);
        if bad_report {
            assert_eq!(touch.report(&[1], 60), None);
        }
        // A pause during a drag, even with no rotation, must consume its lift.
        touch.reset_view(Orientation::Portrait);
        touch.reset_view(Orientation::Portrait);
        assert_eq!(touch.report(&down, 75), None);
        assert_eq!(touch.report(&motion, 100), None);
        assert_eq!(touch.report(&lift, 130), None);
        assert_eq!(touch.report(&down, 200), None);
        assert_eq!(touch.report(&motion, 260), None);
        assert_eq!(touch.report(&lift, 300), Some(Gesture::Home));
    }
}

#[test]
fn startup_frame_can_finish_only_home_and_only_without_a_rotation() {
    use folioink_picco_board::orientation::Orientation::{Clockwise, Portrait};
    let mut touch = Touch::default();
    let lift = report(&[]);
    let swipe = |touch: &mut Touch, start, end, orientation| {
        assert_eq!(touch.report(&report(&[start]), 0), None);
        touch.reset_startup_view(Portrait);
        assert_eq!(touch.report(&report(&[end]), 80), None);
        touch.reset_startup_view(orientation);
        touch.report(&lift, 100)
    };
    let down = (1, 1, 240, 20);
    let up = (1, 2, 240, 105);
    assert_eq!(swipe(&mut touch, down, up, Portrait), Some(Gesture::Home));
    assert_eq!(touch.report(&lift, 110), None);
    // Tap, horizontal page turn, bottom-corner Back, vertical reading
    // swipe, warmth and brightness must not act on the newly drawn page.
    for (start, end) in [
        (down, (1, 2, 240, 20)),
        (down, (1, 2, 390, 20)),
        ((1, 1, 475, 20), (1, 2, 300, 20)),
        ((1, 1, 240, 150), (1, 2, 240, 290)),
        ((1, 1, 478, 48), (1, 2, 478, 210)),
        ((1, 1, 2, 48), (1, 2, 2, 210)),
    ] {
        assert_eq!(swipe(&mut touch, start, end, Portrait), None);
    }
    assert_eq!(touch.report(&report(&[down]), 0), None);
    touch.reset_startup_view(Portrait);
    assert_eq!(touch.held(610), None);
    assert_eq!(touch.report(&report(&[up]), 630), None);
    assert_eq!(touch.report(&lift, 700), None);
    assert_eq!(swipe(&mut touch, down, up, Clockwise), None);
}

#[test]
fn empty_controller_read_preserves_idle_but_cancels_a_live_finger() {
    let mut touch = Touch::default();
    let down = report(&[(1, 1, 240, 44)]);
    let motion = report(&[(1, 2, 240, 175)]);
    let lift = report(&[]);
    touch.cancel_active();
    assert_eq!(touch.report(&down, 0), None);
    assert_eq!(touch.report(&motion, 40), None);
    assert_eq!(touch.report(&lift, 80), Some(Gesture::Home));
    assert_eq!(touch.report(&down, 100), None);
    touch.cancel_active();
    touch.cancel_active();
    assert_eq!(touch.report(&motion, 140), None);
    assert_eq!(touch.report(&lift, 180), None);
}

#[test]
fn edge_swipes_are_relative_to_the_view_and_fire_once_on_lift() {
    use folioink_picco_board::orientation::Orientation;
    for orientation in [
        Orientation::Portrait,
        Orientation::Clockwise,
        Orientation::Inverted,
        Orientation::Counterclockwise,
    ] {
        let (width, height) = orientation.dimensions();
        let raw = |event, (x, y)| {
            let (px, py) = orientation.to_portrait(x, y).unwrap();
            report(&[(3, event, (480 - px) as u16, (800 - py) as u16)])
        };
        let mut touch = Touch::default();
        touch.set_orientation(orientation);
        touch.report(&report(&[]), 0);
        for (start, end, expected) in [
            (
                (width / 2, height - 1),
                (width / 2 + 13, height - 210),
                Gesture::Home,
            ),
            ((0, height / 2), (190, height / 2 - 12), Gesture::Back),
            ((23, height / 2), (103, height / 2 + 60), Gesture::Back),
            ((0, height - 32), (12, height - 112), Gesture::Home),
            ((31, height - 32), (31, height - 112), Gesture::Home),
            ((31, height - 32), (111, height - 32), Gesture::Back),
            ((32, 100), (112, 100), Gesture::Swipe(Turn::Previous)),
            (
                (100, height - 33),
                (100, height - 113),
                Gesture::Slide { up: true },
            ),
        ] {
            let start_report = raw(1, start);
            let end_report = raw(2, end);
            assert_eq!(touch.report(&start_report, 10), None);
            assert_eq!(touch.report(&end_report, 100), None);
            assert_eq!(touch.held(710), None);
            assert_eq!(touch.report(&raw(3, end), 800), Some(expected));
            assert_eq!(touch.report(&report(&[]), 810), None);
        }
    }
}

#[test]
fn top_right_bookmark_tap_is_distinct_from_light_and_page_swipes() {
    use folioink_picco_board::orientation::Orientation;
    for orientation in [
        Orientation::Portrait,
        Orientation::Clockwise,
        Orientation::Inverted,
        Orientation::Counterclockwise,
    ] {
        let x = orientation.dimensions().0 - 1;
        let raw = |event, x, y| {
            let (px, py) = orientation.to_portrait(x, y).unwrap();
            report(&[(1, event, (480 - px) as u16, (800 - py) as u16)])
        };
        let mut touch = Touch::default();
        touch.set_orientation(orientation);
        touch.report(&report(&[]), 0);
        assert_eq!(touch.report(&raw(1, x, 8), 10), None);
        assert_eq!(touch.report(&raw(2, x - 3, 12), 40), None);
        assert_eq!(
            touch.report(&raw(3, x - 3, 12), 90),
            Some(Gesture::Tap { x: x as u16, y: 8 })
        );
        assert_eq!(touch.report(&raw(1, x, 8), 100), None);
        assert_eq!(
            touch.report(&raw(2, x - 3, 104), 180),
            Some(Gesture::Brightness(-2))
        );
        assert_eq!(touch.report(&raw(3, x - 3, 104), 200), None);
        assert_eq!(touch.report(&raw(1, x, 8), 300), None);
        assert_eq!(touch.report(&raw(2, x - 100, 14), 380), None);
        assert_eq!(
            touch.report(&raw(3, x - 100, 14), 400),
            Some(Gesture::Swipe(Turn::Next))
        );
        assert_eq!(touch.report(&report(&[]), 410), None);
    }
}

#[test]
fn edge_swipes_require_a_valid_origin_direction_and_travel() {
    let swipe = |from, to| classify_swipe(480, 800, from, to);
    assert_eq!(swipe((0, 799), (80, 739)), Some(Gesture::Back));
    assert_eq!(swipe((0, 799), (60, 719)), Some(Gesture::Home));
    assert_eq!(swipe((0, 799), (80, 719)), None);
    assert_eq!(swipe((0, 400), (79, 400)), None);
    assert_eq!(swipe((200, 799), (200, 720)), None);
    assert_eq!(
        swipe((24, 400), (24, 600)),
        Some(Gesture::Slide { up: false })
    );
    assert_eq!(
        swipe((300, 799), (150, 799)),
        Some(Gesture::Swipe(Turn::Next))
    );
    assert_eq!(swipe((0, 800), (0, 500)), None);
    assert_eq!(swipe((0, 400), (480, 400)), None);
    assert_eq!(swipe((u16::MAX, 250), (0, 250)), None);
}

#[test]
fn deliberate_home_tolerates_a_late_first_sample_and_thumb_drift() {
    let swipe = |from, to| classify_swipe(480, 800, from, to);
    assert_eq!(swipe((240, 754), (242, 543)), Some(Gesture::Home));
    assert_eq!(swipe((240, 783), (318, 528)), Some(Gesture::Home));
    assert_eq!(swipe((240, 736), (192, 640)), Some(Gesture::Home));
    // The extra band is only for clear upward strokes, outside both side strips.
    assert_eq!(
        swipe((240, 735), (242, 543)),
        Some(Gesture::Slide { up: true })
    );
    assert_eq!(
        swipe((240, 736), (192, 641)),
        Some(Gesture::Slide { up: true })
    );
    assert_eq!(
        swipe((240, 736), (191, 640)),
        Some(Gesture::Slide { up: true })
    );
    assert_eq!(swipe((240, 783), (372, 528)), None);
    assert_eq!(
        swipe((240, 783), (80, 750)),
        Some(Gesture::Swipe(Turn::Next))
    );
    assert_eq!(swipe((5, 754), (175, 715)), Some(Gesture::Back));
    assert_eq!(swipe((5, 754), (5, 610)), Some(Gesture::Warmth(3)));
    assert_eq!(swipe((476, 754), (473, 610)), Some(Gesture::Brightness(3)));
}

#[test]
fn compressed_reports_allow_only_a_confirmed_upstroke_from_the_bottom() {
    // PIP samples queued while waking can be read 10 ms apart. Only actual
    // live motion counts: a lift can carry zero or unrelated coordinates.
    let flick = |start, middle, end, duration: u64| {
        let mut touch = Touch::default();
        assert_eq!(touch.report(&report(&[start]), 100), None);
        assert_eq!(touch.report(&report(&[middle]), 110), None);
        touch.report(&report(&[end]), 100 + duration)
    };
    let start = (4, 1, 240, 43);
    let up = (4, 2, 220, 214);
    let lift = (4, 3, 0, 0);
    assert_eq!(flick(start, up, lift, 20), Some(Gesture::Home));
    assert_eq!(flick(start, up, lift, 1001), None);
    assert_eq!(flick(start, (4, 2, 240, 44), (4, 3, 240, 214), 20), None);
    assert_eq!(flick(start, (4, 2, 240, 122), lift, 20), None);
    assert_eq!(flick(start, (4, 2, 40, 43), lift, 20), None);
    assert_eq!(flick(start, (5, 2, 240, 214), lift, 20), None);
    assert_eq!(flick((4, 1, 240, 110), up, lift, 20), None);
    assert_eq!(flick((4, 1, 10, 43), (4, 2, 10, 214), lift, 20), None);
}

#[test]
fn cancelled_or_timed_out_edges_never_navigate() {
    let mut touch = Touch::default();
    for duration in [39, 1001] {
        touch.report(&report(&[(0, 1, 480, 200)]), 0);
        touch.report(&report(&[(0, 2, 200, 200)]), 25);
        assert_eq!(touch.report(&report(&[]), duration), None);
    }
    touch.report(&report(&[(0, 1, 480, 200)]), 0);
    touch.report(&report(&[(0, 2, 200, 200), (1, 1, 240, 210)]), 100);
    touch.report(&report(&[(0, 2, 200, 200)]), 110);
    assert_eq!(touch.report(&report(&[]), 120), None);
    touch.report(&report(&[(0, 1, 480, 200)]), 200);
    assert_eq!(touch.held(800), Some(Gesture::Hold { x: 0, y: 600 }));
    touch.report(&report(&[(0, 2, 200, 200)]), 810);
    assert_eq!(touch.report(&report(&[]), 820), None);
}

#[test]
fn edge_light_controls_track_motion_and_ignore_jitter_in_every_view() {
    use folioink_picco_board::orientation::Orientation;
    for orientation in [
        Orientation::Portrait,
        Orientation::Clockwise,
        Orientation::Inverted,
        Orientation::Counterclockwise,
    ] {
        let (width, _) = orientation.dimensions();
        for (x, adjustment) in [
            (23, Gesture::Warmth as fn(i8) -> Gesture),
            (width - 24, Gesture::Brightness),
        ] {
            let mut touch = Touch::default();
            touch.set_orientation(orientation);
            touch.report(&report(&[]), 0);
            let mut finger = |event, y, now| {
                let (px, py) = orientation.to_portrait(x, y).unwrap();
                touch.report(
                    &report(&[(1, event, (480 - px) as u16, (800 - py) as u16)]),
                    now,
                )
            };
            assert_eq!(finger(1, 350, 0), None);
            assert_eq!(finger(2, 311, 100), None);
            assert_eq!(finger(2, 310, 150), Some(adjustment(1)));
            assert_eq!(finger(2, 311, 170), None);
            assert_eq!(finger(2, 310, 190), None);
            assert_eq!(finger(2, 263, 200), None);
            assert_eq!(finger(2, 262, 210), Some(adjustment(1)));
            assert_eq!(finger(2, 154, 300), Some(adjustment(2)));
            assert_eq!(finger(2, 197, 380), None);
            assert_eq!(finger(2, 198, 400), Some(adjustment(-1)));
            assert_eq!(finger(2, 294, 1400), Some(adjustment(-2)));
            assert_eq!(finger(3, 294, 1500), None);
            assert_eq!(touch.report(&report(&[]), 1510), None);
        }
    }
}

#[test]
fn left_edge_warmth_respects_back_home_and_the_strip_boundaries() {
    let swipe = |from, to| classify_swipe(480, 800, from, to);
    assert_eq!(swipe((0, 430), (24, 334)), Some(Gesture::Warmth(2)));
    assert_eq!(swipe((23, 334), (10, 430)), Some(Gesture::Warmth(-2)));
    assert_eq!(swipe((23, 767), (22, 0)), Some(Gesture::Warmth(9)));
    assert_eq!(swipe((0, 0), (0, 799)), Some(Gesture::Warmth(-9)));
    assert_eq!(swipe((24, 430), (23, 390)), None);
    assert_eq!(swipe((0, 430), (25, 390)), None);
    assert_eq!(swipe((0, 430), (80, 370)), Some(Gesture::Back));
    assert_eq!(swipe((23, 768), (23, 720)), None);
    assert_eq!(swipe((23, 768), (23, 688)), Some(Gesture::Home));
}

#[test]
fn a_single_contact_cannot_both_change_warmth_and_go_back() {
    let mut touch = Touch::default();
    let mut finger =
        |event, x: u16, y: u16, now| touch.report(&report(&[(0, event, 480 - x, 800 - y)]), now);
    // A horizontal start followed by a wobble back into the edge.
    assert_eq!(finger(1, 3, 300, 0), None);
    assert_eq!(finger(2, 35, 312, 20), None);
    assert_eq!(finger(2, 22, 342, 80), None);
    assert_eq!(finger(2, 120, 358, 100), None);
    assert_eq!(finger(3, 120, 358, 140), Some(Gesture::Back));
    // Lifting in the strip after a horizontal start cannot create a light step.
    assert_eq!(finger(1, 3, 300, 200), None);
    assert_eq!(finger(2, 39, 311, 240), None);
    assert_eq!(finger(2, 18, 344, 280), None);
    assert_eq!(finger(3, 18, 344, 300), None);
    // Once warmth changes, drifting out of the strip cannot trigger Back.
    assert_eq!(finger(1, 3, 300, 400), None);
    assert_eq!(finger(2, 9, 256, 460), Some(Gesture::Warmth(1)));
    assert_eq!(finger(2, 100, 256, 500), None);
    assert_eq!(finger(3, 100, 256, 520), None);
    assert_eq!(finger(1, 3, 300, 600), None);
    assert_eq!(finger(3, 3, 300, 670), Some(Gesture::Tap { x: 3, y: 300 }));
}

#[test]
fn brightness_preserves_other_directions_and_reserves_the_corner_for_home() {
    let swipe = |from, to| classify_swipe(480, 800, from, to);
    assert_eq!(swipe((473, 430), (472, 334)), Some(Gesture::Brightness(2)));
    assert_eq!(swipe((472, 334), (473, 430)), Some(Gesture::Brightness(-2)));
    assert_eq!(swipe((456, 767), (456, 0)), Some(Gesture::Brightness(10)));
    assert_eq!(swipe((456, 0), (456, 799)), Some(Gesture::Brightness(-10)));
    assert_eq!(swipe((455, 500), (455, 440)), None);
    assert_eq!(
        swipe((455, 500), (455, 400)),
        Some(Gesture::Slide { up: true })
    );
    assert_eq!(swipe((479, 500), (454, 440)), None);
    assert_eq!(swipe((479, 500), (400, 410)), None);
    assert_eq!(
        swipe((479, 500), (379, 480)),
        Some(Gesture::Swipe(Turn::Next))
    );
    assert_eq!(swipe((479, 768), (479, 720)), None);
    assert_eq!(swipe((479, 768), (479, 680)), Some(Gesture::Home));
}

#[test]
fn a_live_brightness_drag_can_reverse_at_the_limit_and_never_turns_a_page() {
    let mut touch = Touch::default();
    let mut finger = |event, x, y, now| touch.report(&report(&[(0, event, x, y)]), now);
    assert_eq!(finger(1, 8, 50, 0), None);
    assert_eq!(finger(2, 8, 770, 100), Some(Gesture::Brightness(10)));
    assert_eq!(finger(2, 8, 730, 200), Some(Gesture::Brightness(-1)));
    assert_eq!(finger(2, 8, 50, 300), Some(Gesture::Brightness(-10)));
    assert_eq!(finger(2, 270, 50, 400), None);
    assert_eq!(touch.report(&report(&[]), 450), None);
    // A new contact can turn a page again.
    touch.report(&report(&[(0, 1, 8, 50)]), 500);
    touch.report(&report(&[(0, 2, 270, 50)]), 600);
    assert_eq!(
        touch.report(&report(&[]), 650),
        Some(Gesture::Swipe(Turn::Next))
    );
}

#[test]
fn vertical_swipes_and_resting_contacts_are_reading_gestures() {
    let mut touch = Touch::default();
    // Raw coordinates grow toward the top of the portrait view.
    touch.report(&report(&[(0, 1, 200, 300)]), 10);
    touch.report(&report(&[(0, 2, 210, 500)]), 100);
    assert_eq!(
        touch.report(&report(&[]), 150),
        Some(Gesture::Slide { up: true })
    );
    touch.report(&report(&[(0, 1, 200, 500)]), 200);
    touch.report(&report(&[(0, 2, 200, 300)]), 300);
    assert_eq!(
        touch.report(&report(&[]), 350),
        Some(Gesture::Slide { up: false })
    );
    // A diagonal drag is neither swipe.
    touch.report(&report(&[(0, 1, 100, 300)]), 400);
    touch.report(&report(&[(0, 2, 300, 500)]), 500);
    assert_eq!(touch.report(&report(&[]), 550), None);

    // A still contact is reported once while down, and its lift is silent.
    touch.report(&report(&[(0, 1, 400, 600)]), 1000);
    assert_eq!(touch.held(1599), None);
    assert_eq!(touch.held(1600), Some(Gesture::Hold { x: 80, y: 200 }));
    assert_eq!(touch.held(1700), None);
    assert_eq!(touch.report(&report(&[(0, 2, 400, 600)]), 1750), None);
    assert_eq!(touch.report(&report(&[]), 1800), None);
    // A contact that moved is not a hold.
    touch.report(&report(&[(0, 1, 400, 600)]), 2000);
    touch.report(&report(&[(0, 2, 400, 500)]), 2100);
    assert_eq!(touch.held(2700), None);
}
