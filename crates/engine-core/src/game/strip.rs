//! Selection and context controls in the unused part of the lower command bar.
//! Hit testing uses the last painted controls. A moving or lost unit must not
//! turn a held press into a command for whatever takes its place.

mod roster;

use super::{BAR_Y0, BattleResponse, BattleSession, Capture, Game, UnitDto};
use crate::canvas::{Canvas, Image};
use crate::commands::{Bindings, Command};
use crate::input::{Mode, carrier_has_cargo, is_mcv};
use crate::menu::font::{label, line_width};

const LEFT: i32 = 346;
const ACTION: i32 = 778;
const ACTION_W: i32 = 161;
const Y: i32 = BAR_Y0 + 4;
const H: i32 = 24;
const WHITE: [u8; 4] = [222, 238, 255, 255];
const ICE: [u8; 4] = [116, 207, 255, 255];
const GOLD: [u8; 4] = [255, 211, 101, 255];
const DULL: [u8; 4] = [119, 149, 181, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Command(Command),
    Type(u32),
    More,
    Watch(u8),
    Scores,
}

struct Group {
    index: usize,
    count: usize,
    health: i64,
    capacity: i64,
}

#[derive(Default)]
pub(super) struct Strip {
    buttons: Vec<(i32, i32, Action)>,
    groups: Vec<Group>,
    page: usize,
    last_fight: Option<(i32, i32)>,
    roster: Vec<roster::Row>,
    roster_start: usize,
}

impl Strip {
    pub(super) fn note_battle(&mut self, state: &BattleResponse) {
        if let BattleResponse::State { shots, impacts, .. } = state
            && let Some(shot) = shots
                .last()
                .into_iter()
                .chain(impacts.as_ref().and_then(|events| events.last()))
                .max_by_key(|shot| shot.tick)
        {
            self.last_fight = Some((shot.tx, shot.ty));
        }
    }

    pub(super) fn last_fight(&self) -> Option<(i32, i32)> {
        self.last_fight
    }

    pub(super) fn hit(&self, x: i32, y: i32) -> Option<Action> {
        if !(Y..Y + H).contains(&y) {
            return roster::hit(&self.roster[self.roster_start..], x, y).map(Action::Watch);
        }
        self.buttons
            .iter()
            .find(|&&(a, b, _)| (a..b).contains(&x))
            .map(|b| b.2)
    }

    fn collect(&mut self, units: &[UnitDto], selection: &[u32]) {
        self.groups.clear();
        for &id in selection {
            let Ok(index) = units.binary_search_by_key(&id, |u| u.id) else {
                continue;
            };
            let u = &units[index];
            if u.side != 0 || u.hp <= 0 || u.sortie {
                continue;
            }
            let max = i64::from(u.max_hp.unwrap_or(u.hp).max(1));
            if let Some(g) = self.groups.iter_mut().find(|g| {
                let other = &units[g.index];
                (other.kind, &other.type_id) == (u.kind, &u.type_id)
            }) {
                g.count += 1;
                g.capacity += max;
                g.health += i64::from(u.hp);
            } else {
                self.groups.push(Group {
                    index,
                    count: 1,
                    health: i64::from(u.hp),
                    capacity: max,
                });
            }
        }
        if self.groups.len() <= 4 || self.page * 4 >= self.groups.len() {
            self.page = 0;
        }
    }
}

impl Game {
    pub(super) fn strip_action(&mut self, action: Action, subtract: bool) {
        let Some(BattleResponse::State { units, .. }) = self.state.as_ref() else {
            return;
        };
        match action {
            Action::Scores => {
                self.toggle_spectator_scores();
                return;
            }
            Action::Watch(side) => {
                if self.watching()
                    && let Some(land) = &self.land
                    && let Some(unit) = units
                        .iter()
                        .filter(|u| u.side == side && u.hp > 0)
                        .min_by_key(|u| (u.kind != 2, u.id))
                {
                    self.center_world(land.world(unit.x, unit.y));
                }
                return;
            }
            Action::More => {
                self.strip.page =
                    (self.strip.page + 1) % self.strip.groups.len().div_ceil(4).max(1);
                return;
            }
            Action::Command(cmd) => {
                self.run_command(cmd);
                return;
            }
            Action::Type(sample) => {
                if !self.input.filter_selected_type(units, sample, subtract) {
                    return;
                }
            }
        }
        self.nav.interrupt();
        self.nav.follow = None;
        self.plan.deselect();
        self.target_lines.restart(self.tick());
        self.audio.selection(&self.input.selected);
    }

    pub(super) fn draw_strip(&mut self, c: &mut Canvas, observer: bool) {
        self.strip.buttons.clear();
        let Some(BattleResponse::State {
            units,
            cargo,
            deployed,
            winner: None,
            ..
        }) = self.state.as_ref()
        else {
            return;
        };
        if !observer {
            self.strip.collect(units, &self.input.selected);
            if self.strip.groups.is_empty() {
                return;
            }
        }
        let language = self.hud.language();
        let tips = self.hud.tooltips_enabled();
        let held = match self.press_origin {
            Some(Capture::Strip(action)) => Some(action),
            _ => None,
        };
        let mut panel = |c: &mut Canvas, left: i32, width: i32, action: Action, active: bool| {
            self.strip.buttons.push((left, left + width, action));
            let hovered = self
                .hover
                .is_some_and(|(x, y)| (left..left + width).contains(&x) && (Y..Y + H).contains(&y));
            let lit = active || (hovered && held == Some(action));
            plate(c, left, width, hovered, lit);
            hovered
        };

        if observer
            && self
                .session
                .as_deref()
                .is_some_and(BattleSession::watching_skirmish)
        {
            let cmd = Command::CenterOnRadarEvent;
            plate(c, 27, 100, false, false);
            label(
                c,
                language.text("觀戰中", "观战中", "Spectating"),
                27,
                Y + 4,
                100,
                14,
                true,
                GOLD,
            );
            if self.strip.last_fight.is_some() {
                panel(c, 130, 207, Action::Command(cmd), false);
                command(
                    c,
                    &self.bindings,
                    cmd,
                    language.text("最近交火", "最近交火", "Last firefight"),
                    130,
                    207,
                    ICE,
                );
            } else {
                plate(c, 130, 207, false, false);
                label(
                    c,
                    language.text("等待交火", "等待交火", "Awaiting contact"),
                    130,
                    Y + 4,
                    207,
                    14,
                    true,
                    DULL,
                );
            }
            for (row, seat) in self.cfg.setup.rows.iter().enumerate().skip(1) {
                let side = super::Setup::side_for_row(row);
                let x = 342 + 67 * (row as i32 - 1);
                if seat.cpu == 0
                    || !self
                        .session
                        .as_ref()
                        .is_some_and(|s| s.watched_side_active(side))
                {
                    plate(c, x, 64, false, false);
                    continue;
                }
                let hovered = panel(c, x, 64, Action::Watch(side), false);
                let name = format!("{} {row}", language.text("電腦", "电脑", "CPU"));
                c.rect(
                    x + 3,
                    Y + 4,
                    5,
                    H - 8,
                    self.hud.seat_ink(side).unwrap_or(ICE),
                );
                label(c, &name, x + 9, Y + 5, 54, 13, true, WHITE);
                if hovered && tips {
                    hint(
                        c,
                        x,
                        language.text(
                            "前往此玩家的基地或部隊",
                            "前往此玩家的基地或部队",
                            "Go to base or surviving units",
                        ),
                    );
                }
            }
            panel(c, 813, 126, Action::Scores, false);
            label(
                c,
                language.text("積分榜   Esc", "积分榜   Esc", "Scores   Esc"),
                813,
                Y + 4,
                126,
                14,
                true,
                ICE,
            );
            return;
        }
        if observer {
            return;
        }

        let groups = &self.strip.groups;
        let only = (groups.len() == 1).then(|| &units[groups[0].index]);
        let (cmd, title) = if only.is_some_and(is_mcv) {
            (
                Command::DeployObject,
                language.text("展開基地", "展开基地", "Deploy"),
            )
        } else if groups.iter().any(|g| units[g.index].kind != 2) {
            (
                Command::AttackMove,
                language.text("攻擊移動", "攻击移动", "Attack move"),
            )
        } else {
            (
                Command::CombatantSelect,
                language.text("選取部隊", "选取部队", "Select army"),
            )
        };
        let advance = cmd == Command::AttackMove;
        let active = advance && self.input.mode == Mode::AttackMove;
        let hover = panel(c, ACTION, ACTION_W, Action::Command(cmd), active);
        if advance && hover && tips {
            hint(
                c,
                ACTION,
                language.text(
                    "前進時自動交戰   右鍵取消",
                    "前进时自动交战   右键取消",
                    "Engage on the way   Right-click to cancel",
                ),
            );
        }
        let title = if active {
            language.text("取消攻擊移動", "取消攻击移动", "Cancel advance")
        } else {
            title
        };
        command(
            c,
            &self.bindings,
            cmd,
            title,
            ACTION,
            ACTION_W,
            if advance { GOLD } else { ICE },
        );

        let auxiliary = only.and_then(|unit| {
            if self.input.selected.len() == 1 && carrier_has_cargo(cargo.as_deref(), unit.id) {
                return Some(language.text("卸載", "卸载", "Unload"));
            }
            let session = self.session.as_ref()?;
            if !self
                .input
                .selected
                .iter()
                .any(|&id| session.can_toggle_stance(id))
            {
                return None;
            }
            // The session emits deployed ids in the same sorted order as units.
            let packed = deployed.as_ref().is_some_and(|ids| {
                self.input
                    .selected
                    .iter()
                    .all(|id| ids.binary_search(id).is_ok())
            });
            Some(if packed {
                language.text("收起", "收起", "Pack up")
            } else {
                language.text("部署", "部署", "Deploy")
            })
        });
        let pages = groups.len().div_ceil(4);
        let start = self.strip.page * 4;
        let slots = groups.len().min(4);
        let more = if let Some(title) = auxiliary {
            panel(
                c,
                ACTION - 114,
                109,
                Action::Command(Command::DeployObject),
                false,
            );
            command(
                c,
                &self.bindings,
                Command::DeployObject,
                title,
                ACTION - 114,
                109,
                ICE,
            );
            114
        } else if pages > 1 {
            54
        } else {
            0
        };
        let step = (ACTION - LEFT - more) / slots as i32;
        for (index, g) in groups.iter().skip(start).take(4).enumerate() {
            let u = &units[g.index];
            let left = LEFT + step * index as i32;
            let width = step - 5;
            let hovered = if groups.len() > 1 {
                panel(c, left, width, Action::Type(u.id), false)
            } else {
                plate(c, left, width, false, false);
                false
            };
            let (name, image) = self
                .hud
                .selection_art(&self.lib, u.type_id.as_deref().unwrap_or("–"));
            let mut x = left + 6;
            if let Some(img) = image {
                portrait(c, img, left + 2, Y + 2);
                x += 31;
            }
            let health =
                (g.health * (width - 4) as i64 / g.capacity).clamp(1, i64::from(width - 4)) as i32;
            let ink = if g.health * 4 < g.capacity {
                [251, 101, 80, 255]
            } else if g.health * 2 < g.capacity {
                GOLD
            } else {
                [66, 204, 151, 255]
            };
            c.rect(left + 2, Y + H - 2, health, 1, ink);
            let count = format!("×{}", g.count);
            let count_w = line_width(&count, 14) + 10;
            if width >= 200 {
                let w = (line_width(name, 14) + 9).min(width - 40 - count_w);
                label(c, name, x, Y + 3, w, 14, false, WHITE);
                label(c, &count, x + w, Y + 3, count_w, 14, false, ICE);
                if groups.len() == 1 {
                    let hp = format!("{} / {}", g.health, g.capacity);
                    let hp_w = line_width(&hp, 13) + 12;
                    if x + w + count_w < left + width - hp_w {
                        label(c, &hp, left + width - hp_w, Y + 4, hp_w, 13, false, ink);
                    }
                }
            } else {
                label(c, &count, x, Y + 3, left + width - x - 3, 14, true, ICE);
            }
            if hovered && tips {
                let message = format!(
                    "{name}   {}",
                    language.text(
                        "點選保留   Shift 點選移除",
                        "点击保留   Shift 点击移除",
                        "Click to isolate   Shift-click to remove"
                    )
                );
                hint(c, left, &message);
            }
        }
        if pages > 1 {
            let x = ACTION - more;
            panel(c, x, more - 5, Action::More, false);
            label(
                c,
                &format!("{}/{} ›", self.strip.page + 1, pages),
                x,
                Y + 5,
                more - 5,
                12,
                true,
                ICE,
            );
        }
    }
}

fn command(
    c: &mut Canvas,
    keys: &Bindings,
    cmd: Command,
    title: &str,
    x: i32,
    width: i32,
    ink: [u8; 4],
) {
    let shortcut = keys.shortcut(cmd).map(|k| k.label()).unwrap_or_default();
    let label_w = line_width(title, 14);
    let key_w = line_width(&shortcut, 12) + 12;
    if shortcut.is_empty() || label_w + key_w > width - 16 {
        label(c, title, x, Y + 4, width, 14, true, ink);
        return;
    }
    let left = x + (width - label_w - key_w - 8) / 2;
    label(c, title, left, Y + 4, label_w + 3, 14, false, ink);
    let key_x = left + label_w + 8;
    c.rect(key_x, Y + 3, key_w, 18, [7, 14, 25, 255]);
    c.outline(key_x, Y + 3, key_w, 18, [76, 102, 133, 255]);
    label(c, &shortcut, key_x, Y + 5, key_w, 12, true, WHITE);
}

fn plate(c: &mut Canvas, x: i32, width: i32, hover: bool, active: bool) {
    let (edge, fill) = if active {
        (GOLD, [83, 59, 18, 255])
    } else if hover {
        (ICE, [23, 58, 92, 255])
    } else {
        ([52, 79, 112, 255], [11, 24, 42, 255])
    };
    c.rect(x, Y, width, H, fill);
    c.rect(x, Y + H / 2, width, H / 2, [0, 0, 0, 60]);
    c.outline(x, Y, width, H, edge);
}

fn hint(c: &mut Canvas, x: i32, text: &str) {
    let width = (line_width(text, 13) + 18).min(super::BATTLE_W - 8);
    let x = x.min(super::BATTLE_W - width - 4);
    c.rect(x, Y - 33, width, 25, [6, 15, 28, 230]);
    c.outline(x, Y - 33, width, 25, [66, 114, 147, 255]);
    label(c, text, x, Y - 28, width, 13, true, WHITE);
}

/// Half-sized cameo, excluding the baked-in title at its lower edge.
fn portrait(c: &mut Canvas, img: &Image, x: i32, y: i32) {
    if img.w < 2 || img.h < 2 {
        return;
    }
    for row in 0..19 {
        for col in 0..30 {
            let px = col * (img.w - 1) / 30;
            let py = row * (img.h - 1) / 25;
            let src = (py * img.w + px) * 4;
            let dest = ((y as usize + row) * c.w + x as usize + col) * 4;
            for channel in 0..3 {
                let a = src + channel;
                let b = a + img.w * 4;
                let p = &img.pixels;
                c.pixels[dest + channel] =
                    ((p[a] as u16 + p[a + 4] as u16 + p[b] as u16 + p[b + 4] as u16) / 4) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soldier(id: u32, name: &str) -> UnitDto {
        UnitDto {
            id,
            side: 0,
            shared_control: false,
            kind: 0,
            x: 0,
            y: 0,
            hp: 80,
            type_id: Some(name.into()),
            max_hp: Some(100),
            sight: None,
            sortie: false,
            stride: 0,
            stride_age: 0,
            air_height: 0,
            flash_until: 0,
        }
    }

    #[test]
    fn grouping_uses_selection_order_and_adds_health_of_live_local_units_only() {
        let mut strip = Strip::default();
        let units = [
            soldier(1, "GI"),
            UnitDto {
                hp: 40,
                ..soldier(2, "GI")
            },
            soldier(4, "ENGINEER"),
            UnitDto {
                hp: 0,
                ..soldier(5, "GI")
            },
            UnitDto {
                side: 1,
                ..soldier(6, "GI")
            },
            UnitDto {
                sortie: true,
                ..soldier(7, "GI")
            },
        ];
        strip.collect(&units, &[4, 3, 2, 1, 5, 6, 7]);
        assert_eq!(strip.groups.len(), 2);
        let first = &strip.groups[0];
        assert_eq!(
            (first.index, first.count, first.health, first.capacity),
            (2, 1, 80, 100)
        );
        let other = &strip.groups[1];
        assert_eq!(
            (other.index, other.count, other.health, other.capacity),
            (1, 2, 120, 200)
        );
    }

    #[test]
    fn page_falls_back_when_last_type_is_lost_and_gaps_do_not_hit_buttons() {
        let units = ["A", "B", "C", "D", "E"].map(|name| soldier(name.as_bytes()[0] as u32, name));
        let mut strip = Strip {
            page: 1,
            ..Strip::default()
        };
        strip.collect(&units, &[65, 66, 67, 68, 69]);
        assert_eq!(strip.page, 1);
        strip.collect(&units[..4], &[65, 66, 67, 68, 69]);
        assert_eq!(strip.page, 0);
        strip.buttons.push((LEFT, LEFT + 50, Action::Type(65)));
        assert_eq!(strip.hit(LEFT, Y), Some(Action::Type(65)));
        assert_eq!(strip.hit(LEFT + 49, Y + H - 1), Some(Action::Type(65)));
        assert_eq!(strip.hit(LEFT + 50, Y), None);
        assert_eq!(strip.hit(LEFT, Y + H), None);
        assert_eq!(strip.hit(LEFT, Y - 1), None);
    }
}
