//! Stable seat order for the spectator sidebar. A camera click must not
//! switch to another army when a house is eliminated between frames.
use super::{Action, BattleResponse, Canvas, Capture, DULL, GOLD, Game, ICE, Image, WHITE, label};
use crate::config::Setup;

const X: i32 = 1132;
const WIDTH: i32 = 127;
const TOP: i32 = 237;
const VISIBLE: usize = 7;
const HEIGHT: i32 = 89;
const INK: [u8; 4] = [9, 20, 35, 255];

pub(super) struct Row {
    side: u8,
    team: u8,
    flag: Option<Image>,
    active: bool,
}

pub(super) fn hit(rows: &[Row], x: i32, y: i32) -> Option<u8> {
    if !(X..X + WIDTH).contains(&x) || y < TOP || (y - TOP) % HEIGHT >= HEIGHT - 3 {
        return None;
    }
    let row = rows
        .get(..rows.len().min(VISIBLE))?
        .get(((y - TOP) / HEIGHT) as usize)?;
    row.active.then_some(row.side)
}

impl super::Strip {
    pub(in crate::game) fn scroll_roster(&mut self, lines: f32) {
        let last = self.roster.len().saturating_sub(VISIBLE);
        if lines > 0.0 {
            self.roster_start = self.roster_start.saturating_sub(1);
        } else if lines < 0.0 {
            self.roster_start = (self.roster_start + 1).min(last);
        }
    }
}

impl Game {
    pub(in crate::game) fn draw_spectator_roster(&mut self, c: &mut Canvas) {
        let (Some(session), Some(BattleResponse::State { units, .. })) =
            (self.session.as_ref(), self.state.as_ref())
        else {
            return;
        };
        let rows = &mut self.strip.roster;
        if rows.is_empty() {
            for (i, seat) in self.cfg.setup.rows.iter().enumerate().skip(1) {
                if seat.cpu != 0 {
                    let side = Setup::side_for_row(i);
                    let flag = self.hud.skirmish_flag(&self.lib, side);
                    rows.push(Row {
                        side,
                        team: seat.team,
                        flag,
                        active: true,
                    });
                }
            }
        }
        let mut counts = [[0u32; 2]; rera21_profiles::seats::SIDE_SLOTS];
        for u in units.iter().filter(|u| u.hp > 0 && !u.sortie) {
            if let Some(count) = counts.get_mut(usize::from(u.side)) {
                count[usize::from(u.kind == 2)] += 1;
            }
        }
        for row in rows.iter_mut() {
            row.active = session.watched_side_active(row.side);
        }
        let lang = self.hud.language();
        let visible = &rows[self.strip.roster_start..];
        let hot = self.hover.and_then(|(x, y)| hit(visible, x, y));
        let remaining = rows.iter().filter(|row| row.active).count();
        c.rect(X, 177, WIDTH, 750, INK);
        c.outline(X, 177, WIDTH, 750, [70, 94, 121, 255]);
        let title = lang.text("場上玩家", "场上玩家", "In play");
        label(
            c,
            &format!("{title}  {remaining}"),
            X,
            185,
            WIDTH,
            15,
            true,
            GOLD,
        );
        let columns = [
            lang.text("部隊", "部队", "Army"),
            lang.text("建築", "建筑", "Bldgs"),
            lang.text("摧毀", "摧毁", "Kills"),
        ];
        for (n, name) in columns.into_iter().enumerate() {
            label(c, name, X + 2 + n as i32 * 41, 213, 41, 12, true, DULL);
        }
        for (i, row) in visible.iter().take(VISIBLE).enumerate() {
            let y = TOP + i as i32 * HEIGHT;
            let side = row.side;
            let over = hot == Some(side);
            let held = over
                && matches!(self.press_origin, Some(Capture::Strip(Action::Watch(s))) if s == side);
            let color = self.hud.seat_ink(side).unwrap_or(ICE);
            let background = if over {
                [29, 61, 87, 255]
            } else {
                [15, 32, 53, 255]
            };
            c.rect(X + 1, y, WIDTH - 2, HEIGHT - 3, background);
            c.rect(X + 3, y + 7, 4, 23, if row.active { color } else { DULL });
            if let Some(flag) = &row.flag {
                crate::menu::blit_fit(c, flag, X + 11, y + 8, 36, 20);
            }
            label(
                c,
                self.hud.skirmish_player_name(side),
                X + 48,
                y + 10,
                76,
                12,
                true,
                if row.active { WHITE } else { DULL },
            );
            if !row.active {
                label(
                    c,
                    lang.text("已淘汰", "已淘汰", "Eliminated"),
                    X,
                    y + 46,
                    WIDTH,
                    13,
                    true,
                    DULL,
                );
                continue;
            }
            let [army, buildings] = counts[usize::from(side)];
            for (n, count) in [army, buildings, session.skirmish_kills(side)]
                .into_iter()
                .enumerate()
            {
                label(
                    c,
                    &count.to_string(),
                    X + 2 + n as i32 * 41,
                    y + 43,
                    41,
                    15,
                    true,
                    WHITE,
                );
            }
            if over {
                c.outline(X, y, WIDTH, HEIGHT - 3, if held { GOLD } else { ICE });
            }
            if row.team == 0 {
                c.rect(X + 8, y + 71, WIDTH - 16, 2, color);
            } else {
                let tag = format!("{} {}", lang.text("隊伍", "队伍", "Team"), row.team);
                label(c, &tag, X, y + 65, WIDTH, 12, true, ICE);
                for x in [X + 8, X + WIDTH - 34] {
                    c.rect(x, y + 71, 26, 2, color);
                }
            }
        }
        label(
            c,
            if rows.len() > VISIBLE {
                lang.text("滾輪翻頁", "滚轮翻页", "Scroll for more")
            } else {
                lang.text("點選玩家定位", "点击玩家定位", "Click to locate")
            },
            X,
            884,
            WIDTH,
            13,
            true,
            ICE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_roster_scrolls_to_the_last_seat_without_clicking_hidden_rows() {
        let mut strip = super::super::Strip::default();
        for seat in 1..rera21_profiles::seats::SOLO_MAX_SEATS {
            strip.roster.push(Row {
                side: Setup::side_for_row(seat),
                team: 0,
                flag: None,
                active: true,
            });
        }
        assert_eq!(strip.hit(X, TOP + HEIGHT * VISIBLE as i32), None);
        for _ in 0..strip.roster.len() {
            strip.scroll_roster(-1.0);
        }
        let last = strip.roster.last().unwrap().side;
        assert_eq!(
            strip.hit(X, TOP + HEIGHT * (VISIBLE as i32 - 1)),
            Some(Action::Watch(last))
        );
        strip.scroll_roster(1.0);
        assert_eq!(
            strip.hit(X, TOP),
            Some(Action::Watch(strip.roster[strip.roster_start].side))
        );
    }

    #[test]
    fn row_gaps_and_knocked_out_sides_do_not_redirect_clicks() {
        let rows = [1, 4, 6].map(|side| Row {
            side,
            team: 0,
            flag: None,
            active: side != 4,
        });
        assert_eq!(hit(&rows, X, TOP - 1), None);
        assert_eq!(hit(&rows, X, TOP), Some(1));
        assert_eq!(hit(&rows, X + WIDTH, TOP), None);
        assert_eq!(hit(&rows, X, TOP + HEIGHT - 1), None);
        assert_eq!(hit(&rows, X, TOP + HEIGHT), None);
        assert_eq!(hit(&rows, X, TOP + 2 * HEIGHT), Some(6));
        assert_eq!(hit(&rows, X, TOP + 3 * HEIGHT), None);
    }
}
