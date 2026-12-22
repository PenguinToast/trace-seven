use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "access_to_globalsec",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "armitage_codebusting",
        &Definition {
            ai: &[Hint::collect(2)],
            triggers: &[
                on(Event::Installed, Effect::Load(12)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<2>()],
            ..Definition::EMPTY
        },
    ),
    (
        "borrowed_satellite",
        &Definition {
            modifiers: &[Modifier::Link(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "data_folding",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted).only_if(|g| g.unused_memory() >= 2)],
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "laguna_velasco_district",
        &Definition {
            modifiers: &[Modifier::BasicDraw(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "liberated_account",
        &Definition {
            ai: &[Hint::collect(4)],
            triggers: &[
                on(Event::Installed, Effect::Load(16)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<4>()],
            ..Definition::EMPTY
        },
    ),
    (
        "professional_contacts",
        &Definition {
            abilities: &[click(&[Effect::Gain(1), Effect::Draw(1)], |_| Offer {
                label: Label::Brief,
                ..Offer::new(crate::ability::Text::Numbers(
                    "Gain {0}₡, then draw {1} cards",
                    1,
                    1,
                ))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "public_sympathy",
        &Definition {
            modifiers: &[Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "underworld_contact",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::GainForLink {
                    minimum: 2,
                    amount: 1,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "wyldside",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Draw(2)),
                on(Event::TurnStarted, Effect::LoseClick),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "xanadu",
        &Definition {
            modifiers: &[Modifier::IceRezTax(1)],
            ..Definition::EMPTY
        },
    ),
];
