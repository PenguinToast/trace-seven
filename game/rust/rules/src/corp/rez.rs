//! Pay a printed rez cost before revealing the card. A free rez bypasses
//! the entire exchange, even when the default price is already zero.
use super::*;
use crate::effects::Task;
use cards::rez::Cost;

impl Game {
    /// One rez can match the rezzed copy, the identity and cards on several
    /// servers. Capture the physical subject before either seat responds.
    pub(crate) fn rez_triggers(&mut self, uid: Uid, first_ice: bool) -> Result<()> {
        use Event::*;
        let card = self.piece(uid).ok_or("Missing rezzed card")?;
        let ice = card.id.card().kind == Kind::Ice;
        let foreign = self.foreign_print(card.id);
        let identity = &self.corp.identity;
        let mut instructions = Vec::new();
        let mut include = |source: &Piece, event| {
            instructions.extend(self.instruction_on(source, event, card));
        };
        // The rezzed card's own text precedes observers in the order
        // menu, including when it only applies on the attacked server.
        let location = self
            .servers
            .iter()
            .position(|site| site.ice.iter().chain(&site.root).any(|p| p.uid == uid));
        include(card, Rezzed);
        // The run record survives through cleanup, including effects
        // that rez ice after the attack has already ended.
        if let (Some(index), Some(run)) = (location, self.active_run())
            && run.server == self.servers[index].id
        {
            include(card, RezzedAgainstThisServer);
        }
        if ice {
            include(identity, IceRezzed);
        }
        if first_ice {
            include(identity, FirstIceRezzed);
        }
        if identity.used != Some(self.serial) && self.corp_has_type(card, "advertisement") {
            include(identity, FirstAdvertisementRez);
        }
        for (index, site) in self.servers.iter().enumerate() {
            let local = location == Some(index);
            for p in site.root.iter().filter(|p| p.rezzed) {
                include(p, CardRezzed);
                if local && p.uid != uid {
                    include(p, OtherRezzedHere);
                }
                if ice {
                    include(p, IceRezzed);
                    if local {
                        include(p, IceRezzedHere);
                    }
                }
                if foreign {
                    include(p, ForeignCorpCard);
                }
            }
            for p in site.ice.iter().filter(|p| p.rezzed) {
                include(p, CardRezzed);
            }
        }
        if instructions
            .iter()
            .any(|t| t.source == identity.uid && t.event == FirstAdvertisementRez)
        {
            self.corp.identity.used = Some(self.serial);
        }
        // Even a lone Corp observer must still be active after the Runner's
        // earlier reactions have resolved. Queue it with the same liveness
        // check as a group instead of committing its effects here.
        self.queue_instructions(Rezzed, Some(uid), instructions);
        Ok(())
    }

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
        if self.current_blanks_print(print) {
            return None;
        }
        let check = definition(print)?.rez_restriction?;
        check(self.stats())
    }
    fn printed_rez_cost(&self, print: PrintId) -> Option<Cost> {
        if self.current_blanks_print(print) {
            return None;
        }
        definition(print)?.rez_cost
    }

    pub fn rez_cost(&self, uid: Uid) -> Option<Cost> {
        self.printed_rez_cost(self.piece(uid)?.id)
    }

    pub(crate) fn additional_rez_cost(&self, uid: Uid) -> bool {
        self.rez_cost(uid).is_some_and(Cost::additional)
    }

    /// A forced rez may use discounts but must pay the actual price.
    /// The ordinary quote also considers replacement costs when checking
    /// affordability, so recheck the available funds before charging it.
    pub(crate) fn require_rez_price(&mut self, uid: Uid, price: i16) -> Result<()> {
        if self.rez_cost(uid).is_some_and(Cost::replaces_price) {
            if self.rez_funds(uid) < price {
                return Ok(());
            }
            self.pay_rez_price(uid, price)
        } else {
            self.begin_rez(uid, price)
        }
    }

    /// A substitute may pay a mandatory additional cost. Discounts for
    /// actually forfeiting an agenda still require a scored agenda.
    pub fn forfeit_substitutes(&self) -> impl Iterator<Item = &Piece> {
        self.installed().filter(|p| {
            p.rezzed
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::ReplacesForfeit))
                && !self.suppressed(p.uid)
                && !p.fixed_installation()
                && !p.immune_to_trash()
        })
    }

    pub(crate) fn forfeit_cost_targets(&self) -> impl Iterator<Item = &Piece> {
        self.corp
            .forfeitable_agendas()
            .chain(self.forfeit_substitutes())
    }

    fn derez_candidates(&self, subtype: &'static str) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(move |p| p.rezzed && self.ice_has_type(p, subtype))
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
        match self.printed_rez_cost(print) {
            Some(Cost::ForfeitOrTrashHq(n)) => (self.corp.can_forfeit()
                || self.corp.hand.len() >= usize::from(n))
            .then_some(cost)
            .ok_or("Requires 3 cards in HQ or an agenda to forfeit."),
            Some(extra) if extra.requires_forfeit() => self
                .forfeit_cost_targets()
                .next()
                .map(|_| cost)
                .ok_or("Forfeit an agenda"),
            Some(Cost::Forfeit {
                discount: Some(discount),
                ..
            }) if self.corp.can_forfeit() => Ok(discount.price(cost)),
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
            // A face-down HQ discard never identifies the private card.
            self.queue.push(Task::RevealPaid {
                source,
                paid,
                quote: Box::default(),
            });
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
            }) if !self.corp.can_forfeit() => self.pay_rez_price(source, cost),
            Some(Cost::ForfeitOrTrashHq(n))
                if !self.corp.can_forfeit() || self.corp.hand.len() < usize::from(n) =>
            {
                let can_forfeit = self.corp.can_forfeit();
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
            Some(extra) if extra.requires_forfeit() => {
                out.extend(self.forfeit_cost_targets().map(|p| Action::Select(p.uid)));
            }
            Some(Cost::Forfeit { .. }) => {
                out.extend(
                    self.corp
                        .forfeitable_agendas()
                        .map(|p| Action::Select(p.uid)),
                );
                if self.rez_funds(source) >= cost {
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
                if self.corp.can_forfeit() {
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
                    let paid = discount.price(cost);
                    let mut quote = RezPrice::capture(self, source, cost);
                    quote.extra.push(crate::AdditionalRez::ForfeitDiscount {
                        agenda: self.piece(agenda).ok_or("Missing forfeited agenda")?.id,
                        amount: paid - cost,
                    });
                    self.queue.push(Task::CompleteRez {
                        source,
                        cost: paid,
                        quote: Box::new(quote),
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
        quote: RezPrice,
    ) -> Result<()> {
        use crate::AdditionalRez;
        let extra = self.rez_cost(source).ok_or("Missing printed rez cost")?;
        self.queue.push(Task::RevealPaid {
            source,
            paid,
            quote: Box::new(quote),
        });
        match (extra, payment) {
            (extra, Action::Select(uid))
                if extra.requires_forfeit() && self.forfeit_substitutes().any(|p| p.uid == uid) =>
            {
                self.rez_card_payment(source, uid, AdditionalRez::Trash);
                self.trash_corp_cost(uid)
            }
            (Cost::Forfeit { .. }, Action::Select(uid)) => {
                self.rez_card_payment(source, uid, AdditionalRez::Forfeit);
                self.forfeit(uid)
            }
            (Cost::DerezIce { .. }, Action::Select(uid)) => {
                self.rez_card_payment(source, uid, AdditionalRez::Derez);
                self.derez(uid)
            }
            (Cost::ForfeitOrTrashHq(_), Action::Answer(true)) if self.corp.can_forfeit() => self
                .effects(
                    Corp,
                    source,
                    &[Effect::Corp(cards::CorpEffect::Forfeit {
                        count: 1,
                        repeat_on_full: false,
                    })],
                ),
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
                self.rez_payment(source, AdditionalRez::BadPublicity);
                self.effects(Corp, source, &[Effect::BadPublicity(1)])
            }
            (Cost::BadPublicityOrTag, Action::Answer(false)) => {
                self.rez_payment(source, AdditionalRez::RemoveTag);
                self.remove_tags_for(Corp, 1, Some(crate::TagPurpose::Rez))
            }
            _ => Err("Invalid additional rez cost"),
        }
    }

    /// A nested pick may finish on a later move. Write only to the
    /// continuation of the same physical card, before its observers run.
    fn rez_payment(&mut self, source: Uid, cost: crate::AdditionalRez) {
        if let Some(Task::RevealPaid {
            source: card,
            quote,
            ..
        }) = self.queue.last_mut()
            && source == *card
        {
            quote.extra.push(cost);
        }
    }

    pub(crate) fn rez_card_payment(
        &mut self,
        source: Uid,
        uid: Uid,
        kind: fn(crate::PrintId) -> crate::AdditionalRez,
    ) {
        if let Some(p) = self.piece(uid) {
            self.rez_payment(source, kind(p.id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Server, id,
        test_support::{install, restore, table},
    };

    #[test]
    fn local_rez_text_precedes_identity_and_earlier_server_observers() {
        for attacked in ["remote2", "hq"] {
            let mut g = table();
            g.corp.identity.id = id("the_foundry_refining_the_process").unwrap();
            let identity = g.corp.identity.uid;
            let prototype = install(&mut g, "working_prototype");
            let mut first = Server::new("remote1".into());
            first.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
            g.servers.push(first);
            let ping = install(&mut g, "ping");
            let mut second = Server::new("remote2".into());
            second.ice = std::mem::take(&mut g.server_mut("hq").unwrap().ice);
            second.ice[0].rezzed = false;
            g.servers.push(second);
            crate::run::start(&mut g, attacked, None, cards::Run::ANY).unwrap();
            g.complete_rez(ping, 0).unwrap();
            g.settle().unwrap();

            let observers = [
                (identity, Event::FirstIceRezzed),
                (prototype, Event::CardRezzed),
            ];
            let mut expected = observers.to_vec();
            if attacked == "remote2" {
                expected.insert(0, (ping, Event::RezzedAgainstThisServer));
            }
            assert_eq!(g.order_occurrences().collect::<Vec<_>>(), expected);
            let menu = g.actions();
            assert_eq!(menu.len(), expected.len());
            let mut resumed = restore(&g);
            for (action, (source, event)) in menu.iter().zip(expected) {
                assert_eq!(resumed.ordered_source(action), Some(source));
                assert_eq!(resumed.ordered_event(action), Some(event));
                assert_eq!(resumed.order_subject(action), Some(ping));
            }
            if attacked == "remote2" {
                resumed.apply(menu[0].clone()).unwrap();
                assert_eq!(resumed.runner.tags, 1);
                assert_eq!(resumed.order_occurrences().collect::<Vec<_>>(), observers);
            }
        }
    }
}
