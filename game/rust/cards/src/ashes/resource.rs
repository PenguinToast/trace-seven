use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "daily_casts",
        &Definition {
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::Installed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(2)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dreamnet",
        &Definition {
            triggers: &[
                on(Event::FirstSuccessfulRun, Effect::Draw(1)),
                on(
                    Event::FirstSuccessfulRun,
                    Effect::Runner(RunnerEffect::Response(Response::DigitalOrLink {
                        link: 2,
                        gain: 1,
                    })),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "penumbral_toolkit",
        &Definition {
            ai: &[Hint::RunFunding],
            modifiers: &[Modifier::RunCredits, Modifier::DiscountAfterHq(2)],
            triggers: &[
                on(Event::Installed, Effect::Load(4)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_class_act",
        &Definition {
            modifiers: &[Modifier::FilterFirstDraw],
            triggers: &[on(Event::InstallationTurnEnded, Effect::Draw(4))],
            ..Definition::EMPTY
        },
    ),
    (
        "trickster_taka",
        &Definition {
            ai: &[Hint::RunFunding],
            modifiers: &[Modifier::CompanionCredits],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                on(Event::DiscardEnded, Effect::CompanionUpkeep),
            ],
            ..Definition::EMPTY
        },
    ),
];
