//! Pay a printed rez cost before revealing the card. A free rez bypasses
//! the entire exchange, even when the default price is already zero.
use super::*;
use crate::effects::Task;
use cards::rez::Cost;

impl Game {
    pub(crate) fn rez_restriction(&self, print: PrintId) -> Option<&'static str> {
        if print.card().kind == crate::Kind::Ice && !self.ice_rez_available(0) {
            return Some("Cannot rez");
        }
        let check = definition(print)?.rez_restriction?;
        check(self.stats())
    }
    pub(crate) fn rez_cost(&self, uid: Uid) -> Option<Cost> {
        definition(self.piece(uid)?.id)?.rez_cost
    }

    fn derez_candidates(&self, subtype: &'static str) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(move |p| p.rezzed && p.id.card().has_subtype(subtype))
    }

    /// Menus quote the full credit price, including for an affordable
    /// alternative. Do not reveal which agenda the player might choose.
    pub fn rez_minimum(&self, print: PrintId, cost: i16) -> Result<i16> {
        if let Some(reason) = self.rez_restriction(print) {
            return Err(reason);
        }
        match definition(print).and_then(|d| d.rez_cost) {
            Some(Cost::Forfeit { discount, .. }) if self.corp.scored.is_empty() => {
                discount.map(|_| cost).ok_or("Forfeit an agenda")
            }
            Some(Cost::Forfeit { discount, .. }) => Ok((cost - discount.unwrap_or(0)).max(0)),
            Some(Cost::DerezIce {
                subtype,
                requirement,
                ..
            }) => self
                .derez_candidates(subtype)
                .next()
                .map(|_| cost)
                .ok_or(requirement),
            _ => Ok(cost),
        }
    }

    pub(crate) fn begin_rez(&mut self, source: Uid, cost: i16) -> Result<()> {
        match self.rez_cost(source) {
            None => self.rez(source, cost),
            Some(Cost::Forfeit {
                discount: Some(_), ..
            }) if self.corp.scored.is_empty() => self.rez(source, cost),
            Some(Cost::BadPublicityOrTag) if self.runner.tags == 0 => {
                self.settle_rez(source, cost, Action::Answer(true))
            }
            Some(_) => self.ask(Corp, Corp, source, Effect::RezPayment(cost)),
        }
    }

    pub(crate) fn rez_payments(&self, source: Uid, cost: i16, out: &mut Vec<Action>) {
        match self.rez_cost(source) {
            Some(Cost::Forfeit { discount, .. }) => {
                out.extend(self.corp.scored.iter().map(|p| Action::Select(p.uid)));
                if discount.is_some() && self.corp.credits >= cost {
                    out.push(Action::Answer(false));
                }
            }
            Some(Cost::DerezIce { subtype, .. }) => {
                out.extend(
                    self.derez_candidates(subtype)
                        .map(|p| Action::Select(p.uid)),
                );
            }
            Some(Cost::BadPublicityOrTag) => {
                out.push(Action::Answer(true));
                if self.runner.tags > 0 {
                    out.push(Action::Answer(false));
                }
            }
            None => (),
        }
    }

    pub(crate) fn settle_rez(&mut self, source: Uid, cost: i16, payment: Action) -> Result<()> {
        let extra = self.rez_cost(source).ok_or("Missing printed rez cost")?;
        if let Cost::Forfeit {
            discount: Some(discount),
            ..
        } = extra
        {
            return match payment {
                Action::Select(agenda) => {
                    // An exchange resolves its reactions before charging
                    // the reduced quote. Preserve it even if a rebate leaves.
                    self.queue.push(Task::CompleteRez {
                        source,
                        cost: (cost - discount).max(0),
                    });
                    self.forfeit(agenda)
                }
                Action::Answer(false) => self.rez(source, cost),
                _ => Err("Invalid alternative rez payment"),
            };
        }
        // Additional costs occur with credits already paid and the source
        // still facedown. Their triggers must finish before the reveal.
        self.pay(Corp, cost)?;
        self.queue.push(Task::CompleteRez { source, cost: 0 });
        match (extra, payment) {
            (Cost::Forfeit { .. }, Action::Select(uid)) => self.forfeit(uid),
            (Cost::DerezIce { .. }, Action::Select(uid)) => self.derez(uid),
            (Cost::BadPublicityOrTag, Action::Answer(true)) => {
                self.effects(Corp, source, &[Effect::BadPublicity(1)])
            }
            (Cost::BadPublicityOrTag, Action::Answer(false)) => self.remove_tags_by(Corp, 1),
            _ => Err("Invalid additional rez cost"),
        }
    }
}
