use crate::behavior::{Damage, Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "esca",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[
                on(
                    Event::Accessed,
                    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                ),
                when(Event::Accessed, |g| {
                    if g.stats.tags > 0 {
                        Decision::Apply(|g| g.damage(1, Damage::Net))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "magistrate_revontulet",
        &Definition {
            timing: crate::eligibility::Timing {
                before_steal: true,
                smart_rez: Some(|w| w.name == "approach-server" && w.may_steal),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::StealTax(3)],
            triggers: &[on(
                Event::AgendaScored,
                Effect::Corp(CorpEffect::LoseRunnerCredits(3)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "synchrocyclotron",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Double discount",
                crate::limits::Usage::DoubleOperation,
            )],
            modifiers: &[Modifier::FirstDoubleDiscount],
            ..Definition::EMPTY
        },
    ),
];
