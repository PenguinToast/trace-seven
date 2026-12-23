use crate::behavior::{Count, Decision, when};
use crate::selection::trade::{Area, Benefit, Trade};
use crate::shared::prelude::*;

const SIDE_HUSTLE_TARGET: i16 = 6;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "cacophony",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Power gain",
                crate::limits::Usage::StealOrTrash,
            )],
            reactions: &[Reaction::when(Event::RunnerActionPhaseEnded, |g| {
                g.power() >= 2
            })],
            triggers: &[
                on(
                    Event::FirstInterference,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
                crate::Trigger::preview(
                    Event::RunnerActionPhaseEnded,
                    crate::TurnQuestion::SpendPowerToSabotage(2, 3),
                    |_| {
                        crate::behavior::Decision::runner_confirm(
                            Key("Spend 2 power counters to sabotage 3?"),
                            |g| {
                                g.queue(&[
                                    Effect::Runner(RunnerEffect::Power(-2)),
                                    Effect::Runner(RunnerEffect::Response(
                                        crate::Response::Sabotage(3),
                                    )),
                                ])
                            },
                        )
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "knickknack_obrian",
        &Definition {
            ai: &[Hint::RigPayoff {
                draw: true,
                credits: true,
            }],
            trade: Some(&Trade {
                benefit: Benefit::WithTarget(|uid| {
                    vec![Effect::GainPrintedCost(uid), Effect::Draw(1)]
                }),
                ..Trade::trash(
                    Area::OtherInstalled,
                    "Trash a card for its printed cost and draw 1?",
                    &[],
                )
            }),
            turn_limits: &[crate::limits::TurnLimit::new(
                "Trash for credits and a draw",
                crate::limits::Usage::RunStarted,
            )],
            reactions: &[Reaction::optional(Event::FirstRunStarted, |g| {
                g.can_trade()
            })],
            triggers: &[on(
                Event::FirstRunStarted,
                Effect::Runner(RunnerEffect::TradeRig),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "fransofia_ward",
        &Definition {
            modifiers: &[Modifier::IceRezTax(1)],
            bypass: Some(crate::ice::Bypass {
                decline: None,
                subtypes: &[],
                target: crate::ice::BypassTarget::CorpCreditsAtLeast(15),
                once: false,
                cost: crate::ice::BypassCost::TrashOnUse,
                prompt: crate::ice::BypassPrompt::Source("Trash {0} to bypass this ice?"),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "open_market",
        &Definition {
            hosted_credits: Some(|s| {
                matches!(s, crate::bonuses::Spend::Install(id)
                if id.card().kind == trace7_catalog::Kind::Resource
                && (id.card().has_subtype("job") || id.card().has_subtype("connection")))
            }),
            reactions: &[crate::shared::campaign_order::<1, 0>()],
            ai: &[
                Hint::DeferredIncome,
                Hint::RigPayoff {
                    draw: false,
                    credits: true,
                },
            ],
            triggers: &[
                on(Event::Installed, Effect::Load(6)),
                on(Event::TurnStarted, Effect::Take(1)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "rent_rioters",
        &Definition {
            ai: &[Hint::RigPayoff {
                draw: false,
                credits: true,
            }],
            abilities: &[action(Cost::ClickAndTrash(3), &[Effect::Gain(9)], |_| {
                Offer {
                    cue: Some("credits"),
                    badge: Badge::Hidden,
                    dynamic: Some("resource-action"),
                    ..Offer::gain(9)
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "side_hustle",
        &Definition {
            transcript: &crate::TranscriptStyle::POOL_FIRST,
            reactions: &[Reaction::new(Event::RunStarted, |g| {
                (g.credits() < SIDE_HUSTLE_TARGET - 1).then_some(OrderHint::FIXED)
            })],
            ai: &[
                Hint::DeferredIncome,
                Hint::RigPayoff {
                    draw: true,
                    credits: true,
                },
            ],
            triggers: &[
                on(Event::Installed, Effect::Load(1)),
                when(Event::RunStarted, |_| {
                    Decision::Apply(|g| {
                        if g.count(Count::SourceCredits) >= SIDE_HUSTLE_TARGET - 1 {
                            g.queue(&[
                                Effect::Load(1),
                                Effect::TakeAll,
                                Effect::TrashSelf,
                                Effect::Draw(1),
                            ])
                        } else {
                            g.queue(&[Effect::Load(1)])
                        }
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
