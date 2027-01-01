//! Installation during an encounter can change subsequent access or
//! the return trip. Keep only moves of public physical copies. A hidden
//! install alternative cannot establish a forced line.
use super::*;
#[cfg(test)]
mod tests;
use crate::prizes::SiteTax;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Destination<'a> {
    Archives,
    Root(&'a str),
    New,
}
#[derive(Clone, Copy)]
pub(super) struct Shift<'a> {
    card: &'a Seen,
    to: Destination<'a>,
}

fn restriction(id: PrintId) -> bool {
    let p = Seen {
        id: Some(id),
        ..Default::default()
    };
    access_trace::restriction(&p).is_some() || SiteTax::from_print(id) != SiteTax::default()
}

impl Seat<'_> {
    pub(crate) fn installation_risk(&self, row: &Row) -> Option<i64> {
        let from = row.effect.install_from.as_deref()?;
        if row.effect.ice_only.is_some() || self.level != ARCHITECT {
            return None;
        }
        let archives = matches!(from, "archives" | "hqArchives");
        if archives
            && self
                .view
                .corp
                .discard
                .iter()
                .filter_map(|p| p.id)
                .any(|id| restriction(id) || crate::tolls::approach_toll(id).is_some())
        {
            return Some(64);
        }
        None
    }

    /// An installation can change the breach after the approach quote.
    /// Certify the finish only against every available Corp response.
    pub(in crate::runner) fn installation_finish(
        &self,
        site: &Server,
        via: Option<PrintId>,
    ) -> Option<bool> {
        if !installs_during_passage(site)
            || !self.visible_win(site)
            || site.ice.iter().any(|p| !p.rezzed)
        {
            return None;
        }
        Some(Route::launch(self, site, via).is_some_and(|route| route.scores()))
    }

    pub(in crate::runner) fn returning_upgrade(&self) -> Option<usize> {
        let v = self.view;
        if self.opponent.is_none() || v.phase != "action" || v.run.is_some() {
            return None;
        }
        let mut reserve = false;
        for (slot, offer) in v
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Run)
        {
            let site = self.server(offer.server.as_deref()?);
            let Some(scores) = self.installation_finish(site, None) else {
                continue;
            };
            if scores {
                return Some(slot);
            }
            reserve = true;
        }
        reserve
            .then(|| v.offers.iter().position(|a| a.kind == OfferKind::Credit))
            .flatten()
    }
}

impl<'a> Route<'a> {
    fn location(&self, p: &Seen) -> Option<Destination<'a>> {
        self.moved
            .iter()
            .rev()
            .find(|change| change.card.uid == p.uid)
            .map(|change| change.to)
    }
    fn discards(&self) -> impl Iterator<Item = &'a Seen> + '_ {
        self.actor
            .view
            .corp
            .discard
            .iter()
            .filter(|p| self.location(p).is_none_or(|d| d == Destination::Archives))
            .chain(
                self.actor
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .filter(|p| self.location(p) == Some(Destination::Archives)),
            )
    }

    fn local_cards(&self) -> impl Iterator<Item = (&'a Seen, bool)> + '_ {
        self.site
            .root_contents()
            .filter(|p| self.location(p).is_none())
            .map(|p| (p, p.rezzed))
            .chain(
                self.moved
                    .iter()
                    .enumerate()
                    .filter(|(i, shift)| {
                        shift.to == Destination::Root(&self.site.id)
                            && !self.moved[*i + 1..]
                                .iter()
                                .any(|m| m.card.uid == shift.card.uid)
                    })
                    .map(|(_, m)| (m.card, false)),
            )
    }

    fn unknown_install(&self, from: &str) -> bool {
        let corp = &self.actor.view.corp;
        let hidden = match from {
            "archives" => false,
            "hqArchives" | "hq" => self.left.hq > 0,
            name if name.starts_with("rd") => corp.deck > 0,
            _ => true,
        };
        hidden
            && self.actor.opponent.is_none_or(|list| {
                list.keys().any(|&id| {
                    matches!(id.card().kind, Kind::Upgrade | Kind::Agenda | Kind::Asset)
                        && self.actor.memory.knowledge.copies(Some(list), id) > 0
                        && (id.card().kind != Kind::Upgrade
                            || i64::from(id.card().cost.unwrap_or_default()) <= self.left.corp)
                })
            })
    }

    /// All known placements of a revealed upgrade. The selected copy
    /// leaves Archives on every install, including installs elsewhere.
    pub(super) fn restoration(&self, ice: &Seen) -> Option<Vec<Self>> {
        if self.actor.opponent.is_none() || ice.suppressed || ice.subs.is_empty() {
            return None;
        }
        let mut archive = None;
        for row in ice.subs.iter().filter(|r| !r.fired && !r.broken) {
            if row.effect.ice_only.is_some() {
                return None;
            }
            let from = row.effect.install_from.as_deref()?;
            if self.unknown_install(from) {
                return Some(vec![]);
            }
            if matches!(from, "archives" | "hqArchives") {
                if archive.is_some() {
                    return Some(vec![]);
                }
                archive = Some(row.effect.install_required);
            }
        }
        let mut out = vec![];
        if archive.is_some() {
            let mut unique = Vec::new();
            for p in self.discards() {
                let Some(id) = p.id.filter(|_| !p.facedown_in_archives) else {
                    return Some(vec![]);
                };
                if id.card().kind == Kind::Operation || unique.contains(&id) {
                    continue;
                }
                if id.card().kind != Kind::Upgrade || !restriction(id) {
                    return Some(vec![]);
                }
                unique.push(id);
                for to in self
                    .actor
                    .view
                    .servers
                    .iter()
                    .map(|s| Destination::Root(&s.id))
                    .chain([Destination::New])
                {
                    let mut branch = self.clone();
                    branch.moved.push(Shift { card: p, to });
                    out.push(branch);
                }
            }
        }
        if archive != Some(true) || out.is_empty() {
            out.push(self.clone());
        }
        Some(out)
    }

    fn can_steal(&self) -> bool {
        let mut cash = self.left.cash + self.left.temporary;
        let mut corp = self.left.corp;
        let mut tax = SiteTax::default();
        let mut agenda = None;
        for (p, rezzed) in self.local_cards() {
            let Some(id) = p
                .print()
                .or_else(|| self.actor.memory.knowledge.known_root(&p.uid))
            else {
                continue;
            };
            if id.card().kind == Kind::Agenda {
                agenda = Some(prize::Agenda::installed(id, p));
                continue;
            }
            let cost = if rezzed {
                0
            } else {
                i64::from(id.card().cost.unwrap_or(0))
            };
            if p.suppressed || cost > corp || !restriction(id) {
                continue;
            }
            corp -= cost;
            tax.add(id);
            if let Some(base) = access_trace::restriction(p) {
                cash -= (base + corp + self.actor.corp_trace_accounts()
                    - self.actor.view.runner.link
                    - self.actor.trace_accounts())
                .max(0);
            }
        }
        agenda
            .and_then(|goal| self.actor.return_steal(self.site, goal, tax))
            .is_some_and(|fee| {
                fee.credits <= cash && fee.cards <= self.left.hand && fee.clicks <= self.left.clicks
            })
    }

    fn scores(&self) -> bool {
        if self.stopped {
            return false;
        }
        if self.ahead == 0 {
            return self.can_steal()
                || (self.left.clicks > 0
                    && self
                        .local_cards()
                        .filter(|(card, rez)| *rez && access_trace::restriction(card).is_some())
                        .any(|(card, _)| {
                            self.after_trashing(card).is_some_and(|next| next.scores())
                        }));
        }
        let lines = self.step(None);
        !lines.is_empty() && lines.iter().all(|r| r.scores())
    }

    /// The Runner may trash the trace source on a first visit to enable
    /// a second. Price the reply before counting the second steal.
    pub(in crate::runner) fn after_trashing(&self, p: &'a Seen) -> Option<Self> {
        if !self.local_cards().any(|(card, _)| card.uid == p.uid) {
            return None;
        }
        let mut branch = self.clone();
        if !branch.pay(self.actor.trash_price(p, p.id?, true)?) {
            return None;
        }
        branch.moved.push(Shift {
            card: p,
            to: Destination::Archives,
        });
        branch.retry()
    }
}
