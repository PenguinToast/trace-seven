//! An active lockdown stays face up beside the current. A set-aside
//! operation shares the backing pile but cannot affect either player.
use crate::{Game, Piece, Result};

impl Game {
    pub fn lockdown(&self) -> Option<&Piece> {
        self.corp
            .resolving
            .iter()
            .find(|p| p.faceup && p.id.card().has_subtype("lockdown") && !self.is_set_aside(p.uid))
    }

    pub(crate) fn expire_lockdown(&mut self) -> Result<()> {
        if let Some(uid) = self.lockdown().map(|p| p.uid) {
            self.chosen_servers.retain(|(source, _)| *source != uid);
            let lockdown = self.take(uid)?;
            let card = crate::Source::from(&lockdown);
            self.discard_card(lockdown);
            let enclosing = self.queue.suspend();
            let play = self.queue.take_lockdown(uid);
            self.queue.resume(play);
            self.record_resolution(card, None, 0);
            self.queue.resume(enclosing);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action,
        Side::{Corp, Runner},
        id, run, runner,
        test_support::{install, restore, table},
        view::view,
    };

    fn play(g: &mut Game, name: &str) {
        let mut card = g.corp.hand.pop().unwrap();
        card.id = id(name).unwrap();
        g.play_card(card).unwrap();
        g.settle().unwrap();
    }

    #[test]
    fn temporary_steal_tax_coexists_with_current_and_expires_before_the_corp_turn() {
        let mut g = table();
        play(&mut g, "cerebral_static");
        play(&mut g, "napd_cordon");
        let mut g = restore(&g);
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("bellona").unwrap();
        agenda.advancement = 3;
        g.corp.clicks = 3;
        assert_eq!(g.steal_fee(&agenda), 15);
        assert!(!g.can_play(id("sync_rerouting").unwrap()));
        assert_eq!(
            view(&g, Runner, &[])["corp"]["other"][1]["otherZone"],
            "resolving"
        );
        g.begin_turn(Corp).unwrap();
        assert_eq!(g.steal_fee(&agenda), 5);
        assert_eq!(g.current(Corp).unwrap().id.name(), "cerebral_static");
        assert_eq!(g.corp.discard.last().unwrap().id.name(), "napd_cordon");
    }

    #[test]
    fn strength_bonus_and_break_lock_target_different_sources() {
        let mut g = table();
        let ice = install(&mut g, "eli_1_0");
        let breaker = install(&mut g, "cleaver");
        let base = run::strength(&g, ice).unwrap();
        play(&mut g, "next_activation_command");
        assert_eq!(run::strength(&g, ice), Some(base + 2));
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..16 {
            if g.run.as_ref().is_some_and(|r| r.ice == Some(ice)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.break_limits(ice).total, 0);
        assert!(g.break_limits(breaker).total > 0);
    }

    #[test]
    fn pay_or_tag_survives_reloading_and_does_not_prompt_if_unaffordable() {
        let mut g = table();
        play(&mut g, "sync_rerouting");
        let mut broke = g.clone();
        broke.runner.credits = 3;
        broke.apply(Action::Run("archives".into())).unwrap();
        assert_eq!(broke.runner.tags, 1);
        assert!(broke.prompt.is_none());

        let before = g.runner.credits;
        g.apply(Action::Run("archives".into())).unwrap();
        for pay in [false, true] {
            let mut g = restore(&g);
            g.apply(Action::Answer(pay)).unwrap();
            assert_eq!(g.runner.tags, u16::from(!pay));
            assert_eq!(g.runner.credits, before - if pay { 4 } else { 0 });
        }
    }

    #[test]
    fn the_sealed_contest_runs_only_at_the_chosen_server() {
        let mut g = table();
        play(&mut g, "hyoubu_precog_manifold");
        g.apply(Action::Runner(runner::Choice::Assign(Some("hq".into()))))
            .unwrap();
        let mut g = restore(&g);
        assert_eq!(view(&g, Runner, &[])["choices"][0]["server"], "hq");
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..20 {
            if g.actions().contains(&Action::Bid(1)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.side, Corp);
        g.apply(Action::Bid(1)).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Bid(0)).unwrap();
        assert!(
            g.run
                .as_ref()
                .is_none_or(|r| r.phase == run::Window::RunEnd)
        );
    }
}
