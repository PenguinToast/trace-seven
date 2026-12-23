use crate::behavior::Damage;
use crate::bonuses::{Bonuses, Changes};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "wake_implant_v2a_jrj",
        &Definition {
            reactions: &[
                Reaction::fixed(Event::SuccessfulHq),
                Reaction::when(Event::RdBreach, |g| g.power() > 0),
            ],
            triggers: &[
                on(Event::Installed, Effect::Damage(Damage::Meat, 1)),
                on(Event::SuccessfulHq, Effect::Runner(RunnerEffect::Power(1))),
                on(
                    Event::RdBreach,
                    Effect::Runner(RunnerEffect::ExtraAccessForPower(3)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "poison_vial",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(3))),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[encounter(
                Cost::Power(1),
                Encounter::Break {
                    count: 2,
                    host_only: false,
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
