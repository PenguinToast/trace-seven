use crate::Definition;
use crate::bonuses::{Balance, Bonuses, Recurring, Spend};
use trace7_catalog::Kind;

pub(super) const DEDICATED_TECHNICIAN_TEAM: Definition = Definition {
    credit_scope: crate::bonuses::CreditScope::LocalIceInstall,
    bonuses: Bonuses::recurring(
        2,
        |payment| matches!(payment, Spend::CorpInstall { card, here: true } if card.card().kind == Kind::Ice),
    ),
    ..Definition::EMPTY
};

pub(super) const KHONDI_PLAZA: Definition = Definition {
    credit_scope: crate::bonuses::CreditScope::LocalRezIce,
    bonuses: Bonuses {
        recurring: Some(Recurring {
            amount: Balance::Remotes,
            accepts: |payment| matches!(payment, Spend::Rez { card, here: true } if card.card().kind == Kind::Ice),
        }),
        ..Bonuses::NONE
    },
    ..Definition::EMPTY
};

pub(super) const SIMONE_DIEGO: Definition = Definition {
    credit_scope: crate::bonuses::CreditScope::LocalAdvance,
    bonuses: Bonuses::recurring(2, |payment| {
        matches!(payment, Spend::Advance { here: true, .. })
    }),
    ..Definition::EMPTY
};
