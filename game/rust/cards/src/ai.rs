//! Public card facts used by an opponent. No access to either deck or to
//! the mutable game, and no policy weights in the card definitions.
#[derive(Clone, Copy, Debug)]
pub enum Hint {
    Refill {
        credits: i16,
        draw: u8,
        lose_click: bool,
    },
    RunIncome {
        after: u8,
        per_ice: u8,
    },
    EconomyAction {
        mode: Option<&'static str>,
        payout: Payout,
    },
    DeferredIncome,
    FlexibleIncome,
    ExtraAccess,
    ExtraDraw,
    RunFunding,
    /// Scripted operations expose printed costs and quantities. Simple
    /// Tag/Damage instructions are already available from the definition.
    TagUnlessPay(i16),
    TaggedDamage {
        damage: u8,
        spend: u8,
    },
    DamagePerTag {
        cap: u8,
        mode: &'static str,
    },
    DamagePerPointScored,
    /// Score damage with at least one tag, otherwise give one tag.
    ScoreDamageIfTagged(u8),
}

#[derive(Clone, Copy, Debug)]
pub enum Payout {
    FromCounters(u8),
    TakeAllPlus(u8),
    Fixed(u8),
}

impl Hint {
    pub const fn credits(credits: i16) -> Self {
        Self::Refill {
            credits,
            draw: 0,
            lose_click: false,
        }
    }

    pub const fn collect(n: u8) -> Self {
        Self::EconomyAction {
            mode: None,
            payout: Payout::FromCounters(n),
        }
    }
}
