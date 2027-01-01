//! Price an access from the information visible to the acting seat.
//! Reaching the card and stealing it are different commitments. A forecast
//! for the whole route covers both. Declining the theft cannot undo the
//! cost of entering the access.
use super::*;
use planning::Spend;
use prizes::SiteTax;

/// One actual or hypothesized agenda. Never reconstruct a specific
/// card's counters from the number of cards sharing its server.
#[derive(Clone, Copy)]
pub(super) struct Agenda {
    pub id: PrintId,
    pub place: AccessSite,
    pub advancement: i64,
    pub suppressed: bool,
}

impl Agenda {
    pub(super) fn installed(id: PrintId, card: &Seen) -> Self {
        Self {
            id,
            place: AccessSite::Installed,
            advancement: card.counters.advancement,
            suppressed: card.suppressed,
        }
    }

    pub(super) fn pile(id: PrintId, site: &Server) -> Self {
        Self {
            id,
            place: AccessSite::pile(&site.id),
            advancement: 0,
            suppressed: false,
        }
    }

    pub(super) fn entry(self, seat: &Seat<'_>, site: &Server) -> Spend {
        let hit = if self.suppressed {
            0
        } else {
            seat.single_access_damage(self.id, self.place, self.advancement)
        };
        let installed = self.place == AccessSite::Installed;
        Spend {
            credits: if installed {
                seat.root_entry_fee(site)
            } else {
                0
            },
            cards: if installed {
                hit + seat.faceup_damage(site)
            } else {
                hit
            },
            ..Default::default()
        }
    }

    /// An unseen card in a pile has no installed counters. In a remote
    /// use the identified slot or the one slot this hypothesis can occupy.
    pub(super) fn candidate(seat: &Seat<'_>, site: &Server, id: PrintId) -> Self {
        if !site.id.starts_with("remote") {
            return Self::pile(id, site);
        }
        let known = |p: &Seen| {
            p.print()
                .or_else(|| seat.memory.knowledge.known_root(&p.uid))
        };
        let slot = site
            .root_contents()
            .find(|p| known(p) == Some(id))
            .or_else(|| {
                let mut hidden = site.root_contents().filter(|p| known(p).is_none());
                let p = hidden.next()?;
                hidden.next().is_none().then_some(p)
            });
        match slot {
            Some(p) => Self::installed(id, p),
            None => Self {
                id,
                place: AccessSite::Installed,
                advancement: 0,
                suppressed: false,
            },
        }
    }
}

/// Count every steal for score modifiers. Only a steal subject to the
/// current identity's limit competes for its once-per-turn allowance.
/// Already completed real steals are accounted for by the seat's limits.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Steals {
    pub count: i64,
    limited: bool,
}

impl Steals {
    pub(super) fn one(seat: &Seat<'_>, archives: bool) -> Self {
        Self {
            count: 1,
            limited: seat.steal_once(archives),
        }
    }

    pub(super) fn combine(self, other: Self) -> Option<Self> {
        (!(self.limited && other.limited)).then_some(Self {
            count: self.count + other.count,
            limited: self.limited || other.limited,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Quote {
    pub entry: Spend,
    pub steal: Spend,
    pub points: i64,
    pub claims: Steals,
    pub contested: bool,
}

impl Quote {
    pub(super) fn total(self) -> Spend {
        Spend {
            credits: self.entry.credits + self.steal.credits,
            ..self.after_reveal()
        }
    }

    /// The remote access fee has already been paid at the hosting offer.
    pub(super) fn after_reveal(self) -> Spend {
        Spend {
            cards: self.entry.cards + self.steal.cards,
            ..self.steal
        }
    }
}

/// Combined spending for visible candidates, including any contested
/// points. A zero-point agenda can still have a price and use a steal.
#[derive(Clone, Copy, Default)]
pub(super) struct Prize {
    pub claims: Steals,
    pub points: i64,
    pub contested: i64,
    pub spend: Spend,
}

impl Prize {
    pub(super) fn single(quote: Quote) -> Self {
        Self {
            claims: quote.claims,
            points: quote.points,
            contested: if quote.contested { quote.points } else { 0 },
            spend: quote.total(),
        }
    }

    fn include(&mut self, other: Self) {
        if let Some(claims) = self.claims.combine(other.claims) {
            self.claims = claims;
            self.points += other.points;
            self.contested += other.contested;
            self.spend.credits += other.spend.credits;
            self.spend.clicks += other.spend.clicks;
            self.spend.cards += other.spend.cards;
        } else {
            // Archives cards may be accessed in either order. Compare
            // mutually exclusive steals independently of display order.
            let rank = |p: &Self| {
                (
                    p.points - p.contested,
                    p.points,
                    -p.spend.clicks,
                    -p.spend.cards,
                    -p.spend.credits,
                )
            };
            if rank(&other) > rank(self) {
                *self = other;
            }
        }
    }
}

impl Seat<'_> {
    pub(super) fn local_steal_tax(&self, site: &Server) -> SiteTax {
        if self.view.run.is_some() {
            SiteTax::active(site)
        } else {
            SiteTax::forecast(site, self.view.corp.credits)
        }
    }

    pub(super) fn quote_agenda(
        &self,
        site: &Server,
        agenda: Agenda,
        local: SiteTax,
        additional_program: bool,
    ) -> Option<Quote> {
        self.quote_agenda_after(
            site,
            agenda,
            local,
            additional_program,
            self.view.runner.points,
            0,
        )
    }

    pub(super) fn quote_agenda_after(
        &self,
        site: &Server,
        agenda: Agenda,
        local: SiteTax,
        additional_program: bool,
        score: i64,
        released_tax: i64,
    ) -> Option<Quote> {
        let Agenda {
            id,
            place,
            advancement,
            suppressed,
        } = agenda;
        let archives = place == AccessSite::Archives;
        if id.card().kind != Kind::Agenda {
            return None;
        }
        let d = definition(id)?;
        let text = (!suppressed).then_some(d);
        if !local.permits(self, id, archives, text) {
            return None;
        }
        let taxes = self.taxes_with_local(local);
        let points = taxes.steal_points(id, place, suppressed) + released_tax;
        // Keep the hypothetical rig intact for follow-up contests.
        // A winning steal can spend every eligible installed card.
        if !suppressed
            && d.steal_requirement.requires_installation()
            && (!self.view.runner.point_goal().wins(score + points)
                || self.steal_rig_shortfall(d) > i64::from(additional_program))
        {
            return None;
        }
        // A prospective bid only buys a chance at the prize. Once the
        // actual access starts its bid is a separate live decision.
        let bid = if !suppressed
            && place != AccessSite::Installed
            && self.view.access_server.is_none()
            && d.psi.is_some()
        {
            self.pile_steal_bid(id)
        } else {
            0
        };
        let mut steal = taxes.steal_cost(advancement, text);
        steal.credits += bid;
        Some(Quote {
            entry: agenda.entry(self, site),
            steal,
            points,
            contested: bid > 0,
            claims: Steals::one(self, archives),
        })
    }

    pub(super) fn steal_cost(&self, site: &Server, id: PrintId) -> Prize {
        self.quote_agenda(
            site,
            Agenda::candidate(self, site, id),
            self.local_steal_tax(site),
            false,
        )
        .map(Prize::single)
        .unwrap_or_default()
    }

    pub(super) fn return_steal(
        &self,
        site: &Server,
        agenda: Agenda,
        local: SiteTax,
    ) -> Option<Spend> {
        self.with_access_scope(AccessScope::NextRun(None), |s| {
            s.quote_agenda(site, agenda, local, false).map(Quote::total)
        })
    }

    pub(super) fn priced_steal(&self, site: &Server, local: SiteTax) -> Prize {
        let mut prize = Prize::default();
        let mut add = |agenda| {
            if let Some(quote) = self.quote_agenda(site, agenda, local, false) {
                prize.include(Prize::single(quote));
            }
        };
        let k = &self.memory.knowledge;
        for p in site.root_contents() {
            if let Some(id) = p.print().or_else(|| k.known_root(&p.uid)) {
                add(Agenda::installed(id, p));
            }
        }
        match site.id.as_str() {
            "archives" => {
                for p in &self.view.corp.discard {
                    if let Some(id) = p.id {
                        add(Agenda::pile(id, site));
                    }
                }
            }
            "rd" if self.view.corp.deck > 0 => {
                if let Some(id) = k.top() {
                    add(Agenda::pile(id, site));
                }
            }
            "hq" if self.view.corp.hand_size == 1 => {
                if let Some(id) = k.known_hq().next() {
                    add(Agenda::pile(id, site));
                }
            }
            _ => (),
        }
        prize
    }
}
