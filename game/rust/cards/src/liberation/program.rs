use crate::behavior::{Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "saci",
        &Definition {
            modifiers: &[Modifier::HostIce],
            triggers: &[
                on(Event::HostRezzed, Effect::Gain(3)),
                on(Event::HostDerezzed, Effect::Gain(3)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "laser_pointer",
        &Definition {
            bypass: Some(crate::ice::Bypass {
                subtypes: &["ap", "destroyer", "observer"],
                marked: false,
                once: false,
                cost: crate::ice::BypassCost::Trash,
                prompt: crate::ice::BypassPrompt::Source("Trash {0} to bypass this ice?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "curupira",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 1, 1, 1, 1)),
            triggers: &[on(Event::FullBreak, Effect::Runner(RunnerEffect::Power(1)))],
            reactions: &[Reaction::fixed(Event::FullBreak)],
            bypass: Some(crate::ice::Bypass {
                subtypes: &["barrier"],
                marked: false,
                once: false,
                cost: crate::ice::BypassCost::Power(3),
                prompt: crate::ice::BypassPrompt::Question(
                    "Spend 3 power counters to bypass this barrier?",
                ),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "monkeywrench",
        &Definition {
            modifiers: &[Modifier::HostIce],
            modify_strength: Some(|t| {
                if t.host {
                    -2
                } else if t.protects_host_server {
                    -1
                } else {
                    0
                }
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "boi_tata",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 2, 3, 3)),
            modifiers: &[Modifier::OwnTrashDiscount {
                activation: 1,
                pump: 1,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "living_mural",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 1, 1, 1, 2)),
            breaker_target: Some(|target| {
                (!target.protects_host_server())
                    .then_some("Only on ice protecting the same server as the host.")
            }),
            modifiers: &[Modifier::HostIce],
            triggers: &[when(Event::Installed, |ctx| {
                if ctx.stats.threat >= 4 {
                    Decision::Apply(|g| g.mark_used())
                } else {
                    Decision::Done
                }
            })],
            strength: Some(|p| if p.used_this_turn() { 3 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
    (
        "slap_vandal",
        &Definition {
            breaker: Some(Breaker {
                payment: crate::ice::BreakPayment::OncePerEncounter,
                ..fixed(Class::Any, 1, 1, 0, 0)
            }),
            breaker_target: Some(|target| {
                (!target.on_host()).then_some("Only on the ice hosting this card.")
            }),
            modifiers: &[Modifier::HostIce],
            ..Definition::EMPTY
        },
    ),
    (
        "shibboleth",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            strength: Some(|p| if p.threat() >= 4 { -2 } else { 0 }),
            ..Definition::EMPTY
        },
    ),
];
