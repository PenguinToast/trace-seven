//! The fee and each contribution come from the same live calculation.
//! Only a recorded payment materializes the breakdown.
use super::*;

#[derive(Default)]
pub(crate) struct RezPrice {
    parts: Vec<(Option<Source>, i16)>,
}

impl RezPrice {
    pub(crate) fn capture(g: &Game, uid: Uid, paid: i16) -> Self {
        let mut quote = Self::default();
        if g.activity.is_none() {
            return quote;
        }
        let Some(ice) = g.piece(uid).filter(|p| p.id.card().kind == Kind::Ice) else {
            return quote;
        };
        let price = g.ice_rez_cost_with(ice, |uid, amount| {
            if amount != 0 {
                let source = uid.and_then(|id| g.piece(id)).map(Source::from);
                quote.parts.push((source, amount));
            }
        });
        // A waived or substituted price belongs to its own grant.
        if price != Some(paid) {
            quote.parts.clear();
        }
        quote
    }

    pub(super) fn record(self, g: &mut Game, owner: Option<crate::EventRef>, base: i16, paid: i16) {
        if self.parts.is_empty() {
            return g.record_grant(owner, base, paid);
        }
        let (Some(owner), Some(activity)) = (owner, &mut g.activity) else {
            return;
        };
        // Increases apply before reductions. No discount can lower the
        // charge below zero, including when another source already did.
        let mut left = base + self.parts.iter().map(|(_, n)| (*n).max(0)).sum::<i16>();
        for (source, amount) in self.parts {
            let amount = amount.max(-left);
            if amount == 0 {
                continue;
            }
            left += amount.min(0);
            activity.modifiers.push(crate::ModifierChange::Price {
                receipt: owner.id,
                source,
                base,
                paid,
                amount,
            });
        }
        debug_assert_eq!(left, paid);
    }
}

impl Game {
    pub(crate) fn rig_ice_rez_tax(
        &self,
        ice: &Piece,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> i16 {
        runner::active(self)
            .flat_map(|source| {
                definition(source.id)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .map(move |&m| (source, m))
            })
            .filter_map(|(source, m)| {
                let amount = match m {
                    cards::Modifier::HostServerRezTax(n)
                        if source.host.is_some_and(|id| {
                            self.servers.iter().any(|s| {
                                s.ice.iter().any(|p| p.uid == id)
                                    && s.ice.iter().any(|p| p.uid == ice.uid)
                            })
                        }) =>
                    {
                        Some(n)
                    }
                    cards::Modifier::FirstIceRezTax(n) if !self.runner_state.ice_rezzed => Some(n),
                    cards::Modifier::IceRezTax(n) => Some(n),
                    cards::Modifier::IceFeePerSub { at_least } if self.corp.credits >= at_least => {
                        Some(run::live_subroutines(self, ice).count() as i16)
                    }
                    cards::Modifier::IceSubtypeRezTax(class, n)
                        if class.subtype().is_none_or(|t| self.ice_has_type(ice, t)) =>
                    {
                        Some(n)
                    }
                    _ => None,
                }?;
                contribute(Some(source.uid), amount);
                Some(amount)
            })
            .sum()
    }
    pub fn ice_rez_cost(&self, card: &Piece) -> Option<i16> {
        self.ice_rez_cost_with(card, |_, _| {})
    }

    fn ice_rez_cost_with(
        &self,
        card: &Piece,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> Option<i16> {
        if self.run.is_some()
            && self.runner_state.outer_ice_block == Some(self.serial)
            && self
                .servers
                .iter()
                .any(|s| s.ice.last().is_some_and(|p| p.uid == card.uid))
        {
            return None;
        }
        let adjustment = self
            .ice_text(card)?
            .rez_adjustment
            .map_or(0, |cost| cost(&run::IceContext { game: self, card }));
        contribute(Some(card.uid), adjustment);
        let mut price =
            card.id.card().cost? + self.ice_rez_tax_with(card, &mut contribute) + adjustment;
        if self.heist.is_some() {
            let discount = crate::heist::systems::ice_discount(self);
            contribute(None, -discount);
            price -= discount;
        }
        for (source, m) in self.local_modifier_sources(card, true) {
            if let cards::Modifier::IceRezDiscountHere(n) = m {
                contribute(Some(source.uid), -n);
                price -= n;
            }
        }
        let first_tagged = !self.runner_state.ice_rezzed && self.is_tagged();
        for source in self.corp_sources() {
            for modifier in definition(source.id).into_iter().flat_map(|d| d.modifiers) {
                let amount = match *modifier {
                    cards::Modifier::FirstIceDiscountPerTag(rate) if first_tagged => {
                        i16::from(self.effective_tags()) * rate
                    }
                    cards::Modifier::IceDiscountPerClick(subtype)
                        if self.ice_has_type(card, subtype) =>
                    {
                        i16::from(self.runner.clicks)
                    }
                    _ => continue,
                };
                contribute(Some(source.uid), -amount);
                price -= amount;
            }
        }
        for (source, amount) in self.ice_discounts_from_agendas() {
            contribute(Some(source.uid), -amount);
            price -= amount;
        }
        Some(price.max(0))
    }
}
