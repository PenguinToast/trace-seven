//! Extra payments and alternative prices on printed cards.

#[derive(Clone, Copy, Debug)]
pub enum Cost {
    Forfeit {
        /// None means a mandatory cost in addition to the credit payment.
        discount: Option<i16>,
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
    pub const FORFEIT: Self = Self::Forfeit {
        discount: None,
        prompt: "Forfeit an agenda",
        verb: true,
    };
}
