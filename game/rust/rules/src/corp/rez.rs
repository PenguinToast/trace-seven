//! Pay a printed rez cost before revealing the card. A free rez bypasses
//! the entire exchange, even when the default price is already zero.
use super::*;
use crate::effects::Task;
use cards::rez::Cost;

impl Game {
    pub(crate) fn rez_restriction(&self, print: PrintId) -> Option<&'static str> {
        if self.active == Runner
            && print.card().kind != crate::Kind::Ice
            && self
                .current_modifiers()
                .any(|m| m == cards::Modifier::NoRootRezDuringRunnerTurn)
        {
            return Some("Cannot rez");
        }
        if print.card().kind == crate::Kind::Ice && !self.ice_rez_available(0) {
            return Some("Cannot rez");
        }
        let check = definition(print)?.rez_restriction?;
        check(self.stats())
    }
    pub fn rez_cost(&self, uid: Uid) -> Option<Cost> {
        definition(self.piece(uid)?.id)?.rez_cost
    }

    /// A substitute may pay a mandatory additional cost. Discounts for
    /// actually forfeiting an agenda still require a scored agenda.
    pub fn forfeit_substitutes(&self) -> impl Iterator<Item = &Piece> {
        self.installed().filter(|p| {
            p.rezzed
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::ReplacesForfeit))
                && !self.suppressed(p.uid)
                && !p.immune_to_trash()
        })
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
        if self.corp.hand.is_empty() && self.random_trash_to_rez(print) {
            return Err("Not enough cards in HQ.");
        }
        if let Some(reason) = self.rez_restriction(print) {
            return Err(reason);
        }
        match definition(print).and_then(|d| d.rez_cost) {
            Some(Cost::ForfeitOrTrashHq(n)) => (self.forfeitable_agendas().next().is_some()
                || self.corp.hand.len() >= usize::from(n))
            .then_some(cost)
            .ok_or("Requires 3 cards in HQ or an agenda to forfeit."),
            Some(Cost::Forfeit { discount, .. }) if self.forfeitable_agendas().next().is_none() => {
                (discount.is_some() || self.forfeit_substitutes().next().is_some())
                    .then_some(cost)
                    .ok_or("Forfeit an agenda")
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

    pub(crate) fn install_locked(&self, uid: Uid) -> bool {
        self.score_locks
            .iter()
            .any(|lock| lock.target == Some(uid) && lock.scope != crate::ScoreScope::Score)
    }

    pub(crate) fn rez_locked(&self, uid: Uid) -> bool {
        self.install_locked(uid) || self.runner_state.no_rez.contains(&uid)
    }

    fn random_trash_to_rez(&self, print: PrintId) -> bool {
        print.card().kind != Kind::Ice
            && self
                .current_modifiers()
                .any(|m| m == cards::Modifier::RandomTrashForRootRez)
    }

    /// Only an ordinary rez pays this surcharge. A printed price of zero
    /// is still an ordinary rez, whereas a free rez skips all costs.
    pub(crate) fn pay_rez_price(&mut self, source: Uid, cost: i16) -> Result<()> {
        if self
            .piece(source)
            .is_some_and(|p| self.random_trash_to_rez(p.id))
        {
            if self.corp.hand.is_empty() {
                return Ok(());
            }
            return crate::pay::corp::Bill::RezWithDiscard(source).pay(self, cost);
        }
        self.rez(source, cost)
    }

    pub(crate) fn pay_random_rez_cost(&mut self, source: Uid, paid: i16) -> Result<()> {
        if !self.corp.hand.is_empty() {
            let index = self.random(self.corp.hand.len());
            let uid = self.corp.hand[index].uid;
            self.queue.push(Task::RevealPaid { source, paid });
            self.trash_corp_cost(uid)?;
        }
        Ok(())
    }

    pub(crate) fn begin_rez(&mut self, source: Uid, cost: i16) -> Result<()> {
        if self.rez_locked(source) {
            return Err("The Corp can’t score or rez this card this turn.");
        }
        match self.rez_cost(source) {
            None => self.pay_rez_price(source, cost),
            Some(Cost::Forfeit {
                discount: Some(_), ..
            }) if self.forfeitable_agendas().next().is_none() => self.pay_rez_price(source, cost),
            Some(Cost::ForfeitOrTrashHq(n))
                if self.forfeitable_agendas().next().is_none()
                    || self.corp.hand.len() < usize::from(n) =>
            {
                let can_forfeit = self.forfeitable_agendas().next().is_some();
                self.settle_rez(source, cost, Action::Answer(can_forfeit))
            }
            Some(Cost::BadPublicityOrTag) if self.runner.tags == 0 => {
                self.settle_rez(source, cost, Action::Answer(true))
            }
            Some(_) => self.ask(Corp, Corp, source, Effect::RezPayment(cost)),
        }
    }

    pub(crate) fn rez_payments(&self, source: Uid, cost: i16, out: &mut Vec<Action>) {
        match self.rez_cost(source) {
            Some(Cost::Forfeit { discount, .. }) => {
                out.extend(self.forfeitable_agendas().map(|p| Action::Select(p.uid)));
                if discount.is_none() {
                    out.extend(self.forfeit_substitutes().map(|p| Action::Select(p.uid)));
                }
                if discount.is_some() && self.rez_funds(source) >= cost {
                    out.push(Action::Answer(false));
                }
            }
            Some(Cost::DerezIce { subtype, .. }) => {
                out.extend(
                    self.derez_candidates(subtype)
                        .map(|p| Action::Select(p.uid)),
                );
            }
            Some(Cost::ForfeitOrTrashHq(n)) => {
                if self.forfeitable_agendas().next().is_some() {
                    out.push(Action::Answer(true));
                }
                if self.corp.hand.len() >= usize::from(n) {
                    out.push(Action::Answer(false));
                }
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
                Action::Answer(false) => self.pay_rez_price(source, cost),
                _ => Err("Invalid alternative rez payment"),
            };
        }
        // Additional costs occur with credits already paid and the source
        // still facedown. Their triggers must finish before the reveal.
        crate::pay::corp::Bill::Rez(source, Some(payment)).pay(self, cost)
    }

    pub(crate) fn pay_additional_rez(
        &mut self,
        source: Uid,
        payment: Action,
        paid: i16,
    ) -> Result<()> {
        let extra = self.rez_cost(source).ok_or("Missing printed rez cost")?;
        self.queue.push(Task::RevealPaid { source, paid });
        match (extra, payment) {
            (Cost::Forfeit { discount: None, .. }, Action::Select(uid))
                if self.forfeit_substitutes().any(|p| p.uid == uid) =>
            {
                self.trash_corp_cost(uid)
            }
            (Cost::Forfeit { .. }, Action::Select(uid)) => self.forfeit(uid),
            (Cost::DerezIce { .. }, Action::Select(uid)) => self.derez(uid),
            (Cost::ForfeitOrTrashHq(_), Action::Answer(true))
                if self.forfeitable_agendas().next().is_some() =>
            {
                self.effects(
                    Corp,
                    source,
                    &[Effect::Corp(cards::CorpEffect::Forfeit {
                        count: 1,
                        repeat_on_full: false,
                    })],
                )
            }
            (Cost::ForfeitOrTrashHq(n), Action::Answer(false))
                if self.corp.hand.len() >= usize::from(n) =>
            {
                self.effects(
                    Corp,
                    source,
                    &[Effect::Corp(cards::CorpEffect::Batch(
                        cards::orders::Batch::RevealTrashHq(n),
                    ))],
                )
            }
            (Cost::BadPublicityOrTag, Action::Answer(true)) => {
                self.effects(Corp, source, &[Effect::BadPublicity(1)])
            }
            (Cost::BadPublicityOrTag, Action::Answer(false)) => {
                self.remove_tags_for(Corp, 1, Some(crate::TagPurpose::Rez))
            }
            _ => Err("Invalid additional rez cost"),
        }
    }
}
