//! Public card facts used by an opponent. No access to either deck or to
//! the mutable game, and no policy weights in the card definitions.
#[derive(Clone, Copy, Debug)]
pub enum Setup {
    /// Either a refill or a payout at the opponent's discretion.
    CreditsOrCards,
    /// A successful run lets the search double as an installation.
    BreakerSearch,
    /// Invest a click for a stream of credits on later turns.
    LoadIncome,
    /// Repeated runs increase the depth of this card's access.
    GrowingAccess,
    /// Cash in virus counters for credits, trashing the program.
    SellCounters,
}

#[derive(Clone, Copy, Debug)]
pub enum Hint {
    /// Let the ice fire if the Runner can absorb the loss and still
    /// retain at least the required number of pool credits.
    PassWithLoss {
        loss: i16,
        reserve: i16,
    },
    /// Denying this asset or upgrade has a high value on access.
    TrashPriority,
    /// This card has no continuing value once its access has resolved.
    AccessOnly,
    /// The card helps the Corp's economy or provides a utility action.
    UtilityAsset,
    /// A Runner strategy that benefits from trashing Corp cards.
    TrashPayoff,
    Setup(Setup),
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
    /// The card offers this optional choice. Exact costs come from the
    /// current legal action, never from a fixed price in the policy.
    Optional(Optional),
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
    /// Printed ambush damage and the price the Corp must pay for it.
    AccessDamage {
        cost: u8,
        base: u8,
        per_advance: u8,
        installed_only: bool,
    },
    TrashPoints(i16),
    /// Score damage with at least one tag, otherwise give one tag.
    ScoreDamageIfTagged(u8),
    /// Mandatory draws if the agenda does not end the game.
    ScoreDraw(u8),
    /// Guaranteed credit gain for a basic advance before any thresholds.
    AdvanceIncome(u8),
    IncomePerRunnerCard,
    TraceDamagePerStolenPoint,
    /// Net damage after the Runner steals, before optional prevention.
    OnStealDamage {
        base: u8,
        per_corp_copy: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Optional {
    TagForAccess,
    TagToKeepBadPublicity,
    MillToDraw(u8),
    PayToBypass,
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
