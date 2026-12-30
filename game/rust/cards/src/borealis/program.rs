use crate::behavior::{Decision, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "hush",
        &Definition {
            timing: crate::eligibility::Timing {
                before_encounter: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::HostIce, Modifier::SuppressHost],
            triggers: &[crate::Trigger::activate_modifiers(Event::Installed)],
            host_move: Some(|_| true),
            abilities: &[click(&[Effect::Runner(RunnerEffect::MoveHost)], |_| Offer {
                badge: Badge::Verb(Key("Move")),
                ..Offer::new(crate::ability::Text::Source("Move {0} to different ice"))
            })
            .requires(Requirement::MoveHost)],
            ..Definition::EMPTY
        },
    ),
    (
        "matryoshka",
        &Definition {
            storage: Some(crate::selection::Storage {
                faceup: None,
                accepts: |host, child| child == host,
                ..crate::selection::Storage::RUNNER
            }),
            breaker: Some(fixed(Class::Any, 0, 0, 1, 1)),
            modifiers: &[Modifier::PumpWithHostedCopy],
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::RestoreHeldCopies),
            )],
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                // A start-of-turn run could turn a held copy facedown, but
                // adding the first copy requires a click outside this window.
                if g.held_count() == 0 {
                    Some(OrderHint {
                        group: Some(crate::reactions::Group::Inert),
                        ..OrderHint::FIXED
                    })
                } else {
                    (!g.has_facedown_held()).then_some(OrderHint::NO_TARGETS)
                }
            })],
            abilities: &[
                click(&[Effect::Runner(RunnerEffect::HostGripCopy)], |_| Offer {
                    badge: Badge::Verb(Key("Host")),
                    cue: Some("host"),
                    ..Offer::new(Key("Host a copy from your grip faceup"))
                })
                .requires(Requirement::CopyInGrip)
                .ordered(0)
                .identified(0),
                crate::ability::per_row(crate::ability::AdditionalCost::FlipHostedCopy, |_| {
                    Offer::new(Key("Break any number"))
                })
                .requires(Requirement::FaceupHostedCopy)
                .ordered(1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "world_tree",
        &Definition {
            turn_limits: &[TurnLimit::new("Replacement install", Usage::SuccessfulRun)],
            triggers: &[on(
                Event::FirstSuccessfulRun,
                Effect::Runner(RunnerEffect::ReplaceFromStack { discount: 3 }),
            )],
            reactions: &[Reaction::optional(Event::FirstSuccessfulRun, |g| {
                g.rig_size() > 1
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "revolver",
        &Definition {
            breaker: Some(Breaker {
                payment: crate::ice::BreakPayment::Power(1),
                ..fixed(Class::Sentry, 0, 1, 2, 3)
            }),
            break_mode: Some(crate::ability::AbilityMode {
                id: Some("power"),
                order: Some(0),
            }),
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(6),
            ))],
            abilities: &[encounter(
                Cost::TrashAndPay(0),
                Encounter::Interface(BreakLimit::Fixed(1)),
                |_| {
                    use crate::ability::Text;
                    const PRICE: Text = Text::Source("trash {0}");
                    Offer {
                        badge: Badge::Hidden,
                        cost: Some(PRICE),
                        label: Label::Custom(Text::Join(&Number("Break {0}", 1), &PRICE)),
                        ..Offer::new(Number("Break {0}", 1))
                    }
                },
            )
            .mode("trash", 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "k2cp_turbine",
        &Definition {
            modify_strength: Some(|t| {
                if t.card.has_subtype("icebreaker") && !t.card.has_subtype("ai") {
                    2
                } else {
                    0
                }
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "flux_capacitor",
        &Definition {
            modifiers: &[Modifier::HostIce],
            reactions: &[Reaction::optional(Event::FirstHostBreak, |g| {
                g.can_charge()
            })],
            triggers: &[on(
                Event::FirstHostBreak,
                Effect::Runner(RunnerEffect::Charge { optional: true }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "cezve",
        &Definition {
            credit_scope: crate::bonuses::CreditScope::CentralRun,
            bonuses: crate::bonuses::Bonuses::recurring(2, |usage| {
                matches!(usage, crate::bonuses::Spend::Run { central: true, .. })
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "propeller",
        &Definition {
            breaker: Some(breaker(Class::Barrier, 0, Pump::Power(2))),
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(4),
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "abaasy",
        &Definition {
            turn_limits: &[TurnLimit::new("Grip exchange", Usage::Source)],
            breaker: Some(fixed(Class::CodeGate, 1, 1, 2, 2)),
            triggers: &[on(
                Event::FirstFullBreak,
                Effect::Runner(RunnerEffect::Response(Response::Exchange)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "begemot",
        &Definition {
            breaker: Some(unlimited(Class::Barrier, 1, 0, 0)),
            triggers: &[on(
                Event::Installed,
                Effect::Damage(crate::behavior::Damage::Core, 1),
            )],
            strength: Some(|p| p.core()),
            ..Definition::EMPTY
        },
    ),
    (
        "cats_cradle",
        &Definition {
            breaker: Some(fixed(Class::CodeGate, 1, 1, 1, 1)),
            modifiers: &[Modifier::IceSubtypeRezTax(Class::CodeGate, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "hyperbaric",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| w.paid == PaidWindow::Response && w.active == Side::Runner),
                ..crate::eligibility::Timing::DEFAULT
            },
            breaker: Some(fixed(Class::CodeGate, 1, 1, 0, 0)),
            triggers: &[crate::shared::fixed_install(Effect::Runner(
                RunnerEffect::Power(1),
            ))],
            strength: Some(|p| p.power()),
            abilities: &[action(
                Cost::Pay(2),
                &[Effect::Runner(RunnerEffect::Power(1))],
                |_| Offer {
                    quick: Some(Quick::Pay),
                    badge: Badge::Verb(Key("+1 power")),
                    cue: Some("charge"),
                    stores: Some("power"),
                    label: Label::Custom(Key("Pay 2 credits to place 1 power counter")),
                    blocked_at_ice: Some(crate::ability::QuickTarget::PumpToBreak),
                    ..Offer::new(Key("Add 1 power counter"))
                },
            )
            .pump()],
            ..Definition::EMPTY
        },
    ),
    (
        "nanuq",
        &Definition {
            breaker: Some(fixed(Class::Any, 2, 2, 1, 1)),
            modifiers: &[Modifier::RemoveOnUninstall],
            triggers: &[
                when(Event::Uninstalled, |_| {
                    Decision::Apply(|g| g.remove_from_game(crate::Removal::Cleanup))
                }),
                when(Event::Scored, |_| {
                    Decision::Apply(|g| g.remove_from_game(crate::Removal::Cleanup))
                }),
                when(Event::Stolen, |_| {
                    Decision::Apply(|g| g.remove_from_game(crate::Removal::Cleanup))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "nga",
        &Definition {
            turn_limits: &[TurnLimit::new("Sabotage", Usage::SuccessfulRun)],
            triggers: &[
                crate::shared::fixed_install(Effect::Runner(RunnerEffect::Power(3))),
                crate::Trigger::ordered_when(
                    &Reaction::when(Event::FirstSuccessfulRun, |g| g.power() > 0),
                    |ctx| {
                        if ctx.power == 0 {
                            return Decision::Done;
                        }
                        Decision::Choose(crate::behavior::Choice::runner_steps(
                            Key("Spend 1 power counter to sabotage 1?"),
                            &[
                                Effect::Countdown,
                                Effect::Runner(RunnerEffect::Response(Response::Sabotage(1))),
                            ],
                        ))
                    },
                ),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "num",
        &Definition {
            breaker: Some(fixed(Class::Sentry, 2, 1, 0, 0)),
            ..Definition::EMPTY
        },
    ),
    (
        "orca",
        &Definition {
            breaker: Some(unlimited(Class::Sentry, 2, 2, 3)),
            turn_limits: &[TurnLimit::new("Charge", Usage::Source)],
            triggers: &[on(
                Event::FirstFullBreak,
                Effect::Runner(RunnerEffect::Charge { optional: true }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "tremolo",
        &Definition {
            breaker: Some(fixed(Class::Barrier, 3, 2, 2, 2)),
            modifiers: &[Modifier::BreakDiscountPerHardware("cybernetic", 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "tunnel_vision",
        &Definition {
            breaker: Some(fixed(Class::Any, 2, 2, 2, 2)),
            breaker_target: Some(|t| (!t.marked()).then_some("Only on the marked server.")),
            reactions: &[Reaction::identify_mark()],
            triggers: &[on(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::IdentifyMark),
            )],
            ..Definition::EMPTY
        },
    ),
];
