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
        let Some(q) = g
            .piece(uid)
            .and_then(|p| g.rez_quote(p))
            .filter(|q| q.paid == paid)
        else {
            return Self::default();
        };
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
            Kind::Asset | Kind::Upgrade => (self.root_rez_cost_with(p, &mut collect)?, 0),
            _ => return None,
        };
        let quote =
            crate::terms::PriceQuote::checked(p.uid, base, raw - base + minimum, minimum, parts);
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
                        let term =
                            IceAdjustment::corporation(*m, || i16::from(self.effective_tags()))?;
                        Some((source, term))
                    })
            })
            .chain(
                self.ice_discounts_from_agendas()
                    .map(|(p, n)| (p, IceAdjustment::Price(-n))),
            )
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
            || run::live_subroutines(self, ice).count() as i16,
        )
    }
    pub(crate) fn rig_ice_rez_tax(
        &self,
        ice: &Piece,
        additional: &mut i16,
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
                    *additional += n;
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
        if self.run.is_some()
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
            (cost - discount).max(0) + extra
        })
    }

    pub(crate) fn modified_ice_rez_cost(&self, card: &Piece) -> Option<i16> {
        self.ice_rez_cost_with(card, |_, _| {})
            .map(|(cost, _)| cost.max(0))
    }

    fn ice_rez_cost_with(
        &self,
        card: &Piece,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> Option<(i16, i16)> {
        let adjustment = self
            .ice_text(card)?
            .rez_adjustment
            .map_or(0, |cost| cost(&run::IceContext { game: self, card }));
        contribute(Some(card.uid), adjustment);
        let (tax, additional) = self.ice_rez_tax_with(card, &mut contribute);
        let mut price = card.id.card().cost? + tax + adjustment;
        if self.heist.is_some() {
            for (source, discount) in crate::heist::systems::ice_discounts(self) {
                contribute(Some(source), -discount);
                price -= discount;
            }
        }
        for (source, m) in self.local_modifier_sources(card, true) {
            if let cards::Modifier::IceRezDiscountHere(n) = m {
                contribute(Some(source.uid), -n);
                price -= n;
            }
        }
        for (source, term) in self.corp_ice_modifiers() {
            if let Some(Change::Price(amount)) = self.ice_price_change(card, term) {
                contribute(Some(source.uid), amount);
                price += amount;
            }
        }
        Some((price, additional))
    }
}
