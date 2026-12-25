//! Observations used only when a house has an opportunity to form a team.

use super::triggers::TeamOwner;
use super::{Battle, Opponent, Rules, SIDE_NEUTRAL, StrategyShare, TriggerObs, UnitMeta};
use super::{P_AIR, P_INFANTRY, P_SHIP, P_WAR, Techno, product_primary_slot};
use super::{legal_produce_with, meets_prerequisites, techno_armed};
use std::collections::HashMap;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HouseSample {
    pub(super) credits: u32,
    pub(super) power: i32,
    pub(super) iron: bool,
    pub(super) chrono: bool,
}

impl Opponent {
    pub(in crate::battle) fn set_country(&mut self, country: &str) {
        self.country = Some(country.into());
    }

    /// Sample all seats before the first can spend money this tick. No AI
    /// may see a different balance just because it runs later in seat order.
    pub(in crate::battle) fn prepare_team_strategy(
        share: &mut StrategyShare,
        ais: &[Self],
        b: &Battle,
        income: &[u32; 256],
        factory: &super::super::factory::Factory,
        support: &super::super::support::Support,
    ) {
        let tick = b.tick_count();
        if !ais.iter().any(|ai| ai.planning_due(tick)) {
            return Self::prepare_strategy_share(share, b);
        }
        // Read both views of the same pre-order world. Neither side touches
        // the decision stream or observes an earlier house spending funds.
        let mut houses = std::mem::take(&mut share.houses);
        super::super::parallel::join(
            b.units().len(),
            || Self::prepare_strategy_share(share, b),
            || {
                let last = ais.iter().map(|ai| ai.side).max().unwrap_or(0);
                houses.resize(usize::from(last) + 1, HouseSample::default());
                houses[0] = HouseSample {
                    credits: b.credits(),
                    power: factory.power_balance(),
                    ..HouseSample::default()
                };
                for ai in ais {
                    let side = ai.side;
                    // Every house can be a rival. Only the planning house consults
                    // its own superweapon gates when choosing a team.
                    let mut sample = HouseSample {
                        credits: ai.credits.saturating_add(income[usize::from(side)]),
                        power: ai.grid_output().saturating_sub(ai.power_drain),
                        ..HouseSample::default()
                    };
                    if ai.planning_due(tick) {
                        let iron = support.team_super_gate(side, true);
                        let chrono = support.team_super_gate(side, false);
                        sample.iron = iron.ready || iron.nearly;
                        sample.chrono = chrono.ready || chrono.nearly;
                    }
                    houses[usize::from(side)] = sample;
                }
            },
        );
        share.houses = houses;
    }

    #[cfg(test)]
    pub(super) fn advance_triggers(
        &mut self,
        b: &mut Battle,
        rules: &Rules,
        meta: &HashMap<u32, UnitMeta>,
    ) {
        self.recruit(b, rules, meta, &StrategyShare::default());
    }

    pub(super) fn recruit(
        &mut self,
        b: &mut Battle,
        rules: &Rules,
        meta: &HashMap<u32, UnitMeta>,
        share: &StrategyShare,
    ) {
        self.triggers
            .bind_teams(rules, self.country.as_deref(), self.level);
        if !self.triggers.is_authored() && !self.triggers.has_catalog() {
            let (inf, veh) = super::army_types(self.faction);
            self.triggers.ensure_default_assault(
                inf,
                veh,
                rules.get(inf).map_or(200, |t| t.cost),
                rules.get(veh).map_or(700, |t| t.cost),
                self.faction.min(2),
            );
        }
        self.detect_building_losses(b, meta);
        let losses = self.triggers.update_rosters(b, self.side);
        if self.triggers.stranded() && self.factory_count(rules, P_SHIP) == 0 {
            self.triggers.record_outcome(false);
            self.refresh_recruit_needs();
        } else if losses {
            self.refresh_recruit_needs();
        }
        let enemy = self.threat.enemy();
        let own = share
            .houses
            .get(usize::from(self.side))
            .copied()
            .unwrap_or_default();
        let rival = enemy
            .and_then(|side| share.houses.get(usize::from(side)))
            .copied()
            .unwrap_or_default();
        let obs = TriggerObs {
            iron_nearly: own.iron,
            chrono_nearly: own.chrono,
            country_side: self.faction.min(2),
            team_total: self.triggers.total_team_count(),
            team_defense: self.triggers.defense_team_count(),
            enemy_credits: rival.credits.min(i32::MAX as u32) as i32,
            enemy_power: rival.power,
            ..TriggerObs::default()
        };
        let tick = b.tick_count().max(self.ai_clock);
        self.triggers
            .arm_opening(b, self.side, self.level, &rules.general);
        if !self.triggers.due(tick) {
            return;
        }
        let infantry = self.factory_count(rules, P_INFANTRY) != 0;
        let land = self.factory_count(rules, P_WAR) != 0;
        let water = self.factory_count(rules, P_SHIP) != 0;
        let air = self.factory_count(rules, P_AIR) != 0;
        let crossing = self.crossing(b, rules, water, enemy);
        self.air_slots.clear();
        if air {
            self.air_slots
                .extend(b.open_airfield_slots(self.side).map(|(_, kind, _, _)| kind));
        }
        let slots = &mut self.air_slots;
        let mut available =
            |t: &Techno, count: u32, used: &mut usize| match product_primary_slot(rules, t) {
                Some(P_INFANTRY) => infantry,
                Some(P_WAR) => land,
                Some(P_SHIP) => water,
                Some(P_AIR) => {
                    let allowed = rules.dock_allow_list(&t.id);
                    for _ in 0..count {
                        let Some(offset) = slots[*used..]
                            .iter()
                            .position(|k| allowed.is_none_or(|list| list.contains(k)))
                        else {
                            return false;
                        };
                        slots.swap(*used, *used + offset);
                        *used += 1;
                    }
                    true
                }
                _ => false,
            };
        let counts = &mut self.observed_types;
        let mut counted = false;
        let choose = self.triggers.tick_observed(
            b,
            tick,
            self.level,
            obs,
            enemy.is_some(),
            |idx, live, o, b| {
                let team = &rules.skirmish_teams[idx];
                if team.max > 0 && live >= team.max as usize
                    || team.tech_level > self.kit.max_tech
                    || team.team_tech_level > self.kit.max_tech
                {
                    return false;
                }
                // Do not strand the production queue on an unavailable factory
                // or an unbuildable member. Each row is checked as a whole.
                let mut can_dispatch = team.team_base_defense || team.base_defense;
                let mut used = 0;
                for m in &team.members {
                    let Some(t) = m.index.and_then(|i| rules.get_by_index(i)) else {
                        return false;
                    };
                    if t.harvester
                        || !legal_produce_with(&self.kit, t)
                        || !rules.faction_owns(self.faction, t)
                        || !rules.meets_stolen_tech(t, self.stolen_mask)
                        || !rules.available_to_country(t, self.country.as_deref())
                        || !rules.ai_plan.as_ref().map_or_else(
                            || meets_prerequisites(&self.owned, t),
                            |plan| {
                                plan.prerequisites(t.index, false, |i| {
                                    self.build_plan.count(i) != 0
                                })
                            },
                        )
                        || !available(t, m.count, &mut used)
                    {
                        return false;
                    }
                    // Bound team scripts can direct engineers without a damaging
                    // weapon. The unscripted assault path still needs a fighter.
                    can_dispatch |= if t.special.engineer {
                        t.kind == super::KIND_INFANTRY
                            && team.script.is_some()
                            && rules.ai_plan.is_some()
                    } else {
                        techno_armed(t) || t.wing.is_some()
                    };
                }
                if !can_dispatch
                    || crossing
                        .as_ref()
                        .is_some_and(|front| front.assess(rules, team).is_none())
                {
                    return false;
                }
                if let Some(object) = team.object.as_deref() {
                    if !counted {
                        counts.fill([0; 3]);
                        // The object condition observes counts, never cross-side
                        // ordering. Do not visit unrelated armies or lose passive houses.
                        for side in b.unit_sides() {
                            let col = if side == self.side {
                                0
                            } else if Some(side) == enemy {
                                1
                            } else if side == SIDE_NEUTRAL || !b.is_combatant(side) {
                                2
                            } else {
                                continue;
                            };
                            for (_, u) in b.units_on_side(side).filter(|(_, u)| u.hp > 0) {
                                let Some(t) = meta
                                    .get(&u.id)
                                    .and_then(|m| m.type_id.as_deref())
                                    .and_then(|name| rules.get(name))
                                else {
                                    continue;
                                };
                                let i = usize::from(t.index);
                                if counts.len() <= i {
                                    counts.resize(i + 1, [0; 3]);
                                }
                                counts[i][col] += 1;
                            }
                        }
                        counted = true;
                    }
                    let Some(t) = rules.get(object) else {
                        return false;
                    };
                    let [ours, theirs, neutral] = counts
                        .get(usize::from(t.index))
                        .copied()
                        .unwrap_or_default();
                    o.own_type_count = ours;
                    o.enemy_type_count = theirs;
                    o.neutral_type_count = neutral;
                }
                true
            },
        );
        if let Some(slot) = choose {
            if let Some(front) = &crossing {
                self.triggers.reserve_lift(front, b, rules, self.side, meta);
            }
            let mut reserved = 0;
            self.triggers.emit_needs(&mut |need| {
                if let Some(t) = need.type_id().and_then(|name| rules.get(name)) {
                    available(t, need.count as u32, &mut reserved);
                }
            });
            self.triggers.request_support(
                slot,
                tick,
                rules,
                TeamOwner {
                    country: self.country.as_deref(),
                    faction: self.faction,
                    level: self.level,
                    max_tech: self.kit.max_tech,
                },
                |t, count| {
                    // A separate escort has no seats on the assault's ferry.
                    (crossing.is_none() || t.mobility != rera21_sim::battle::MOBILITY_LAND)
                        && rules.meets_stolen_tech(t, self.stolen_mask)
                        && rules.ai_plan.as_ref().is_some_and(|plan| {
                            plan.prerequisites(t.index, false, |i| self.build_plan.count(i) != 0)
                        })
                        && available(t, count, &mut reserved)
                },
            );
            if !self.triggers.active_is_defense()
                && self.triggers.is_authored()
                && b.skirmish_configured()
                && let Some(ours) = share.bases.cell(self.side)
                && let Some(theirs) = enemy.and_then(|s| share.bases.cell(s))
                && b.separated_by_terrain(ours, theirs)
            {
                self.plan_island_assault(rules, meta);
            }
            self.refresh_recruit_needs();
        }
    }

    /// Some difficulties have only ground attack teams. Supply one flight
    /// at a time on island maps, using fully local production and tech gates.
    fn plan_island_assault(&mut self, rules: &Rules, meta: &HashMap<u32, UnitMeta>) {
        use rera21_sim::battle::{MOBILITY_FLY, TARGETS_GROUND};
        let airborne = self.triggers.deployed_attackers().any(|id| {
            meta.get(&id)
                .and_then(|m| m.type_id.as_deref())
                .and_then(|t| rules.get(t))
                .is_some_and(|t| t.mobility == MOBILITY_FLY)
        });
        if airborne {
            return;
        }
        // Restrict this fallback to self-contained jumpjets and airships.
        // Pad aircraft need a different launch, reload and return cycle.
        let flyer = rules
            .iter()
            .filter(|t| {
                t.mobility == MOBILITY_FLY
                    && t.jumpjet.is_some()
                    && !t.no_passive
                    && !t.harvester
                    && t.wing.is_none()
                    && !rules.is_pad_aircraft(&t.id)
                    && rules.build_limit_of(t) == i32::MAX
                    && rules.faction_owns(self.faction, t)
                    && self.production_slot(rules, t).is_some()
                    && t.primary
                        .iter()
                        .chain(&t.secondary)
                        .any(|w| w.damage > 0 && w.targets & TARGETS_GROUND != 0)
            })
            .min_by_key(|t| (t.cost, t.index));
        if let Some(flyer) = flyer {
            self.triggers.adapt_island_assault(rules, flyer);
        }
    }
}

impl Opponent {
    fn can_expand_with(&self, rules: &Rules, id: &str) -> bool {
        rules.get(id).is_some_and(|t| {
            t.kind == super::KIND_BUILDING
                && rules.faction_owns(self.faction, t)
                && self.can_afford(rules, id)
        })
    }

    /// Reserve power for the next building, or repair an existing deficit.
    /// A temporary grid drain cannot be fixed by building more generators.
    pub(super) fn try_supply_power(&mut self, b: &Battle, rules: &Rules, power: i32) -> bool {
        if !rules.has_skirmish_teams
            || self.power_out.saturating_add(power) >= self.power_drain
            || b.grid_drained(self.side)
        {
            return false;
        }
        let generators = rules
            .general
            .prereq_list(crate::rules::PrereqCategory::Power);
        if generators
            .iter()
            .any(|id| self.expanding.iter().any(|x| super::eq_id(x, id)))
        {
            return true;
        }
        let Some(generator) = generators.iter().find(|id| {
            rules.get(id).is_some_and(|t| t.power > 0) && self.can_expand_with(rules, id)
        }) else {
            return false;
        };
        self.try_start(rules, generator)
    }

    /// Resolve additional tech from the active rules, including national
    /// alternatives. Do not keep ordering a second copy during buildup.
    pub(super) fn expand_technology(&mut self, b: &Battle, rules: &Rules) -> bool {
        use crate::rules::PrereqCategory::{Radar, Tech};
        if !rules.has_skirmish_teams {
            return false;
        }
        if self.try_supply_power(b, rules, 0) {
            return true;
        }
        for group in [Radar, Tech] {
            let list = rules.general.prereq_list(group);
            if list.iter().any(|id| self.owns(id)) {
                continue;
            }
            if list
                .iter()
                .any(|id| self.expanding.iter().any(|x| super::eq_id(x, id)))
            {
                return true;
            }
            let Some(id) = list.iter().find(|id| self.can_expand_with(rules, id)) else {
                continue;
            };
            let power = rules.get(id).map_or(0, |t| t.power);
            return self.try_supply_power(b, rules, power) || self.try_start(rules, id);
        }
        false
    }
}
