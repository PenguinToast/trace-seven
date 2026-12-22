use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "cookbook",
        &Definition {
            triggers: &[on(Event::VirusInstalled, Effect::OptionalVirus(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "red_team",
        &Definition {
            ai: &[Hint::RunFunding],
            triggers: &[
                on(Event::Installed, Effect::Load(12)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[click(&[Effect::StartRun(Run {
                target: Target::UnrunCentral,
                take_on_success: 3,
                ..Run::ANY
            })])],
            ..Definition::EMPTY
        },
    ),
    (
        "smartware_distributor",
        &Definition {
            abilities: &[click(&[Effect::Load(3)])],
            triggers: &[on(Event::TurnStarted, Effect::Take(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "telework_contract",
        &Definition {
            ai: &[Hint::collect(3)],
            triggers: &[
                on(Event::Installed, Effect::Load(9)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[click(&[Effect::Take(3)]).once()],
            ..Definition::EMPTY
        },
    ),
    (
        "verbal_plasticity",
        &Definition {
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::FirstDraw(1)],
            ..Definition::EMPTY
        },
    ),
];
