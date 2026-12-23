//! Currents remain in the public resolving zone. Keep the UID separately
//! so a set-aside card with that subtype cannot activate or expire.
use crate::{Event, Game, Piece, Result, Side, Uid, definition};
use serde::{Deserialize, Serialize};
use trace7_cards::Modifier;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Active {
    owner: Side,
    pub(crate) source: Uid,
    remove_on_expiry: bool,
}

impl Game {
    pub(crate) fn current(&self, owner: Side) -> Option<&Piece> {
        let active = self.current.filter(|c| c.owner == owner)?;
        self.player(owner)
            .resolving
            .iter()
            .find(|p| p.uid == active.source)
    }

    pub(crate) fn currents(&self) -> impl Iterator<Item = &Piece> {
        self.current.and_then(|c| self.current(c.owner)).into_iter()
    }

    pub(crate) fn identity_suppressor(&self, seat: Side) -> Option<&Piece> {
        self.current(seat.other()).filter(|p| {
            definition(p.id)
                .is_some_and(|rule| rule.modifiers.contains(&Modifier::BlankOpponentIdentity))
        })
    }

    pub(crate) fn current_suppresses(&self, uid: Uid) -> bool {
        let Some(active) = self.current else {
            return false;
        };
        let seat = active.owner.other();
        if self.player(seat).identity.uid == uid {
            return self.identity_suppressor(seat).is_some();
        }
        self.current_modifiers()
            .any(|m| m == Modifier::BlankUniqueNonRegion)
            && self.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.uid == uid
                    && p.id.card().unique
                    && matches!(p.id.card().kind, crate::Kind::Asset | crate::Kind::Upgrade)
                    && !p.id.card().has_subtype("region")
            })
    }

    pub(crate) fn current_modifiers(&self) -> impl Iterator<Item = Modifier> + '_ {
        self.currents()
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
            .copied()
    }

    pub(crate) fn effective_bad_pub(&self) -> u8 {
        self.current_modifiers().fold(self.bad_pub, |n, m| match m {
            Modifier::ExtraBadPublicity(extra) => n.saturating_add(extra),
            _ => n,
        })
    }

    pub(crate) fn trigger_current(&mut self, owner: Side, event: Event) -> Result<()> {
        if let Some(p) = self.current(owner) {
            self.trigger(p.uid, event)?;
        }
        Ok(())
    }

    /// The choice is atomic. A server can lose its final root card to a
    /// score, so identify each remaining server by a physical card, never
    /// by an index in the pre-score board.
    pub(crate) fn remotes_to_keep(&self) -> impl Iterator<Item = (&crate::Server, Uid)> {
        self.servers
            .iter()
            .filter(|s| !crate::run::central(&s.id))
            .filter_map(|s| {
                let uid = s.root.first().or(s.ice.first())?.uid;
                (!self.selected.contains(&uid)).then_some((s, uid))
            })
    }

    pub(crate) fn restored_limit(&self) -> Option<u8> {
        self.remote_limit()
            .filter(|limit| self.remotes_to_keep().count() > usize::from(*limit))
    }

    pub(crate) fn keep_remote(&mut self, name: &str, limit: u8) -> Result<()> {
        let uid = self
            .remotes_to_keep()
            .find(|(s, _)| s.id == name)
            .map(|(_, uid)| uid)
            .ok_or("Missing remote server")?;
        self.selected.push(uid);
        if self.selected.len() < usize::from(limit) {
            return self.ask(
                Side::Corp,
                Side::Corp,
                self.corp.identity.uid,
                crate::Effect::KeepRemotes(limit),
            );
        }
        let targets: Vec<_> = self
            .remotes_to_keep()
            .flat_map(|(s, _)| s.root.iter().chain(&s.ice))
            .map(|p| p.uid)
            .collect();
        self.selected.clear();
        for uid in targets {
            self.trash_installed(None, uid)?;
        }
        Ok(())
    }

    pub(crate) fn announce_current(
        &mut self,
        owner: Side,
        source: Uid,
        remove_on_expiry: bool,
    ) -> Result<()> {
        if let Some(previous) = self.current {
            self.expire_current(previous.owner)?;
        }
        self.current = Some(Active {
            owner,
            source,
            remove_on_expiry,
        });
        Ok(())
    }

    /// Replacing a Current or awarding an opposing agenda moves the old
    /// Current without a trash action, before any score/steal observers.
    pub(crate) fn expire_current(&mut self, owner: Side) -> Result<()> {
        let Some(active) = self.current.filter(|c| c.owner == owner) else {
            return Ok(());
        };
        let p = self.detach(active.source)?;
        if active.remove_on_expiry {
            self.player_mut(owner).removed.push(p);
        } else {
            self.discard_card(p);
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
        id,
        run::fees,
        test_support::{install, restore, table},
        view::view,
    };
    use trace7_cards::behavior::Damage;

    fn play(g: &mut Game, name: &str) -> Uid {
        let print = id(name).unwrap();
        let mut card = g.player_mut(print.card().side).hand.pop().unwrap();
        card.id = print;
        let uid = card.uid;
        g.play_card(card).unwrap();
        g.settle().unwrap();
        uid
    }

    #[test]
    fn blanking_keeps_the_identity_visible_but_removes_its_memory_until_replaced() {
        let mut g = table();
        g.runner.identity.id = id("chaos_theory_wunderkind").unwrap();
        assert_eq!(crate::runner::max_memory(&g), 5);
        play(&mut g, "cerebral_static");
        let mut g = restore(&g);
        assert_eq!(crate::runner::max_memory(&g), 4);
        for seat in [Runner, Corp] {
            let board = view(&g, seat, &[]);
            let face = &board["runner"]["identity"];
            assert_eq!(face["id"], "chaos_theory_wunderkind");
            assert_eq!(face["suppressed"]["source"], "cerebral_static");
        }
        play(&mut g, "rumor_mill");
        assert_eq!(crate::runner::max_memory(&g), 5);
    }

    #[test]
    fn scoring_unblanks_remote_limit_and_resumes_after_two_distinct_choices() {
        use crate::corp_extra::orders::Choice::KeepRemote;
        let mut g = table();
        g.corp.identity.id = id("a_teia_ip_recovery").unwrap();
        play(&mut g, "employee_strike");
        for i in 1..=3 {
            assert!(g.can_create_remote());
            install(&mut g, "pad_campaign");
            let p = g.server_mut("hq").unwrap().root.pop().unwrap();
            g.servers.push(crate::Server {
                id: format!("remote{i}"),
                root: vec![p],
                ice: vec![],
            });
        }
        let agenda = install(&mut g, "offworld_office");
        g.award(agenda, Corp).unwrap();
        g.settle().unwrap();
        let keep = |i| Action::CorpChoice(KeepRemote(format!("remote{i}")));
        assert_eq!(g.actions(), [keep(1), keep(2), keep(3)]);
        g.apply(keep(2)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.actions(), [keep(1), keep(3)]);
        g.apply(keep(1)).unwrap();
        assert!(g.server("remote3").is_none());
        assert!(!g.can_create_remote());
        assert!(g.server("remote1").is_some() && g.server("remote2").is_some());
    }

    #[test]
    fn play_tax_applies_to_both_sides_but_pays_the_corp_only_for_the_first_event() {
        let mut g = table();
        play(&mut g, "rolling_brownout");
        assert_eq!(g.operation_cost(id("hedge_fund").unwrap()), 6);
        let before = g.corp.credits;
        for _ in 0..2 {
            let p = &g.runner.hand[0];
            let play = Action::Play {
                uid: p.uid,
                cost: 6,
            };
            assert!(g.actions().contains(&play));
            g.apply(play).unwrap();
            g = restore(&g);
            assert_eq!(g.corp.credits, before + 1);
            g.phase = crate::Phase::Action;
            g.side = Runner;
        }
        g.expire_current(Corp).unwrap();
        assert_eq!(g.operation_cost(id("hedge_fund").unwrap()), 5);
    }

    #[test]
    fn recurring_markers_follow_the_active_copy_across_replacement() {
        let mut g = table();
        play(&mut g, "net_celebrity");
        let mut g = restore(&g);
        for side in [Corp, Runner] {
            assert_eq!(
                view(&g, side, &[])["runner"]["other"][0]["recurringCredit"],
                true
            );
        }
        play(&mut g, "predictive_algorithm");
        assert!(
            view(&g, Runner, &[])["runner"]["discard"][0]
                .get("recurringCredit")
                .is_none()
        );
    }

    #[test]
    fn current_survives_restore_until_replaced_or_an_opposing_agenda_is_awarded() {
        let mut g = table();
        g.bad_pub = 2;
        let old = play(&mut g, "itinerant_protesters");
        assert_eq!(g.hand_limit(Corp), 3);
        let mut g = restore(&g);
        for seat in [Corp, Runner] {
            let board = view(&g, seat, &g.actions());
            let face = &board["runner"]["other"][0];
            assert_eq!(face["id"], "itinerant_protesters");
            assert_eq!(face["otherZone"], "resolving");
        }
        let tax = play(&mut g, "predictive_algorithm");
        assert_eq!(g.runner.discard.last().unwrap().uid, old);
        assert_eq!(g.hand_limit(Corp), 5);
        let own = install(&mut g, "offworld_office");
        g.award(own, Corp).unwrap();
        g.settle().unwrap();
        assert_eq!(g.current(Corp).unwrap().uid, tax);
        let steal = install(&mut g, "offworld_office");
        assert_eq!(g.steal_fee(g.piece(steal).unwrap()), 2);
        g.steal(steal).unwrap();
        g.settle().unwrap();
        assert!(g.current(Corp).is_none());
        assert_eq!(g.corp.discard.last().unwrap().uid, tax);
        assert_eq!(g.steal_fee(g.piece(steal).unwrap()), 0);
    }

    #[test]
    fn adding_a_current_to_the_score_area_never_expires_a_second_copy() {
        for (name, seat) in [
            ("freedom_through_equality", Runner),
            ("clones_are_not_people", Corp),
        ] {
            let mut g = table();
            let uid = play(&mut g, name);
            let agenda = install(&mut g, "vanity_project");
            g.award(agenda, seat).unwrap();
            g.settle().unwrap();
            let mut g = restore(&g);
            assert_eq!(g.player(seat).points, 5);
            assert!(g.current(seat).is_none());
            play(&mut g, "traffic_jam");
            assert!(g.player(seat).scored.iter().any(|p| p.uid == uid));
        }
    }

    #[test]
    fn first_positive_increase_extends_only_that_breakers_pumps_for_this_run() {
        use crate::run::{boost, start, strength};
        let mut g = table();
        let first = install(&mut g, "cleaver");
        let other = install(&mut g, "unity");
        play(&mut g, "system_seizure");
        start(&mut g, "archives", None, trace7_cards::Run::ANY).unwrap();
        let before = strength(&g, first).unwrap();
        assert!(g.pump_lasts(first) && g.pump_lasts(other));
        boost(&mut g, first, 2);
        let mut g = restore(&g);
        assert!(g.pump_lasts(first));
        assert!(!g.pump_lasts(other));
        boost(&mut g, first, 2);
        assert_eq!(strength(&g, first), Some(before + 4));
    }

    #[test]
    fn first_basic_run_click_tax_does_not_apply_to_card_runs() {
        let mut g = table();
        play(&mut g, "enhanced_login_protocol");
        let site = g.server("hq").unwrap();
        assert!(fees::quote(&g, site).free());
        assert_eq!(fees::basic(&g, site).clicks, 1);
        g.apply(Action::Run("hq".into())).unwrap();
        let g = restore(&g);
        assert_eq!(g.runner.clicks, 2);
        assert!(fees::basic(&g, g.server("rd").unwrap()).free());
    }

    #[test]
    fn core_damage_cost_counts_as_first_attempt_without_taking_the_bonus() {
        let mut g = table();
        play(&mut g, "defective_brainchips");
        let mut ordinary = restore(&g);
        ordinary.damage(1, Damage::Core).unwrap();
        assert_eq!(ordinary.runner.core, 2);
        g.damage_cost(1, Damage::Core).unwrap();
        assert_eq!(g.runner.core, 1);
        let mut g = restore(&g);
        g.damage(1, Damage::Core).unwrap();
        assert_eq!(g.runner.core, 2);
    }
}
