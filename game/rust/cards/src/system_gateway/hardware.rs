use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "carnivore",
        &Definition {
            turn_limits: &[TurnLimit::new("Trash on access", Usage::Source)],
            modifiers: &[
                Modifier::Memory(1),
                Modifier::AccessTrashWithGrip(2),
                Modifier::PayUnderTrashProhibition,
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "docklands_pass",
        &Definition {
            turn_limits: &[TurnLimit::new("Extra HQ access", Usage::Breach("hq"))],
            ai: &[Hint::ExtraAccess],
            modifiers: &[Modifier::FirstBreachHq(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "dzmz_optimizer",
        &Definition {
            turn_limits: &[TurnLimit::new("Program discount", Usage::ProgramInstall)],
            modifiers: &[Modifier::Memory(1), Modifier::FirstProgramDiscount(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "pantograph",
        &Definition {
            modifiers: &[Modifier::Memory(1)],
            triggers: &[
                on(Event::Scored, Effect::Gain(1)),
                on(Event::Scored, Effect::Runner(RunnerEffect::OptionalInstall)),
                on(Event::Stolen, Effect::Gain(1)),
                on(Event::Stolen, Effect::Runner(RunnerEffect::OptionalInstall)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pennyshaver",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            ai: &[Hint::EconomyAction {
                mode: None,
                payout: Payout::TakeAllPlus(1),
            }],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[on(Event::SuccessfulRun, Effect::Load(1))],
            abilities: &[click(&[Effect::Load(1), Effect::TakeAll], |_| Offer {
                label: Label::Brief,
                badge: Badge::Verb(Key("Collect")),
                ..Offer::new(Key("Load 1 and take all credits"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "t400_memory_diamond",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::MaxHand(1)],
            ..Definition::EMPTY
        },
    ),
];
