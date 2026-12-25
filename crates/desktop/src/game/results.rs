//! End-of-skirmish transitions. Leaving from the in-game menu and
//! acknowledging the final standings both return to the previous setup.
use super::{BattleResponse, BattleSession, Canvas, Game};
use crate::menu::results::{Action, Choices, Results};

impl Game {
    fn return_from_skirmish(&mut self) {
        if self.direct {
            self.quit = true;
            return;
        }
        self.leave_battle();
        if let Some(menu) = &mut self.menu {
            menu.resume_skirmish(&mut self.cfg);
        }
    }

    pub(super) fn resign_skirmish(&mut self) -> bool {
        if self.cfg.campaign
            || !self
                .session
                .as_mut()
                .is_some_and(BattleSession::resign_player)
        {
            return false;
        }
        self.return_from_skirmish();
        true
    }

    pub(super) fn watching(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(BattleSession::watching_skirmish)
    }

    pub(super) fn interim_standings(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(BattleSession::skirmish_can_watch)
    }

    pub(super) fn toggle_spectator_scores(&mut self) {
        let resume = self.interim_standings();
        if !self
            .session
            .as_mut()
            .is_some_and(|s| s.set_skirmish_watching(resume))
        {
            return;
        }
        self.results = None;
        self.clear_keys();
        self.leave_canvas();
        self.input.cancel();
        self.input.replace_selection([]);
        self.press_origin = None;
        self.nav = Default::default();
        self.message = None;
        self.pointer_icon = Default::default();
        self.skip_frame_dt = true;
        self.sync_match_time();
    }

    fn settled_skirmish(&self) -> bool {
        !self.cfg.campaign
            && (self.interim_standings() || matches!(
                self.state,
                Some(BattleResponse::State {
                    winner: Some(_),
                    ..
                })
            ))
    }

    pub(super) fn begin_skirmish_announcement(&mut self) {
        self.leave_canvas();
        self.clear_keys();
        self.nav = Default::default();
        self.input.mode = super::Mode::Normal;
        self.input.cancel();
        self.pending_order_tick = None;
        self.target_lines = super::TargetLines::default();
        self.pointer_icon = crate::cursor::Icon::Arrow;
        if let Some(session) = &self.session {
            self.hud.announce_defeats(session.skirmish_announced_defeats());
        }
    }

    pub(super) fn closing_skirmish(&self) -> bool {
        self.settled_skirmish()
            || self.session.as_ref().and_then(BattleSession::skirmish_announcement).is_some()
    }

    pub(super) fn draw_results(&mut self, c: &mut Canvas) -> bool {
        if !self.settled_skirmish() {
            return false;
        }
        if self.results.is_none() {
            let Some(rows) = self
                .session
                .as_ref()
                .and_then(BattleSession::skirmish_results)
            else {
                return false;
            };
            let elapsed = self.sync_match_time();
            self.press_origin = None;
            self.pending_order_tick = None;
            self.pointer_icon = Default::default();
            self.body_hit = None;
            self.key_pan = (0, 0);
            let watch = self.interim_standings();
            if !watch {
                self.audio.screen("score");
            }
            let outcome = self
                .session
                .as_ref()
                .and_then(BattleSession::skirmish_outcome)
                .unwrap_or(rera21_match::battle::SkirmishOutcome::Observer);
            // A pinned seed already gives the exact same opening on rematch.
            let retry = self.lobby_seed == Some(None) && self.cfg.setup.seed.is_some();
            self.results = Some(Results::new(
                &self.lib,
                &self.cfg,
                &self.hud,
                elapsed,
                &rows,
                outcome,
                Choices { retry, watch },
            ));
        }
        if let Some(results) = &mut self.results {
            results.draw(c, self.hover.unwrap_or((-1, -1)), self.hud.ui_now());
        }
        true
    }

    pub(super) fn results_key(&mut self, key: crate::commands::Chord) -> bool {
        if self.results.is_some() && matches!(key.index(), 13 | 27) {
            self.return_from_skirmish();
            return true;
        }
        if self.watching() && key.index() == 27 {
            self.toggle_spectator_scores();
            return true;
        }
        self.closing_skirmish()
    }

    pub(super) fn results_pointer(&mut self, action: &str, x: i32, y: i32) -> bool {
        if let Some(results) = &mut self.results {
            self.hover = Some((x, y));
            match results.pointer(action, x, y) {
                Some(Action::Continue) => self.return_from_skirmish(),
                Some(Action::Watch) => self.toggle_spectator_scores(),
                Some(choice @ (Action::Retry | Action::Rematch)) => {
                    let seed = (choice == Action::Retry).then(|| self.cfg.match_seed());
                    self.leave_battle();
                    self.queue_menu_load(seed);
                }
                None => {}
            }
            return true;
        }
        // A click begun before the outcome must not dismiss the new page.
        self.closing_skirmish()
    }
}
