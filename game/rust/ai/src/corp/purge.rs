//! Estimate what removing counters prevents on the next turn. An answer
//! that regrows in time still belongs to the Runner's projected rig.
use super::*;
use defense::Guard;
use trace7_rules::cards::{
    CorpEffect, Event, RunnerEffect, effects,
    orders::{Rule, modes::ModeId},
};

fn payout(p: &Seen, counters: i64) -> i64 {
    let rate = p
        .live_text()
        .and_then(|d| {
            d.abilities
                .iter()
                .filter_map(crate::income::virus_sale_rate)
                .max()
        })
        .unwrap_or(0);
    rate * counters
}

pub(super) fn purge_upgrade(d: &Definition) -> bool {
    // A damage trap can turn the rez into a lethal hit. Keep that
    // decision in the access and purge-window forecasts.
    offers_purge(d) && d.rezzed_damage().is_none()
}

fn offers_purge(d: &Definition) -> bool {
    d.abilities
        .iter()
        .any(|ability| matches!(ability.effects(), [Effect::Corp(CorpEffect::Purge)]))
}

fn trashed_by_purge(p: &Seen) -> bool {
    !p.suppressed
        && p.id
            .is_some_and(|id| effects(id, Event::Purged).any(|e| matches!(e, Effect::TrashSelf)))
}

pub(super) fn purgeable_lock(p: &Seen) -> bool {
    p.live_text()
        .is_some_and(|d| d.modifiers.contains(&Modifier::BlockFastScore))
        && trashed_by_purge(p)
}

impl Seat<'_> {
    pub(super) fn local_purge(&self, site: &Server, rez: bool) -> i64 {
        if self.rig().any(|p| {
            p.counters.virus - self.virus_stock(p, true) >= 2
                || purgeable_lock(p)
                    && (self.hand.iter().any(agenda)
                        || self
                            .view
                            .servers
                            .iter()
                            .any(|s| s.root_contents().any(agenda)))
        }) {
            120
        } else if rez
            && self
                .view
                .run
                .as_ref()
                .is_some_and(|run| run.server == site.id)
        {
            // Rez on the run, but save the single-use purge until counters
            // or a scoring lock justify trashing the upgrade.
            80
        } else {
            0
        }
    }
}

impl Seat<'_> {
    fn purge_cash(&self) -> i64 {
        self.rig()
            .map(|p| payout(p, p.counters.virus - self.virus_stock(p, true)))
            .sum()
    }
    fn purge_income(&self) -> i64 {
        self.view
            .corp
            .scored
            .iter()
            .filter(|p| !p.suppressed && p.used.first() != Some(&true))
            .filter_map(|p| p.id)
            .flat_map(|id| effects(id, Event::Purged))
            .filter_map(|e| match e {
                Effect::Gain(n) => Some(i64::from(n)),
                _ => None,
            })
            .sum()
    }
    fn purge_loss(&self) -> i64 {
        let bill = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .flat_map(|id| effects(id, Event::Purged))
            .filter_map(|e| match e {
                Effect::TrashRandomHq { count, .. } => Some(i64::from(count)),
                _ => None,
            })
            .sum::<i64>();
        bill.min(self.hand.len() as i64) * if self.hand.iter().any(agenda) { 5 } else { 2 }
    }
    /// Price the same public route before and after a basic purge. It
    /// changes counters and purge-sensitive attachments, never the
    /// Runner's ability to allocate grip, power or disposable programs.
    pub(super) fn after_purge<T>(
        &self,
        site: &Server,
        recovery: i64,
        evaluate: impl FnOnce(&Seat<'_>) -> T,
    ) -> T {
        let mut changes = crate::runner::position::Balances::default();
        for p in self.rig() {
            if trashed_by_purge(p) {
                changes.remove(p);
            } else {
                let left = self.recovered_viruses(p, recovery);
                if left != p.counters.virus {
                    changes.change(p).virus = left;
                }
            }
        }
        self.with_counters(&changes, &site.id, evaluate)
    }

    fn purged_guard(&self, site: &Server, recovery: i64) -> Guard {
        self.after_purge(site, recovery, |next| {
            next.guard(next.server(&site.id), self.credits)
        })
    }
    pub(super) fn can_enter(&self, site: &Server, wall: Guard, purged: bool) -> bool {
        let entry = wall.entry.visits(1, true, true);
        !wall.stop
            && wall.passages().any(|(clicks, cost)| {
                let available = 3 - clicks - entry.clicks;
                if available < 0 {
                    return false;
                }
                let bank = self.contest_funds(available, purged) - entry.credits;
                bank >= 0 && cost <= (bank + self.run_funding(site)) as f64
            })
    }
    pub(super) fn purge_hq(&self) -> Option<i64> {
        if !self.hand.iter().any(|p| {
            p.id.and_then(|id| crate::prizes::prize(id, false))
                .is_some_and(|n| near_win(&self.view.runner, n as i64))
        }) {
            return None;
        }
        if !self.resets_rig() {
            return Some(0);
        }
        let hq = self.server("hq");
        let before = self.guard(hq, self.credits);
        if !self.can_enter(hq, before, false) {
            return Some(0);
        }
        // Three setup clicks before the threatened breach.
        let cleared = self.purged_guard(hq, 3);
        if self.can_enter(hq, cleared, true) {
            return Some(0);
        }
        Some(86)
    }

    /// A permanent closure is better than repeating the same purge on
    /// every turn. Include the installation tax as well as the rez.
    pub(super) fn cover_instead_of_purge(&self, ranks: &[f64]) -> Option<usize> {
        if self.opponent.is_none() || self.view.corp.discard.iter().any(agenda) {
            return None;
        }
        let hq = self.purge_hq() == Some(86) || self.purge_access("hq").is_some();
        let rd = self.purge_access("rd").is_some();
        // Preserve resets that cover both threats at once.
        let site = match (hq, rd) {
            (true, false) => self.server("hq"),
            (false, true) => self.server("rd"),
            _ => return None,
        };
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.kind != OfferKind::Play
                    || a.server.as_deref() != Some(site.id.as_str())
                    || !legal(a)
                    || !printed(a).is_some_and(|c| c.kind == Kind::Ice)
                {
                    return None;
                }
                let ice = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
                let funds = self.credits - cost(a);
                if funds < defense::fee(ice) {
                    return None;
                }
                let wall = self.coverage_after(site, funds, Some(ice)).mandatory_cost();
                let stop = !self.can_enter(site, wall, false);
                (stop || self.slows_regrowth(site, wall)).then_some((i, stop))
            })
            .rev()
            .max_by(|&(i, a), &(j, b)| a.cmp(&b).then_with(|| ranks[i].total_cmp(&ranks[j])))
            .map(|(i, _)| i)
    }

    fn reopens_remote(&self) -> bool {
        if self.view.corp.deck < 2
            || !self.hand.iter().any(agenda)
            || self
                .memory
                .last_purge
                .is_some_and(|t| t + 1 == self.view.turn)
        {
            return false;
        }
        let mut opens = false;
        for room in self.view.servers.iter().filter(|s| {
            remote(s)
                && !s.ice.is_empty()
                && !s
                    .root_contents()
                    .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Asset))
        }) {
            let before = self.guard(room, self.credits);
            if before.stop || before.tax >= 1.3 {
                return false;
            }
            // A full Runner turn after purging, then up to three more
            // setup clicks once the agenda is installed.
            let after = self.purged_guard(room, 7);
            opens |= after.stop || after.tax >= 5.;
        }
        opens
    }
    fn resets_rig(&self) -> bool {
        self.rig()
            .any(|p| p.counters.virus > self.virus_stock(p, true) || trashed_by_purge(p))
    }
    pub(crate) fn purge(&self) -> i64 {
        if self
            .view
            .servers
            .iter()
            .any(|s| s.root_contents().any(agenda))
            || self.purge_loss() > 0
        {
            return 0;
        }
        let reset = self.resets_rig();
        if reset && self.level > APPRENTICE && self.reopens_remote() {
            return 85;
        }
        if self.level != ARCHITECT {
            return 0;
        }
        let income = self.purge_income();
        if income >= 4 && self.credits < 8 {
            return 75;
        }
        if !reset {
            return 0;
        }
        if self.opponent.is_none() {
            let count =
                self.central_access_width("rd", false) - self.central_access_width("rd", true);
            return match count {
                4.. if self.view.mission.is_none() => 106,
                3.. => 76,
                _ => 0,
            };
        }
        if let Some(score) = self.purge_multiaccess() {
            return score;
        }
        if let Some(score) = self.purge_hq() {
            return score;
        }
        let cash = self
            .purge_cash()
            .min((10 - self.view.runner.credits).max(0));
        if cash >= 5 && self.credits >= 4 && self.hand.iter().filter(agenda).count() < 3 {
            (cash * 10 - 5).min(76)
        } else {
            0
        }
    }
}

impl Seat<'_> {
    // Re-evaluate after every click and every paid action. All estimates
    // use the remaining registration, never the order of an unknown R&D.
    pub(super) fn prepare_purge(&self) -> Option<usize> {
        self.purge_plan().map(|(i, _)| i)
    }
    pub(super) fn purge_plan(&self) -> Option<(usize, f64)> {
        use trace7_rules::cards::ability::Cost;
        if self.opponent.is_none()
            || !self.view.active.is_corp()
            // The actual width check below includes shared and protected
            // counters. No individual program needs to hold four.
            || !self.rig().any(|p| p.counters.virus > 0)
            || self.view.servers.iter().any(|s| s.root_contents().any(agenda))
            || self.hand.iter().any(agenda)
            || self.purge_loss() > 0
            || self
                .memory
                .knowledge
                .top()
                .is_some_and(|p| p.card().kind == Kind::Agenda)
        {
            return None;
        }
        let taken = self.view.corp.distinct_actions;
        let bonus = taken.is_some_and(|p| p.count == 2);
        let candidates = &self.view.offers;
        let index = match self.view.phase {
            "choice"
                if self.clicks >= 2
                    && taken.is_some()
                    && self.view.focus.as_ref().and_then(|p| p.id)
                        == self.view.corp.active_identity =>
            {
                candidates
                    .iter()
                    .position(|a| a.mode.as_deref() == Some("action"))?
            }
            "response" | "action" if self.clicks >= 3 => {
                candidates.iter().position(|a| a.kind == OfferKind::Purge)?
            }
            "response" | "action" if self.clicks == 2 || self.clicks == 1 && bonus => {
                let can_play = self.clicks > 1 || !taken.is_some_and(|p| p.operation);
                candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| {
                        if !legal(a) {
                            return false;
                        }
                        let Some(d) = rules(*a) else {
                            return false;
                        };
                        match a.kind {
                            OfferKind::Ability | OfferKind::Rez => d.abilities.iter().any(|b| {
                                matches!((b.cost, b.effects()),
                                (Cost::ClickAndTrash(1), [Effect::GainClicks(n)]) if *n >= 2)
                            }),
                            OfferKind::Play if can_play => {
                                matches!(d.play,[Effect::GainClicks(n)] if *n >= 2)
                            }
                            _ => false,
                        }
                    })
                    .min_by_key(|(_, a)| cost(a))
                    .map(|(i, _)| i)?
            }
            _ => return None,
        };
        let rd = self.server("rd");
        let before = self
            .central_access_width("rd", false)
            .min(self.view.corp.deck);
        let after = self.central_access_width("rd", true);
        if before - after < 4 {
            return None;
        }
        let risk = self.rd_risk(before as usize)?.1;
        let reset = self.rd_risk(after as usize)?.1;
        let current = self.central_odds(rd, self.guard(rd, self.credits), None)?.1;
        if risk < 0.5 || current - reset < 0.2 {
            return None;
        }
        let cash = self.credits
            + (self.clicks - 1).max(0)
            + i64::from(bonus && !taken.is_some_and(|p| p.install));
        let bank = cash - rd.ice.len() as i64;
        if self
            .hand
            .iter()
            .filter(|p| printed(*p).is_some_and(|f| f.kind == Kind::Ice))
            .any(|p| {
                if defense::fee(p) > bank {
                    return false;
                }
                let defense = self.coverage_after(rd, bank, Some(p));
                defense.stop
                    || self
                        .central_odds(rd, defense, Some(p))
                        .is_some_and(|(_, protected)| protected - reset < 0.2)
            })
        {
            return None;
        }
        Some((index, current - reset))
    }
    fn threatened_rez(&self) -> i64 {
        self.view.servers.iter().flat_map(|s| &s.ice).filter(|ice| ice.rezzed)
            .filter(|ice| ice.hosted.iter().filter(|p| !p.suppressed).any(|p| {
                let Some(id) = p.id else { return false };
                let growth = effects(id, Event::TurnStarted).filter_map(|e|
                    if let Effect::AddVirus(n) = e { Some(i64::from(n)) } else {None}
                ).sum::<i64>();
                effects(id, Event::TurnStarted).any(|e| matches!(e,
                    Effect::Runner(RunnerEffect::DerezHostAt(n)) if self.counted_viruses(p, false) + growth >= i64::from(n)))
            })).filter_map(|ice| printed(ice)?.cost.map(i64::from)).max().unwrap_or(0)
    }

    pub(super) fn purge_ability(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT || self.view.active.is_corp() || !offers_purge(rules(a)?) {
            return None;
        }
        let cash = self.purge_cash();
        let protection = match self.view.window {
            Some("response") if self.view.runner.clicks > 0 && cash > 0 => 0,
            Some("start-window") => self.threatened_rez(),
            Some("initiation" | "approach-server") => 0,
            _ => return Some(0),
        };
        if self.view.window == Some("start-window") && protection == 0 {
            return Some(0);
        }
        let fee = cost(a);
        let income = self.purge_income();
        let benefit = cash.min((10 - self.view.runner.credits).max(0)) + protection + income
            - self.purge_loss();
        if benefit < 2 || benefit < fee + 2 && protection <= fee {
            return Some(0);
        }
        if fee > 0
            && self.view.servers.iter().any(|s| {
                let risk = match s.id.as_str() {
                    "hq" => self.hand.iter().any(agenda),
                    "rd" => self
                        .rd_risk(self.installed_accesses("rd") as usize)
                        .is_some_and(|(p, _)| p > 0.),
                    _ => s.root_contents().any(agenda),
                };
                if !risk || s.ice.is_empty() {
                    return false;
                }
                let guard = self.guard(s, self.credits);
                guard.paid > self.credits - fee + income && (guard.stop || guard.tax >= 3.)
            })
        {
            return Some(0);
        }
        Some(180)
    }

    pub(crate) fn useful_free_purge(&self) -> bool {
        self.purge_loss() == 0
            && (self.purge_income() > 0
                || self
                    .rig()
                    .any(|p| p.counters.virus > self.virus_stock(p, true) || purgeable_lock(p)))
    }

    pub(super) fn clear_one(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT {
            return None;
        }
        match a.kind {
            OfferKind::Play if matches!(rules(a)?.order_rule,Some(Rule::Modes(menu)) if menu.benefit(ModeId::RemoveVirus).is_some()) =>
                {}
            OfferKind::Choice if a.mode.as_deref() == Some(ModeId::RemoveVirus.name()) => {}
            OfferKind::Choice | OfferKind::Select
                if a.pick_purpose == Some(PickPurpose::RemoveVirus) =>
            {
                let card = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())?;
                return Some(payout(card, card.counters.virus) * 10);
            }
            OfferKind::Choice if a.pick_purpose == Some(PickPurpose::Purge) => {
                let yes = self.useful_free_purge();
                return Some(if a.answer == Some(yes) { 120 } else { 0 });
            }
            _ => return None,
        }
        let best = self
            .rig()
            .map(|p| payout(p, p.counters.virus))
            .max()
            .unwrap_or(0);
        (best >= 3).then_some((best + 3).min(10) * 10)
    }
}
