use crate::behavior::Damage;
use crate::bonuses::{Bonuses, Changes};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const WAKE_ACCESS_LIMIT: u8 = 3;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "virtuoso",
        &Definition {
            timing: crate::eligibility::Timing {
                first_mark_breach: Some(crate::Central::Hq),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::Memory(1)],
            turn_limits: &[TurnLimit::new("Extra HQ access", Usage::SuccessfulMark)],
            reactions: &[
                Reaction::identify_mark(),
                Reaction::fixed(Event::FirstMarkSuccess),
            ],
            triggers: &[
                on(
                    Event::TurnStarted,
                    Effect::Runner(RunnerEffect::IdentifyMark),
                ),
                on(Event::FirstMarkSuccess, Effect::MarkUsed),
                on(
                    Event::FirstMarkSuccess,
                    Effect::Runner(RunnerEffect::BonusBreach(crate::Central::Hq)),
                ),
                on(
                    Event::SuccessfulRunAfterActivation,
                    Effect::Breach {
                        server: crate::Central::Hq,
                        skip_root: false,
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "time_bomb",
        &Definition {
            modifiers: &[Modifier::TrashOnSabotage],
            requires: &[Condition::AnyCentral("Successful run")],
            timing: crate::eligibility::Timing {
                charge_at_start: Some(2),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                (g.power() < 3).then_some(OrderHint::FIXED)
            })],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(1))),
                crate::behavior::when(Event::TurnStarted, |_| {
                    crate::behavior::Decision::Apply(|g| {
                        let effect = if g.count(crate::behavior::Count::SourcePower) >= 3 {
                            RunnerEffect::Response(Response::Sabotage(3))
                        } else {
                            RunnerEffect::Power(1)
                        };
                        g.queue(&[Effect::Runner(effect)])
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "wake_implant_v2a_jrj",
        &Definition {
            ai: &[crate::ai::Hint::HqReward {
                power_cap: Some(WAKE_ACCESS_LIMIT),
            }],
            reactions: &[
                Reaction::fixed(Event::SuccessfulHq),
                Reaction::when(Event::RdBreach, |g| g.power() > 0),
            ],
            triggers: &[
                on(Event::Installed, Effect::Damage(Damage::Meat, 1)),
                on(Event::SuccessfulHq, Effect::Runner(RunnerEffect::Power(1))),
                on(
                    Event::RdBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower(WAKE_ACCESS_LIMIT)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "poison_vial",
        &Definition {
            reactions: &[Reaction::fixed(Event::Installed)],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[encounter(
                Cost::Power(1),
                Encounter::Break {
                    count: 2,
                    host_only: false,
                    repeatable: false,
                },
                |_| Offer {
                    label: Label::Custom(Key("Break up to 2 subroutines · 1 power counter")),
                    cost: Some(Key("1 power")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Break up to {0}", 2))
                },
            )
            .requires(Requirement::BrokenSubroutine)],
            ..Definition::EMPTY
        },
    ),
    (
        "zenit_chip_jz_2mj",
        &Definition {
            turn_limits: &[TurnLimit::new(
                "Draw on central success",
                Usage::SuccessfulCentral,
            )],
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| w.name == "approach-server" && w.first_central),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[Reaction::new(Event::FirstCentralSuccess, |g| {
                OrderHint::draw(g, Side::Runner, 1)
            })],
            triggers: &[
                on(Event::Installed, Effect::CyberneticDamage(Damage::Core, 1)),
                on(Event::FirstCentralSuccess, Effect::Draw(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pan_weave",
        &Definition {
            ai: &[Hint::FlexibleIncome],
            turn_limits: &[TurnLimit::new("HQ credit transfer", Usage::Success("hq"))],
            reactions: &[Reaction::new(Event::FirstHqSuccess, |g| {
                (g.corp_credits() == 0).then_some(OrderHint::FIXED)
            })],
            triggers: &[
                on(Event::Installed, Effect::CyberneticDamage(Damage::Meat, 1)),
                crate::behavior::when(Event::FirstHqSuccess, |_| {
                    crate::behavior::Decision::Apply(|g| {
                        let amount = g.lose_credits(Side::Corp, 1);
                        if amount > 0 {
                            g.gain(Side::Runner, amount)?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "basilar_synthgland_2kvj",
        &Definition {
            bonuses: Bonuses::continuous(|_| Changes {
                clicks: 1,
                ..Changes::default()
            }),
            triggers: &[on(Event::Installed, Effect::Damage(Damage::Core, 2))],
            ..Definition::EMPTY
        },
    ),
    (
        "hippocampic_mechanocytes",
        &Definition {
            bonuses: Bonuses::continuous(|s| Changes {
                hand: s.power,
                ..Changes::default()
            }),
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(2))),
                on(Event::Installed, Effect::Damage(Damage::Meat, 1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "endurance",
        &Definition {
            turn_limits: &[TurnLimit::new("Power gain", Usage::SuccessfulRun)],
            reactions: &[Reaction::fixed(Event::FirstSuccessfulRun)],
            modifiers: &[Modifier::Memory(2)],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(
                    Event::FirstSuccessfulRun,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
            ],
            abilities: &[encounter(
                Cost::Power(2),
                Encounter::Break {
                    count: 2,
                    host_only: false,
                    repeatable: true,
                },
                |_| Offer {
                    label: Label::Custom(Key(
                        "Spend 2 power counters to break up to 2 subroutines",
                    )),
                    cost: Some(Key("2 power")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Break up to {0}", 2))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ghosttongue",
        &Definition {
            modifiers: &[Modifier::EventDiscount(1)],
            triggers: &[on(
                Event::Installed,
                Effect::Damage(crate::behavior::Damage::Core, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "marrow",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::MaxHand(3)],
            triggers: &[
                on(
                    Event::Installed,
                    Effect::Damage(crate::behavior::Damage::Core, 1),
                ),
                on(
                    Event::Scored,
                    Effect::Runner(RunnerEffect::Response(Response::Sabotage(1))),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
];
