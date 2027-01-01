//! Corp credit sources may be restricted to the protected server.
//! Quote only after choices that change the final cost (forfeits, discounts
//! and replacement ice), before disclosing any unrezzed card.
use super::*;
use crate::{Piece, PrintId, Replacement, Server, Side, Side::Corp};
use trace7_cards::bonuses::Spend;
use trace7_cards::trace::Bid;

#[derive(Clone, Copy)]
enum Use<'a> {
    Install(PrintId, &'a str, &'a [Uid]),
    Rez(Uid),
    Advance(Uid),
    Trace,
}

impl Use<'_> {
    fn spend(self, g: &Game, location: Option<&Server>) -> Option<Spend> {
        Some(match self {
            Self::Install(card, destination, _) => Spend::CorpInstall {
                card,
                here: location.is_some_and(|s| s.id == destination),
            },
            Self::Advance(uid) => Spend::Advance {
                card: g.piece(uid)?.id,
                here: location.is_some_and(|s| s.has_installation(uid)),
            },
            Self::Rez(uid) => {
                let card = g.piece(uid)?.id;
                Spend::Rez {
                    card,
                    here: location.is_some_and(|s| {
                        if card.card().kind == crate::Kind::Ice {
                            s.protects(uid)
                        } else {
                            s.in_root(uid)
                        }
                    }),
                }
            }
            Self::Trace => Spend::Trace,
        })
    }

    fn sources<'a>(self, g: &'a Game) -> impl Iterator<Item = Account> + 'a
    where
        Self: 'a,
    {
        active(g)
            .filter_map(move |(p, site)| {
                if p.credits <= 0
                    || matches!(self, Self::Install(_, _, removed)
                        if g.leaves_with(p, removed))
                {
                    return None;
                }
                CreditSource::declared(g, p)?.corp(p, self.spend(g, site)?)
            })
            .chain((g.corp.credits > 0).then(|| Account::new(Source::Pool, g.corp.credits)))
    }

    fn total(self, g: &Game) -> i16 {
        self.sources(g).fold(0i16, |n, a| n.saturating_add(a.total))
    }
}

fn active(g: &Game) -> impl Iterator<Item = (&Piece, Option<&Server>)> {
    std::iter::once((&g.corp.identity, None))
        .chain(g.servers.iter().flat_map(|s| {
            s.target_order()
                .filter(|p| p.rezzed)
                .map(move |p| (p, Some(s)))
        }))
        .chain(g.corp.scored.iter().map(|p| (p, None)))
        .filter(|(p, _)| !g.suppressed(p.uid))
}

impl Game {
    /// A card can ask for a payment after its target or amount is chosen.
    /// Preserve the opening invocation and attach only the purchased
    /// effects to the debit, including any suspended continuations.
    pub(crate) fn after_corp_payment<T>(
        &mut self,
        amount: i16,
        reason: PaymentReason,
        effect: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let payment = self.pay_pool(Corp, amount, reason)?;
        self.during_event(payment, effect)
    }

    /// Only the *new* account is included. It cannot pay for its own
    /// activation. Use the same restriction and refill as the live account.
    pub(crate) fn new_rez_account(&self, support: &Piece, target: Uid) -> i16 {
        let Some(r) = definition(support.id).and_then(|d| d.bonuses.recurring) else {
            return 0;
        };
        if Use::Rez(target)
            .spend(self, self.installed_site(support.uid))
            .is_some_and(r.accepts)
        {
            crate::bonus::refill(self, support, r.amount)
        } else {
            0
        }
    }

    pub(crate) fn rez_accounts(&self, uid: Uid) -> i16 {
        Use::Rez(uid)
            .sources(self)
            .filter(|account| matches!(account.source, Source::Card(_)))
            .fold(0i16, |n, account| n.saturating_add(account.total))
    }

    pub fn rez_funds(&self, uid: Uid) -> i16 {
        Use::Rez(uid).total(self)
    }

    pub fn advance_funds(&self, uid: Uid) -> i16 {
        Use::Advance(uid).total(self)
    }

    pub fn reserved_install_funds(&self) -> i16 {
        self.replacement
            .as_ref()
            .map_or(self.corp.credits, |plan| plan.funds(self))
    }

    pub fn installation_funds(&self, card: PrintId, server: &str) -> i16 {
        self.install_funds_after(card, server, &[])
    }

    pub(crate) fn install_funds_after(&self, card: PrintId, server: &str, removed: &[Uid]) -> i16 {
        Use::Install(card, server, removed).total(self)
    }
}

impl Replacement {
    pub fn funds(&self, g: &Game) -> i16 {
        g.piece(self.uid).map_or(g.corp.credits, |p| {
            g.install_funds_after(p.id, &self.server, &self.selected)
        })
    }
}

pub(crate) fn trace_funds(g: &Game) -> i16 {
    Use::Trace.total(g)
}

fn refill(g: &Game, p: &Piece) -> Option<(Uid, i16)> {
    let n = definition(p.id)?.bonuses.recurring?.amount;
    let refill = crate::bonus::refill(g, p, n);
    (refill > p.credits || p.credit_spent > 0).then_some((p.uid, refill))
}

pub(crate) fn refill_rezzed(g: &mut Game, uid: Uid) {
    if let Some((_, n)) = g.piece(uid).and_then(|p| refill(g, p)) {
        g.refill_hosted_credits(uid, n);
    }
}

pub(crate) fn start(g: &mut Game) {
    let refills = active(g)
        .filter_map(|(p, _)| refill(g, p))
        .collect::<Vec<_>>();
    for (uid, n) in refills {
        g.refill_hosted_credits(uid, n);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum Bill {
    Install(Replacement),
    Rez(Uid, Option<Action>),
    /// Allocate the balance of the chosen quote. A new quote owns
    /// its pending forfeit. A saved older one can already have paid it.
    QuotedRez(Uid, Box<crate::corp::RezPrice>),
    RezWithDiscard(Uid),
    Advance(Uid),
    Trace(Uid, Bid),
}

impl Bill {
    pub(super) fn source(&self) -> Uid {
        match self {
            Self::Install(p) => p.uid,
            Self::Advance(uid)
            | Self::RezWithDiscard(uid)
            | Self::Rez(uid, _)
            | Self::QuotedRez(uid, _)
            | Self::Trace(uid, _) => *uid,
        }
    }

    pub(super) fn kind(&self) -> FundingKind {
        match self {
            Self::Advance(_) => FundingKind::Advance,
            Self::Install(_) => FundingKind::Install,
            Self::Rez(..) | Self::QuotedRez(..) | Self::RezWithDiscard(_) => FundingKind::Rez,
            Self::Trace(..) => FundingKind::Trace,
        }
    }

    fn purpose(&self, g: &Game) -> Result<Use<'_>> {
        Ok(match self {
            Self::Install(p) => {
                Use::Install(g.piece(p.uid).ok_or(INVALID)?.id, &p.server, &p.selected)
            }
            Self::Rez(uid, _) | Self::QuotedRez(uid, _) | Self::RezWithDiscard(uid) => {
                Use::Rez(*uid)
            }
            Self::Advance(uid) => Use::Advance(*uid),
            Self::Trace(..) => Use::Trace,
        })
    }

    /// A trace bid or negotiated rez price was already chosen. Fixed
    /// charges instead belong to the action or the saved replacement plan.
    fn accepts(&self, g: &Game, cost: i16) -> bool {
        match self {
            Self::Advance(uid) => cost == 1 && g.advance_targets().any(|p| p.uid == *uid),
            Self::Install(plan) => cost == plan.cost() && g.server(&plan.server).is_some(),
            Self::QuotedRez(uid, quote) => cost >= 0 && quote.pending(g, *uid),
            Self::Rez(uid, _) | Self::RezWithDiscard(uid) => {
                cost >= 0 && g.pending_rez_target(*uid)
            }
            Self::Trace(..) => cost >= 0,
        }
    }

    pub(super) fn valid(&self, g: &Game, cost: i16, sources: &[Account]) -> bool {
        g.side == Corp
            && self.accepts(g, cost)
            && match self {
                Self::Rez(uid, Some(payment)) => g.additional_payment(*uid, payment).is_ok(),
                Self::Trace(source, bid) => crate::trace::validate(g, *source, *bid, true).is_ok(),
                _ => true,
            }
            && self
                .purpose(g)
                .is_ok_and(|cost| same_offers(sources, cost.sources(g)))
    }

    fn reason(&self, g: &Game) -> Result<PaymentReason> {
        Ok(match self {
            Self::Trace(..) => PaymentReason::Trace,
            Self::Rez(uid, _) | Self::QuotedRez(uid, _) | Self::RezWithDiscard(uid) => {
                PaymentReason::Rez(g.piece(*uid).ok_or(INVALID)?.into())
            }
            Self::Install(plan) => PaymentReason::Install(plan.uid),
            Self::Advance(uid) => PaymentReason::Advance(g.piece(*uid).ok_or(INVALID)?.into()),
        })
    }

    pub(crate) fn pay(self, g: &mut Game, cost: i16) -> Result<()> {
        if !self.accepts(g, cost) {
            return Err(INVALID);
        }
        if cost == 0 {
            return self.complete(g, cost, std::iter::empty());
        }
        if g.funding.is_some() {
            return Err(INVALID);
        }
        if !self
            .purpose(g)?
            .sources(g)
            .next()
            .is_some_and(|a| matches!(a.source, Source::Card(_)))
        {
            return self.complete(g, cost, std::iter::once((Source::Pool, cost)));
        }
        let sources = self.purpose(g)?.sources(g).collect::<Vec<_>>();
        let available = sources.iter().map(|a| i32::from(a.total)).sum::<i32>();
        if available < i32::from(cost) {
            return Err(INVALID);
        }
        if sources.len() > 1 && available > i32::from(cost) {
            return Pending::open(
                g,
                Resume::Corp(Box::new(self), g.side),
                Purpose::Ordinary,
                cost,
                sources,
            );
        }
        // With no choice of split, either one source covers the whole
        // amount or every source must be exhausted.
        self.complete(
            g,
            cost,
            sources.into_iter().map(|a| (a.source, a.total.min(cost))),
        )
    }

    pub(super) fn finish(self, g: &mut Game, pending: &Pending, side: Side) -> Result<()> {
        validate_split(&pending.sources, &pending.assigned, pending.cost)?;
        g.side = side;
        self.complete(
            g,
            pending.cost,
            pending
                .sources
                .iter()
                .zip(&pending.assigned)
                .map(|(a, &n)| (a.source, n)),
        )
    }

    fn complete(
        self,
        g: &mut Game,
        cost: i16,
        accounts: impl Iterator<Item = (Source, i16)>,
    ) -> Result<()> {
        // Freeze the ordinary quote while the ice is unrezzed and the Corp
        // still has the pre-payment balance used by conditional taxes.
        let additional = match &self {
            Self::Rez(uid, Some(payment)) => Some(g.additional_payment(*uid, payment)?),
            _ => None,
        };
        let quote = match self {
            Self::Rez(uid, _) | Self::RezWithDiscard(uid) => {
                crate::corp::RezPrice::capture(g, uid, cost)
            }
            _ => crate::corp::RezPrice::default(),
        };
        let mut charge = Charge::new(self.reason(g)?);
        for (source, n) in accounts {
            charge.spend(g, Corp, source, n)?;
        }
        match self {
            Self::Install(p) => p.complete(g),
            Self::RezWithDiscard(uid) => g.finish_rez_costs(uid, cost, Box::new(quote), true),
            Self::Rez(uid, None) => g.complete_quoted_rez(uid, cost, quote),
            Self::QuotedRez(uid, quote) => g.complete_quoted_rez(uid, cost, *quote),
            Self::Rez(_, Some(_)) => g.pay_additional_rez(additional.ok_or(INVALID)?, cost, quote),
            Self::Advance(uid) => g.complete_advance_with(uid, charge.first),
            Self::Trace(source, bid) => crate::trace::offer(
                g,
                source,
                Bid {
                    corp: Some(cost),
                    ..bid
                },
            ),
        }
    }
}
