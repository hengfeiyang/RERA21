//! Local base alerts survive a rapid simulation burst. Lifetime and speech
//! throttling use presentation time, just like the sidebar tooltips.

use super::{BATTLE_W, CANVAS_H, Canvas, Hud, Terrain};
use crate::commands::{Bindings, Command};
use crate::menu::font::{label, line_width};
use web_time::{Duration, Instant};

const DISPLAY: Duration = Duration::from_millis(3400);
const REPEAT: Duration = Duration::from_secs(8);
const RECALL: Duration = Duration::from_secs(12);

#[derive(Clone, Copy)]
pub(super) struct BaseAlert {
    cell: (i32, i32),
    tick: u32,
    announced: Instant,
    latest: Instant,
}

impl Hud {
    /// Keep the most recent damage location even while speech is suppressed.
    pub(crate) fn base_under_attack(&mut self, cell: (i32, i32), tick: u32) -> bool {
        let now = self.ui_now();
        if let Some(alert) = self.base_alert.as_mut()
            && tick >= alert.tick
            && now.saturating_duration_since(alert.announced) < REPEAT
        {
            alert.cell = cell;
            alert.latest = now;
            alert.tick = tick;
            return false;
        }
        self.base_alert = Some(BaseAlert {
            cell,
            tick,
            announced: now,
            latest: now,
        });
        self.radar_events.notify(0, cell.0, cell.1, tick);
        true
    }

    pub(crate) fn last_alert(&self) -> Option<(i32, i32)> {
        let radar = self.radar_events.active().last();
        if let Some(hit) = self.base_alert
            && self.ui_now().saturating_duration_since(hit.latest) < RECALL
            && radar.is_none_or(|other| other.start_tick <= hit.tick)
        {
            return Some(hit.cell);
        }
        radar.map(|other| (other.x, other.y))
    }

    pub(crate) fn draw_base_alert(
        &self,
        c: &mut Canvas,
        land: &Terrain,
        cam: (i32, i32),
        keys: &Bindings,
    ) -> bool {
        let Some(alert) = self.base_alert else {
            return false;
        };
        let age = self.ui_now().saturating_duration_since(alert.announced);
        if age >= DISPLAY || self.last_alert() != Some(alert.cell) {
            return false;
        }
        let lang = self.language();
        let title = lang.text("基地遭到攻擊", "基地遭到攻击", "Base under attack");
        let (wx, wy) = land.world(alert.cell.0, alert.cell.1);
        let (dx, dy) = (wx - cam.0, wy - cam.1);
        let away = dx.abs() > BATTLE_W / 2 - 42 || dy.abs() > CANVAS_H / 2 - 72;
        let shortcut = if away && self.tooltips_enabled() {
            // Space remains reserved even with a custom secondary binding.
            keys.shortcut(Command::CenterOnRadarEvent)
                .map(|k| k.label())
                .unwrap_or_else(|| "Space".into())
        } else {
            String::new()
        };
        let extra = if shortcut.is_empty() {
            0
        } else {
            line_width(&shortcut, 12) + 24
        };
        let w = line_width(title, 15) + 51 + extra;
        let x = (BATTLE_W - w) / 2;
        let pulse = ((age.as_millis() % 960).abs_diff(480) / 2) as u8;
        let red = [255, 97 + pulse / 6, 77, 255];
        c.rect(x, 18, w, 32, [28, 13, 22, 238]);
        c.outline(x, 18, w, 32, [161, 68, 58, 245]);
        c.rect(x, 18, 3, 32, red);
        for j in -9i32..=9 {
            let k = 9 - j.abs();
            for sign in [-1, 1] {
                c.rect(x + 19 + sign * k, 34 + j, 2, 1, red);
            }
        }
        c.rect(x + 19, 29, 2, 6, red);
        c.rect(x + 19, 37, 2, 2, red);
        label(
            c,
            title,
            x + 36,
            25,
            w - 45 - extra,
            15,
            false,
            [255, 226, 211, 255],
        );
        if extra != 0 {
            let key = x + w - extra - 2;
            c.rect(key, 24, extra - 8, 20, [93, 44, 44, 255]);
            label(
                c,
                &shortcut,
                key,
                27,
                extra - 8,
                12,
                true,
                [255, 230, 214, 255],
            );
        }
        if away {
            draw_bearing(c, dx, dy, red);
        }
        true
    }
}

/// A small pair of chevrons on the corresponding edge. They point at the
/// player's damaged building, never at the location of an unseen attacker.
fn draw_bearing(c: &mut Canvas, dx: i32, dy: i32, red: [u8; 4]) {
    let (dx, dy) = (dx as f32, dy as f32);
    let (cx, cy) = (BATTLE_W as f32 / 2.0, crate::game::BAR_Y0 as f32 / 2.0);
    let scale = ((cx - 16.) / dx.abs().max(1.)).min((cy - 16.) / dy.abs().max(1.));
    let (x, y) = (cx + dx * scale, cy + dy * scale);
    let length = dx.hypot(dy).max(1.);
    let (nx, ny) = (dx / length, dy / length);
    for (radius, ink) in [(2, [19, 9, 16, 188]), (1, red)] {
        for step in [0, 8] {
            for j in -8i32..=8 {
                let d = (step + j.abs()) as f32;
                let px = (x - nx * d - ny * j as f32).round() as i32;
                let py = (y - ny * d + nx * j as f32).round() as i32;
                c.rect(
                    px - radius,
                    py - radius,
                    2 * radius + 1,
                    2 * radius + 1,
                    ink,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn burst_updates_recall_but_never_repeats_voice_or_masks_a_newer_radar_event() {
        let mut hud = Hud::default();
        let t = Instant::now();
        hud.set_capture_time(t);
        assert!(hud.base_under_attack((8, 6), 50));
        hud.set_capture_time(t + Duration::from_secs(2));
        assert!(!hud.base_under_attack((6, 7), 151));
        assert_eq!(hud.last_alert(), Some((6, 7)));
        hud.radar_events.notify(1, 14, 12, 152);
        assert_eq!(hud.last_alert(), Some((14, 12)));
        hud.set_capture_time(t + REPEAT);
        assert!(hud.base_under_attack((17, 9), 1200));
        hud.radar_events.expire(10000);
        assert_eq!(hud.last_alert(), Some((17, 9)));
        hud.set_capture_time(t + REPEAT + RECALL);
        assert_eq!(hud.last_alert(), None);
    }
}
