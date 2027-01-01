//! Freeze the initial public read before exploring hypothetical replies.
//! Every row is settled independently with the same access budget. Only
//! permanent credits and cards remaining in that row finance a later run.
use super::access::Row;
use super::*;
use crate::runner::access::{Breach, Funding};

pub(super) struct Goal<'a> {
    site: &'a Server,
    samples: Vec<Row>,
    pub buffer: i64,
    blind_archive: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Evaluation {
    pub win: f64,
    pub fatal: f64,
    pub stolen: f64,
    pub value: f64,
    pub safe: bool,
    pub follow_up: bool,
}

pub(super) struct Receipt {
    pub breach: Breach,
    pub value: f64,
    pub won: bool,
    pub unresolved: bool,
}

pub(super) fn settle(
    seat: &Seat<'_>,
    site: &Server,
    row: &Row,
    funds: Funding,
    clicks: i64,
    after_run: i64,
) -> Option<Receipt> {
    let mut b = Breach::start(seat, funds, clicks);
    let c = &seat.view.corp;
    let r = &seat.view.runner;
    let mut uncertain = false;
    let (root, pile) = row.cards.split_at_checked(site.root_contents().count())?;

    // Reserve the compulsory hits in later roots before considering an
    // optional grip cost. A winning steal need not pay a subsequent hit.
    let mut bank = c.credits;
    let hits = seat.root_hits(site, &mut bank, true);
    let reserve = hits.later;
    let mut resolve = |face: &super::access::Face, slot: Option<&Seen>| -> Option<bool> {
        let mut possible = Seen {
            // Keep an anonymous root tied to its public slot for local costs.
            uid: slot.map(|p| p.uid.clone()).unwrap_or_default(),
            id: Some(face.print),
            suppressed: slot.is_some_and(|p| p.suppressed),
            ..Default::default()
        };
        possible.counters.advancement = face.advances;
        let card = slot.filter(|p| p.print().is_some()).unwrap_or(&possible);
        let active = !card.suppressed;
        let definition = rules(card);
        if active
            && slot.is_none()
            && c.credits > 0
            && definition.is_some_and(|d| d.psi.is_some())
            && seat.pile_steal_bid(face.print) > 0
        {
            uncertain = true;
            return Some(false);
        }
        b.access(seat, site, card, slot.is_some(), true, reserve)?;
        Some(b.points >= r.goal)
    };
    // A sampled pile keeps its actual order. The unknown remote face, if
    // present, is the last sampled card after all known root cards.
    let known = site.root_contents().filter(|p| p.print().is_some());
    let hidden = site.root_contents().filter(|p| p.print().is_none());
    let mut order = pile.iter().map(|f| (f, None)).chain(
        root.iter()
            .zip(known.chain(hidden))
            .map(|(f, p)| (f, Some(p))),
    );
    for (face, slot) in &mut order {
        if resolve(face, slot)? {
            break;
        }
    }
    let won = b.points >= r.goal;
    if !won {
        b.funds.cards -= reserve;
        if b.funds.cards < 0 {
            return None;
        }
    }
    let points = b.points - r.points;
    let exposed = points > 0
        && !won
        && !seat.can_recover(
            b.funds.cards,
            b.funds.cash + after_run,
            b.clicks,
            r.deck,
            b.points.max(c.points),
            false,
        );
    let value = if won {
        48.
    } else if exposed || points <= 0 {
        0.
    } else {
        13. + points as f64
    };
    Some(Receipt {
        breach: b,
        won,
        value,
        unresolved: uncertain || exposed,
    })
}

impl Seat<'_> {
    pub(super) fn breach_goal<'s>(&self, site: &'s Server, width: usize) -> Option<Goal<'s>> {
        let samples = self.samples_for_site(site, width)?;
        let blind_archive =
            site.id == "archives" && self.view.corp.discard.iter().any(|p| p.print().is_none());
        Some(Goal {
            site,
            samples,
            blind_archive,
            buffer: self.ambush_buffer(site),
        })
    }
}

impl Goal<'_> {
    pub(super) fn evaluate(
        &self,
        seat: &Seat<'_>,
        funds: Funding,
        clicks: i64,
        after_run: i64,
    ) -> Evaluation {
        let mut result = Evaluation {
            safe: funds.cards >= self.buffer,
            follow_up: !self.blind_archive,
            ..Default::default()
        };
        for sample in &self.samples {
            let p = sample.probability;
            let Some(out) = settle(seat, self.site, sample, funds, clicks, after_run) else {
                result.safe = false;
                result.follow_up = false;
                result.fatal += p;
                continue;
            };
            result.follow_up &= !out.unresolved && !out.won;
            if !self.blind_archive {
                if out.won {
                    result.win += p;
                }
                if out.breach.claims.count > 0 {
                    result.stolen += p;
                }
                result.value += p * out.value;
            }
        }
        result.fatal = result.fatal.min(1.);
        result
    }
}

#[cfg(test)]
mod tests;
