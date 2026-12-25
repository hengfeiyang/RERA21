//! The diplomacy view and the final standings share the same seat ledger.
//! Visibility, team and colour do not affect attribution.
use super::{BattleSession, settlement::Settlement};
use rera21_sim::battle::{Battle, ScoreEvent};

/// What the local player should see and hear. The legacy result code can
/// be zero when a surviving ally is still fighting after our elimination.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SkirmishOutcome {
    Victory,
    Defeat,
    Eliminated,
    Stalemate,
    Observer,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct SkirmishResult {
    pub side: u8,
    pub won: bool,
    pub killed: u32,
    pub lost: u32,
    pub built: u32,
    pub score: u32,
}

impl Settlement {
    pub(super) fn local_outcome(&self, battle: &Battle) -> Option<SkirmishOutcome> {
        if self.interim_standings() {
            return Some(SkirmishOutcome::Eliminated);
        }
        let result = self.announcement().or_else(|| battle.winner())?;
        let players = self.players();
        if players.order().is_empty() {
            return None;
        }
        if players.stalemate().force_defeat_now() {
            return Some(SkirmishOutcome::Stalemate);
        }
        if players.seat(0).observer || self.watching() {
            return Some(SkirmishOutcome::Observer);
        }
        if self.defeated(0) && self.hostility_remains(battle) {
            return Some(SkirmishOutcome::Eliminated);
        }
        Some(if result == 0 {
            SkirmishOutcome::Victory
        } else {
            SkirmishOutcome::Defeat
        })
    }

    pub(super) fn collect_scores(&mut self, battle: &mut Battle) {
        let players = self.players_mut();
        for event in battle.drain_score_events() {
            match event {
                ScoreEvent::Destroyed {
                    owner,
                    kind,
                    killer,
                    value,
                } => {
                    let bucket = usize::from(kind);
                    players.note_lost(owner, bucket, 1);
                    if let Some(side) = killer {
                        players.note_killed(side, bucket, 1);
                        players.add_score(side, value);
                    }
                }
                ScoreEvent::Built { side, kind } => players.note_built(side, usize::from(kind), 1),
                ScoreEvent::Harvested { side, loads } => {
                    players.add_score(side, loads.saturating_mul(5))
                }
            }
        }
    }

    fn standings(&self) -> Vec<SkirmishResult> {
        let players = self.players();
        let mut rows: Vec<_> = players
            .order()
            .iter()
            .map(|&side| {
                let seat = players.seat(side);
                SkirmishResult {
                    side,
                    won: !self.interim_standings() && !self.defeated(side),
                    killed: seat.units_killed(),
                    lost: seat.units_lost(),
                    built: seat.units_built(),
                    score: seat.score,
                }
            })
            .collect();
        rows.sort_by_key(|entry| core::cmp::Reverse(entry.score));
        rows
    }
}

impl BattleSession {
    /// Local, single-human skirmishes only. No effect on the wire protocol,
    /// campaigns, two-seat games, or the outcome of any active combatant.
    pub fn enable_skirmish_spectating(&mut self) {
        if self.mission.is_none() && !self.campaign_ended() {
            self.settlement.enable_spectating();
        }
    }

    pub fn skirmish_can_watch(&self) -> bool {
        self.settlement.interim_standings()
    }

    pub fn watching_skirmish(&self) -> bool {
        self.settlement.watching()
    }

    /// Keep eliminated rows in their original slots while watching.
    pub fn watched_side_active(&self, side: u8) -> bool {
        self.watching_skirmish() && self.settlement.players().is_combatant(side)
    }

    /// Pause on the current standings or resume from the very same tick.
    pub fn set_skirmish_watching(&mut self, live: bool) -> bool {
        self.battle.as_ref().is_some_and(|b| b.winner().is_none())
            && self.settlement.set_watching(live)
    }

    /// The announcement and the final results screen share this verdict.
    pub fn skirmish_outcome(&self) -> Option<SkirmishOutcome> {
        self.settlement.local_outcome(self.battle.as_ref()?)
    }

    /// A decided skirmish still runs its final animation turns before scoring.
    pub fn skirmish_announcement(&self) -> Option<u8> {
        self.settlement.announcement()
    }

    /// Seats eliminated on the deciding turn only, in notification order.
    pub fn skirmish_announced_defeats(&self) -> &[u8] {
        self.settlement.announced_defeats()
    }

    pub fn skirmish_kills(&self, side: u8) -> u32 {
        self.settlement.players().seat(side).units_killed()
    }

    /// Final scores or the local intermission. Repeated reads never draw bonuses.
    pub fn skirmish_results(&self) -> Option<Vec<SkirmishResult>> {
        if !self.skirmish_can_watch() {
            self.battle.as_ref()?.winner()?;
        }
        (!self.settlement.players().order().is_empty()).then(|| self.settlement.standings())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::SkirmishSeat;
    use rera21_sim::battle::{KIND_TANK, Unit, UnitAbilityBind, VeteranLevel};
    use std::collections::HashMap;

    #[test]
    fn a_wipe_preserves_causal_kills_and_credits_production_only_once() {
        let mut battle = Battle::new(
            12,
            4,
            vec![
                Unit {
                    id: 1,
                    side: 0,
                    x: 1,
                    y: 1,
                    kind: KIND_TANK,
                    hp: 100,
                },
                Unit {
                    id: 2,
                    side: 4,
                    x: 8,
                    y: 1,
                    kind: KIND_TANK,
                    hp: 100,
                },
            ],
            vec![false; 48],
        );
        let mut settlement = Settlement::new(
            &[
                SkirmishSeat {
                    side: 0,
                    team: 0,
                    cpu: 0,
                },
                SkirmishSeat {
                    side: 4,
                    team: 0,
                    cpu: 2,
                },
            ],
            false,
        );
        assert!(battle.set_skirmish_teams(&[(0, 0), (4, 0)]));
        battle.manage_skirmish_end();
        assert!(battle.configure_abilities(
            2,
            UnitAbilityBind {
                cost: 200,
                initial_level: VeteranLevel::Veteran,
                ..Default::default()
            }
        ));
        assert!(settlement.standings().iter().all(|r| r.built == 0));
        battle.score_production(4, KIND_TANK);
        battle.score_harvest(4, 2);
        assert_eq!(battle.power_damage(2, 100, 1, 0, true), 100);
        assert_eq!(battle.power_damage(2, 100, 1, 0, true), 0);
        settlement.collect_scores(&mut battle);
        assert_eq!(settlement.players().seat(0).score, 400);
        settlement.check(&mut battle, None, &HashMap::new());
        assert_eq!(battle.winner(), Some(0));
        let once = settlement.standings();
        assert_eq!((once[0].side, once[0].killed, once[0].lost), (0, 1, 0));
        assert!((800..=1000).contains(&once[0].score));
        assert_eq!(
            (once[1].side, once[1].lost, once[1].built, once[1].score),
            (4, 1, 1, 10)
        );
        settlement.check(&mut battle, None, &HashMap::new());
        assert_eq!(settlement.standings(), once);
        assert!(battle.campaign_events().is_empty());
    }
}
