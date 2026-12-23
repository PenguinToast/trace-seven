//! Corp recurring credits may be restricted to the protected server.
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
        let protects =
            |uid| location.is_some_and(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == uid));
        Some(match self {
            Self::Install(card, destination, _) => Spend::CorpInstall {
                card,
                here: location.is_some_and(|s| s.id == destination),
            },
            Self::Advance(uid) => Spend::Advance {
                card: g.piece(uid)?.id,
                here: protects(uid),
            },
            Self::Rez(uid) => Spend::Rez {
                card: g.piece(uid)?.id,
                here: protects(uid),
            },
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
                    || matches!(self, Self::Install(_, _, removed) if removed.contains(&p.uid))
                {
                    return None;
                }
                let rule = definition(p.id)?.bonuses.recurring?;
                if !(rule.accepts)(self.spend(g, site)?) {
                    return None;
                }
                let mut account = Account::new(Source::Card(p.uid), p.credits);
                account.recurring = true;
                Some(account)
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
            s.ice
                .iter()
                .chain(&s.root)
                .filter(|p| p.rezzed)
                .map(move |p| (p, Some(s)))
        }))
        .chain(g.corp.scored.iter().map(|p| (p, None)))
        .filter(|(p, _)| !g.suppressed(p.uid))
}

impl Game {
    pub fn rez_funds(&self, uid: Uid) -> i16 {
        Use::Rez(uid).total(self)
    }

    pub fn advance_funds(&self, uid: Uid) -> i16 {
        Use::Advance(uid).total(self)
    }

    pub(crate) fn reserved_install_funds(&self) -> i16 {
        self.replacement
            .as_ref()
            .map_or(self.corp.credits, |plan| plan.funds(self))
    }

    pub fn installation_funds(&self, card: PrintId, server: &str) -> i16 {
        Use::Install(card, server, &[]).total(self)
    }
}

impl Replacement {
    pub(crate) fn funds(&self, g: &Game) -> i16 {
        g.piece(self.uid).map_or(g.corp.credits, |p| {
            Use::Install(p.id, &self.server, &self.selected).total(g)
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
    Advance(Uid),
    Trace(Uid, Bid),
}

impl Bill {
    pub(super) fn source(&self) -> Uid {
        match self {
            Self::Install(p) => p.uid,
            Self::Advance(uid) | Self::Rez(uid, _) | Self::Trace(uid, _) => *uid,
        }
    }

    pub(super) fn reason(&self) -> &'static str {
        match self {
            Self::Advance(_) => "Advance",
            Self::Install(_) => "Install",
            Self::Rez(..) => "Rez",
            Self::Trace(..) => "Trace",
        }
    }

    fn purpose(&self, g: &Game) -> Result<Use<'_>> {
        Ok(match self {
            Self::Install(p) => {
                Use::Install(g.piece(p.uid).ok_or(INVALID)?.id, &p.server, &p.selected)
            }
            Self::Rez(uid, _) => Use::Rez(*uid),
            Self::Advance(uid) => Use::Advance(*uid),
            Self::Trace(..) => Use::Trace,
        })
    }

    pub(super) fn valid(&self, g: &Game, sources: &[Account]) -> bool {
        g.side == Corp
            && self
                .purpose(g)
                .is_ok_and(|cost| cost.sources(g).eq(sources.iter().copied()))
    }

    pub(crate) fn pay(self, g: &mut Game, cost: i16) -> Result<()> {
        if cost == 0 {
            return self.complete(g, cost);
        }
        if cost < 0 || g.funding.is_some() {
            return Err(INVALID);
        }
        if !self
            .purpose(g)?
            .sources(g)
            .next()
            .is_some_and(|a| matches!(a.source, Source::Card(_)))
        {
            g.pay(Corp, cost)?;
            return self.complete(g, cost);
        }
        let sources = self.purpose(g)?.sources(g).collect::<Vec<_>>();
        let available = sources.iter().map(|a| i32::from(a.total)).sum::<i32>();
        if available < i32::from(cost) {
            return Err(INVALID);
        }
        if sources.len() > 1 && available > i32::from(cost) && g.manual_funding[Corp as usize] {
            let side = std::mem::replace(&mut g.side, Corp);
            g.funding = Some(Box::new(Pending {
                resume: Resume::Corp(Box::new(self), side),
                purpose: Purpose::Ordinary,
                cost,
                sources,
                assigned: Vec::new(),
                batch: None,
            }));
            return Ok(());
        }
        // Every eligible Corp card here is recurring. Use them in card
        // order, with the permanent pool last, just as in the suggested split.
        let mut left = cost;
        for account in sources {
            let used = account.total.min(left);
            debit(g, account, used)?;
            left -= used;
            if left == 0 {
                break;
            }
        }
        self.complete(g, cost)
    }

    pub(super) fn finish(self, g: &mut Game, pending: &Pending, side: Side) -> Result<()> {
        if pending.owed() != 0 || pending.assigned.len() != pending.sources.len() {
            return Err(INVALID);
        }
        g.side = side;
        for (&account, &amount) in pending.sources.iter().zip(&pending.assigned) {
            debit(g, account, amount)?;
        }
        self.complete(g, pending.cost)
    }

    fn complete(self, g: &mut Game, cost: i16) -> Result<()> {
        match self {
            Self::Install(p) => p.complete(g),
            Self::Rez(uid, None) => g.complete_rez(uid, cost),
            Self::Rez(uid, Some(payment)) => g.pay_additional_rez(uid, payment, cost),
            Self::Advance(uid) => g.complete_advance(uid),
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

fn debit(g: &mut Game, account: Account, n: i16) -> Result<()> {
    if n == 0 {
        return Ok(());
    }
    match account.source {
        Source::Pool => g.pay(Corp, n),
        Source::Card(uid) => {
            g.pay_hosted(Corp, uid, n)?;
            Ok(())
        }
        Source::Run => Err(INVALID),
    }
}
