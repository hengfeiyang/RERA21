//! Short-lived order acknowledgement, independent of simulation speed.
//! Only accepted receipts have a marker. It never counts as a painted route.

use super::{Canvas, DrawView, VIEW_W, world_to_screen};
use crate::game::BAR_Y0 as FIELD_H;
use crate::input::{building_art_center, pose_by_id};
use rera21_match::battle::{FeedbackPulse, OrderFeedback};
use std::time::Instant;

const DURATION_MS: u128 = 440;
const MOVE: [u8; 3] = [74, 247, 176];
const ADVANCE: [u8; 3] = [255, 203, 67];
const STRIKE: [u8; 3] = [255, 100, 76];
const SHADOW: [u8; 3] = [5, 14, 23];

#[derive(Clone, Copy)]
pub(super) struct Cue {
    pulse: FeedbackPulse,
    start: Instant,
    advance: bool,
}

impl Cue {
    pub(super) fn new(pulse: FeedbackPulse, start: Instant, advance: bool) -> Option<Self> {
        if !matches!(
            pulse.kind,
            OrderFeedback::Move | OrderFeedback::Attack | OrderFeedback::SpecialAttack
        ) || pulse.unit == 0
            || (pulse.target == 0 && (pulse.x < 0 || pulse.y < 0))
        {
            return None;
        }
        Some(Self {
            pulse,
            start,
            advance,
        })
    }

    fn move_color(self) -> [u8; 3] {
        if self.advance { ADVANCE } else { MOVE }
    }

    pub(super) fn draw(&self, c: &mut Canvas, view: &DrawView<'_>, selected: &[u32]) {
        let elapsed = view.now.saturating_duration_since(self.start).as_millis();
        if elapsed >= DURATION_MS || !selected.contains(&self.pulse.unit) {
            return;
        }
        let FeedbackPulse {
            unit,
            target,
            kind,
            x,
            y,
            ..
        } = self.pulse;
        let (sx, sy) = if target != 0 {
            // Never use a hidden target's world position after it leaves vision.
            let Some(p) = pose_by_id(view.poses, target) else {
                return;
            };
            match view.session.structure_size(target) {
                Some((w, h)) => building_art_center(p, w, h),
                None => (p.x, p.y),
            }
        } else {
            let lift = view.session.deck_elevation(unit, x, y);
            world_to_screen(view.cam, view.land.world_lifted(x, y, lift))
        };
        let attack = matches!(kind, OrderFeedback::Attack | OrderFeedback::SpecialAttack);
        let color = if attack { STRIKE } else { self.move_color() };
        marker(c, (sx, sy), color, elapsed as i32, attack);
    }
}

fn dot(c: &mut Canvas, x: i32, y: i32, color: [u8; 3], alpha: u8) {
    if !(0..VIEW_W).contains(&x) || !(0..FIELD_H).contains(&y) {
        return;
    }
    c.rect(x, y, 1, 1, [color[0], color[1], color[2], alpha]);
}

/// Four contracting pointers and an expanding isometric ripple. Leave the
/// centre transparent so a unit, bridge or tiny ore patch stays readable.
fn marker(c: &mut Canvas, (cx, cy): (i32, i32), color: [u8; 3], ms: i32, attack: bool) {
    if !(-48..VIEW_W + 48).contains(&cx) || !(-36..FIELD_H + 36).contains(&cy) {
        return;
    }
    let end = DURATION_MS as i32;
    let alpha = ((end - ms) * 255 / 160).clamp(0, 255) as u8;
    let radius = 13 + 19 * (end - ms).pow(3) / end.pow(3);
    let height = if attack { radius } else { (radius + 1) / 2 };
    let ripple = 10 + 30 * ms / end;
    let ry = (ripple + 1) / 2;
    for sy in [-1, 1] {
        for sx in [-1, 1] {
            let mut last = ripple;
            for y in 0..=ry {
                let x =
                    (ripple as f32 * (1.0 - (y as f32 / ry as f32).powi(2)).sqrt()).round() as i32;
                for dx in x..=last {
                    let px = cx + sx * dx;
                    let py = cy + sy * y;
                    dot(c, px, py + 1, SHADOW, alpha / 3);
                    dot(c, px, py, color, alpha / 2);
                }
                last = x;
            }
        }
    }
    for sign in [-1, 1] {
        for offset in -4i32..=4 {
            let d = offset.abs();
            for (x, y) in [
                (cx + sign * (radius + d), cy + offset),
                (cx + offset, cy + sign * (height + d)),
            ] {
                dot(c, x, y + 2, SHADOW, alpha);
                dot(c, x, y + 1, color, alpha);
                dot(c, x, y, if d < 2 { [245, 255, 248] } else { color }, alpha);
            }
        }
    }
}
