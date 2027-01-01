//! Distinguish a win-threatening HQ access from mere pressure. Some
//! assets can recycle only facedown agendas, so reserve space for them
//! before choosing how many additional copies to move from HQ.
use super::*;
use trace7_rules::cards::economy::rez_draws;

impl Seat<'_> {
    pub(super) fn rescue_from_hq(&self, capacity: u8) -> Vec<&str> {
        let waiting = self
            .view
            .corp
            .discard
            .iter()
            .filter(|p| p.facedown_in_archives && agenda(*p))
            .count();
        let slots = usize::from(capacity).saturating_sub(waiting);
        let draws = self.installed_accesses("hq").max(1.) as usize;
        let mut risk = self.hq_risk(None, draws).1;
        if slots == 0 || risk == 0. {
            return Vec::new();
        }
        let mut prizes: Vec<_> = self
            .hand
            .iter()
            .filter_map(|p| Some((p.uid.as_str(), crate::prizes::prize(p.id?, false)?)))
            .collect();
        prizes.sort_by_key(|(_, points)| std::cmp::Reverse(*points));
        let mut hidden = Vec::new();
        let mut count = 0;
        for (id, _) in prizes.into_iter().take(slots) {
            hidden.push(id);
            let after = self.hq_risk_without(&hidden, draws).win;
            if after < risk {
                count = hidden.len();
                risk = after;
                if risk == 0. {
                    break;
                }
            }
        }
        hidden.truncate(count);
        hidden
    }

    fn needed_in_archives(&self) -> bool {
        let discard = &self.view.corp.discard;
        if !discard.iter().any(agenda) {
            return false;
        }
        if self.hand.iter().any(|card| self.recover_next_turn(card)) {
            return true;
        }
        let extra = discard
            .iter()
            .filter(|p| p.facedown_in_archives && agenda(*p))
            .count() as i64;
        let roots = || self.view.servers.iter().flat_map(|s| s.root_contents());
        let pool = roots()
            .filter_map(|p| p.live_text())
            .filter_map(recycle::capacity)
            .max()
            .unwrap_or_default();
        let usable = extra.min(i64::from(pool));
        usable > 0
            && self
                .hand
                .iter()
                .filter(agenda)
                .any(|target| left(target) > 2 && left(target) <= 2 + usable)
    }

    /// Until the final approach the Runner can still jack out. Revealing
    /// or consuming the asset earlier can give away the whole bluff.
    fn approached_asset(&self, a: &Offer) -> bool {
        self.view.run.as_ref().is_some_and(|run| {
            run.phase == "approach-server"
                && self
                    .server(&run.server)
                    .root_contents()
                    .any(|p| a.card.as_ref() == Some(&p.uid))
        })
    }

    pub(super) fn recycle_priority(&self, a: &Offer, slots: usize) -> Option<i64> {
        let c = &self.view.corp;
        if c.discard.is_empty() {
            return None;
        }
        let now = self.approached_asset(a);
        let agendas = c.discard.iter().filter(agenda).count();
        if !now && c.deck > 4 && agendas == 0 {
            return None;
        }
        // Against repeatable milling, keep enough recycling slots for
        // later prizes unless this asset or Archives is under attack.
        if !now
            && c.deck > 4
            && agendas < slots
            && !self
                .view
                .run
                .as_ref()
                .is_some_and(|r| r.server == "archives")
            && self.opponent.is_some_and(|list| {
                list.keys().any(|id| {
                    definition(*id).is_some_and(|d| {
                        d.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
                    })
                })
            })
        {
            return Some(0);
        }
        Some(170)
    }

    pub(super) fn archive_response(&self, a: &Offer) -> Option<i64> {
        if !matches!(a.kind, OfferKind::Ability | OfferKind::Rez) || self.level != ARCHITECT {
            return None;
        }
        let d = rules(a)?;
        let rez = a.kind == OfferKind::Rez;
        let c = &self.view.corp;
        if let Some(cap) = recycle::capacity(d) {
            if let Some(run) = &self.view.run {
                if run.phase != "approach-server" {
                    return Some(0);
                }
                if rez
                    && self
                        .view
                        .servers
                        .iter()
                        .flat_map(|s| s.root_contents())
                        .any(|p| p.rezzed && !p.suppressed && p.id == a.id)
                {
                    return Some(0);
                }
                let protect = match run.server.as_str() {
                    "hq" => !self.rescue_from_hq(cap).is_empty(),
                    "archives" => c
                        .discard
                        .iter()
                        .any(|p| p.facedown_in_archives && agenda(p)),
                    _ => false,
                };
                return Some(if protect { 190 } else { 0 });
            }
            if self.view.active.is_corp() && self.view.phase == "response" {
                for target in self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| s.root_contents())
                    .filter(agenda)
                {
                    if left(target) > 0 && self.recycling_plan(target, cap).total() >= left(target)
                    {
                        return Some(190);
                    }
                }
            }
            return None;
        }
        let slots = research::recycler(d)?;
        let waiting = c.discard.iter().any(agenda);
        if !rez && waiting && self.view.run.is_none() && self.needed_in_archives() {
            return Some(0);
        }
        if rez {
            let draws = rez_draws(a.id?) as i64;
            if c.deck == draws && c.discard.is_empty() {
                return Some(0);
            }
            if let Some(run) = &self.view.run {
                return Some(
                    if (run.phase == "approach-server" && run.server == "archives" && waiting)
                        || self.approached_asset(a)
                    {
                        160
                    } else {
                        0
                    },
                );
            }
            if draws > 0
                && self.view.active.is_corp()
                && self.clicks > 0
                && matches!(self.view.phase, "response" | "action")
            {
                if self.can_conceal()
                    && self.view.servers.iter().any(|s| {
                        bluff::fresh_remote(s)
                            && s.root_contents().any(|p| a.card.as_ref() == Some(&p.uid))
                    })
                {
                    return Some(0);
                }
                let overflow = self.hand.len() as i64 + draws - c.limit;
                if self.opponent.is_some() && cost(a) == 0 {
                    if self.exposes_top(draws as usize) {
                        return Some(0);
                    }
                    if c.deck > draws + 2
                        && overflow < self.clicks
                        && (overflow <= 0 || self.hand.iter().filter(agenda).count() < slots)
                    {
                        return Some(150);
                    }
                }
                if overflow <= 0 {
                    return Some(90);
                }
            }
            if self.view.active.is_corp()
                && self.clicks > 0
                && self.view.phase == "response"
                && !self
                    .view
                    .servers
                    .iter()
                    .any(|s| s.root_contents().any(agenda))
                && self.hand.iter().filter(agenda).count() > slots
            {
                return Some(if !waiting && c.deck > draws + 4 {
                    75
                } else {
                    0
                });
            }
        }
        None
    }

    /// A cap on remote servers can leave an occupied room as the only
    /// place to stage a prize. Check the actual install offer, not a
    /// speculative empty room, then clear its recycler if it is safe.
    pub(super) fn limited_install(&self) -> Option<usize> {
        if self.opponent.is_none()
            || self.clicks == 0
            || !self
                .view
                .corp
                .identity
                .and_then(definition)?
                .modifiers
                .contains(&Modifier::RemoteLimit(1))
        {
            return None;
        }
        let room = self.view.servers.iter().find(|s| remote(s))?;
        // A vacant slot already participates in ordinary development.
        // Overriding that menu with the largest printed prize can stage
        // a long agenda too late and expose it to a second Runner turn.
        if !room
            .root_slots()
            .iter()
            .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Asset))
            || !self.guard(room, self.credits).stop
        {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.kind == OfferKind::Play
                    && a.server.as_deref() == Some(&room.id)
                    && agenda(*a)
                    && legal(a)
            })
            .filter_map(|(i, a)| {
                let rank = self.agenda_install(a, printed(a)?, room);
                (rank > 0).then_some((i, rank))
            })
            .max_by_key(|&(i, rank)| (rank, std::cmp::Reverse(i)))
            .map(|(i, _)| i)
    }

    /// Before installing over a recycler, take any cost-free shuffle
    /// that can replace the cards drawn on rez. Otherwise just install.
    pub(super) fn clear_recycler(&self, action: usize) -> Option<usize> {
        let a = self.view.offers.get(action)?;
        let c = &self.view.corp;
        if self.opponent.is_none()
            || a.kind != OfferKind::Play
            || !agenda(a)
            || c.discard.is_empty()
        {
            return None;
        }
        let room = self.server(a.server.as_deref()?);
        let asset = room
            .root_contents()
            .find(|p| p.live_text().and_then(research::recycler).is_some())?;
        let (ability, slots) = rules(asset)?.archive_recovery()?;
        if self.needed_in_archives() {
            return None;
        }
        if asset.rezzed {
            // A different ability on this copy can consume a click
            // required by the score. Match the free shuffle exactly.
            return self.view.offers.iter().position(|a| {
                a.kind == OfferKind::Ability
                    && a.card.as_ref() == Some(&asset.uid)
                    && a.ability_id == Some(ability.id)
                    && a.click_cost == 0
                    && cost(a) == 0
                    && legal(a)
            });
        }
        let draw = rez_draws(asset.id?);
        if draw == 0 {
            return None;
        }
        let i = self.offer(OfferKind::Rez, asset)?;
        (cost(&self.view.offers[i]) == 0
            && c.deck >= draw as i64
            && usize::from(slots).min(c.discard.len()) >= draw)
            .then_some(i)
    }
}
