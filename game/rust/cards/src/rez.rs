//! Extra payments and alternative prices on printed cards.

/// A forced payment of the rez cost can still be reduced. An alternative
/// cost replaces that payment entirely and therefore cannot satisfy it.
#[derive(Clone, Copy, Debug)]
pub enum Discount {
    Reduce(i16),
    Replace,
}

impl Discount {
    pub fn price(self, cost: i16) -> i16 {
        match self {
            Self::Reduce(amount) => (cost - amount).max(0),
            Self::Replace => 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Cost {
    Forfeit {
        /// None means a mandatory cost in addition to the credit payment.
        discount: Option<Discount>,
        prompt: &'static str,
        verb: bool,
    },
    DerezIce {
        subtype: &'static str,
        prompt: &'static str,
        requirement: &'static str,
    },
    BadPublicityOrTag,
    ForfeitOrTrashHq(u8),
}

/// Public price thresholds for hidden roots. Index the printed rules once
/// so pass coverage never has to inspect the unrezzed copy on the table.
pub fn root_hq_costs() -> &'static [(trace7_catalog::PrintId, u8)] {
    use std::sync::LazyLock;
    static COSTS: LazyLock<Vec<(trace7_catalog::PrintId, u8)>> = LazyLock::new(|| {
        trace7_catalog::prints()
            .filter_map(|id| match crate::definition(id)?.rez_cost? {
                Cost::ForfeitOrTrashHq(n) => Some((id, n)),
                _ => None,
            })
            .collect()
    });
    &COSTS
}

impl Cost {
    /// Ordinary credits alone cannot pay this cost. A replacement may
    /// satisfy the additional cost without actually forfeiting a score.
    pub fn requires_forfeit(self) -> bool {
        matches!(self, Self::Forfeit { discount: None, .. })
    }

    pub fn additional(self) -> bool {
        !matches!(
            self,
            Self::Forfeit {
                discount: Some(_),
                ..
            }
        )
    }

    pub fn replaces_price(self) -> bool {
        matches!(
            self,
            Self::Forfeit {
                discount: Some(Discount::Replace),
                ..
            }
        )
    }

    pub const FORFEIT: Self = Self::Forfeit {
        discount: None,
        prompt: "Forfeit an agenda",
        verb: true,
    };
}

/// Public facts needed by a printed adjustment. A seat can quote a possible
/// hidden defender without reading the physical card underneath the sleeve.
pub trait Context {
    fn advancement(&self) -> i16;
    fn hand(&self) -> usize;
    fn installed_subtype(&self, subtype: &str) -> i16;
    fn rezzed_subtype(&self, subtype: &str) -> i16;
    fn other_unrezzed_ice(&self) -> i16;
}

impl<T: crate::ice::Strength> Context for T {
    fn advancement(&self) -> i16 {
        crate::ice::Strength::advancement(self)
    }
    fn hand(&self) -> usize {
        crate::ice::Strength::hand(self)
    }
    fn installed_subtype(&self, subtype: &str) -> i16 {
        crate::ice::Strength::installed_subtype(self, subtype)
    }
    fn rezzed_subtype(&self, subtype: &str) -> i16 {
        crate::ice::Strength::rezzed_subtype(self, subtype)
    }
    fn other_unrezzed_ice(&self) -> i16 {
        crate::ice::Strength::other_unrezzed_ice(self)
    }
}

/// A public adjustment that can be quoted for any possible ice print.
/// Additional payments are applied after the modified price floors at zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum IceAdjustment {
    Price(i16),
    Here(i16),
    First(i16),
    Subtype(crate::Class, i16),
    PerRow { at_least: i16 },
    DiscountPerClick(&'static str),
}

impl IceAdjustment {
    pub fn runner(modifier: crate::Modifier) -> Option<Self> {
        use crate::Modifier::*;
        Some(match modifier {
            HostServerRezTax(n) => Self::Here(n),
            IceRezTax(n) => Self::Price(n),
            FirstIceRezTax(n) => Self::First(n),
            IceFeePerSub { at_least } => Self::PerRow { at_least },
            IceSubtypeRezTax(class, n) => Self::Subtype(class, n),
            _ => return None,
        })
    }
    pub fn corporation(modifier: crate::Modifier, tags: impl FnOnce() -> i16) -> Option<Self> {
        use crate::Modifier::*;
        Some(match modifier {
            FirstIceDiscountPerTag(n) => Self::First(n.saturating_mul(tags()).saturating_neg()),
            IceDiscountPerClick(subtype) => Self::DiscountPerClick(subtype),
            _ => return None,
        })
    }

    pub fn amount(
        self,
        quote: Budget,
        has: impl Fn(&str) -> bool,
        rows: impl FnOnce() -> usize,
    ) -> Option<Change> {
        Some(match self {
            Self::Price(n) | Self::Here(n) => Change::Price(n),
            Self::First(n) if quote.first => Change::Price(n),
            Self::Subtype(class, n) if class.subtype().is_none_or(&has) => Change::Price(n),
            Self::PerRow { at_least } if quote.credits >= at_least => {
                Change::Additional(i32::try_from(rows()).unwrap_or(i32::MAX))
            }
            Self::DiscountPerClick(t) if has(t) => Change::Price(-quote.clicks),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy)]
pub struct Budget {
    pub credits: i16,
    pub clicks: i16,
    pub first: bool,
}

pub enum Change {
    Price(i16),
    Additional(i32),
}
