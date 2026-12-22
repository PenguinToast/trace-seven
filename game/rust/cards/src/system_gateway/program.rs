use crate::eligibility::Timing;
use crate::shared::prelude::*;

const DEREZ_AT: u8 = 3;

fn derez_on_next_virus(viruses: i16, host_rezzed: bool) -> bool {
    host_rezzed && viruses >= i16::from(DEREZ_AT) - 1
}

fn tranquilizer(g: &dyn crate::reactions::Facts) -> Option<OrderHint> {
    (!derez_on_next_virus(g.viruses(), g.host_rezzed())).then_some(OrderHint::FIXED)
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "botulus",
        &Definition {
            reactions: &[
                Reaction::fixed(Event::Installed),
                Reaction::fixed(Event::TurnStarted),
            ],
            modifiers: &[Modifier::HostIce],
            triggers: &[
                on(Event::Installed, Effect::AddVirus(1)),
                on(Event::TurnStarted, Effect::AddVirus(1)),
            ],
            abilities: &[encounter(
                Cost::Virus(1),
                Encounter::Break {
                    count: 1,
                    host_only: true,
                },
                |_| Offer {
                    label: Label::Custom(Key("Break 1 · spend a virus")),
                    cost: Some(Key("1 virus")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Break {0}", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "buzzsaw",
        &Definition {
            breaker: Some(Breaker {
                break_count: 2,
                ..breaker(Class::CodeGate, 3, Pump::Fixed(1))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "carmen",
        &Definition {
            breaker: Some(breaker(Class::Sentry, 2, Pump::Fixed(3))),
            modifiers: &[Modifier::SuccessfulRunDiscount(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "cleaver",
        &Definition {
            breaker: Some(Breaker {
                break_count: 2,
                ..breaker(Class::Barrier, 2, Pump::Fixed(1))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "conduit",
        &Definition {
            triggers: &[on(Event::SuccessfulRdEnded, Effect::OptionalVirus(1))],
            abilities: &[click(
                &[Effect::StartRun(Run {
                    target: Target::Rd,
                    extra_access: AccessCount::Virus,
                    ..Run::ANY
                })],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Verb(Key("Run R&D")),
                    ..Offer::new(Key("Run R&D · extra access per virus"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "echelon",
        &Definition {
            breaker: Some(breaker(Class::Sentry, 3, Pump::Fixed(2))),
            strength: Some(|p| p.icebreakers()),
            ..Definition::EMPTY
        },
    ),
    (
        "fermenter",
        &Definition {
            reactions: &[
                Reaction::fixed(Event::Installed),
                Reaction::fixed(Event::TurnStarted)
                    .quoted(|_| crate::reactions::Quote::text("Place 1 virus counter here.")),
            ],
            triggers: &[
                on(Event::Installed, Effect::AddVirus(1)),
                on(Event::TurnStarted, Effect::AddVirus(1)),
            ],
            abilities: &[click(
                &[Effect::Runner(RunnerEffect::CashInVirus(2))],
                |p| Offer {
                    quick: Some(Quick::Trash),
                    ..Offer::gain(2 * i32::from(p.viruses))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "leech",
        &Definition {
            reactions: &[Reaction::fixed(Event::SuccessfulCentral)],
            triggers: &[on(Event::SuccessfulCentral, Effect::AddVirus(1))],
            abilities: &[encounter(Cost::Virus(1), Encounter::Weaken(1), |_| Offer {
                cue: Some("weaken"),
                quick: Some(Quick::Spend),
                badge: Badge::Verb(Key("Weaken")),
                ..Offer::new(Number("This ice gets −{0} strength this encounter", 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "marjanah",
        &Definition {
            breaker: Some(Breaker {
                break_cost: 2,
                ..breaker(Class::Barrier, 1, Pump::Fixed(1))
            }),
            modifiers: &[Modifier::SuccessfulBreakDiscount(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "mayfly",
        &Definition {
            breaker: Some(Breaker {
                trash_after_run: true,
                ..breaker(Class::Any, 1, Pump::Fixed(1))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "tranquilizer",
        &Definition {
            timing: Timing {
                purge_at_start: Some(derez_on_next_virus),
                ..Timing::DEFAULT
            },
            reactions: &[
                Reaction::new(Event::Installed, tranquilizer),
                Reaction::new(Event::TurnStarted, tranquilizer),
            ],
            modifiers: &[Modifier::HostIce],
            triggers: &[
                on(Event::Installed, Effect::AddVirus(1)),
                on(
                    Event::Installed,
                    Effect::Runner(RunnerEffect::DerezHostAt(DEREZ_AT)),
                ),
                on(Event::TurnStarted, Effect::AddVirus(1)),
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::DerezHostAt(DEREZ_AT)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "unity",
        &Definition {
            breaker: Some(breaker(Class::CodeGate, 1, Pump::Icebreakers)),
            ..Definition::EMPTY
        },
    ),
];
