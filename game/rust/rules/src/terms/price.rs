//! A payment and its explanation share a single ordered set of adjustments.
//! Collapse anonymous contributions before clipping discounts. Splitting or
//! ordering hidden sources must not become observable at the zero floor.
use crate::{Result, Source, Uid};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PriceQuote {
    pub base: i16,
    pub paid: i16,
    pub added: i16,
    pub parts: Vec<(Option<Source>, i16)>,
}

impl PriceQuote {
    /// Verify the *unclamped* adjustment, even when a missing reduction
    /// would leave the final amount at zero. Additional charges have their
    /// own minimum and cannot be paid with ordinary discounts.
    pub(crate) fn checked(
        target: Uid,
        base: i16,
        adjustment: impl Into<i32>,
        minimum: i16,
        mut parts: Vec<(Option<Source>, i16)>,
    ) -> Result<Self> {
        let mut net = 0i32;
        let mut hidden = 0i32;
        parts.retain(|(source, amount)| {
            net += i32::from(*amount);
            if source.is_none() {
                hidden += i32::from(*amount);
                return false;
            }
            *amount != 0
        });
        if net != adjustment.into() {
            return Err("Price modifiers do not match the rule adjustment");
        }
        const RANGE: &str = "Invalid payment range";
        if hidden != 0 {
            parts.push((None, i16::try_from(hidden).map_err(|_| RANGE)?));
        }
        let mut paid = i32::from(base);
        let mut added = 0i32;
        for (source, amount) in &parts {
            if *amount > 0 {
                paid += i32::from(*amount);
                if source.is_none_or(|s| s.uid != target) {
                    added += i32::from(*amount);
                }
            }
        }
        parts.retain_mut(|(_, amount)| {
            if *amount < 0 {
                *amount = i32::from(*amount).max((i32::from(minimum) - paid).min(0)) as i16;
                paid += i32::from(*amount);
            }
            *amount != 0
        });
        if paid < i32::from(minimum) {
            return Err("Missing mandatory payment");
        }
        Ok(Self {
            base,
            paid: paid.try_into().map_err(|_| RANGE)?,
            added: added.try_into().map_err(|_| RANGE)?,
            parts,
        })
    }

    pub fn explanation(
        &self,
        target: Uid,
    ) -> impl Iterator<Item = (Option<crate::PrintId>, i16)> + '_ {
        self.parts.iter().copied().filter_map(move |(source, n)| {
            (self.added > 0 && (n < 0 || source.is_none_or(|s| s.uid != target)))
                .then_some((source.map(|s| s.print), n))
        })
    }
}

/// Hand losses are additional costs and cannot be reduced with credits.
/// The quoted amount includes the target's intrinsic cost. Only external
/// contributions need a separate explanation on the control.
#[derive(Clone, Debug, Serialize)]
pub struct HandCost {
    pub parts: Vec<(Source, u16)>,
}
impl HandCost {
    pub fn count(&self) -> usize {
        self.parts.iter().map(|(_, n)| usize::from(*n)).sum()
    }
}
impl crate::Game {
    pub(crate) fn hand_cost(&self, target: &crate::Piece) -> Option<HandCost> {
        use trace7_cards::Modifier;
        let mut parts = Vec::new();
        for source in crate::runner::active(self) {
            let Some(rule) = crate::definition(source.id) else {
                continue;
            };
            for modifier in rule.modifiers {
                let n = match *modifier {
                    Modifier::ResourceTrashTax { subtype, amount }
                        if target.id.card().has_subtype(subtype) =>
                    {
                        amount
                    }
                    Modifier::SelfTrashTaxAtThreat { threat, amount }
                        if source.uid == target.uid
                            && self.corp.points.max(self.runner.points) >= threat =>
                    {
                        amount
                    }
                    _ => continue,
                };
                if n > 0 {
                    parts.push((Source::from(source), n as u16));
                }
            }
        }
        (!parts.is_empty()).then_some(HandCost { parts })
    }

    pub fn resource_trash_hq(&self, uid: Uid) -> usize {
        self.piece(uid)
            .and_then(|p| self.hand_cost(p))
            .map_or(0, |q| q.count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, table};

    #[test]
    fn hidden_price_adjustments_are_combined_before_clipping_and_never_identify_the_cards() {
        let mut g = table();
        let tax = install(&mut g, "fransofia_ward");
        let source = Some(Source::from(g.piece(tax).unwrap()));
        for (base, paid, hidden) in [(4, 2, -3), (1, 0, -2)] {
            for parts in [
                vec![(None, -7), (source, 1), (None, 4)],
                vec![(source, 1), (None, -3)],
                vec![(None, 4), (None, -7), (source, 1)],
            ] {
                let q = PriceQuote::checked(0, base, -2, 0, parts).unwrap();
                assert_eq!((q.paid, q.added), (paid, 1));
                assert_eq!(q.parts, [(source, 1), (None, hidden)]);
                assert_eq!(
                    q.explanation(0).collect::<Vec<_>>(),
                    [(source.map(|s| s.print), 1), (None, hidden)]
                );
            }
        }
        let q = PriceQuote::checked(0, 1, -5, 2, vec![(source, 2), (None, -7)]).unwrap();
        assert_eq!(q.paid, 2);
        assert_eq!(q.parts, [(source, 2), (None, -1)]);
    }

    #[test]
    fn missing_discounts_are_detected_even_when_the_price_is_already_zero() {
        let mut g = table();
        let discount = install(&mut g, "dzmz_optimizer");
        let p = Some(Source::from(g.piece(discount).unwrap()));
        assert_eq!(
            PriceQuote::checked(0, 1, -2, 0, vec![(p, -1)]).unwrap_err(),
            "Price modifiers do not match the rule adjustment"
        );
        assert_eq!(
            PriceQuote::checked(0, 1, -2, 0, vec![(p, -2)])
                .unwrap()
                .paid,
            0
        );
    }
}
