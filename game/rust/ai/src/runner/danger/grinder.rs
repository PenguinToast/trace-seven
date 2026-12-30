//! Pressure from scoring costs and unavoidable access hits. Only the
//! published opposing list and the Runner's own board authorize estimates.
use super::*;
use crate::prizes::SiteTax;
use crate::runner::access::TrashHits;
use trace7_rules::cards::{Event, effects};

impl Seat<'_> {
    /// The installed-only reaction spends a turn limit shared by copies.
    /// Each active observer, including the one removed, sees the trash.
    pub(crate) fn observer_trash_hit(id: PrintId, first_installed: bool) -> usize {
        let mut hits = TrashHits::default();
        hits.observe(id, first_installed);
        hits.points as usize
    }

    pub(in crate::runner) fn trash_observers(&self, installed: bool) -> TrashHits {
        let mut hits = TrashHits::default();
        for p in self.view.servers.iter().flat_map(|s| &s.root) {
            if p.rezzed
                && !p.suppressed
                && let Some(id) = p.id
            {
                hits.observe(id, installed && !p.used.first().copied().unwrap_or(false));
            }
        }
        hits
    }

    pub(crate) fn trash_hits(&self, installed: bool) -> usize {
        self.trash_observers(installed).points as usize
    }

    pub(crate) fn anti_retaliation(&self, card: &Seen, installed: bool, grip: i64) -> Option<i64> {
        let (hits, _) = self.trash_loss(card, installed, self.credits);
        self.observed_trash(card, installed, grip, hits)
    }

    pub(crate) fn observed_trash(
        &self,
        card: &Seen,
        installed: bool,
        grip: i64,
        hits: i64,
    ) -> Option<i64> {
        if self.level != ARCHITECT || self.finale() {
            // Finale collection can draw before damage. That branch
            // quotes the same observers with its own grip at resolution.
            return None;
        }
        if hits > grip && !self.flatline_blocked() {
            return Some(-60);
        }
        self.opponent?;
        (installed && self.activated_hit(card).is_some()
            || Self::observer_trash_hit(card.print()?, !installed || hits == 0 || hits < grip) > 0)
            .then_some(145)
    }

    /// The tag and damage defenses share the same remaining draws.
    /// Account for a draw restriction before paying a voluntary cost.
    pub(crate) fn exposed_after_steal(&self, cards: usize, clicks: i64, cash: i64) -> bool {
        if self.level != ARCHITECT || self.flatline_blocked() {
            return false;
        }
        self.net_uncovered(cards as i64, cash, clicks)
            && !self.net_uncovered(self.hand.len() as i64, self.credits, self.clicks)
    }

    pub(in crate::runner) fn net_uncovered(&self, grip: i64, money: i64, left: i64) -> bool {
        self.recovery_risk(grip, money, left, 0, |s, hand| {
            if s.net_exposed(hand, true) { 1. } else { 0. }
        }) > 0.
    }

    pub(in crate::runner) fn agenda_host_card(d: &Definition) -> bool {
        d.abilities
            .iter()
            .any(|a| a.effects().contains(&Effect::CollectHostedAgenda))
    }

    pub(crate) fn empty_agenda_host(&self) -> bool {
        self.rig().any(|p| {
            !p.suppressed
                && p.stored_count == 0
                && p.hosted.is_empty()
                && rules(p).is_some_and(Self::agenda_host_card)
        })
    }

    pub(in crate::runner) fn host_value(&self) -> i64 {
        let Some(list) = self.opponent else { return 0 };
        let agenda = list.keys().any(|p| p.card().kind == Kind::Agenda);
        let cost = list
            .keys()
            .filter_map(|p| definition(*p))
            .any(|d| crate::prizes::steal_cards(d) > 0 || d.steal_fee > 0 || d.steal_clicks > 0);
        let server_tax = self
            .view
            .servers
            .iter()
            .any(|s| SiteTax::active(s) != SiteTax::default());
        if agenda && (cost || server_tax) { 1 } else { 0 }
    }

    fn central_trap(&self, site: AccessSite) -> i64 {
        let Some(list) = self.opponent else { return 0 };
        list.keys()
            .filter(|p| self.memory.knowledge.copies(Some(list), **p) > 0)
            .filter_map(|p| definition(*p))
            .map(|d| d.access_damage(site, self.view.corp.credits, 0))
            .max()
            .unwrap_or_default()
    }

    pub(crate) fn virus_access(&self, site: AccessSite, top: Option<PrintId>, amount: i64) -> i64 {
        if self.level != ARCHITECT || amount <= 0 {
            return amount;
        }
        let hit = self.central_trap(site);
        if hit == 0 {
            return amount;
        }
        let grip = self.hand.len() as i64;
        if let Some(id) = top.filter(|p| p.card().kind == Kind::Agenda) {
            let tax = SiteTax::active(self.server("rd"));
            let fee = definition(id).map_or(0, crate::prizes::steal_cards) + tax.net + tax.grip;
            if fee > 0 && grip >= fee && grip < fee + hit && !self.empty_agenda_host() {
                return -amount;
            }
        }
        if amount > grip - hit + i64::from(self.clicks > 0) {
            -amount
        } else {
            amount
        }
    }

    pub(crate) fn choose_additional(&self, n: i64) -> i64 {
        let Some(source) = self.view.focus.as_ref().and_then(|p| p.id) else {
            return n;
        };
        for event in [Event::RdAccessCount, Event::HqAccessCount] {
            if crate::runner::central::grows_access(source, event) {
                return if event == Event::RdAccessCount {
                    self.virus_access(AccessSite::Rd, self.memory.knowledge.top(), n)
                } else {
                    self.virus_access(AccessSite::Other, None, n)
                };
            }
        }
        n
    }
}

impl Seat<'_> {
    /// Reserve the approach click when a central unlocks a server about
    /// to score. A required success is stricter than a required attempt.
    fn central_to_open(&self, site: &Server) -> Option<usize> {
        let open = self
            .view
            .corp
            .active_identity
            .and_then(definition)
            .is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::CentralRunBeforeRemote))
            });
        let success = site
            .root
            .iter()
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(|p| p.id)
            .any(|id| {
                definition(id)
                    .is_some_and(|d| d.modifiers.iter().any(|m| matches!(m, Modifier::NoRunHere)))
                    && effects(id, Event::SuccessfulHq).any(|e| matches!(e, Effect::TrashSelf))
            });
        if !open && !success {
            return None;
        }
        let offered = |name: &str| {
            self.view
                .offers
                .iter()
                .position(|o| o.kind == OfferKind::Run && o.server.as_deref() == Some(name))
        };
        if let Some(i) = offered(&site.id) {
            return Some(i);
        }
        if self.clicks < 2 {
            return None;
        }
        let lethal = |name: &str| {
            self.lethal_pass(
                self.server(name)
                    .ice
                    .iter()
                    .filter(|p| p.rezzed)
                    .map(crate::tolls::layer_damage)
                    .sum(),
            )
        };
        if success {
            return offered("hq").filter(|_| !lethal("hq"));
        }
        ["archives", "hq", "rd"]
            .into_iter()
            // A mere attempt can satisfy this restriction. Prefer a
            // safe lane, even if a cheaper one has a lethal pass.
            .filter_map(|id| Some(((lethal(id), self.server(id).ice.len()), offered(id)?)))
            .min_by_key(|&(n, _)| n)
            .map(|(_, i)| i)
    }

    /// Pressure through damage servers with a visible, reachable target.
    /// Recurring trash credits cannot pay a fee to enter access.
    pub(in crate::runner) fn central_pressure(&self) -> Option<usize> {
        self.pressure(false)
    }

    pub(super) fn pressure(&self, activated_only: bool) -> Option<usize> {
        use crate::runner::access::Funding;
        if self.level != ARCHITECT || self.opponent.is_none() || self.view.phase != "action" {
            return None;
        }
        let offered = |name: &str| {
            self.view
                .offers
                .iter()
                .position(|o| o.kind == OfferKind::Run && o.server.as_deref() == Some(name))
        };
        let c = &self.view.corp;
        for site in self
            .view
            .servers
            .iter()
            .filter(|s| s.id.starts_with("remote") && s.ice.is_empty())
        {
            if activated_only
                && !matches!(site.root.as_slice(), [p] if self.activated_hit(p).is_some())
            {
                continue;
            }
            if !activated_only
                && site
                    .root
                    .iter()
                    .any(|p| !p.rezzed && p.counters.advancement >= 2)
                && let Some(i) = self.central_to_open(site)
            {
                return Some(i);
            }
            let Some(i) = offered(&site.id) else {
                continue;
            };
            let run = &self.view.offers[i];
            let Some(funds) = self.open_arrival(site, run) else {
                continue;
            };
            let cash = funds.cash;
            for p in site
                .root
                .iter()
                .filter(|p| !p.suppressed && (p.rezzed || activated_only))
            {
                if self
                    .anti_retaliation(p, true, funds.cards)
                    .is_none_or(|n| n <= 0)
                {
                    continue;
                }
                if let Some(after) = self.purchase(p, true, true, funds) {
                    if self.safe_removal(site, run, p, funds, after) {
                        return Some(i);
                    }
                    continue;
                }
                if !activated_only {
                    continue;
                }
                // Quote the actual access using all eligible balances, then
                // reserve the launch click and the cards needed at access.
                let Some(price) = p.print().and_then(|id| self.trash_price(p, id, true)) else {
                    continue;
                };
                let quote = Funding {
                    cash: price,
                    ..funds
                };
                let Some(after) = self.purchase(p, true, true, quote) else {
                    continue;
                };
                let short = price - after.cash - cash;
                if self.clicks >= 2
                    && let Some((_, next)) = self.earn(crate::runner::planning::Spend {
                        credits: self.credits + short,
                        clicks: 1,
                        cards: funds.cards,
                    })
                {
                    return Some(next);
                }
            }
        }
        if activated_only {
            return None;
        }
        let tax = self
            .server("rd")
            .ice
            .iter()
            .any(|p| p.rezzed && crate::tolls::layer_damage(p) > 0);
        if c.hand_size > 0
            && self.server("hq").ice.is_empty()
            && tax
            && self.central_trap(AccessSite::Other) > 0
        {
            return offered("hq");
        }
        None
    }
}
