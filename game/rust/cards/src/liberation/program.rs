use crate::behavior::{Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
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
