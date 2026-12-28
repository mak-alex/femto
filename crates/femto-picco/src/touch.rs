//! Bounded TMA525C PIP reports and single-finger gestures in view coordinates.
use crate::{input::Turn, orientation::Orientation};

pub const MAX_REPORT: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Tap {
        x: u16,
        y: u16,
    },
    /// Upward from the bottom edge of the current view.
    Home,
    /// Rightward from the left edge of the current view.
    Back,
    /// Signed increments of the frontlight from the right edge.
    Brightness(i8),
    /// Signed warmth increments from the left edge.
    Warmth(i8),
    Swipe(Turn),
    /// A vertical swipe, upward or downward in view coordinates.
    Slide {
        up: bool,
    },
    /// A contact resting in place; reported while it is still down.
    Hold {
        x: u16,
        y: u16,
    },
}

const EDGE: usize = 32;

/// Live drags and one-shot pointer input use identical thresholds. Snap the
/// anchor by a whole step even for a 40 px movement. Reversing then needs
/// 32 px of travel, so contact jitter cannot toggle adjacent light levels.
fn light_step(
    width: usize,
    height: usize,
    (x, y): (u16, u16),
    (end_x, end_y): (u16, u16),
    anchor: Option<i32>,
) -> Option<(Gesture, i32)> {
    const STRIP: usize = 24;
    const START: i32 = 40;
    const STEP: i32 = 48;
    let warmth = usize::from(x) < STRIP;
    if (!warmth && width - usize::from(x) > STRIP)
        || height - usize::from(y) <= EDGE
        || usize::from(x.abs_diff(end_x)) > STRIP
    {
        return None;
    }
    let origin = anchor.unwrap_or(i32::from(y));
    let travel = origin - i32::from(end_y);
    if travel.abs() < START {
        return None;
    }
    let steps = travel.signum() * (1 + (travel.abs() - START) / STEP);
    // Move the anchor even at the physical light limits. The next reverse
    // movement must take effect immediately without undoing excess travel.
    let gesture = if warmth {
        Gesture::Warmth(steps.clamp(-9, 9) as i8)
    } else {
        Gesture::Brightness(steps.clamp(-10, 10) as i8)
    };
    Some((gesture, origin - steps * STEP))
}

/// Classify a drag in logical display pixels. Only the initial contact can
/// reserve a system gesture.
pub fn classify_swipe(
    width: usize,
    height: usize,
    from: (u16, u16),
    to: (u16, u16),
) -> Option<Gesture> {
    let (x, y) = from;
    let (end_x, end_y) = to;
    if usize::from(x.max(end_x)) >= width || usize::from(y.max(end_y)) >= height {
        return None;
    }
    light_step(width, height, from, to, None)
        .map(|(gesture, _)| gesture)
        .or_else(|| navigation(width, height, from, to))
}

fn home_origin(width: usize, height: usize, (x, y): (u16, u16)) -> bool {
    let bottom = height - usize::from(y);
    let central = usize::from(x) >= EDGE && width - usize::from(x) > EDGE;
    bottom <= EDGE || (bottom <= 2 * EDGE && central)
}

/// A fast thumb can already be inside the screen on the first report.
/// Accept the second bottom band only for a longer, clearly vertical
/// stroke. In both side strips the original bottom corners still apply.
fn deliberate_home(
    width: usize,
    height: usize,
    (x, y): (u16, u16),
    (end_x, end_y): (u16, u16),
) -> bool {
    let rise = y.saturating_sub(end_y);
    rise >= 96 && x.abs_diff(end_x) <= rise / 2 && home_origin(width, height, (x, y))
}

fn navigation(
    width: usize,
    height: usize,
    (x, y): (u16, u16),
    (end_x, end_y): (u16, u16),
) -> Option<Gesture> {
    const TRAVEL: u16 = 80;
    const DRIFT: u16 = 60;
    let dx = x.abs_diff(end_x);
    let dy = y.abs_diff(end_y);
    if dx >= TRAVEL && dy <= DRIFT {
        Some(if end_x < x {
            Gesture::Swipe(Turn::Next)
        } else if usize::from(x) < EDGE {
            Gesture::Back
        } else {
            Gesture::Swipe(Turn::Previous)
        })
    } else if deliberate_home(width, height, (x, y), (end_x, end_y)) {
        Some(Gesture::Home)
    } else if dy >= TRAVEL && dx <= DRIFT {
        let up = end_y < y;
        Some(if up && height - usize::from(y) <= EDGE {
            Gesture::Home
        } else {
            Gesture::Slide { up }
        })
    } else {
        None
    }
}

/// A still contact becomes a hold after this long, in milliseconds.
pub const HOLD_MS: u64 = 600;
/// Maximum displacement in either axis for taps and holds, in pixels.
pub const TAP_SLOP: u16 = 20;
/// Normal contact duration in milliseconds. Only deliberate Home strokes
/// between live samples can complete faster when queued reports are drained.
pub const CONTACT_MS: core::ops::RangeInclusive<u64> = 40..=1000;

#[derive(Clone, Copy)]
struct Contact {
    id: u8,
    x: u16,
    y: u16,
    started: u64,
    updated: u64,
    moved: bool,
    horizontal_start: bool,
    home_only: bool,
    light_anchor: Option<i32>,
}

#[derive(Default)]
pub struct Touch {
    orientation: Orientation,
    contact: Option<Contact>,
    blocked: bool,
    last: Option<(u16, u16)>,
}

impl Touch {
    /// A changed orientation discards the active gesture until all contacts lift.
    pub fn set_orientation(&mut self, orientation: Orientation) {
        if orientation != self.orientation {
            self.reset_view(orientation);
        }
    }

    /// Cancel only a stroke already in progress, e.g. after a controller reset.
    /// An idle controller need not send an empty report before the next down.
    /// Existing blocks from malformed input or a held finger stay in force.
    pub fn cancel_active(&mut self) {
        if self.contact.is_some() {
            self.cancel();
        }
    }

    /// Discard unfinished input as a view pauses or resumes.
    pub fn reset_view(&mut self, orientation: Orientation) {
        self.cancel_active();
        self.orientation = orientation;
    }

    /// Across a startup refresh in the same orientation, a swipe from
    /// the bottom can still go Home. It cannot act on the new page.
    pub fn reset_startup_view(&mut self, orientation: Orientation) {
        let (width, height) = orientation.dimensions();
        if orientation == self.orientation
            && let Some(c) = &mut self.contact
            && !c.horizontal_start
            && c.light_anchor.is_none()
            && home_origin(width, height, (c.x, c.y))
        {
            c.home_only = true;
        } else {
            self.reset_view(orientation);
        }
    }

    /// An input gap cancels the gesture; it must never manufacture a tap.
    pub fn expire(&mut self, now: u64) {
        if self
            .contact
            .is_some_and(|c| now < c.updated || now - c.updated >= 3000)
        {
            self.cancel();
        }
    }

    /// Reports a contact that has rested in place, once; lifting it then
    /// produces no further gesture.
    pub fn held(&mut self, now: u64) -> Option<Gesture> {
        let contact = self
            .contact
            .filter(|c| !c.moved && now.saturating_sub(c.started) >= HOLD_MS)?;
        self.cancel();
        (!contact.home_only).then_some(Gesture::Hold {
            x: contact.x,
            y: contact.y,
        })
    }

    pub fn cancel(&mut self) {
        self.contact = None;
        self.last = None;
        self.blocked = true;
    }

    pub fn report(&mut self, bytes: &[u8], now: u64) -> Option<Gesture> {
        self.expire(now);
        if bytes.len() < 3
            || bytes.len() > MAX_REPORT
            || usize::from(u16::from_le_bytes([bytes[0], bytes[1]])) != bytes.len()
        {
            self.cancel();
            return None;
        }
        if bytes[2] != 1 {
            return None;
        }
        if bytes.len() < 7 {
            self.cancel();
            return None;
        }
        let count = usize::from(bytes[5] & 31);
        if count > 12 || bytes.len() < 7 + count * 10 {
            self.cancel();
            return None;
        }
        let mut live = None;
        let mut ids = 0_u32;
        for record in bytes[7..7 + count * 10].as_chunks::<10>().0 {
            let id = record[1] & 31;
            if ids & (1 << id) != 0 {
                self.cancel();
                return None;
            }
            ids |= 1 << id;
            if (record[1] >> 5) & 3 == 3 {
                continue;
            }
            let x = u16::from_le_bytes([record[2], record[3]]);
            let y = u16::from_le_bytes([record[4], record[5]]);
            if x > 480 || y > 800 || live.is_some() {
                self.cancel();
                return None;
            }
            let (x, y) = self
                .orientation
                .from_portrait(
                    usize::from((480 - x).min(479)),
                    usize::from((800 - y).min(799)),
                )
                .expect("bounded calibrated touch coordinates");
            live = Some((id, x as u16, y as u16));
        }
        let Some((id, x, y)) = live else {
            let contact = self.contact.take();
            let last = self.last.take();
            let blocked = core::mem::replace(&mut self.blocked, false);
            if blocked {
                return None;
            }
            let (c, (x, y)) = (contact?, last?);
            let duration = now.saturating_sub(c.started);
            if c.light_anchor.is_some()
                || duration > *CONTACT_MS.end()
                || (c.home_only && c.horizontal_start)
            {
                return None;
            }
            let (width, height) = self.orientation.dimensions();
            if duration < *CONTACT_MS.start() {
                // Queued reports can be drained faster than the finger moved.
                // Only trust a clear Home stroke between two live samples.
                return deliberate_home(width, height, (c.x, c.y), (x, y)).then_some(Gesture::Home);
            }
            if c.home_only {
                return navigation(width, height, (c.x, c.y), (x, y))
                    .filter(|gesture| *gesture == Gesture::Home);
            }
            if !c.moved {
                return Some(Gesture::Tap { x: c.x, y: c.y });
            }
            if c.horizontal_start {
                return navigation(width, height, (c.x, c.y), (x, y));
            }
            return classify_swipe(width, height, (c.x, c.y), (x, y));
        };
        if self.blocked {
            return None;
        }
        if let Some(c) = &mut self.contact {
            if c.id != id {
                self.cancel();
                return None;
            }
            let dx = c.x.abs_diff(x);
            let dy = c.y.abs_diff(y);
            if !c.moved && dx.max(dy) > TAP_SLOP {
                c.moved = true;
                // A Back or page swipe may wobble into the strip. Its first
                // deliberate movement reserves navigation until lift.
                c.horizontal_start = dx >= dy;
            }
            c.updated = now;
            if !c.home_only
                && !c.horizontal_start
                && (c.light_anchor.is_some() || CONTACT_MS.contains(&now.saturating_sub(c.started)))
            {
                let (width, height) = self.orientation.dimensions();
                if let Some((gesture, anchor)) =
                    light_step(width, height, (c.x, c.y), (x, y), c.light_anchor)
                {
                    c.light_anchor = Some(anchor);
                    return Some(gesture);
                }
            }
        } else {
            self.contact = Some(Contact {
                id,
                x,
                y,
                started: now,
                updated: now,
                moved: false,
                horizontal_start: false,
                home_only: false,
                light_anchor: None,
            });
        }
        self.last = Some((x, y));
        None
    }
}
