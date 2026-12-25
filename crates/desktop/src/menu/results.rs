//! Final standings. Keep text on a high-contrast plate, independent of the
//! faction backdrop and player colours selected in the lobby.
use super::{
    Canvas, Config, LOGIC_H, LOGIC_W, Library, RailNav, Skin, clear_logic, font, present_logic,
    rail_row_at, to_logic,
};
use crate::hud::{Hud, UiLanguage};
use rera21_match::battle::{SkirmishOutcome, SkirmishResult};

const GOLD: [u8; 4] = [255, 214, 112, 255];
const LIGHT: [u8; 4] = [235, 242, 251, 255];
const SUBTLE: [u8; 4] = [169, 194, 217, 255];
const LOSS: [u8; 4] = [255, 147, 120, 255];
const COL_RIGHT: [i32; 4] = [313, 389, 465, 565];
const ROW_H: i32 = 32;
const LEFT: i32 = 42;
const WIDTH: i32 = 548;
const BOTTOM: i32 = 518;

struct Line {
    player: String,
    team: u8,
    flag: Option<crate::canvas::Image>,
    color: [u8; 4],
    fields: [String; 4],
    won: bool,
    local: bool,
}

// The extra computer seats skip the civilian and special owner IDs.
fn lobby_team(setup: &crate::config::Setup, side: u8) -> u8 {
    setup
        .rows
        .iter()
        .enumerate()
        .find(|(row, _)| crate::config::Setup::side_for_row(*row) == side)
        .map_or(0, |(_, seat)| seat.team)
}

/// Only name a winner when every surviving seat belongs to the same lobby
/// team, or a single unteamed computer has survived. Diplomacy can change.
fn spectator_title(
    setup: &crate::config::Setup,
    language: UiLanguage,
    mut winners: impl Iterator<Item = u8>,
) -> Option<String> {
    let side = winners.next()?;
    let team = lobby_team(setup, side);
    let (name, number) = if team != 0 {
        if winners.any(|s| lobby_team(setup, s) != team) {
            return None;
        }
        (language.text("隊伍", "队伍", "Team"), team)
    } else {
        if winners.next().is_some() {
            return None;
        }
        let row = (1..setup.rows.len()).find(|&r| crate::config::Setup::side_for_row(r) == side)?;
        (language.text("電腦", "电脑", "CPU"), row as u8)
    };
    let result = language.text("獲勝", "获胜", "wins");
    Some(format!("{name} {number} {result}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Watch,
    Retry,
    Rematch,
    Continue,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Choices {
    pub retry: bool,
    pub watch: bool,
}

pub(crate) struct Results {
    skin: Skin,
    opened: std::time::Instant,
    lines: Vec<Line>,
    time: String,
    title: String,
    accent: [u8; 4],
    map: String,
    language: UiLanguage,
    direct: bool,
    choices: Choices,
    logic: Canvas,
    pressed: Option<Action>,
}

fn clock(elapsed: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        elapsed / 3600,
        elapsed / 60 % 60,
        elapsed % 60
    )
}

fn aligned(canvas: &mut Canvas, text: &str, right: i32, y: i32, size: u32, color: [u8; 4]) {
    let width = font::line_width(text, size);
    font::label(
        canvas,
        text,
        right - width,
        y,
        width + 1,
        size,
        false,
        color,
    );
}

fn hit(x: i32, y: i32, choices: Choices) -> Option<Action> {
    let (x, y) = to_logic(x, y);
    match rail_row_at(x, y) {
        Some(6) if choices.retry => Some(Action::Retry),
        Some(row) if choices.watch && row == 6 - usize::from(choices.retry) => Some(Action::Watch),
        Some(7) => Some(Action::Rematch),
        Some(8) => Some(Action::Continue),
        _ => None,
    }
}

// A press started on the battlefield or on the other row must never fire.
fn release(pressed: &mut Option<Action>, action: &str, over: Option<Action>) -> Option<Action> {
    match action {
        "down" => *pressed = over,
        "right" | "right-down" => *pressed = None,
        "up" => return pressed.take().filter(|&start| Some(start) == over),
        _ => {}
    }
    None
}

impl Results {
    pub(crate) fn new(
        lib: &Library,
        cfg: &Config,
        hud: &Hud,
        elapsed: u32,
        standings: &[SkirmishResult],
        outcome: SkirmishOutcome,
        choices: Choices,
    ) -> Self {
        let stem = match cfg.faction {
            1 => "mpsscrn",
            2 => "mpyscrn",
            _ => "mpascrn",
        };
        let language = hud.language();
        let winner = if outcome == SkirmishOutcome::Observer {
            spectator_title(
                &cfg.setup,
                language,
                standings.iter().filter(|r| r.won).map(|r| r.side),
            )
        } else {
            None
        };
        let accent = match outcome {
            SkirmishOutcome::Victory => GOLD,
            SkirmishOutcome::Observer if winner.is_some() => GOLD,
            SkirmishOutcome::Defeat | SkirmishOutcome::Eliminated => LOSS,
            _ => LIGHT,
        };
        let title = winner.unwrap_or_else(|| language.outcome_title(outcome).to_owned());
        let decided = matches!(
            outcome,
            SkirmishOutcome::Victory | SkirmishOutcome::Defeat | SkirmishOutcome::Observer
        );
        let lines = standings
            .iter()
            .map(|r| Line {
                player: hud.skirmish_player_name(r.side).to_owned(),
                team: lobby_team(&cfg.setup, r.side),
                flag: hud.skirmish_flag(lib, r.side),
                color: hud.seat_ink(r.side).unwrap_or(GOLD),
                fields: [r.killed, r.lost, r.built, r.score].map(|n| n.to_string()),
                won: r.won && decided,
                local: r.side == 0,
            })
            .collect();
        let map = match hud.skirmish_map_label() {
            "" => std::path::Path::new(&cfg.map)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .replace('_', " "),
            title => title.to_owned(),
        };
        Self {
            skin: Skin::with_backdrop(lib, Some(stem)),
            opened: hud.ui_now(),
            lines,
            time: clock(elapsed),
            map,
            title,
            accent,
            language,
            direct: cfg.direct,
            choices,
            logic: Canvas {
                labels: Default::default(),
                w: LOGIC_W as usize,
                h: LOGIC_H as usize,
                pixels: vec![0; (LOGIC_W * LOGIC_H * 4) as usize],
            },
            pressed: None,
        }
    }

    pub(crate) fn cancel_press(&mut self) {
        self.pressed = None;
    }

    pub(crate) fn pointer(&mut self, action: &str, x: i32, y: i32) -> Option<Action> {
        release(&mut self.pressed, action, hit(x, y, self.choices))
    }

    pub(crate) fn draw(&mut self, dest: &mut Canvas, hover: (i32, i32), now: std::time::Instant) {
        let c = &mut self.logic;
        let lang = self.language;
        std::mem::swap(&mut c.labels, &mut dest.labels);
        c.labels.clear();
        clear_logic(c);
        self.skin.base(c, "results");

        let top = BOTTOM - 103 - ROW_H * self.lines.len() as i32;
        let height = BOTTOM - top;
        c.rect(LEFT + 3, top + 5, WIDTH, height, [0, 0, 0, 115]);
        c.rect(LEFT, top, WIDTH, height, [9, 18, 29, 232]);
        c.outline(LEFT, top, WIDTH, height, [118, 138, 154, 255]);
        c.rect(LEFT, top, WIDTH, 2, self.accent);
        font::label(
            c,
            &self.title,
            LEFT + 19,
            top + 13,
            147,
            24,
            false,
            self.accent,
        );
        let prefix = font::line_width(&self.title, 24).min(147);
        let map_x = LEFT + 50 + prefix;
        c.rect(map_x - 14, top + 20, 1, 17, [102, 122, 143, 255]);
        font::label(c, &self.map, map_x, top + 20, 441 - map_x, 14, false, LIGHT);
        aligned(c, &self.time, COL_RIGHT[3], top + 20, 15, LIGHT);
        c.rect(LEFT + 1, top + 53, WIDTH - 2, 28, [45, 67, 88, 170]);
        font::label(
            c,
            lang.text("玩家", "玩家", "Player"),
            LEFT + 20,
            top + 60,
            113,
            13,
            false,
            SUBTLE,
        );
        let teams = self.lines.iter().any(|line| line.team != 0);
        // Leave room for a seat number and the full five-character difficulty
        // even when a flag, victory badge and team all share the same row.
        let name_end = if self.lines.iter().any(|line| line.won) {
            211
        } else if teams {
            240
        } else {
            253
        };
        let right_edges = if teams {
            font::label(
                c,
                lang.text("隊伍", "队伍", "Team"),
                244,
                top + 60,
                40,
                13,
                true,
                SUBTLE,
            );
            [335, 403, 471, COL_RIGHT[3]]
        } else {
            COL_RIGHT
        };
        let columns = [
            lang.text("摧毀", "摧毁", "Kills"),
            lang.text("損失", "损失", "Lost"),
            lang.text("建造", "建造", "Built"),
            lang.text("分數", "分数", "Score"),
        ];
        for (text, right) in columns.into_iter().zip(right_edges) {
            aligned(c, text, right, top + 60, 13, SUBTLE);
        }
        for (n, line) in self.lines.iter().enumerate() {
            let y = top + 85 + ROW_H * n as i32;
            if line.local {
                c.rect(LEFT + 1, y, WIDTH - 2, ROW_H, [62, 107, 153, 80]);
            }
            if n > 0 {
                c.rect(LEFT + 17, y, WIDTH - 34, 1, [78, 99, 118, 140]);
            }
            c.rect(LEFT + 20, y + 9, 5, 15, line.color);
            let name_x = if let Some(flag) = &line.flag {
                super::setup::blit_fit(c, flag, LEFT + 32, y + 7, 32, 18);
                LEFT + 71
            } else {
                LEFT + 33
            };
            font::label(
                c,
                &line.player,
                name_x,
                y + 8,
                name_end - name_x,
                15,
                false,
                LIGHT,
            );
            if line.won {
                c.rect(215, y + 7, 32, 19, [88, 65, 24, 230]);
                font::label(
                    c,
                    lang.text("勝方", "胜方", "WIN"),
                    215,
                    y + 10,
                    32,
                    11,
                    true,
                    GOLD,
                );
            }
            if teams {
                font::label(
                    c,
                    super::setup::team_label(line.team),
                    244,
                    y + 8,
                    40,
                    15,
                    true,
                    if line.won { GOLD } else { LIGHT },
                );
            }
            for (text, right) in line.fields.iter().zip(right_edges) {
                let color = if right == COL_RIGHT[3] && line.won {
                    GOLD
                } else {
                    LIGHT
                };
                aligned(c, text, right, y + 8, 15, color);
            }
        }
        let next = if self.direct {
            lang.text("離開", "离开", "Exit")
        } else {
            lang.text("返回設定", "返回设置", "Back to setup")
        };
        let mut rows = [
            (5, lang.text("繼續觀戰", "继续观战", "Spectate"), true),
            (6, lang.text("重試本局", "重试本局", "Retry"), true),
            (7, lang.text("再來一局", "再来一局", "Rematch"), true),
            (8, next, true),
        ];
        if !self.choices.retry {
            rows[1].1 = rows[0].1;
        }
        let first = 2 - usize::from(self.choices.retry) - usize::from(self.choices.watch);
        self.skin.rail(
            c,
            "results",
            lang.text("遭遇戰積分", "遭遇战积分", "Results"),
            &rows[first..],
            to_logic(hover.0, hover.1),
            self.pressed.is_some() && self.pressed == hit(hover.0, hover.1, self.choices),
            "",
            RailNav {
                elapsed_ms: now.saturating_duration_since(self.opened).as_millis(),
                ..RailNav::default()
            },
        );
        present_logic(c, dest);
        std::mem::swap(&mut c.labels, &mut dest.labels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_commands_require_a_fresh_press_and_release_on_the_same_row() {
        let mut down = None;
        let both = Choices {
            retry: true,
            watch: true,
        };
        let pinned = Choices {
            retry: false,
            watch: true,
        };
        assert_eq!(hit(1140, 755, Choices::default()), None, "hidden retry row");
        assert_eq!(hit(1140, 755, pinned), Some(Action::Watch));
        assert_eq!(hit(1140, 689, pinned), None);
        for (y, other, expected) in [
            (689, 755, Action::Watch),
            (755, 821, Action::Retry),
            (821, 890, Action::Rematch),
            (890, 821, Action::Continue),
        ] {
            let over = hit(1140, y, both);
            assert_eq!(release(&mut down, "up", over), None);
            release(&mut down, "down", over);
            assert_eq!(release(&mut down, "up", hit(1140, other, both)), None);
            release(&mut down, "down", hit(500, y, both));
            assert_eq!(release(&mut down, "up", over), None);
            release(&mut down, "down", over);
            release(&mut down, "right", over);
            assert_eq!(release(&mut down, "up", over), None);
            release(&mut down, "down", over);
            assert_eq!(release(&mut down, "up", over), Some(expected));
            assert_eq!(release(&mut down, "up", over), None);
        }
    }

    #[test]
    fn standings_show_lobby_teams_even_when_sorted_by_score() {
        let mut setup = crate::config::Setup::default();
        setup.rows[0].team = 1;
        setup.rows[2].team = 2;
        setup.rows[7].team = 4;
        assert_eq!(lobby_team(&setup, 9), 4);
        assert_eq!(lobby_team(&setup, 0), 1);
        assert_eq!(lobby_team(&setup, 4), 2);
        assert_eq!(lobby_team(&setup, 2), 0);
        let title = |ids: &[u8]| spectator_title(&setup, UiLanguage::English, ids.iter().copied());
        assert_eq!(title(&[1]).as_deref(), Some("CPU 1 wins"));
        assert_eq!(title(&[4, 9]), None);
        assert_eq!(title(&[1, 5]), None);
        assert_eq!(title(&[]), None);
        setup.rows[7].team = 2;
        assert_eq!(
            spectator_title(&setup, UiLanguage::Simplified, [9, 4].into_iter()).as_deref(),
            Some("队伍 2 获胜")
        );
    }

    #[test]
    fn time_has_independent_hours_minutes_and_seconds() {
        assert_eq!(clock(31), "00:00:31");
        assert_eq!(clock(3_719), "01:01:59");
    }
}
