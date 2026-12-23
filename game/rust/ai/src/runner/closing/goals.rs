//! Freeze the initial public read before exploring hypothetical replies.
//! Every row is settled independently with the same access budget. Only
//! permanent credits and cards remaining in that row finance a later run.
use super::access::Row;
use super::*;
use crate::runner::access::{Breach, Funding};
use trace7_rules::cards::psi::Stakes;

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
    let (root, pile) = row.cards.split_at_checked(site.root.len())?;
    let archives = site.id == "archives";

    // Reserve the compulsory hits in later roots before considering an
    // optional grip cost. A winning steal need not pay a subsequent hit.
    let mut bank = c.credits;
    let reserve = seat.access_hits(site, &mut bank);
    let mut resolve = |face: &super::access::Face, slot: Option<&Seen>| -> Option<bool> {
        let mut possible = Seen {
            id: Some(face.print),
            ..Default::default()
        };
        possible.counters.advancement = face.advances;
        let card = slot.filter(|p| p.print().is_some()).unwrap_or(&possible);
        let active = !card.suppressed;
        let definition = rules(card);
        if active
            && slot.is_none()
            && c.credits > 0
            && definition
                .and_then(|d| d.psi)
                .is_some_and(|psi| matches!(psi.stakes, Stakes::StealUninstalled))
        {
            uncertain = true;
            return Some(false);
        }
        let damage = if !active || archives && slot.is_none() {
            0
        } else {
            definition
                .into_iter()
                .flat_map(|d| d.ai)
                .filter_map(|hint| match *hint {
                    Hint::AccessDamage {
                        cost,
                        base,
                        per_advance,
                        installed_only,
                    } if i64::from(cost) <= bank && (!installed_only || slot.is_some()) => {
                        Some(i64::from(base) + i64::from(per_advance) * face.advances)
                    }
                    _ => None,
                })
                .sum::<i64>()
        };
        if damage > b.funds.cards {
            return None;
        }
        let mut next = b;
        let outcome = next.visit(seat, site, card, slot.is_some())?;
        if next.points < r.goal && next.funds.cards < reserve && next.taken > b.taken {
            let (credits, clicks, cards) = seat.future_steal(site, face.print)?;
            if credits > 0 || clicks > 0 || cards > damage {
                b.funds.cards -= damage;
                return Some(false);
            }
        }
        if outcome == crate::runner::access::Outcome::Leave && agenda(card) {
            next.funds.cards -= damage;
        }
        b = next;
        Some(b.points >= r.goal)
    };
    // A sampled pile keeps its actual order. The unknown remote face, if
    // present, is the last sampled card after all known root cards.
    let known = site.root.iter().filter(|p| p.print().is_some());
    let hidden = site.root.iter().filter(|p| p.print().is_none());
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
        let samples = self.access_samples(&site.id, width)?;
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
                if out.breach.taken > 0 {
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
