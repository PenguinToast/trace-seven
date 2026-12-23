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

impl Cost {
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
