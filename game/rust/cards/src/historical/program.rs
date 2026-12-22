use crate::behavior::{Count, Decision, when};
use crate::bonuses::{Bonuses, Spend};
use crate::ice::BreakPayment;
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

fn central_only(target: &dyn crate::BreakTarget) -> Option<&'static str> {
    (!target.central()).then_some("Central server only.")
}

const fn disposable(class: Class) -> Definition {
    Definition {
        breaker: Some(Breaker {
            payment: BreakPayment::TrashSelf,
            ..fixed(class, 0, 3, 0, 0)
        }),
        modifiers: &[Modifier::MemoryWaivedAtLink(2)],
        strength: Some(|p| p.icebreakers()),
        ..Definition::EMPTY
    }
}

const fn power_break(class: Class, amount: u8) -> Breaker {
    Breaker {
        payment: BreakPayment::Power(1),
        ..fixed(class, 0, amount, 1, 1)
    }
}

const fn cerberus(class: Class) -> Definition {
    const LOAD: &[crate::Trigger] = &[on(Event::Installed, Effect::Runner(RunnerEffect::Power(4)))];
    Definition {
        breaker: Some(power_break(class, 2)),
        triggers: LOAD,
        ..Definition::EMPTY
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "alias",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 3)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    (
        "alpha",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            breaker_target: Some(|t| (!t.outermost()).then_some("Outermost")),
            ..Definition::EMPTY
        },
    ),
    (
        "amina",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 3, 2, 3)),
            turn_limits: &[TurnLimit::new("Refund", Usage::Source)],
            triggers: &[when(Event::FirstFullBreak, |ctx| {
                if ctx.stats.corp_credits > 0 {
                    Decision::Apply(|g| g.gain(Side::Corp, -1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ankusa",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 1, 1, 1)),
            triggers: &[when(Event::FullBreak, |_| {
                Decision::Apply(|g| g.return_encountered_ice())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "aurora",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "battering_ram",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "berserker",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 2, 0, 0)),
            modifiers: &[Modifier::EncounterBoostPerSubroutine(Class::Barrier)],
            ..Definition::EMPTY
        },
    ),
    (
        "breach",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, 3, 2, 4)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    ("cerberus_cuj_0_h3", &cerberus(Class::Sentry)),
    ("cerberus_lady_h1", &cerberus(Class::Barrier)),
    ("cerberus_rex_h2", &cerberus(Class::CodeGate)),
    (
        "cloak",
        &Definition {
            bonuses: Bonuses::recurring(
                1,
                |purpose| matches!(purpose, Spend::Ability(id) if id.card().has_subtype("icebreaker")),
            ),
            ..Definition::EMPTY
        },
    ),
    (
        "corroder",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "cradle",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, u8::MAX, 0, 0)),
            strength: Some(|p| -p.grip()),
            ..Definition::EMPTY
        },
    ),
    (
        "creeper",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 1, 1)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    ("crowbar", &disposable(Class::CodeGate)),
    (
        "dagger",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "eater",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.prevent_access())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "force_of_nature",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 2, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "garrote",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "faerie",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 0, 1, 1, 1)),
            triggers: &[on(Event::EncounterEndedAfterBreak, Effect::TrashSelf)],
            ..Definition::EMPTY
        },
    ),
    (
        "gingerbread",
        &Definition {
            breaker: Some(fixed(Class::Tracer, 1, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "gordian_blade",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_sherman_m3",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 2, u8::MAX, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_shrike_m2",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, u8::MAX, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "gs_striker_m1",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, u8::MAX, 2, 3)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "inti",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "leviathan",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 3, 3, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "magnum_opus",
        &Definition {
            ai: &[Hint::EconomyAction {
                mode: None,
                payout: Payout::Fixed(2),
            }],
            abilities: &[click(&[Effect::Gain(2)], |_| Offer::gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "mass_driver",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 1, 1, 1)),
            triggers: &[when(Event::FullBreak, |_| {
                Decision::Apply(|g| g.skip_next_subroutines(3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "maven",
        &Definition {
            breaker: Some(fixed(Class::Any, 2, 1, 0, 0)),
            strength: Some(|p| p.programs()),
            ..Definition::EMPTY
        },
    ),
    (
        "mimic",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "mongoose",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 2, 2, 2)),
            breaker_target: Some(|target| {
                target.broke_other_ice().then_some("Breaking is prevented.")
            }),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.remember_encountered_ice())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "morning_star",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, u8::MAX, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "nanotk",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 2)),
            strength: Some(|p| p.attacked_ice()),
            ..Definition::EMPTY
        },
    ),
    (
        "nfr",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 0, 0)),
            strength: Some(|p| p.power()),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            ..Definition::EMPTY
        },
    ),
    (
        "ninja",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 3, 5)),
            ..Definition::EMPTY
        },
    ),
    (
        "omega",
        &Definition {
            breaker: Some(fixed(Class::Any, 1, 1, 1, 1)),
            breaker_target: Some(|t| (!t.innermost()).then_some("Innermost")),
            ..Definition::EMPTY
        },
    ),
    (
        "overmind",
        &Definition {
            breaker: Some(power_break(Class::Any, 1)),
            triggers: &[when(Event::Installed, |_| {
                Decision::Apply(|g| {
                    let counters = g.count(Count::UnusedMemory).max(0);
                    g.queue(&[Effect::Runner(RunnerEffect::Power(counters))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "passport",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            breaker_target: Some(central_only),
            ..Definition::EMPTY
        },
    ),
    (
        "peacock",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 2, 1, 2, 3)),
            ..Definition::EMPTY
        },
    ),
    (
        "pipeline",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 2, 1)),
            modifiers: &[Modifier::RunLongStrength],
            ..Definition::EMPTY
        },
    ),
    (
        "refractor",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            modifiers: &[Modifier::StealthPump(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "sahasrara",
        &Definition {
            bonuses: Bonuses::recurring(
                2,
                |purpose| matches!(purpose, Spend::Install(id) if id.card().kind == trace7_catalog::Kind::Program),
            ),
            ..Definition::EMPTY
        },
    ),
    ("shiv", &disposable(Class::Sentry)),
    (
        "snowball",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            triggers: &[when(Event::Break, |_| {
                Decision::Apply(|g| g.add_run_strength(1))
            })],
            ..Definition::EMPTY
        },
    ),
    ("spike", &disposable(Class::Barrier)),
    (
        "study_guide",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            strength: Some(|p| p.power()),
            abilities: &[action(
                Cost::Pay(2),
                &[Effect::Runner(RunnerEffect::Power(1))],
                |_| Offer {
                    quick: Some(Quick::Pay),
                    badge: Badge::Verb(Key("+1 power")),
                    cue: Some("charge"),
                    stores: Some("power"),
                    ..Offer::new(Key("Add 1 power counter"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "sunya",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 0, 0)),
            strength: Some(|p| p.power()),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            ..Definition::EMPTY
        },
    ),
    (
        "torch",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            ..Definition::EMPTY
        },
    ),
    (
        "yog_0",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 0, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "tycoon",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 2, 2, 3)),
            triggers: &[when(Event::EncounterEndedAfterBreak, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, 2))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "zu_13_key_master",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::MemoryWaivedAtLink(2)],
            ..Definition::EMPTY
        },
    ),
];
