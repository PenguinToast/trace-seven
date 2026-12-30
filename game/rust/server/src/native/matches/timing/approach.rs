//! A pass applies only to the quoted paid window. A Corp priority stop
//! between movement and the next approach can span requests and reconnects.
//! Keep a digest of the private instruction inside the signed timing state.
use super::priority::PaidWindow;
use super::{INVALID, ManualMatch, Result, Side, Timing, priority};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use trace7_live::manual::{Action, Game, Source, write_execution_terms, write_offer};

/// A deferred action binds the same consent as a local choice. Only its
/// digest crosses a wait for the other seat. A changed policy can expire
/// that activation without withdrawing unrelated passes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(in super::super) struct Offer([u8; 32]);

impl Offer {
    pub(in super::super) fn new(g: &Game, action: &Action) -> Self {
        let mut digest = Sha256::new();
        write_execution_terms(g, action, &mut digest);
        Self(digest.finalize().into())
    }

    pub(in super::super) fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

pub(super) fn signature(g: &Game, menu: &[Action]) -> Option<[u8; 32]> {
    let window = g.paid_window()?;
    let site = g.run.as_ref().map(|run| {
        let ice = if window == PaidWindow::Inward {
            run.position
                .checked_sub(1)
                .and_then(|i| g.server(&run.server)?.ice.get(i))
        } else {
            run.ice.and_then(|uid| g.piece(uid))
        };
        (
            &run.server,
            run.position,
            ice.map(|p| (Source::from(p), p.face, p.rezzed)),
        )
    });
    let mut terms = Vec::new();
    for action in menu {
        if *action == Action::Continue {
            continue;
        }
        let price = g.action_terms(action);
        // An approach pass never commits to a trigger, even when the two
        // offers happen to share a decision.
        if !price.counts_for_priority() {
            continue;
        }
        // Passing over a paid ability never authorizes spending. A change
        // to how it would be funded cannot withdraw this pass.
        let mut digest = Sha256::new();
        write_offer(g, action, &mut digest);
        terms.push(digest.finalize());
    }
    terms.sort_unstable();
    let mut digest = Sha256::new();
    serde_json::to_writer(&mut digest, &(g.side, window, site)).ok()?;
    for offer in terms {
        digest.update(offer);
    }
    Some(digest.finalize().into())
}

impl Timing {
    /// Only the active seat's live menu can carry a shortcut.
    pub(in super::super) fn approach_offer(&self, game: &ManualMatch) -> Option<(usize, [u8; 32])> {
        let g = game.trusted_game();
        let run = g.run.as_ref()?;
        let seat = &self.0[g.side as usize];
        let menu = game.menu(g.side);
        let i = match g.side {
            Side::Runner
                if g.movement_decision()
                    && (run.position <= 1 || seat.smart(PaidWindow::Inward)) =>
            {
                menu.iter().position(|a| *a == Action::Continue)?
            }
            Side::Corp if g.paid_window() == Some(PaidWindow::ApproachIce) => {
                let mut options = menu
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| matches!(a, Action::Rez { uid, .. } if Some(*uid) == run.ice));
                let (i, _) = options.next()?;
                if options.next().is_some() {
                    return None;
                }
                i
            }
            _ => return None,
        };
        let next = g.preview_approach(&menu[i])?;
        let window = next.paid_window()?;
        if !seat.smart(window) {
            return None;
        }
        let options = next.actions();
        if !priority::smart_stop(&next, g.side, window, &options) {
            return None;
        }
        Some((i, signature(&next, &options)?))
    }

    pub(in super::super) fn plan_approach(
        &mut self,
        game: &ManualMatch,
        index: usize,
        requested: bool,
    ) -> Result<()> {
        let g = game.trusted_game();
        let action = game.menu(g.side).get(index).ok_or(INVALID)?;
        let carrying = g.side == Side::Corp
            && *action == Action::Continue
            && matches!(
                g.paid_window(),
                Some(PaidWindow::Inward | PaidWindow::Movement)
            );
        if !carrying {
            self.0[Side::Runner as usize].approach = None;
        }
        if requested {
            let (_, expected) = self
                .approach_offer(game)
                .filter(|(i, _)| game.menu(g.side).get(*i) == Some(action))
                .ok_or(INVALID)?;
            self.0[g.side as usize].approach = Some(expected);
        }
        Ok(())
    }

    pub(super) fn approach_pass(&mut self, game: &ManualMatch) -> Option<usize> {
        let g = game.trusted_game();
        for owner in [Side::Runner, Side::Corp] {
            let seat = &mut self.0[owner as usize];
            let Some(expected) = seat.approach else {
                continue;
            };
            // Only plain passes through the movement and inward windows
            // may bridge the Runner's request. Never skip a hold or play.
            if owner == Side::Runner
                && !g.is_finished()
                && !seat.manual
                && !seat.hold
                && match (g.side, g.paid_window()) {
                    (Side::Corp, Some(PaidWindow::Movement)) => true,
                    (_, Some(PaidWindow::Inward)) => seat.smart(PaidWindow::Inward),
                    _ => false,
                }
            {
                continue;
            }
            seat.approach = None;
            if !g.is_finished()
                && g.side == owner
                && g.paid_window().is_some_and(|w| seat.smart(w))
                && signature(g, game.menu(owner)) == Some(expected)
            {
                return game.menu(owner).iter().position(|a| *a == Action::Continue);
            }
        }
        None
    }
}

#[cfg(test)]
mod cases;

#[cfg(test)]
mod tests {
    use super::*;
    use Side::{Corp, Runner};
    use serde_json::json;

    fn onward(game: &mut ManualMatch) {
        let side = game.trusted_game().side;
        let i = game
            .menu(side)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        game.apply(side, game.revision(), i).unwrap()
    }

    #[test]
    fn a_pass_can_wait_through_inward_but_never_skips_a_held_approach() {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"onward", "side":"runner", "clicks":4, "target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"arissana_rocha_nahu_street_artist","hand":["unity"],"credits":10},
            "servers":[{"id":"remote1","ice":[{"id":"tithe","rezzed":false},{"id":"tithe","rezzed":false}],"root":["superconducting_hub"]}]
        })).unwrap();
        let mut timing = Timing::smart();
        timing.configure(&mut game);
        onward(&mut game);
        onward(&mut game);
        let run = game
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Run("remote1".into()))
            .unwrap();
        game.apply(Runner, game.revision(), run).unwrap();
        for _ in 0..12 {
            let g = game.trusted_game();
            if g.phase_name() == "movement" && g.side == Runner {
                break;
            }
            onward(&mut game);
        }
        assert_eq!(game.trusted_game().run.as_ref().unwrap().position, 2);
        let (i, _) = timing.approach_offer(&game).unwrap();
        assert!(timing.plan_approach(&game, i + 1, true).is_err());
        timing.update(Corp, "stop/inward/always").unwrap();
        timing.plan_approach(&game, i, true).unwrap();
        game.apply(Runner, game.revision(), i).unwrap();
        timing.settle(&mut game).unwrap();
        assert_eq!(game.trusted_game().side, Corp);
        assert_eq!(game.trusted_game().window(), Some("inward"));
        let mut snapshot = json!({});
        timing.expose(Runner, &mut snapshot);
        assert!(snapshot.get("approach").is_none());
        let mut resumed: Timing = serde_json::from_value(json!(timing)).unwrap();
        assert_eq!(resumed.pause(&game, Corp), Some(priority::Pause::Always));
        let mut held = game.clone();
        resumed.update(Runner, "hold").unwrap();
        for (game, timing, actor) in [
            (&mut game, &mut timing, Corp),
            (&mut held, &mut resumed, Runner),
        ] {
            let i = game
                .menu(Corp)
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap();
            timing.configure(game);
            timing.plan_approach(game, i, false).unwrap();
            onward(game);
            timing.settle(game).unwrap();
            assert_eq!(game.trusted_game().side, actor);
            assert_eq!(game.trusted_game().window(), Some("approach-ice"));
            assert!(timing.0[Runner as usize].approach.is_none());
            let reopened: Timing = serde_json::from_value(json!(timing)).unwrap();
            let expected = if actor == Runner {
                priority::Pause::Held
            } else {
                priority::Pause::Board
            };
            assert_eq!(reopened.pause(game, actor), Some(expected));
            assert_eq!(reopened.pause(game, actor.other()), None);
        }
    }
}
