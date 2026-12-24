use crate::bonuses::{Bonuses, Spend};
use crate::shared::prelude::*;

use crate::behavior::{Decision, when};

const fn taxed<const LOSS: i16>(breaker: Breaker) -> Definition {
    Definition {
        breaker: Some(breaker),
        triggers: const {
            &[
                when(Event::Break, |_| {
                    Decision::Apply(|g| g.remember_encountered_ice())
                }),
                on(Event::SuccessfulRunAfterBreak, Effect::Gain(-LOSS)),
            ]
        },
        ..Definition::EMPTY
    }
}

macro_rules! infecting {
    ($class:expr,$cost:literal,$pump_cost:literal,$pump:literal) => {
        &Definition {
            breaker: Some(fixed($class, 0, 1, $pump_cost, $pump)),
            breaker_target: Some(|t| {
                (t.virus_counters() == 0).then_some("Requires a virus counter.")
            }),
            abilities: &[encounter(
                Cost::Pay($cost),
                Encounter::Infect($class),
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(crate::ability::Text::Nested(
                        "Place {0}",
                        "{n} virus counter",
                        Some(1),
                    ))
                },
            )],
            ..Definition::EMPTY
        }
    };
}

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_faust",
        &crate::historical::program::grip_breaker::<3>(),
    ),
    (
        "reboot_epiph4ny",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::BreakerUseOrInstall,
            modifiers: &[Modifier::FrontPrint("reboot_futureproofing")],
            triggers: &[on(Event::Installed, Effect::Load(7))],
            hosted_credits: Some(|spend| {
                matches!(spend, Spend::Install(id) | Spend::Ability(id)
                    if id.card().has_subtype("icebreaker"))
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_molotov",
        &Definition {
            modifiers: &[Modifier::IceRezTax(2)],
            triggers: &[
                crate::on_subject(Event::IceRezzed, |uid| Effect::TurnOver {
                    reverse: trace7_catalog::id("reboot_blaze").expect("Blaze print"),
                    attach_to: Some(uid),
                }),
                on(Event::IceRezzed, Effect::Load(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_blaze",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::EncounterBreaker,
            modifiers: &[Modifier::FrontPrint("reboot_molotov")],
            modify_strength: Some(|t| if t.host { -1 } else { 0 }),
            bonuses: Bonuses::recurring(
                1,
                |spend| matches!(spend, Spend::EncounterHostAbility(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_hype",
        &Definition {
            triggers: &[
                crate::on_subject(Event::InstalledSelfFromHeap, |_| Effect::TurnOver {
                    reverse: trace7_catalog::id("reboot_hope").expect("Hope print"),
                    attach_to: None,
                }),
                on(Event::Stolen, Effect::TrashSelf),
                on(Event::Stolen, Effect::Draw(3)),
                on(Event::Stolen, Effect::Gain(5)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_hope",
        &Definition {
            modifiers: &[
                Modifier::FrontPrint("reboot_hype"),
                Modifier::ExtraBreach(Target::Rd, 1),
            ],
            triggers: &[on(Event::Stolen, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_bug",
        &crate::historical::program::reveal_draw::<1>(),
    ),
    (
        "reboot_termite",
        &Definition {
            modifiers: &[Modifier::MandatoryTrashFirstRd],
            triggers: &[on(Event::Purged, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_trailblazer",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 1)),
            modifiers: &[Modifier::OneRunPerServer],
            ..Definition::EMPTY
        },
    ),
    ("reboot_moha", infecting!(Class::CodeGate, 2, 2, 2)),
    ("reboot_raga", infecting!(Class::Sentry, 4, 1, 2)),
    ("reboot_dvesha", infecting!(Class::Barrier, 3, 1, 1)),
    (
        "reboot_walrus",
        &Definition {
            breaker: Some(unlimited(Class::Barrier, 3, 1, 1)),
            triggers: &[on(Event::Installed, Effect::Runner(RunnerEffect::Power(2)))],
            abilities: &[encounter(
                Cost::Power(1),
                Encounter::BreakType {
                    class: crate::ability::BreakClasses::Either(Class::Ap, Class::Destroyer),
                    count: 1,
                },
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Break {0}", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_progenitor",
        &Definition {
            program_host: Some(crate::selection::ProgramHost {
                accepts: |p| p.card().has_subtype("virus"),
                capacity: 1,
                slots: 1,
                protected_virus: 1,
                ..crate::selection::ProgramHost::FREE_MEMORY
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_trojan_stable",
        &Definition {
            reactions: &[Reaction::when(Event::TurnStarted, |g| {
                g.local_viruses() > 0
            })],
            triggers: &[
                crate::shared::fixed_install(Effect::AddVirus(3)),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        if g.take_local_virus() {
                            g.gain(Side::Runner, 3)?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_savoir_faire",
        &crate::historical::program::paid_install::<1>(),
    ),
    (
        "reboot_clot",
        &Definition {
            triggers: &[when(Event::Purged, |_| {
                Decision::Apply(|g| g.remove_from_game(crate::Removal::Cleanup))
            })],
            ..crate::historical::program::CLOT
        },
    ),
    (
        "reboot_deep_thought",
        &Definition {
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.viruses() >= 2)],
            ..crate::historical::program::DEEP_THOUGHT
        },
    ),
    (
        "reboot_bishop",
        &Definition {
            modify_strength: Some(|t| if t.host { -3 } else { 0 }),
            ..crate::historical::program::BISHOP
        },
    ),
    (
        "reboot_negative_space",
        &Definition {
            modifiers: &[Modifier::UtilityMemory(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_darwin",
        &Definition {
            strength: Some(|p| 1 + p.viruses()),
            ..crate::historical::program::DARWIN
        },
    ),
    (
        "reboot_sniper",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 1)),
            strength: Some(|p| if p.run_event() { 3 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_gemon",
        &taxed::<2>(fixed(Class::Barrier, 0, 1, 2, 3)),
    ),
    (
        "reboot_maron",
        &taxed::<3>(fixed(Class::CodeGate, 1, 1, 1, 2)),
    ),
    (
        "reboot_lamis",
        &taxed::<2>(fixed(Class::Sentry, 1, 2, 1, 1)),
    ),
    (
        "reboot_aurora",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_collective_consciousness",
        &Definition {
            triggers: &[on(Event::IceRezzed, Effect::Draw(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_gingerbread",
        &Definition {
            breaker: Some(fixed(Class::Tracer, 1, 1, 1, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_leviathan",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 3, 3, 1, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_ninja",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_pipeline",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 2)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
];
