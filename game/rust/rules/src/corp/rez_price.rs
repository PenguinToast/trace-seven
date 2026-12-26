//! The fee and each contribution come from the same live calculation.
//! Materialize the breakdown only when signing, presenting or recording a price.
use super::*;
use cards::rez::{Budget, Change, IceAdjustment};

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RezPrice {
    pub(crate) extra: Vec<crate::AdditionalRez>,
    parts: Vec<(Option<Source>, i16)>,
}

impl RezPrice {
    pub(crate) fn capture(g: &Game, uid: Uid, paid: i16) -> Self {
        if g.activity.is_none() {
            return Self::default();
        }
        let Some(mut q) = g
            .piece(uid)
            .and_then(|p| g.rez_quote(p))
            .filter(|q| q.paid >= paid)
        else {
            return Self::default();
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
            ..Self::default()
        }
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
    pub fn rez_quote(&self, p: &Piece) -> Option<crate::terms::PriceQuote> {
        let base = p.id.card().cost?;
        let mut parts = Vec::new();
        let mut collect = |uid: Option<Uid>, amount: i16| {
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
        let (raw, minimum) = match p.id.card().kind {
            Kind::Ice => self.ice_rez_cost_with(p, &mut collect)?,
            Kind::Asset | Kind::Upgrade => {
                (i32::from(self.root_rez_cost_with(p, &mut collect)?), 0)
            }
            _ => return None,
        };
        // A per-subroutine fee can exceed the credit range even if every
        // ordinary cost is waived. Such a price cannot be offered.
        let minimum = i16::try_from(minimum).ok()?;
        i16::try_from(raw.max(0) + i32::from(minimum)).ok()?;
        let adjustment = raw - i32::from(base) + i32::from(minimum);
        let quote = crate::terms::PriceQuote::checked(p.uid, base, adjustment, minimum, parts);
        debug_assert!(quote.is_ok(), "{quote:?}");
        quote.ok()
    }

    /// Active sources are shared with the seat observation. A local
    /// tax follows the host even when the original server has changed.
    pub(crate) fn rig_ice_modifiers(
        &self,
    ) -> impl Iterator<Item = (&Piece, Option<&str>, IceAdjustment)> {
        runner::active(self).flat_map(move |source| {
            definition(source.id)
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
        let reduced = self.rez_price_before_funding(ice, discount)?;
        self.rez_minimum_for(ice, reduced).ok()?;
        // Price the first purchase from the pool. Existing restricted
        // credits are available for the ice once, not once per purchase.
        let prior = self.rez_accounts(ice.uid);
        let direct = (self.ice_rez_cost(ice)? - prior).max(0);
        let next = (reduced - prior.saturating_add(account)).max(0);
        let total = i64::from(price) + i64::from(next);
        (total < i64::from(direct) && total <= i64::from(self.corp.credits)).then_some(total)
    }

    fn ice_price_change(&self, ice: &Piece, term: IceAdjustment) -> Option<Change> {
        let budget = Budget {
            credits: self.corp.credits,
            clicks: i16::from(self.runner.clicks),
            first: !self.runner_state.ice_rezzed,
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
    pub fn ice_rez_cost(&self, card: &Piece) -> Option<i16> {
        self.discounted_ice_rez_cost(card, 0)
    }

    pub(super) fn discounted_ice_rez_cost(&self, card: &Piece, discount: i16) -> Option<i16> {
        if self.active_run().is_some()
            && self.runner_state.outer_ice_block == Some(self.serial)
            && self
                .servers
                .iter()
                .any(|s| s.ice.last().is_some_and(|p| p.uid == card.uid))
        {
            return None;
        }
        // A numerical discount applies to the modified rez cost only.
        // A full waiver also skips mandatory additional payments.
        let (cost, extra) = self.ice_rez_cost_with(card, |_, _| {})?;
        Some(if discount == i16::MAX {
            0
        } else {
            i16::try_from((cost - i32::from(discount)).max(0).saturating_add(extra)).ok()?
        })
    }

    pub(crate) fn modified_ice_rez_cost(&self, card: &Piece) -> Option<i16> {
        self.ice_rez_cost_with(card, |_, _| {})
            .map(|(cost, _)| crate::bounded_stat(cost.max(0)))
    }

    fn ice_rez_cost_with(
        &self,
        card: &Piece,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> Option<(i32, i32)> {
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
        for (source, m) in self.local_modifier_sources(card, true) {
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
        Some((price, additional))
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
            assert_eq!(g.discounted_ice_rez_cost(card, 3), Some(1));
            let quote = g.rez_quote(card).unwrap();
            assert_eq!((quote.base, quote.paid, quote.added), (1, 1, 1));
            assert_eq!(quote.parts, expected);
        }

        g.runner_state.ice_rezzed = true;
        let card = g.piece(ice).unwrap();
        assert_eq!(g.ice_rez_cost(card), Some(2));
        assert_eq!(g.rez_quote(card).unwrap().parts, [expected[0]]);
    }
}
