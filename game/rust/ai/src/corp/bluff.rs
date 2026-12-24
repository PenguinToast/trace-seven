//! The Corp can disguise a short agenda among newly installed assets.
//! Decide the slot once from private HQ ordering, before the hand changes.
use super::*;
use trace7_rules::observation::RunEvent;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Bluff {
    pub(super) turn: Option<u32>,
    pub(super) slot: usize,
    disguised: bool,
    pub(super) failed: bool,
}

impl Bluff {
    pub(crate) fn from_checkpoint(
        turn: Option<u32>,
        slot: Option<u8>,
        disguised: bool,
        failed: bool,
    ) -> Self {
        let slot = slot.filter(|&i| i < 3);
        Self {
            turn: slot.and(turn),
            slot: usize::from(slot.unwrap_or_default()),
            disguised,
            failed,
        }
    }

    pub(super) fn slot(&self) -> usize {
        self.slot
    }

    pub(crate) fn observe(&mut self, v: &Observation) {
        if !v.side.is_corp() || self.turn == Some(v.turn) {
            return;
        }
        if self.disguised && !v.servers.iter().any(|s| s.root.iter().any(agenda)) {
            self.failed = true;
        }
        self.disguised = false;
        let hq = &v.hand;
        let letters: usize = hq
            .iter()
            .flat_map(|p| p.id)
            .flat_map(|id| id.name().bytes())
            .map(usize::from)
            .sum();
        self.slot =
            (v.turn as usize + letters + hq.iter().position(agenda).unwrap_or_default()) % 3;
        self.turn = Some(v.turn);
    }

    pub(crate) fn remember(&mut self, offer: &Offer, own: Option<&List>) {
        if offer.kind == "score" {
            self.disguised = false;
        } else if offer.kind == "play"
            && offer.server.as_deref() == Some("new")
            && agenda(offer)
            && own.is_some_and(|list| defense::IceProfile::classify(list).swarm)
        {
            self.disguised = true;
        }
    }
}

pub(super) fn fresh_remote(site: &Server) -> bool {
    remote(site)
        && site.ice.is_empty()
        && matches!(site.root.as_slice(),[p] if p.installed_this_turn && !p.rezzed && p.counters.advancement == 0)
}

impl Seat<'_> {
    fn checked_remotes(&self, count: usize) -> bool {
        self.view
            .run_events
            .iter()
            .filter(|e| matches!(e, RunEvent::Outcome { server, success: true, .. } if server.starts_with("remote")))
            .take(count)
            .count() == count
    }

    /// Use the last click to install a short agenda after a real asset
    /// survived a turn in an unprotected remote. Price the attempt below
    /// a protected score and stop when the Runner starts checking remotes.
    pub(super) fn quiet_install(&self, action: &Offer, site: &Server) -> Option<i64> {
        if self.level != ARCHITECT
            || !self.practice
            || self.view.phase != "action"
            || self.view.corp.deck == 0
            || self.clicks != 1
            || action.server.as_deref() != Some("new")
            || !site.ice.is_empty()
            || self.memory.bluff.failed
            || !self.view.runner.stolen_from.is_empty()
            || self.checked_remotes(1)
            || self
                .view
                .servers
                .iter()
                .any(|room| room.root.iter().any(agenda))
        {
            return None;
        }
        let p = self
            .hand
            .iter()
            .find(|p| action.card.as_ref() == Some(&p.uid))?;
        let id = p.id?;
        let text = definition(id)?;
        let finish = schedule::Advances::finishing(left(p), self.delayed_advances());
        let cash = self.credits - cost(action);
        if finish.actions > 3
            || cash < finish.actions
            || text.requirement.is_some()
            || text.scoring.is_some_and(|r| r.cost_restriction.is_some())
            || text.modifiers.contains(&Modifier::InstallFaceup)
            || near_win(&self.view.runner, prizes::prize(id, false)? as i64)
        {
            return None;
        }
        let passed_up_asset = self.view.servers.iter().any(|s| {
            remote(s)
                && s.ice.is_empty()
                && s.root.iter().any(|p| {
                    !p.installed_this_turn && printed(p).is_some_and(|f| f.kind == Kind::Asset)
                })
        });
        if !passed_up_asset
            || !self
                .own?
                .iter()
                .any(|(id, n)| *n > 0 && id.card().kind == Kind::Asset)
        {
            return None;
        }
        // Holding the scoring package leaves this click free. Count a
        // legal credit or installed payout without spending either card
        // or relying on an asset surviving another Runner turn.
        let gain = self
            .view
            .offers
            .iter()
            .filter(|a| matches!(a.kind, "credit" | "ability"))
            .map(|a| self.cash_gain(a))
            .max()
            .unwrap_or_default()
            .max(0);
        if !self.blocks_same_turn_score(p) && self.fast_from_hand(p, self.credits + gain) {
            return None;
        }
        Some(74)
    }

    fn available_cover(&self, id: PrintId) -> bool {
        id.card().kind == Kind::Asset
            && !(id.card().unique
                && self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .any(|p| p.id == Some(id)))
    }

    fn concealed_agenda(&self, piece: &Seen, bonus: i64) -> bool {
        agenda(piece)
            && left(piece) <= 3 + bonus
            && printed(piece).is_some_and(|f| {
                !near_win(&self.view.runner, i64::from(f.points.unwrap_or_default()))
            })
    }

    /// Use the private hand and already committed installations. In a
    /// response window the same plan can keep an asset concealed even
    /// though installation actions aren't offered there.
    pub(super) fn can_conceal(&self) -> bool {
        let prior = &self.memory.bluff;
        if self.level != ARCHITECT || prior.failed || !self.ice_profile().swarm {
            return false;
        }
        if prior.disguised {
            return true;
        }
        let available = self
            .hand
            .iter()
            .filter_map(|p| p.id)
            .filter(|&id| self.available_cover(id))
            .count();
        let facedown = self.view.servers.iter().filter(|s| fresh_remote(s)).count();
        if self.clicks < 1 || facedown + (self.clicks as usize - 1).min(available) < 2 {
            return false;
        }
        let r = &self.view.runner;
        if self.checked_remotes(2)
            && r.hand_size >= 2
            && r.tags == 0
            && !self.view.corp.scored.iter().filter_map(rules).any(|d| {
                d.ai.iter()
                    .any(|h| matches!(h, Hint::ForfeitToDenyClicks(2..)))
            })
        {
            return false;
        }
        let actionable = self
            .hand
            .iter()
            .chain(self.view.servers.iter().flat_map(|s| s.root.iter()));
        if self.ice_profile().lethal
            && (self
                .hand
                .iter()
                .filter_map(rules)
                .any(agenda_filter::setup_for_damage)
                || actionable
                    .clone()
                    .filter_map(rules)
                    .any(|d| recycle::capacity(d).is_some()))
        {
            return false;
        }
        if actionable.into_iter().any(|p| {
            printed(p).is_some_and(|f| f.kind == Kind::Upgrade)
                && score::local_placement(p, true).is_some()
        }) {
            return false;
        }
        let bonus = self.delayed_advances();
        self.hand.iter().any(|p| self.concealed_agenda(p, bonus))
    }

    /// A disguise competes with other purchases. In particular, after the
    /// first decoy leaves HQ the remaining cards can need protection.
    pub(super) fn disguise_value(&self, offer: &Offer) -> Option<f64> {
        if offer.kind != "play" || offer.server.as_deref() != Some("new") || !legal(offer) {
            return None;
        }
        if self.available_cover(offer.id?) {
            return Some(9.75);
        }
        if !agenda(offer)
            || self.view.servers.iter().filter(|s| fresh_remote(s)).count()
                < self.memory.bluff.slot()
        {
            return None;
        }
        let target = self
            .hand
            .iter()
            .find(|p| Some(&p.uid) == offer.card.as_ref())?;
        if !self.concealed_agenda(target, self.delayed_advances()) {
            return None;
        }
        if self.opponent.is_some() {
            let hq = self.server("hq");
            let (_, risk) = self.central_odds(hq, self.guard(hq, self.credits), Some(target))?;
            if risk - self.central_exposure_risk() >= 0.2 {
                return None;
            }
        }
        Some(11.)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        corp::tests::office::{Office, pool},
        tests::pilot::registered,
    };

    #[test]
    fn race_another_remote_only_after_the_runner_passed_up_an_asset() {
        let mut t = Office::standard();
        t.game.corp.clicks = 1;
        t.game.corp.credits = 10;
        t.own = pool(&[
            ("nico_campaign", 3),
            ("project_atlas", 3),
            ("hedge_fund", 8),
            ("scorched_earth", 2),
        ]);
        for _ in 0..3 {
            t.add("project_atlas");
        }
        for _ in 0..2 {
            t.add("scorched_earth");
        }
        let asset = t.put("nico_campaign", "new");
        assert_ne!(t.pick().server.as_deref(), Some("new"));
        t.next_turn();
        t.game.corp.clicks = 1;
        let mut v = t.observe();
        let tries = |v: &crate::Observation| {
            let choice = crate::decide(v, &t.memory, t.context()).unwrap();
            v.offers[choice.index].server.as_deref() == Some("new")
        };
        v.runner.points = v.runner.goal - 2;
        assert!(!tries(&v));
        v.runner.points = 0;
        v.run_events.push(super::RunEvent::Outcome {
            server: t.site(asset),
            success: true,
            stopped_by_ice: false,
        });
        assert!(!tries(&v));
        // With no evidence of remote theft, get the short agenda out of
        // flooded HQ. An uncontested turn should finish the score.
        assert_eq!(t.act().server.as_deref(), Some("new"));
        t.next_turn();
        t.turn(3);
        assert_eq!(t.game.corp.points, 2);
    }

    #[test]
    fn bank_the_last_credit_instead_of_exposing_a_fast_score() {
        let mut t = Office::standard();
        t.identity("haas_bioroid_precision_design");
        t.own = registered("spar-hb");
        t.live("nico_campaign", "new");
        t.put("ansel_1_0", "hq");
        t.put("bran_1_0", "hq");
        t.rig("abaasy");
        t.rig("begemot");
        t.game.runner.credits = 13;
        t.game.corp.points = 1;
        t.next_turn();
        t.game.corp.clicks = 1;
        t.game.corp.credits = 5;
        let prize = t.add("project_ingatan");
        t.add("nanomanagement");
        t.add("send_a_message");
        t.add("send_a_message");
        let bluff = |t: &Office| {
            let v = t.observe();
            let seat = crate::Seat::new(&v, &t.memory, t.context());
            let offer = v
                .offers
                .iter()
                .find(|a| a.card == t.handle(prize) && a.server.as_deref() == Some("new"))
                .unwrap();
            seat.quiet_install(offer, seat.server("new"))
        };
        assert!(bluff(&t).is_some());
        t.game.corp.credits = 6;
        assert!(bluff(&t).is_none());
        assert_eq!(t.act().kind, "credit");
        assert!(t.in_hq(prize));
        t.next_turn();
        t.turn(3);
        assert!(t.scored(prize));
    }

    #[test]
    fn after_the_first_decoy_defending_a_thin_hq_can_beat_completing_the_disguise() {
        let mut t = Office::standard();
        t.identity("ob_superheavy_logistics_extract_export_excel");
        t.game.runner.identity.id = trace7_rules::id("topan_ormas_leader").unwrap();
        t.game.runner.credits = 5;
        t.game.corp.credits = 5;
        t.game.goal = 7;
        t.opponent = registered("adv-anarch");
        t.own = pool(&[
            ("slash_and_burn_agriculture", 3),
            ("azef_protocol", 2),
            ("the_basalt_spire", 3),
            ("spin_doctor", 3),
            ("anthill_excavation_contract", 3),
            ("wall_to_wall", 2),
            ("regolith_mining_license", 2),
            ("hedge_fund", 2),
            ("measured_response", 3),
            ("event_horizon", 3),
            ("envelopment", 2),
            ("maskirovka", 3),
        ]);
        for _ in 0..5 {
            t.add("sure_gamble");
        }
        t.add("anthill_excavation_contract");
        t.add("hedge_fund");
        let decoy = t.add("spin_doctor");
        let defense = t.add("event_horizon");
        t.add("slash_and_burn_agriculture");
        let before = t.observe();
        t.memory.bluff.observe(&before);
        assert_eq!(t.memory.bluff.slot(), 2);
        let agenda = t.copy("azef_protocol");
        t.game.corp.hand.push(agenda);
        let handle = t.handle(decoy);
        assert_eq!(t.act().card, handle);
        let layer = t.handle(defense);
        let protect = t.act();
        assert_eq!(protect.card, layer);
        assert_eq!(protect.server.as_deref(), Some("hq"));
        assert_eq!(t.memory.bluff.slot(), 2);
        assert!(!t.piece(decoy).rezzed);
    }
}
