//! Brief pickup receipts. Lifetime is independent of simulation speed.
use super::{BATTLE_W, Canvas, Hud};
use crate::menu::font::{label, line_width};
use rera21_match::battle::{CrateReward, MAX_CRATE_NOTICES, PowerupKind};
use std::collections::VecDeque;
use web_time::{Duration, Instant};

#[derive(Clone, Copy)]
enum UiLanguage {
    English,
    Simplified,
    Traditional,
}

impl UiLanguage {
    fn text(
        self,
        traditional: &'static str,
        simplified: &'static str,
        english: &'static str,
    ) -> &'static str {
        match self {
            Self::English => english,
            Self::Simplified => simplified,
            Self::Traditional => traditional,
        }
    }
}

const DISPLAY: Duration = Duration::from_millis(3600);
const FADE_MS: u128 = 450;

#[derive(Default)]
pub(super) struct Notices(VecDeque<Notice>);

struct Notice {
    when: Instant,
    result: String,
    danger: bool,
}

impl Notices {
    fn update(
        &mut self,
        now: Instant,
        lang: UiLanguage,
        rewards: impl Iterator<Item = CrateReward>,
    ) {
        self.0
            .retain(|n| now.saturating_duration_since(n.when) < DISPLAY);
        for reward in rewards {
            if self.0.len() == MAX_CRATE_NOTICES {
                self.0.pop_front();
            }
            use PowerupKind::*;
            self.0.push_back(Notice {
                when: now,
                result: result_text(lang, &reward),
                danger: matches!(reward.kind, Gas | Darkness | Explosion | Napalm | IonStorm),
            });
        }
    }
}

fn result_text(lang: UiLanguage, reward: &CrateReward) -> String {
    use PowerupKind::*;
    let text = match reward.kind {
        Money => {
            let title = lang.text("資金", "资金", "Credits");
            return format!("{title} +{}", reward.data.max(0));
        }
        Veteran => match reward.rank {
            Some(1) => lang.text("部隊升為老兵", "部队升为老兵", "Promoted to veteran"),
            Some(2) => lang.text("部隊升為精英", "部队升为精英", "Promoted to elite"),
            _ => lang.text("部隊晉升", "部队晋升", "Unit promoted"),
        },
        Armor | Firepower | Speed => {
            let title = match reward.kind {
                Armor => lang.text("裝甲", "装甲", "Armor"),
                Speed => lang.text("移動速度", "移动速度", "Speed"),
                _ => lang.text("火力", "火力", "Firepower"),
            };
            let delta = reward.data.min(i32::from(u16::MAX)) - 1000;
            if delta % 10 == 0 {
                return format!("{title} {:+}%", delta / 10);
            }
            return format!("{title} {:+.1}%", f64::from(delta) / 10.0);
        }
        HealBase if reward.data > 0 => {
            let title = lang.text("全軍治療", "全军治疗", "Forces healed");
            return format!("{title} +{} HP", reward.data);
        }
        HealBase => lang.text(
            "治療  全軍已滿血",
            "治疗  全军已满血",
            "All units already at full health",
        ),
        Unit | Pod | Squad => {
            if let Some(name) = &reward.unit_type {
                let title = lang.text("增援", "增援", "Reinforcement");
                return format!("{title}  {name}");
            }
            lang.text("增援抵達", "增援抵达", "Reinforcements arrived")
        }
        Reveal => lang.text("全地圖已揭開", "全地图已揭开", "Map revealed"),
        Darkness => lang.text("地圖重新籠罩黑幕", "地图重新笼罩黑幕", "Map shrouded"),
        Invulnerability => lang.text("暫時無敵", "暂时无敌", "Temporary invulnerability"),
        Cloak => lang.text("獲得隱形能力", "获得隐形能力", "Cloaking enabled"),
        Gas => lang.text("毒氣陷阱", "毒气陷阱", "Gas trap"),
        Explosion => lang.text("爆炸陷阱", "爆炸陷阱", "Explosive trap"),
        Napalm => lang.text("燃燒彈陷阱", "燃烧弹陷阱", "Napalm trap"),
        Tiberium => lang.text("發現礦石", "发现矿石", "Ore discovered"),
        Icbm => lang.text("飛彈補給", "导弹补给", "Missile supply"),
        IonStorm => lang.text("離子風暴", "离子风暴", "Ion storm"),
    };
    text.into()
}

impl Hud {
    fn reward_language(&self) -> UiLanguage {
        let speed = self.panel_text("gui:gamespeed", "");
        let ready = self.panel_text("txt_ready", "");
        if speed.contains('戏') || ready.contains('绪') {
            UiLanguage::Simplified
        } else if speed.contains('遊') || speed.contains("速度") || ready.contains('緒') {
            UiLanguage::Traditional
        } else {
            UiLanguage::English
        }
    }

    pub(crate) fn draw_crate_rewards(
        &mut self,
        c: &mut Canvas,
        mut rewards: impl Iterator<Item = CrateReward>,
        alert: bool,
    ) {
        let first = rewards.next();
        if first.is_none() && self.crate_notices.0.is_empty() {
            return;
        }
        let now = self.ui_now();
        let lang = self.reward_language();
        let assets = self.assets.as_ref();
        let localized = first.into_iter().chain(rewards).map(|mut reward| {
            if let (Some(assets), Some(id)) = (assets, reward.unit_type.as_mut()) {
                let name = super::cameo::techno_display_name(
                    Some(&assets.rules_ini),
                    Some(&assets.csf),
                    id,
                );
                if !name.is_empty() {
                    *id = super::truncate_label(&name, 36);
                }
            }
            reward
        });
        self.crate_notices.update(now, lang, localized);
        let title = lang.text("補給箱", "补给箱", "Supply crate");
        let title_w = line_width(title, 14);
        let mut y = if self.notices.is_empty() && !alert {
            24
        } else {
            56
        };
        for notice in &self.crate_notices.0 {
            let remaining = DISPLAY.saturating_sub(now.saturating_duration_since(notice.when));
            let opacity = remaining.as_millis().min(FADE_MS);
            let color = |r, g, b, a: u8| [r, g, b, (u128::from(a) * opacity / FADE_MS) as u8];
            let (accent, border) = if notice.danger {
                (color(255, 136, 99, 255), color(173, 78, 55, 240))
            } else {
                (color(255, 218, 114, 255), color(163, 131, 68, 234))
            };
            let result_w = line_width(&notice.result, 15);
            let w = title_w + result_w + 62;
            let x = (BATTLE_W - w) / 2;
            c.rect(x, y, w, 30, color(9, 18, 28, 235));
            c.outline(x, y, w, 30, border);
            c.rect(x, y, 3, 30, accent);
            // A small slatted wooden box in the same palette as the title.
            c.outline(x + 11, y + 9, 14, 12, accent);
            c.rect(x + 12, y + 12, 12, 1, accent);
            for i in 0..6 {
                c.rect(x + 13 + i, y + 14 + i, 2, 1, accent);
                c.rect(x + 21 - i, y + 14 + i, 2, 1, accent);
            }
            label(c, title, x + 32, y + 7, title_w, 14, false, accent);
            c.rect(x + 41 + title_w, y + 7, 1, 16, border);
            label(
                c,
                &notice.result,
                x + 51 + title_w,
                y + 6,
                result_w,
                15,
                false,
                color(244, 249, 255, 255),
            );
            y += 34;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CASH: CrateReward = CrateReward {
        kind: PowerupKind::Money,
        data: 1830,
        rank: None,
        unit_type: None,
    };

    #[test]
    fn promotion_and_healing_show_resolved_values() {
        let mut reward = CrateReward {
            kind: PowerupKind::Veteran,
            rank: Some(1),
            ..CASH
        };
        assert_eq!(
            result_text(UiLanguage::English, &reward),
            "Promoted to veteran"
        );
        reward.rank = Some(2);
        assert_eq!(result_text(UiLanguage::Simplified, &reward), "部队升为精英");
        reward.kind = PowerupKind::HealBase;
        assert_eq!(
            result_text(UiLanguage::English, &reward),
            "Forces healed +1830 HP"
        );
    }

    #[test]
    fn consecutive_and_duplicate_pickups_expire_separately_in_real_time() {
        let mut notices = Notices::default();
        let start = Instant::now();
        let lang = UiLanguage::Traditional;
        let promote = CrateReward {
            kind: PowerupKind::Veteran,
            data: 1,
            rank: Some(1),
            unit_type: None,
        };
        notices.update(start, lang, [CASH, CASH].into_iter());
        notices.update(start + Duration::from_secs(2), lang, [promote].into_iter());
        assert_eq!(notices.0.len(), 3);
        assert_eq!(notices.0[0].result, "資金 +1830");
        assert_eq!(notices.0[1].result, "資金 +1830");
        notices.update(start + DISPLAY, lang, std::iter::empty());
        assert_eq!(notices.0.len(), 1);
        assert_eq!(notices.0[0].result, "部隊升為老兵");
        notices.update(
            start + DISPLAY + Duration::from_secs(2),
            lang,
            std::iter::empty(),
        );
        assert!(notices.0.is_empty());
    }

    #[test]
    fn newest_results_are_kept_and_hazards_are_distinct() {
        let mut hud = Hud::default();
        let speed = CrateReward {
            kind: PowerupKind::Speed,
            data: 1200,
            rank: None,
            unit_type: None,
        };
        let trap = CrateReward {
            kind: PowerupKind::Explosion,
            ..CASH
        };
        hud.crate_notices.update(
            Instant::now(),
            UiLanguage::English,
            [CASH, CASH, CASH, CASH, speed, trap].into_iter(),
        );
        assert_eq!(hud.crate_notices.0.len(), MAX_CRATE_NOTICES);
        assert_eq!(
            hud.crate_notices.0[MAX_CRATE_NOTICES - 2].result,
            "Speed +20%"
        );
        assert!(hud.crate_notices.0.back().unwrap().danger);
    }
}
