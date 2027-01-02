//! Pay a printed rez cost before revealing the card. A free rez bypasses
//! the entire exchange, even when the default price is already zero.
use super::rez_price::RezCharge;
use super::*;
use crate::effects::Task;
use cards::rez::{Cost, Discount};

/// The same legal methods drive the minimum quote, forced answers, the
/// payment menu and the final check after selecting funding accounts.
enum Method {
    Credits,
    Discount(Discount),
    Forfeit,
    Derez(&'static str),
    Alternatives {
        yes: Option<Payment>,
        no: Option<Payment>,
    },
}

impl Method {
    fn discount(&self) -> Option<Discount> {
        match self {
            Self::Discount(d) => Some(*d),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Payment {
    Forfeit(Uid),
    Substitute(Uid),
    Derez(Uid),
    ChooseForfeit,
    RevealTrashHq(u8),
    BadPublicity,
    RemoveTag,
}

/// Checked before the first credit is spent. The random payment is in
/// addition to every printed payment, and stays private throughout.
pub(crate) struct AdditionalPayment {
    source: Uid,
    payment: Payment,
    random_trash: bool,
}

impl AdditionalPayment {
    pub(crate) fn pick_purpose(&self) -> Option<crate::terms::PickPurpose> {
        use crate::terms::PickPurpose;
        match self.payment {
            Payment::Forfeit(_) => Some(PickPurpose::Forfeit),
            Payment::Substitute(_) => Some(PickPurpose::Trash),
            Payment::Derez(_) => Some(PickPurpose::Derez),
            _ => None,
        }
    }
}

impl Game {
    /// The same physical source, active-run and subject filters govern
    /// both the forecast and the instructions queued after payment.
    pub(crate) fn own_rez_triggers<'a>(
        &'a self,
        card: &'a Piece,
    ) -> impl Iterator<Item = crate::triggers::CorpInstruction> + 'a {
        // "This server" follows a host (CR 4.6.6k), even for ice that
        // isn't protecting it. The attack must still be in progress.
        let local = self.active_run().is_some_and(|run| {
            self.installed_site(card.uid)
                .is_some_and(|site| run.server == site.id)
        });
        std::iter::once(Event::Rezzed)
            .chain(local.then_some(Event::RezzedAgainstThisServer))
            .filter_map(move |event| self.instruction_on(card, event, card))
    }

    /// One rez can match the rezzed copy, the identity and cards on several
    /// servers. Capture the physical subject before either seat responds.
    pub(crate) fn corp_rez_instructions(
        &self,
        card: &Piece,
        first_ice: bool,
    ) -> Vec<crate::triggers::CorpInstruction> {
        use Event::*;
        let ice = card.id.card().kind == Kind::Ice;
        let foreign = self.foreign_print(card.id);
        let identity = &self.corp.identity;
        let mut instructions: Vec<_> = self.own_rez_triggers(card).collect();
        let mut include = |source: &Piece, event| {
            instructions.extend(self.instruction_on(source, event, card));
        };
        if ice {
            include(identity, IceRezzed);
        }
        if first_ice {
            include(identity, FirstIceRezzed);
        }
        if identity.used != Some(self.serial) && self.corp_has_type(card, "advertisement") {
            include(identity, FirstAdvertisementRez);
        }
        for site in &self.servers {
            let here = site.has_installation(card.uid);
            let protecting = site.protects(card.uid);
            for p in site.non_ice().filter(|p| p.rezzed) {
                include(p, CardRezzed);
                if here && p.uid != card.uid {
                    include(p, OtherRezzedHere);
                }
                if ice {
                    include(p, IceRezzed);
                    if protecting {
                        include(p, IceRezzedHere);
                    }
                }
                if foreign {
                    include(p, ForeignCorpCard);
                }
            }
            for p in site.installed_ice().filter(|p| p.rezzed) {
                include(p, CardRezzed);
            }
        }
        instructions
    }

    pub(crate) fn rez_triggers(&mut self, uid: Uid, first_ice: bool) -> Result<()> {
        let card = self.piece(uid).ok_or("Missing rezzed card")?;
        let instructions = self.corp_rez_instructions(card, first_ice);
        if instructions
            .iter()
            .any(|t| t.source == self.corp.identity.uid && t.event == Event::FirstAdvertisementRez)
        {
            self.corp.identity.used = Some(self.serial);
        }
        // Even a lone Corp observer must still be active after the Runner's
        // earlier reactions have resolved. Queue it with the same liveness
        // check as a group instead of committing its effects here.
        self.queue_instructions(Event::Rezzed, Some(uid), instructions);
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
            self.rezzed_text(p)
                .is_some_and(|d| d.modifiers.contains(&cards::Modifier::ReplacesForfeit))
                && !self.fixed_installation(p)
                && !self.immune_to_trash(p)
        })
    }

    pub(crate) fn forfeit_cost_targets(&self) -> impl Iterator<Item = &Piece> {
        self.corp
            .forfeitable_agendas()
            .chain(self.forfeit_substitutes())
    }

    fn derez_candidates(&self, subtype: &'static str) -> impl Iterator<Item = &Piece> {
        self.rezzed_ice()
            .filter(move |p| !self.fixed_installation(p) && self.ice_has_type(p, subtype))
    }

    /// Reserve the public surcharge even for a root with a printed cost.
    /// The remaining HQ cards can be committed to the printed payment.
    pub(crate) fn root_rez_hq(&self) -> Option<(usize, bool)> {
        let random_trash = self
            .current_modifiers()
            .any(|m| m == cards::Modifier::RandomTrashForRootRez);
        let available = self
            .corp
            .hand
            .len()
            .checked_sub(usize::from(random_trash))?;
        Some((available, random_trash))
    }

    fn rez_method(&self, print: PrintId) -> Result<(Method, bool)> {
        let (hq, random_trash) = if print.card().kind == Kind::Ice {
            (self.corp.hand.len(), false)
        } else {
            self.root_rez_hq().ok_or("Not enough cards in HQ.")?
        };
        if let Some(reason) = self.rez_restriction(print) {
            return Err(reason);
        }
        let method = match self.printed_rez_cost(print) {
            None => Method::Credits,
            Some(Cost::ForfeitOrTrashHq(n)) => {
                let yes = self.corp.can_forfeit().then_some(Payment::ChooseForfeit);
                let no = (hq >= usize::from(n)).then_some(Payment::RevealTrashHq(n));
                if yes.is_none() && no.is_none() {
                    return Err(if random_trash {
                        "Not enough cards in HQ."
                    } else {
                        "Requires 3 cards in HQ or an agenda to forfeit."
                    });
                }
                Method::Alternatives { yes, no }
            }
            Some(Cost::BadPublicityOrTag) => Method::Alternatives {
                yes: Some(Payment::BadPublicity),
                no: self.can_pay_tags(1).then_some(Payment::RemoveTag),
            },
            Some(Cost::Forfeit { discount: None, .. }) => {
                self.forfeit_cost_targets()
                    .next()
                    .ok_or("Forfeit an agenda")?;
                Method::Forfeit
            }
            Some(Cost::Forfeit {
                discount: Some(discount),
                ..
            }) => {
                if self.corp.can_forfeit() {
                    Method::Discount(discount)
                } else {
                    Method::Credits
                }
            }
            Some(Cost::DerezIce {
                subtype,
                requirement,
                ..
            }) => {
                self.derez_candidates(subtype).next().ok_or(requirement)?;
                Method::Derez(subtype)
            }
        };
        Ok((method, random_trash))
    }

    fn rez_method_for(&self, source: Uid) -> Result<(Method, bool)> {
        self.rez_method(self.piece(source).ok_or("Missing rez target")?.id)
    }

    /// Check the printed method alone. Installed cards also have to cover
    /// any mandatory payments specific to that copy (see rez_minimum_for).
    pub fn rez_minimum(&self, print: PrintId, cost: i16) -> Result<i16> {
        Ok(RezCharge::committed(cost, 0).minimum(self.rez_method(print)?.0.discount()))
    }

    /// A replacement is a choice of price, not an additional payment.
    pub(super) fn rez_requirements(
        &self,
        print: PrintId,
        charge: RezCharge,
    ) -> Result<(i16, bool)> {
        let (method, trash) = self.rez_method(print)?;
        let additional = trash || !matches!(method, Method::Credits | Method::Discount(_));
        Ok((charge.minimum(method.discount()), additional))
    }

    /// A forfeit reduces or replaces the rez cost, never additional fees.
    /// Calculate this before forfeiting or spending any credits, since the
    /// fee can depend on both the card's live subroutines and the Corp's pool.
    pub fn rez_minimum_for(&self, card: &Piece, cost: i16) -> Result<i16> {
        let discount = self.rez_method(card.id)?.0.discount();
        let additional = if discount.is_some() && cost > 0 && card.id.card().kind == Kind::Ice {
            self.ice_rez_tax_with(card, |_, _| {}).1
        } else {
            0
        };
        Ok(RezCharge::committed(cost, additional).minimum(discount))
    }

    pub(crate) fn install_locked(&self, uid: Uid) -> bool {
        self.score_locks
            .iter()
            .any(|lock| lock.target == Some(uid) && lock.scope != crate::ScoreScope::Score)
    }

    pub(crate) fn rez_locked(&self, uid: Uid) -> bool {
        self.install_locked(uid) || self.runner_state.turn_effects.no_rez.contains(&uid)
    }

    /// Only an ordinary rez pays this surcharge. A printed price of zero
    /// is still an ordinary rez, whereas a free rez skips all costs.
    pub(crate) fn pay_rez_price(&mut self, source: Uid, cost: i16) -> Result<()> {
        if self
            .piece(source)
            .is_some_and(|p| p.id.card().kind != Kind::Ice)
        {
            match self.root_rez_hq() {
                None => return Ok(()),
                Some((_, true)) => {
                    return crate::pay::corp::Bill::RezWithDiscard(source).pay(self, cost);
                }
                Some((_, false)) => (),
            }
        }
        self.rez(source, cost)
    }

    pub(crate) fn pending_rez_target(&self, source: Uid) -> bool {
        if let Some(p) = self.corp_targets().find(|p| p.uid == source) {
            return !p.rezzed;
        }
        // Older positions kept a hosted installation among holdings.
        // A storage host alone does not make its contents installed.
        self.hosted.iter().any(|p| {
            p.uid == source
                && !p.rezzed
                && p.host
                    .and_then(|uid| self.corp_targets().find(|h| h.uid == uid))
                    .is_some_and(|host| self.accepts_install(host, p))
        })
    }

    /// A random HQ loss is another component of the same price. Select
    /// from the remaining copies after all explicit choices, before any
    /// payment reaction (CR 1.16.10b). Consume the saved obligation once.
    fn rez_surcharge(&mut self, source: Uid, reserved: &[Uid]) -> Result<Option<Uid>> {
        let Some((_, random_trash)) = self.paid_rez_mut(source) else {
            return Ok(None);
        };
        if !std::mem::take(random_trash) {
            return Ok(None);
        }
        self.random_rez_card(reserved)
            .map(Some)
            .ok_or("Not enough cards in HQ.")
    }

    fn random_rez_card(&mut self, reserved: &[Uid]) -> Option<Uid> {
        let available = self
            .corp
            .hand
            .len()
            .checked_sub(reserved.len())
            .filter(|n| *n > 0)?;
        let i = self.random(available);
        self.corp
            .hand
            .iter()
            .filter(|p| !reserved.contains(&p.uid))
            .nth(i)
            .map(|p| p.uid)
    }

    pub(crate) fn forfeit_payment(&mut self, source: Uid, chosen: &[Uid]) -> Result<()> {
        for &uid in chosen {
            self.rez_card_payment(source, uid, crate::AdditionalRez::Forfeit);
        }
        let loss = self.rez_surcharge(source, &[])?;
        self.forfeit_with_hq(chosen, loss)
    }

    pub(crate) fn pay_revealed_trash(&mut self, source: Uid, chosen: Vec<Uid>) -> Result<()> {
        use crate::state::HqTrash;
        for &uid in &chosen {
            self.reveal_by_corp(self.piece(uid).ok_or("Missing card in HQ")?.id);
            self.rez_card_payment(source, uid, crate::AdditionalRez::RevealTrash);
        }
        let private = self.rez_surcharge(source, &chosen)?;
        let cards = chosen
            .into_iter()
            .map(|uid| (uid, HqTrash::Revealed))
            .chain(private.map(|uid| (uid, HqTrash::Cost)))
            .collect();
        self.trash_hq_batch(cards, Vec::new())
    }

    pub(crate) fn finish_rez_costs(
        &mut self,
        source: Uid,
        paid: i16,
        quote: Box<RezPrice>,
        random_trash: bool,
    ) -> Result<()> {
        // Printed payments and their reactions may have removed the
        // incoming card or emptied HQ. Never reveal an unpaid card.
        if !quote.pending(self, source) {
            return Ok(());
        }
        if !random_trash {
            return self.complete_quoted_rez(source, paid, *quote);
        }
        // A credit-only rez can reach this point directly. Older saves
        // paused inside a printed payment reaction also still owe the loss.
        let Some(uid) = self.random_rez_card(&[]) else {
            return Ok(());
        };
        self.queue.push(Task::RevealPaid {
            source,
            paid,
            quote,
            random_trash: false,
        });
        self.trash_corp_cost(uid)
    }

    pub(crate) fn begin_rez(&mut self, source: Uid, cost: i16) -> Result<()> {
        if self.rez_locked(source) {
            return Err("The Corp can’t score or rez this card this turn.");
        }
        match self.rez_method_for(source)?.0 {
            Method::Credits => self.pay_rez_price(source, cost),
            Method::Alternatives { yes, no } if yes.is_none() || no.is_none() => {
                self.settle_rez(source, cost, Action::Answer(yes.is_some()))
            }
            _ => self.ask(Corp, Corp, source, Effect::RezPayment(cost)),
        }
    }

    pub(crate) fn rez_payments(&self, source: Uid, cost: i16, out: &mut Vec<Action>) {
        let Ok((method, _)) = self.rez_method_for(source) else {
            return;
        };
        match method {
            Method::Forfeit => {
                out.extend(self.forfeit_cost_targets().map(|p| Action::Select(p.uid)));
            }
            Method::Discount(_) => {
                out.extend(
                    self.corp
                        .forfeitable_agendas()
                        .map(|p| Action::Select(p.uid)),
                );
                if self.rez_funds(source) >= cost {
                    out.push(Action::Answer(false));
                }
            }
            Method::Derez(subtype) => {
                out.extend(
                    self.derez_candidates(subtype)
                        .map(|p| Action::Select(p.uid)),
                );
            }
            Method::Alternatives { yes, no } => {
                if yes.is_some() {
                    out.push(Action::Answer(true));
                }
                if no.is_some() {
                    out.push(Action::Answer(false));
                }
            }
            Method::Credits => (),
        }
    }

    pub(crate) fn additional_payment(
        &self,
        source: Uid,
        action: &Action,
    ) -> Result<AdditionalPayment> {
        let (method, random_trash) = self.rez_method_for(source)?;
        let payment = match (method, action) {
            (Method::Forfeit, &Action::Select(uid))
                if self.corp.forfeitable_agendas().any(|p| p.uid == uid) =>
            {
                Some(Payment::Forfeit(uid))
            }
            (Method::Forfeit, &Action::Select(uid))
                if self.forfeit_substitutes().any(|p| p.uid == uid) =>
            {
                Some(Payment::Substitute(uid))
            }
            (Method::Derez(subtype), &Action::Select(uid))
                if self.derez_candidates(subtype).any(|p| p.uid == uid) =>
            {
                Some(Payment::Derez(uid))
            }
            (Method::Alternatives { yes, .. }, Action::Answer(true)) => yes,
            (Method::Alternatives { no, .. }, Action::Answer(false)) => no,
            _ => None,
        }
        .ok_or("Invalid additional rez cost")?;
        Ok(AdditionalPayment {
            source,
            payment,
            random_trash,
        })
    }

    /// A second decision may accept a discount by forfeiting a particular
    /// agenda. All other additional costs leave the quoted credit price intact.
    pub(crate) fn rez_payment_price(
        &self,
        source: Uid,
        cost: i16,
        payment: &Action,
    ) -> Option<i16> {
        if matches!(payment, Action::Select(_))
            && matches!(self.rez_method_for(source).ok()?.0, Method::Discount(_))
        {
            self.rez_minimum_for(self.piece(source)?, cost).ok()
        } else {
            Some(cost)
        }
    }

    pub(crate) fn settle_rez(&mut self, source: Uid, cost: i16, payment: Action) -> Result<()> {
        if let Method::Discount(_) = self.rez_method_for(source)?.0 {
            return match payment {
                Action::Select(agenda)
                    if self.corp.forfeitable_agendas().any(|p| p.uid == agenda) =>
                {
                    // The agenda and the remaining credits pay one price
                    // (CR 1.16.2e). Quote before either component moves.
                    let paid = self
                        .rez_payment_price(source, cost, &payment)
                        .ok_or("Missing rez target")?;
                    let mut quote = RezPrice::capture(self, source, cost);
                    quote.extra.push(crate::AdditionalRez::ForfeitDiscount {
                        agenda: self.piece(agenda).ok_or("Missing forfeited agenda")?.id,
                        amount: paid - cost,
                    });
                    quote.forfeit = Some(agenda);
                    crate::pay::corp::Bill::QuotedRez(source, Box::new(quote)).pay(self, paid)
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
        checked: AdditionalPayment,
        paid: i16,
        quote: RezPrice,
    ) -> Result<()> {
        use crate::AdditionalRez;
        let AdditionalPayment {
            source,
            payment,
            random_trash,
        } = checked;
        self.queue.push(Task::RevealPaid {
            source,
            paid,
            quote: Box::new(quote),
            random_trash,
        });
        match payment {
            Payment::Substitute(uid) => {
                self.rez_card_payment(source, uid, AdditionalRez::Trash);
                if let Some(loss) = self.rez_surcharge(source, &[])? {
                    self.trash_corp_cost(loss)?;
                }
                self.trash_corp_cost(uid)
            }
            Payment::Forfeit(uid) => self.forfeit_payment(source, &[uid]),
            Payment::Derez(uid) => {
                self.rez_card_payment(source, uid, AdditionalRez::Derez);
                self.derez(uid)
            }
            Payment::ChooseForfeit => {
                self.effects(Corp, source, &[Effect::Forfeit(cards::Forfeit::Cost(Corp))])
            }
            Payment::RevealTrashHq(n) => self.effects(
                Corp,
                source,
                &[Effect::Corp(cards::CorpEffect::Batch(
                    cards::orders::Batch::RevealTrashHq(n),
                ))],
            ),
            Payment::BadPublicity => {
                self.rez_payment(source, AdditionalRez::BadPublicity);
                self.effects(Corp, source, &[Effect::BadPublicity(1)])
            }
            Payment::RemoveTag => {
                self.rez_payment(source, AdditionalRez::RemoveTag);
                self.pay_tags(Corp, 1, Some(crate::TagPurpose::Rez))
            }
        }
    }

    /// A nested pick may finish on a later move. Write only to the
    /// continuation of the same physical card, before its observers run.
    fn rez_payment(&mut self, source: Uid, cost: crate::AdditionalRez) {
        if let Some((quote, _)) = self.paid_rez_mut(source) {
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
    fn hosted_ice_knows_its_server_but_does_not_protect_it() {
        for hosted in [true, false] {
            let mut g = table();
            g.corp.identity.id = id("the_foundry_refining_the_process").unwrap();
            let center = install(&mut g, "awakening_center");
            let surat = install(&mut g, "surat_city_grid");
            let analyzer = install(&mut g, "traffic_analyzer");
            let destination = if hosted {
                format!("host/{}", g.uid(center))
            } else {
                "hq".into()
            };
            g.corp.hand[0].id = id("hakarl_1_0").unwrap();
            let ice = g.corp.hand[0].uid;
            g.install_corp(ice, destination, 0).unwrap();
            g.settle().unwrap();
            crate::run::start(&mut g, "hq", None, cards::Run::ANY).unwrap();
            g.complete_rez(ice, 0).unwrap();
            g.settle().unwrap();

            let resumed = restore(&g);
            let events: Vec<_> = resumed.order_occurrences().collect();
            assert!(events.contains(&(ice, Event::RezzedAgainstThisServer)));
            assert!(events.contains(&(g.corp.identity.uid, Event::FirstIceRezzed)));
            assert!(events.contains(&(surat, Event::OtherRezzedHere)));
            assert_eq!(events.contains(&(analyzer, Event::IceRezzedHere)), !hosted);
            assert_eq!(events.len(), if hosted { 3 } else { 4 });
        }
    }

    #[test]
    fn councilman_and_surat_can_each_answer_a_hosted_asset_rez() {
        let mut g = table();
        let plaza = install(&mut g, "worlds_plaza");
        let surat = install(&mut g, "surat_city_grid");
        let mut remote = Server::new("remote1".into());
        remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
        g.servers.push(remote);
        let receiver = install(&mut g, "ice_wall");
        g.piece_mut(receiver).unwrap().rezzed = false;
        let councilman = install(&mut g, "councilman");
        g.corp.hand[0].id = id("pad_campaign").unwrap();
        let pad = g.corp.hand[0].uid;
        g.install_corp(pad, format!("host/{}", g.uid(plaza)), 0)
            .unwrap();
        g.settle().unwrap();
        g.complete_rez(pad, 0).unwrap();
        g.settle().unwrap();
        let mut g = restore(&g);
        assert_eq!(g.prompt.unwrap().source, councilman);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.prompt.unwrap().source, surat);
        assert_eq!(g.side, crate::Side::Corp);
        assert!(g.actions().contains(&Action::Select(receiver)));
        let pool = g.corp.credits;
        for accept in [false, true] {
            let mut branch = restore(&g);
            branch
                .apply(if accept {
                    Action::Select(receiver)
                } else {
                    Action::Answer(false)
                })
                .unwrap();
            assert!(branch.prompt.is_none());
            assert!(branch.piece(pad).unwrap().rezzed);
            assert_eq!(branch.piece(receiver).unwrap().rezzed, accept);
            assert_eq!(branch.corp.credits, pool);
        }
    }

    #[test]
    fn a_rez_preview_stops_for_a_local_discount_but_not_a_distant_trace() {
        for (observer, local) in [("surat_city_grid", true), ("traffic_analyzer", false)] {
            let mut g = table();
            let source = install(&mut g, observer);
            if !local {
                let card = g.server_mut("hq").unwrap().root.pop().unwrap();
                g.server_mut("rd").unwrap().root.push(card);
            }
            let ice = install(&mut g, "ice_wall");
            g.piece_mut(ice).unwrap().rezzed = false;
            let other = install(&mut g, "eli_1_0");
            g.piece_mut(other).unwrap().rezzed = false;
            g.apply(Action::Run("hq".into())).unwrap();
            let rez = Action::Rez {
                uid: other,
                cost: 3,
            };
            for _ in 0..12 {
                if g.actions().contains(&rez) {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            assert!(g.actions().contains(&rez));
            assert_eq!(g.preview_approach(&rez).is_none(), local);
            g.apply(rez).unwrap();
            assert_eq!(g.prompt.map(|p| p.source), local.then_some(source));
            if local {
                assert!(g.actions().contains(&Action::Select(ice)));
                g.apply(Action::Answer(false)).unwrap();
                assert!(!g.piece(ice).unwrap().rezzed);
            }
        }
    }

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
