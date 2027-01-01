//! The fee and each contribution come from the same live calculation.
//! Materialize the breakdown only when signing, presenting or recording a price.
use super::*;
use crate::installation::InstalledTarget;
use cards::orders::RezWaiver;
use cards::rez::{Budget, Change, Discount, IceAdjustment};

/// Ignoring *all* costs uses rez_free, which bypasses both the credit
/// calculation and the printed payment. These grants only affect credits.
enum Grant {
    Discount(i16),
    Waive(RezWaiver),
}

/// Signed ordinary adjustments must survive until the receipt is checked.
struct RezTerms {
    ordinary: i32,
    additional: i32,
}

/// Only the committed price or discount travels with an existing prompt.
/// Calculate eligibility and any additional costs from the live card.
pub(crate) struct RezOffer {
    pub(crate) cost: i16,
    pub(crate) additional: bool,
    ordinary: i32,
}

impl RezOffer {
    /// A priced offer carries the discount, not the total. These credits
    /// pay only the ordinary portion, leaving the additional fee intact.
    pub(crate) fn waive_ordinary(&self, uid: Uid) -> Option<cards::Selection> {
        let discount = i16::try_from(self.ordinary.max(0)).ok()?;
        self.cost.checked_add(discount)?;
        Some(cards::Selection::OptionalRez { uid, discount })
    }
}

impl RezTerms {
    fn charge(&self, grant: Grant) -> Option<RezCharge> {
        let (ordinary, additional) = match grant {
            Grant::Discount(n) => ((self.ordinary - i32::from(n)).max(0), self.additional),
            Grant::Waive(RezWaiver::RezCost) => (0, self.additional),
            Grant::Waive(RezWaiver::CreditCosts) => (0, 0),
        };
        Some(RezCharge {
            total: ordinary.checked_add(additional)?.try_into().ok()?,
            additional: additional.try_into().ok()?,
        })
    }
}

/// A choice commits to the total. A later exchange may only reduce the
/// ordinary portion, even when it replaces the entire rez cost.
#[derive(Clone, Copy)]
pub(super) struct RezCharge {
    total: i16,
    additional: i16,
}

impl RezCharge {
    pub(super) fn committed(total: i16, additional: i32) -> Self {
        Self {
            total,
            additional: crate::bounded_stat(additional).min(total),
        }
    }

    pub(super) fn minimum(self, discount: Option<Discount>) -> i16 {
        match discount {
            Some(d) => self.additional + d.price(self.total - self.additional),
            None => self.total,
        }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RezPrice {
    /// A discount or additional payment can open reactions while this
    /// copy is still facedown. A reinstall does not inherit its payment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    installation: Option<InstalledTarget>,
    /// The chosen agenda is still in the score area until the credit
    /// allocation commits. Older quotes collected this component first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) forfeit: Option<Uid>,
    pub(crate) extra: Vec<crate::AdditionalRez>,
    parts: Vec<(Option<Source>, i16)>,
}

impl RezPrice {
    pub(crate) fn capture(g: &Game, uid: Uid, paid: i16) -> Self {
        // Capture the rules target even without a journal. Only the
        // price breakdown depends on the recording policy.
        let committed = Self {
            installation: g.piece(uid).map(InstalledTarget::from),
            ..Self::default()
        };
        if g.activity.is_none() {
            return committed;
        }
        let Some(mut q) = g
            .piece(uid)
            .and_then(|p| g.rez_quote(p))
            .filter(|q| q.paid >= paid)
        else {
            return committed;
        };
        // Freeze the granting effect's reduction alongside the ordinary
        // modifiers. A later forfeit reduces this price a second time.
        if paid < q.paid {
            let source = g
                .queue
                .origin()
                .and_then(|o| o.cause.source())
                .filter(|s| s.uid != uid);
            q.parts.push((source, paid - q.paid));
        }
        Self {
            parts: q.parts,
            ..committed
        }
    }

    pub(crate) fn bound(&self) -> bool {
        self.installation.is_some() || self.forfeit.is_some()
    }

    pub(crate) fn pending(&self, g: &Game, source: Uid) -> bool {
        g.pending_rez_target(source)
            && self
                .forfeit
                .is_none_or(|uid| g.corp.forfeitable_agendas().any(|p| p.uid == uid))
            && self.installation.is_none_or(|expected| {
                g.piece(source)
                    .is_some_and(|p| InstalledTarget::from(p) == expected)
            })
    }

    pub(super) fn record(self, g: &mut Game, owner: Option<crate::EventRef>, base: i16, paid: i16) {
        let exchanged = self
            .extra
            .iter()
            .any(|extra| matches!(extra, crate::AdditionalRez::ForfeitDiscount { .. }));
        if let (Some(owner), Some(activity)) = (owner, &mut g.activity) {
            activity
                .modifiers
                .extend(
                    self.extra
                        .into_iter()
                        .map(|cost| crate::ModifierChange::AdditionalRez {
                            receipt: owner.id,
                            base,
                            paid,
                            cost,
                        }),
                );
        }
        if self.parts.is_empty() && !exchanged {
            return g.record_grant(owner, base, paid);
        }
        let (Some(owner), Some(activity)) = (owner, &mut g.activity) else {
            return;
        };
        for (source, amount) in self.parts {
            activity.modifiers.push(crate::ModifierChange::Price {
                receipt: owner.id,
                source,
                base,
                paid,
                amount,
            });
        }
    }
}

impl Game {
    fn rez_terms(&self, p: &Piece, contribute: impl FnMut(Option<Uid>, i16)) -> Option<RezTerms> {
        match p.id.card().kind {
            Kind::Ice => self.ice_rez_cost_with(p, contribute),
            Kind::Asset | Kind::Upgrade => Some(RezTerms {
                ordinary: self.root_rez_cost_with(p, contribute)?.into(),
                additional: 0,
            }),
            _ => None,
        }
    }

    fn rez_price_before_funding(&self, p: &Piece) -> Option<RezTerms> {
        if p.rezzed || self.rez_locked(p.uid) {
            return None;
        }
        if p.id.card().kind == Kind::Ice
            && (!self.ice_rez_available(0) || self.outer_ice_blocked(p))
        {
            return None;
        }
        self.rez_terms(p, |_, _| {})
    }

    fn rez_offer(&self, p: &Piece, grant: Grant) -> Option<RezOffer> {
        let terms = self.rez_price_before_funding(p)?;
        let charge = terms.charge(grant)?;
        let (min, non_credit) = self.rez_requirements(p.id, charge).ok()?;
        (min <= self.corp.credits || min <= self.rez_funds(p.uid)).then_some(RezOffer {
            cost: charge.total,
            additional: charge.additional > 0 || non_credit,
            ordinary: terms.ordinary,
        })
    }

    pub fn discounted_rez_cost(&self, p: &Piece, discount: i16) -> Option<i16> {
        self.discounted_rez(p, discount).map(|offer| offer.cost)
    }

    pub(crate) fn discounted_rez(&self, p: &Piece, discount: i16) -> Option<RezOffer> {
        // Preserve the original numeric interface for existing callers.
        if discount == i16::MAX {
            self.waived_rez(p, RezWaiver::CreditCosts)
        } else {
            self.rez_offer(p, Grant::Discount(discount))
        }
    }

    pub(crate) fn waived_rez(&self, p: &Piece, waiver: RezWaiver) -> Option<RezOffer> {
        self.rez_offer(p, Grant::Waive(waiver))
    }

    pub fn rez_quote(&self, p: &Piece) -> Option<crate::terms::PriceQuote> {
        let base = p.id.card().cost?;
        let mut parts = Vec::new();
        let collect = |uid: Option<Uid>, amount: i16| {
            if amount == 0 {
                return;
            }
            let source = uid
                .and_then(|uid| {
                    if uid == p.uid {
                        Some(p)
                    } else {
                        self.public_piece(uid)
                    }
                })
                .map(Source::from);
            parts.push((source, amount));
        };
        let terms = self.rez_terms(p, collect)?;
        let charge = terms.charge(Grant::Discount(0))?;
        let adjustment = terms.ordinary - i32::from(base) + terms.additional;
        let quote =
            crate::terms::PriceQuote::checked(p.uid, base, adjustment, charge.additional, parts);
        debug_assert_eq!(quote.as_ref().map(|q| q.paid), Ok(charge.total));
        quote.ok()
    }

    /// Active sources are shared with the seat observation. A local
    /// tax follows the host even when the original server has changed.
    pub(crate) fn rig_ice_modifiers(
        &self,
    ) -> impl Iterator<Item = (&Piece, Option<&str>, IceAdjustment)> {
        runner::active(self).flat_map(move |source| {
            self.ability_text(source)
                .into_iter()
                .flat_map(|d| d.modifiers)
                .filter_map(move |m| {
                    let term = IceAdjustment::runner(*m)?;
                    let site = if matches!(term, IceAdjustment::Here(_)) {
                        Some(self.installed_site(source.host?)?.id.as_str())
                    } else {
                        None
                    };
                    Some((source, site, term))
                })
        })
    }
    pub(crate) fn corp_ice_modifiers(&self) -> impl Iterator<Item = (&Piece, IceAdjustment)> {
        self.corp_sources()
            .flat_map(move |source| {
                definition(source.id)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .filter_map(move |m| {
                        let term = IceAdjustment::corporation(*m, || {
                            trace7_cards::tag_amount(self.effective_tags())
                        })?;
                        Some((source, term))
                    })
            })
            .chain(
                self.ice_discounts_from_agendas()
                    .map(|(p, n)| (p, IceAdjustment::Price(-n))),
            )
    }
    /// Price the next offered purchase without mutating a game or
    /// predicting a payment choice. Do not discount mandatory extra costs.
    pub(crate) fn supported_ice_price(
        &self,
        support: &Piece,
        price: i16,
        ice: &Piece,
        here: bool,
    ) -> Option<i64> {
        let mut discount = 0i16;
        for &m in definition(support.id)?.modifiers {
            if let cards::Modifier::IceRezDiscountHere(n) = m
                && here
            {
                discount = discount.saturating_add(n);
            } else if let Some(term) =
                IceAdjustment::corporation(m, || trace7_cards::tag_amount(self.effective_tags()))
                && let Some(Change::Price(n)) = self.ice_price_change(ice, term)
            {
                discount = discount.saturating_sub(n);
            }
        }
        let account = self.new_rez_account(support, ice.uid);
        if discount <= 0 && account <= 0 {
            return None;
        }
        let reduced = self
            .rez_price_before_funding(ice)?
            .charge(Grant::Discount(discount))?;
        self.rez_requirements(ice.id, reduced).ok()?;
        // Price the first purchase from the pool. Existing restricted
        // credits are available for the ice once, not once per purchase.
        let prior = self.rez_accounts(ice.uid);
        let direct = (self.ice_rez_cost(ice)? - prior).max(0);
        let next = (reduced.total - prior.saturating_add(account)).max(0);
        let total = i64::from(price) + i64::from(next);
        (total < i64::from(direct) && total <= i64::from(self.corp.credits)).then_some(total)
    }

    fn ice_price_change(&self, ice: &Piece, term: IceAdjustment) -> Option<Change> {
        let budget = Budget {
            credits: self.corp.credits,
            clicks: i16::from(self.runner.clicks),
            first: !self.runner_state.this_turn.rezzed_ice.any(),
        };
        term.amount(
            budget,
            |subtype| self.ice_has_type(ice, subtype),
            || run::live_subroutines(self, ice).count(),
        )
    }
    pub(crate) fn rig_ice_rez_tax(
        &self,
        ice: &Piece,
        additional: &mut i32,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> i16 {
        let mut tax = 0;
        for (source, site, term) in self.rig_ice_modifiers() {
            if let Some(name) = site
                && !self
                    .server(name)
                    .is_some_and(|s| s.ice.iter().any(|p| p.uid == ice.uid))
            {
                continue;
            }
            let amount = match self.ice_price_change(ice, term) {
                Some(Change::Price(n)) => {
                    tax += n;
                    n
                }
                Some(Change::Additional(n)) => {
                    *additional = additional.saturating_add(n);
                    // A larger fee rules out a quote before it is rendered.
                    let Ok(n) = i16::try_from(n) else { continue };
                    n
                }
                None => continue,
            };
            contribute(Some(source.uid), amount);
        }
        tax
    }
    fn outer_ice_blocked(&self, card: &Piece) -> bool {
        self.active_run().is_some()
            && self.runner_state.turn_effects.outer_ice_block == Some(self.serial)
            && self
                .servers
                .iter()
                .any(|s| s.ice.last().is_some_and(|p| p.uid == card.uid))
    }

    pub fn ice_rez_cost(&self, card: &Piece) -> Option<i16> {
        if self.outer_ice_blocked(card) {
            return None;
        }
        let terms = self.ice_rez_cost_with(card, |_, _| {})?;
        Some(terms.charge(Grant::Discount(0))?.total)
    }

    pub(crate) fn modified_ice_rez_cost(&self, card: &Piece) -> Option<i16> {
        self.ice_rez_cost_with(card, |_, _| {})
            .map(|terms| crate::bounded_stat(terms.ordinary.max(0)))
    }

    fn ice_rez_cost_with(
        &self,
        card: &Piece,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> Option<RezTerms> {
        let adjustment = self
            .ice_text(card)?
            .rez_adjustment
            .map_or(0, |cost| cost(&run::IceContext::new(self, card)));
        contribute(Some(card.uid), adjustment);
        let (tax, additional) = self.ice_rez_tax_with(card, &mut contribute);
        // Independent reductions can exceed the credit range. Keep the
        // full signed sum until the quote verifies every contribution.
        let mut price = i32::from(card.id.card().cost?) + i32::from(tax) + i32::from(adjustment);
        if self.heist.is_some() {
            for (source, discount) in crate::heist::systems::ice_discounts(self) {
                contribute(Some(source), -discount);
                price -= i32::from(discount);
            }
        }
        for (source, amount) in self.root_rez_discounts(card) {
            contribute(Some(source.uid), -amount);
            price -= i32::from(amount);
        }
        for (source, m) in self.local_modifier_sources(card, crate::Server::protects) {
            if let cards::Modifier::IceRezDiscountHere(n) = m {
                contribute(Some(source.uid), -n);
                price -= i32::from(n);
            }
        }
        for (source, term) in self.corp_ice_modifiers() {
            if let Some(Change::Price(amount)) = self.ice_price_change(card, term) {
                contribute(Some(source.uid), amount);
                price += i32::from(amount);
            }
        }
        Some(RezTerms {
            ordinary: price,
            additional,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, table};

    #[test]
    fn stacked_tag_discounts_cannot_wrap_or_reduce_the_additional_rez_payment() {
        let mut g = table();
        let first = install(&mut g, "watchdog");
        install(&mut g, "watchdog");
        let fee = install(&mut g, "hernando_cortez");
        let ice = install(&mut g, "ice_wall");
        g.piece_mut(ice).unwrap().rezzed = false;
        g.corp.credits = 10;
        let source = |uid| Some(Source::from(g.piece(uid).unwrap()));
        let expected = [(source(fee), 1), (source(first), -1)];

        for tags in [1, 256, 16_386, u16::MAX] {
            g.runner.tags = tags;
            let card = g.piece(ice).unwrap();
            assert_eq!(g.modified_ice_rez_cost(card), Some(0));
            assert_eq!(g.ice_rez_cost(card), Some(1));
            assert_eq!(g.discounted_rez_cost(card, 3), Some(1));
            let quote = g.rez_quote(card).unwrap();
            assert_eq!((quote.base, quote.paid, quote.added), (1, 1, 1));
            assert_eq!(quote.parts, expected);
        }

        g.runner_state.this_turn.rezzed_ice.include_prior(true);
        let card = g.piece(ice).unwrap();
        assert_eq!(g.ice_rez_cost(card), Some(2));
        assert_eq!(g.rez_quote(card).unwrap().parts, [expected[0]]);
    }
}
