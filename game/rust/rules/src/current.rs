//! Currents remain in the public resolving zone. Keep the UID separately
//! so a set-aside card with that subtype cannot activate or expire.
use crate::{Event, Game, Piece, Result, Side, Uid, definition};
use serde::{Deserialize, Serialize};
use trace7_cards::Modifier;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Active {
    owner: Side,
    pub source: Uid,
    /// Copy rules, never the physical title, owner, counters or identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    copied: Option<crate::PrintId>,
    remove_on_expiry: bool,
}

impl Active {
    fn agenda_text(self) -> Option<crate::PrintId> {
        // A converted agenda remains a valid choice, but it lost its
        // original text when added to the score area (CR 10.1.3).
        self.copied
            .filter(|print| print.card().kind == crate::Kind::Agenda)
    }
}

impl Game {
    pub fn current(&self, owner: Side) -> Option<&Piece> {
        let active = self.current.filter(|c| c.owner == owner)?;
        self.player(owner)
            .resolving
            .iter()
            .find(|p| p.uid == active.source)
    }

    pub(crate) fn currents(&self) -> impl Iterator<Item = &Piece> {
        self.current.and_then(|c| self.current(c.owner)).into_iter()
    }

    pub fn identity_suppressor(&self, seat: Side) -> Option<&Piece> {
        self.runner
            .resolving
            .iter()
            .find(|p| {
                definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&Modifier::BlankIdentitiesWhileResolving)
                })
            })
            .or_else(|| {
                self.current(seat.other()).filter(|p| {
                    definition(p.id).is_some_and(|rule| {
                        rule.modifiers.contains(&Modifier::BlankOpponentIdentity)
                    })
                })
            })
    }

    pub fn current_suppresses(&self, uid: Uid) -> bool {
        if self.corp.identity.uid == uid {
            return self.identity_suppressor(Side::Corp).is_some();
        }
        if self.runner.identity.uid == uid {
            return self.identity_suppressor(Side::Runner).is_some();
        }
        self.current.is_some()
            && self
                .piece(uid)
                .is_some_and(|p| self.current_blanks_print(p.id))
    }

    /// Some currents blank printed rules in every zone. A cost quote can
    /// precede installation, and an accessed card can still be in R&D.
    pub(crate) fn current_blanks_print(&self, print: crate::PrintId) -> bool {
        let card = print.card();
        card.unique
            && matches!(card.kind, crate::Kind::Asset | crate::Kind::Upgrade)
            && !card.has_subtype("region")
            && self
                .current_modifiers()
                .any(|m| m == Modifier::BlankUniqueNonRegion)
    }

    pub(crate) fn copy_scored_text(&mut self, source: Uid, target: Uid) -> Result<()> {
        let print = self
            .runner
            .scored
            .iter()
            .find(|p| p.uid == target)
            .ok_or("Missing scored card")?
            .id;
        let current = self
            .current
            .as_mut()
            .filter(|c| c.owner == Side::Corp && c.source == source)
            .ok_or("Missing Current")?;
        current.copied = Some(print);
        Ok(())
    }

    /// Resolve text on its physical owner. Only the print is borrowed.
    /// Eligibility, counters, costs, usage and attribution stay on `p`.
    /// Suppression is checked on that owner at the point of use.
    #[inline]
    pub fn ability_print(&self, p: &Piece) -> crate::PrintId {
        self.current
            .filter(|c| c.source == p.uid)
            .and_then(Active::agenda_text)
            .or_else(|| self.hosted_identity(p).map(|guest| guest.id))
            .unwrap_or(p.id)
    }

    pub(crate) fn hosted_identity(&self, owner: &Piece) -> Option<&Piece> {
        if self.hosted.is_empty()
            || !owner.faceup
            || !definition(owner.id)?
                .modifiers
                .contains(&Modifier::HostsIdentity)
        {
            return None;
        }
        self.hosted.iter().find(|guest| {
            guest.host == Some(owner.uid)
                && guest.faceup
                && guest.id.card().kind == crate::Kind::Identity
        })
    }

    pub fn ability_text(&self, owner: &Piece) -> Option<&'static trace7_cards::Definition> {
        definition(self.ability_print(owner))
    }

    /// Older games spent a granted once-per-turn ability on the
    /// identity supplying its text. Transfer that use to its host once
    /// on reopen. Pending signed choices keep their saved source.
    pub(crate) fn bind_granted_uses(&mut self) {
        for index in 0..self.rig.len() {
            if let Some(guest) = self.hosted_identity(&self.rig[index])
                && guest.used == Some(self.serial)
            {
                let uid = guest.uid;
                self.rig[index].used = Some(self.serial);
                if let Some(guest) = self.hosted.iter_mut().find(|p| p.uid == uid) {
                    guest.used = None;
                }
            }
        }
    }

    pub fn copied_choice(&self) -> Option<(&Piece, crate::PrintId)> {
        Some((self.current(Side::Corp)?, self.current?.copied?))
    }

    pub fn copied_agenda(&self) -> Option<&Piece> {
        self.current?.agenda_text()?;
        self.current(Side::Corp)
    }

    pub(crate) fn current_modifiers(&self) -> impl Iterator<Item = Modifier> + '_ {
        self.currents()
            .filter_map(|p| definition(self.ability_print(p)))
            .flat_map(|d| d.modifiers)
            .copied()
    }

    pub(crate) fn effective_bad_pub(&self) -> u8 {
        self.current_modifiers().fold(self.bad_pub, |n, m| match m {
            Modifier::ExtraBadPublicity(extra) => n.saturating_add(extra),
            _ => n,
        })
    }

    pub(crate) fn named_runner_card(&mut self, uid: Uid) -> Result<()> {
        let Some(source) = self.current(Side::Corp).map(|p| p.uid) else {
            return Ok(());
        };
        if let Some(p) = self.piece(uid)
            && p.faceup
            && self.named_cards.contains(&(source, p.id))
        {
            self.trigger_on(source, Event::MatchingRunnerCard, Some(uid))?;
        }
        Ok(())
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
                let uid = s.occupants().next()?.uid;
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
            .flat_map(|(s, _)| s.installations())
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
            copied: None,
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
    fn a_zero_credit_rez_still_trashes_a_card_but_a_free_rez_waives_the_tax() {
        let mut g = table();
        play(&mut g, "hacktivist_meeting");
        let first = install(&mut g, "pad_campaign");
        let second = install(&mut g, "ice_wall");
        for uid in [first, second] {
            g.piece_mut(uid).unwrap().rezzed = false;
        }
        let before = g.corp.hand.len();
        g.begin_rez(first, 0).unwrap();
        g.settle().unwrap();
        assert_eq!(g.corp.hand.len(), before - 1);
        assert!(g.piece(first).unwrap().rezzed);
        g.begin_rez(second, 0).unwrap();
        g.settle().unwrap();
        assert_eq!(g.corp.hand.len(), before - 1);
        let third = install(&mut g, "pad_campaign");
        g.piece_mut(third).unwrap().rezzed = false;
        g.corp.hand.clear();
        assert!(g.rez_minimum(id("pad_campaign").unwrap(), 0).is_err());
        g.rez(third, 0).unwrap();
        assert!(g.piece(third).unwrap().rezzed);
    }

    #[test]
    fn random_rez_cost_uses_one_draw_and_keeps_the_copy_private() {
        let mut g = table();
        play(&mut g, "hacktivist_meeting");
        let source = install(&mut g, "pad_campaign");
        g.piece_mut(source).unwrap().rezzed = false;
        let cursor = g.random_index;
        let mut copy = g.clone();
        let slot = copy.random(copy.corp.hand.len());
        let expected = copy.corp.hand[slot].uid;
        g.begin_rez(source, 0).unwrap();
        g.settle().unwrap();
        assert_eq!(g.random_index, cursor + 1);
        assert_eq!(g.corp.discard[0].uid, expected);
        assert!(g.piece(source).unwrap().rezzed);
        assert!(g.observe(Runner, &[]).unwrap().corp.discard[0].id.is_none());
    }

    #[test]
    fn random_rez_trash_reserves_a_separate_hq_card_and_survives_the_printed_pick() {
        use crate::Occurrence;

        let mut g = table();
        play(&mut g, "hacktivist_meeting");
        g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
        let source = install(&mut g, "plutus");
        g.piece_mut(source).unwrap().rezzed = false;
        let print = g.piece(source).unwrap().id;
        let cost = print.card().cost.unwrap();
        g.corp.hand.truncate(4);
        let private = g.corp.hand.pop().unwrap();
        let hidden = private.uid;
        let revealed: Vec<_> = g.corp.hand.iter().map(|p| p.uid).collect();
        let balance = g.corp.credits;
        assert!(g.rez_minimum(print, cost).is_err());
        assert!(g.begin_rez(source, cost).is_err());
        assert_eq!(g.corp.credits, balance);
        g.corp.hand.push(private);
        assert_eq!(g.rez_minimum(print, cost), Ok(cost));
        g.begin_rez(source, cost).unwrap();
        g.settle().unwrap();
        assert_eq!(g.corp.credits, balance - cost);
        g.apply(Action::Select(revealed[0])).unwrap();
        assert!(!g.piece(source).unwrap().rezzed);
        let mut resumed = restore(&g);
        for game in [&mut g, &mut resumed] {
            game.apply(Action::Select(revealed[1])).unwrap();
            game.begin_recording();
            game.apply(Action::Select(revealed[2])).unwrap();
            assert_eq!(game.corp.credits, balance - cost);
            assert!(game.corp.hand.is_empty());
            assert_eq!(
                game.corp.identity.power, 1,
                "all four losses are one payment"
            );
            assert!(game.piece(source).unwrap().rezzed);
            let events: Vec<_> = game
                .activity()
                .events
                .iter()
                .filter_map(|e| match e.fact {
                    Occurrence::Trash { card, faceup, .. } => Some((card.uid, faceup)),
                    Occurrence::Rezzed { card, .. } => Some((card.uid, true)),
                    _ => None,
                })
                .collect();
            assert_eq!(
                events,
                [
                    (revealed[0], true),
                    (revealed[1], true),
                    (revealed[2], true),
                    (hidden, false),
                    (source, true)
                ]
            );
            let corp = view(game, Corp, &[]);
            assert_eq!(corp["corp"]["discard"][3]["id"], "hedge_fund");
            let seen = game.observe(Runner, &[]).unwrap();
            let archives = &seen.corp.discard;
            assert!(archives[..3].iter().all(|card| card.id.is_some()));
            assert!(archives[3].facedown_in_archives);
            assert_eq!((archives[3].id, archives[3].seen_id), (None, None));
        }
        assert_eq!(g.activity(), resumed.activity());
    }

    #[test]
    fn degree_mill_shuffles_both_payments_before_the_first_uninstall_offer() {
        let mut g = table();
        let member = install(&mut g, "muertos_gang_member");
        let other = install(&mut g, "buzzsaw");
        let wall = install(&mut g, "ice_wall");
        g.piece_mut(wall).unwrap().rezzed = false;
        g.corp.deck[0].id = id("degree_mill").unwrap();
        let agenda = g.corp.deck[0].uid;
        g.apply(Action::Run("rd".into())).unwrap();
        let steal = Action::Encounter(crate::run::Choice::Steal);
        for _ in 0..32 {
            if g.actions().contains(&steal) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        g.apply(steal).unwrap();
        g.apply(Action::Select(member)).unwrap();
        let mut older = g.clone();
        assert!(matches!(
            older.queue.pop(),
            Some(crate::effects::Task::CostObservers(_))
        ));
        let before = g.random_index;
        for mut picked in [g.clone(), restore(&g), restore(&older)] {
            picked.begin_recording();
            picked.apply(Action::Select(other)).unwrap();
            assert!(
                picked.actions().contains(&Action::Select(wall)),
                "{:?}",
                picked.actions()
            );
            assert!(picked.runner.scored.is_empty());
            assert!(picked.rig.is_empty());
            assert!(
                [member, other]
                    .iter()
                    .all(|uid| picked.runner.deck.iter().any(|p| p.uid == *uid))
            );
            assert_eq!(
                picked
                    .activity()
                    .events
                    .iter()
                    .filter(|event| matches!(
                        event.fact,
                        crate::Occurrence::Shuffled { side: Runner, .. }
                    ))
                    .count(),
                1
            );
            let cursor = picked.random_index;
            assert!(cursor > before);
            let mut done = restore(&picked);
            done.apply(Action::Select(wall)).unwrap();
            assert_eq!(done.runner.scored[0].uid, agenda);
            assert_eq!(done.random_index, cursor);
            assert!(done.piece(wall).unwrap().rezzed);
        }
    }

    fn forfeit_rez(root: &str, identity: &str, agenda: &str) -> (Game, Uid, Uid, Uid) {
        let mut g = table();
        g.corp.identity.id = id(identity).unwrap();
        g.corp.credits = 12;
        let mut card = g.corp.deck.pop().unwrap();
        card.id = id(agenda).unwrap();
        let payment = card.uid;
        g.enter_score_area(card, Corp, false).unwrap();
        play(&mut g, "hacktivist_meeting");
        let source = install(&mut g, root);
        g.piece_mut(source).unwrap().rezzed = false;
        let mut remote = crate::Server::new("remote1".into());
        remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
        g.servers.push(remote);
        let wall = install(&mut g, "ice_wall");
        install(&mut g, "ice_wall");
        (g, source, payment, wall)
    }

    #[test]
    fn the_first_forfeit_reaction_sees_the_full_rez_payment_but_no_reveal() {
        for root in ["corporate_town", "plutus"] {
            let (initial, source, agenda, wall) = forfeit_rez(
                root,
                "jemison_astronautics_sacrifice_audacity_success",
                "project_atlas",
            );
            let price = initial.piece(source).unwrap().id.card().cost.unwrap();
            let credits = initial.corp.credits - price;
            let hand = initial.corp.hand.len() - 1;
            let cursor = initial.random_index + 1;
            for (manual, record) in [(true, false), (true, true), (false, false), (false, true)] {
                let mut g = initial.clone();
                g.manual_windows = [manual; 2];
                if record {
                    g.begin_recording();
                }
                g.begin_rez(source, price).unwrap();
                if root == "plutus" {
                    g.apply(Action::Answer(true)).unwrap();
                }
                g.apply(Action::Select(agenda)).unwrap();
                assert!(g.actions().contains(&Action::Select(wall)));
                assert_eq!(g.corp.points, 0);
                assert_eq!(g.corp.credits, credits);
                assert_eq!(g.corp.hand.len(), hand);
                assert_eq!(g.random_index, cursor);
                assert!(!g.piece(source).unwrap().rezzed);
                let peer = view(&g, Runner, &[]);
                assert_eq!(
                    peer["corp"]["discard"][0],
                    serde_json::json!({
                        "uid": g.handle(&g.corp.discard[0])
                    })
                );
                assert_eq!(view(&g, Corp, &[])["corp"]["discard"][0]["facedown"], true);
                let mut reopened = restore(&g);
                for next in [&mut g, &mut reopened] {
                    if record {
                        next.begin_recording();
                    }
                    next.apply(Action::Select(wall)).unwrap();
                    assert_eq!(next.piece(wall).unwrap().advancement, 3);
                    assert!(next.piece(source).unwrap().rezzed);
                    assert_eq!(next.corp.credits, credits);
                    assert_eq!(next.corp.hand.len(), hand);
                    assert_eq!(next.random_index, cursor);
                }
            }
        }
    }

    #[test]
    fn biawak_forfeit_and_credit_split_commit_at_the_same_checkpoint() {
        for manual in [false, true] {
            let (mut g, ice, agenda, wall) = forfeit_rez(
                "biawak",
                "jemison_astronautics_sacrifice_audacity_success",
                "project_atlas",
            );
            let bank = if manual {
                g.manual_funding[Corp as usize] = true;
                let uid = install(&mut g, "the_root");
                g.piece_mut(uid).unwrap().credits = 3;
                Some(uid)
            } else {
                None
            };
            g.begin_rez(ice, 14).unwrap();
            g.apply(Action::Select(agenda)).unwrap();
            if bank.is_some() {
                assert_eq!(g.corp.credits, 12);
                assert_eq!(g.corp.points, 2);
                g = restore(&g);
                g.apply(Action::Funding(1)).unwrap();
            }
            let pool = if let Some(bank) = bank {
                assert_eq!(g.piece(bank).unwrap().credits, 2);
                9
            } else {
                8
            };
            assert_eq!(g.corp.credits, pool);
            assert_eq!(g.corp.points, 0);
            assert!(!g.piece(ice).unwrap().rezzed);
            assert!(g.actions().contains(&Action::Select(wall)));
            let mut g = restore(&g);
            g.apply(Action::Select(wall)).unwrap();
            assert_eq!(g.piece(wall).unwrap().advancement, 3);
            assert_eq!(g.corp.credits, pool);
            assert!(g.piece(ice).unwrap().rezzed);
        }
    }

    #[test]
    fn ordering_forfeit_and_hq_observers_holds_reveal_until_both_are_done() {
        let (mut g, source, agenda, _) =
            forfeit_rez("plutus", "au_co_the_gold_standard_in_clones", "greenmail");
        let credits = g.corp.credits;
        let identity = g.corp.identity.uid;
        g.begin_rez(source, 0).unwrap();
        g.apply(Action::Answer(true)).unwrap();
        g.apply(Action::Select(agenda)).unwrap();
        assert_eq!(g.trigger_order(), [agenda, identity]);
        assert_eq!(g.corp.identity.power, 0);
        assert_eq!(g.corp.credits, credits);
        assert!(!g.piece(source).unwrap().rezzed);
        for first in [agenda, identity] {
            let mut next = restore(&g);
            next.apply(Action::Select(first)).unwrap();
            assert_eq!(next.corp.credits, credits + 4);
            assert_eq!(next.corp.identity.power, 1);
            assert!(next.piece(source).unwrap().rezzed);
        }
    }

    #[test]
    fn a_reinstall_during_forfeit_does_not_inherit_the_paid_rez() {
        let (mut g, source, agenda, wall) = forfeit_rez(
            "corporate_town",
            "jemison_astronautics_sacrifice_audacity_success",
            "project_atlas",
        );
        let price = g.piece(source).unwrap().id.card().cost.unwrap();
        g.begin_rez(source, price).unwrap();
        g.apply(Action::Select(agenda)).unwrap();
        let credits = g.corp.credits;
        let mut copy = g.server_mut("remote1").unwrap().root.pop().unwrap();
        g.begin_corp_installation(&mut copy);
        g.server_mut("remote1").unwrap().root.push(copy);
        let mut g = restore(&g);
        g.apply(Action::Select(wall)).unwrap();
        assert!(!g.piece(source).unwrap().rezzed);
        assert_eq!(g.corp.credits, credits);
    }

    #[test]
    fn a_legacy_reveal_waiting_above_paid_credits_still_owes_its_private_cost() {
        let (mut g, source, _, _) = forfeit_rez(
            "corporate_town",
            "jemison_astronautics_sacrifice_audacity_success",
            "project_atlas",
        );
        let price = g.piece(source).unwrap().id.card().cost.unwrap();
        g.corp.credits -= price;
        let credits = g.corp.credits;
        let hand = g.corp.hand.len();
        let cursor = g.random_index;
        // Old callers stored an unbound quote and the unpaid random component.
        g.queue.push(crate::effects::Task::RevealPaid {
            source,
            paid: price,
            quote: Box::default(),
            random_trash: true,
        });
        let mut g = restore(&g);
        g.settle().unwrap();
        assert!(g.piece(source).unwrap().rezzed);
        assert_eq!(g.corp.credits, credits);
        assert_eq!(g.corp.hand.len(), hand - 1);
        assert_eq!(g.random_index, cursor + 1);
        assert!(g.observe(Runner, &[]).unwrap().corp.discard[0].id.is_none());
    }

    #[test]
    fn two_hq_taxes_for_one_resource_trash_are_paid_together() {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.runner.identity.id = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        g.corp.identity.id = id("au_co_the_gold_standard_in_clones").unwrap();
        g.corp.clicks = 3;
        g.corp.points = 3;
        g.runner.tags = 1;
        let target = install(&mut g, "manuel_lattes_de_moura");
        let charge = Action::trash(target);
        assert_eq!(g.action_terms(&charge).trash_from_hq(), Some(2));
        let hand = g.corp.hand.len();
        let credits = g.corp.credits;
        let first = g.corp.hand[0].uid;
        let second = g.corp.hand[1].uid;
        g.apply(charge).unwrap();
        g.apply(Action::Select(first)).unwrap();
        assert_eq!(g.corp.hand.len(), hand);
        assert_eq!(g.corp.identity.power, 0);
        let mut g = restore(&g);
        assert!(!g.actions().contains(&Action::Select(first)));
        assert!(!g.actions().contains(&Action::Answer(false)));
        g.apply(Action::Select(second)).unwrap();
        assert_eq!(g.corp.hand.len(), hand - 2);
        assert_eq!(g.corp.identity.power, 1);
        assert_eq!(g.corp.credits, credits - 2);
        assert_eq!(g.corp.clicks, 2);
        assert!(g.runner.discard.iter().any(|p| p.uid == target));
    }

    #[test]
    fn random_rez_cost_stays_private_when_the_rezzed_card_is_later_trashed() {
        use crate::{Occurrence, observation::HqChange};

        let mut g = table();
        play(&mut g, "hacktivist_meeting");
        let asset = install(&mut g, "pad_campaign");
        g.piece_mut(asset).unwrap().rezzed = false;
        g.corp.hand.truncate(1);
        let payment = g.corp.hand[0].uid;
        let handle = g.uid(payment);
        g.begin_recording();
        g.begin_rez(asset, 0).unwrap();
        g.settle().unwrap();
        assert!(g.piece(asset).unwrap().rezzed);
        assert_ne!(g.uid(payment), handle);

        // Losing an installed, rezzed copy as a cost remains public.
        g.trash_corp_cost(asset).unwrap();
        g.settle().unwrap();
        let trashed: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                Occurrence::Trash {
                    card,
                    by: Some(Corp),
                    faceup,
                    ..
                } => Some((card.uid, faceup)),
                _ => None,
            })
            .collect();
        assert_eq!(trashed, [(payment, false), (asset, true)]);

        for game in [&g, &restore(&g)] {
            let corp = view(game, Corp, &[]);
            let archives = &corp["corp"]["discard"];
            assert_eq!(archives[0]["id"], "hedge_fund");
            assert_eq!(archives[0]["facedown"], true);
            assert_eq!(archives[1]["id"], "pad_campaign");

            let seen = game.observe(Runner, &[]).unwrap();
            assert!(matches!(
                seen.hq_changes.recent.last(),
                Some((_, HqChange::Unknown))
            ));
            let [hidden, public] = seen.corp.discard.as_slice() else {
                panic!("expected both payments in Archives");
            };
            assert!(hidden.facedown_in_archives);
            assert_eq!((hidden.id, hidden.seen_id), (None, None));
            assert_eq!(public.id, Some(id("pad_campaign").unwrap()));
        }
    }

    #[test]
    fn a_converted_agenda_can_be_selected_without_reactivating_its_previous_text() {
        let mut g = table();
        let mut card = g.corp.hand.pop().unwrap();
        let target = card.uid;
        card.id = id("director_haas").unwrap();
        card.faceup = true;
        card.score_value = Some(2);
        g.add_to_score_area(card, Runner, false).unwrap();
        play(&mut g, "media_blitz");
        g.apply(Action::Select(target)).unwrap();
        let g = restore(&g);
        assert_eq!(g.corp_clicks(), 3);
        assert_eq!(g.runner.points, 2);
        assert!(g.copied_agenda().is_none());
        for side in [Runner, Corp] {
            assert_eq!(
                view(&g, side, &[])["choices"][0]["valueMessage"]["args"]["0"],
                "Director Haas"
            );
        }
    }

    #[test]
    fn a_current_copies_the_selected_text_until_it_leaves_play() {
        let mut g = table();
        let mut card = g.corp.hand.pop().unwrap();
        let uid = card.uid;
        card.id = id("mandatory_upgrades").unwrap();
        card.faceup = true;
        g.runner.scored.push(card);
        let current = play(&mut g, "media_blitz");
        g.apply(Action::Select(uid)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.corp_clicks(), 4);
        assert_eq!(g.piece(current).unwrap().id, id("media_blitz").unwrap());
        for side in [Runner, Corp] {
            assert_eq!(
                view(&g, side, &[])["choices"][0]["valueMessage"]["args"]["0"],
                "Mandatory Upgrades"
            );
        }
        g.expire_current(Corp).unwrap();
        assert_eq!(g.corp_clicks(), 3);
        assert!(
            g.corp
                .discard
                .iter()
                .any(|p| p.uid == current && p.id == id("media_blitz").unwrap())
        );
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
    fn an_expiring_identity_blank_can_change_either_goal_or_both_at_once() {
        use crate::GameResult::{Draw, Won};
        for (identity, power, restored_goal) in [
            ("harmony_medtech_biomedical_pioneer", 0, [6, 6]),
            ("issuaq_adaptics_sustaining_diversity", 1, [6, 7]),
        ] {
            let mut g = table();
            g.goal = 7;
            g.corp.identity.id = id(identity).unwrap();
            g.corp.identity.power = power;
            play(&mut g, "employee_strike");
            for side in [Corp, Runner] {
                assert_eq!(g.goal_and_modifier(side).0, 7);
                assert!(g.goal_and_modifier(side).1.is_none());
            }
            for (corp, runner, expected) in [
                (5, 5, None),
                (6, 5, Some(Won(Corp))),
                (5, 6, (restored_goal[1] == 6).then_some(Won(Runner))),
                (
                    6,
                    6,
                    Some(if restored_goal[1] == 6 {
                        Draw
                    } else {
                        Won(Corp)
                    }),
                ),
            ] {
                let mut branch = g.clone();
                branch.corp.points = corp;
                branch.runner.points = runner;
                branch.settle().unwrap();
                assert!(!branch.is_finished());
                let mut branch = restore(&branch);
                branch.expire_current(Runner).unwrap();
                branch.settle().unwrap();
                assert_eq!(
                    [Corp, Runner].map(|side| branch.goal_for(side)),
                    restored_goal
                );
                assert_eq!(branch.result(), expected);
            }
        }
    }

    #[test]
    fn blanking_a_live_score_penalty_can_win_without_an_agenda_moving() {
        let mut g = table();
        g.goal = 7;
        let board = install(&mut g, "the_board");
        g.piece_mut(board).unwrap().rezzed = false;
        g.activate(board, 0).unwrap();
        for _ in 0..2 {
            let mut agenda = g.corp.deck.pop().unwrap();
            agenda.id = id("vanity_project").unwrap();
            agenda.faceup = true;
            g.add_to_score_area(agenda, Runner, false).unwrap();
        }
        assert_eq!(g.runner.points, 6);
        assert!(!g.is_finished());
        let mut g = restore(&g);
        play(&mut g, "rumor_mill");
        assert!(g.suppressed(board));
        assert_eq!(g.runner.scored.len(), 2);
        assert_eq!(g.runner.points, 8);
        assert_eq!(g.winner, Some(Runner));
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
        use crate::run::BoostDuration::{Immediate, Run};
        assert_eq!(g.pump_duration(first), Run);
        assert_eq!(g.pump_duration(other), Run);
        boost(&mut g, first, 2);
        let mut g = restore(&g);
        assert_eq!(g.pump_duration(first), Run);
        assert_eq!(g.pump_duration(other), Immediate);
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
