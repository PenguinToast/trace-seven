use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const RED_TEAM_PAYOUT: i16 = 3;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "cookbook",
        &Definition {
            triggers: &[on(Event::VirusInstalled, Effect::OptionalVirus(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "red_team",
        &Definition {
            reactions: &[Reaction::new(Event::SuccessfulRun, |g| {
                (g.credits() > RED_TEAM_PAYOUT).then_some(OrderHint::FIXED)
            })],
            ai: &[Hint::RunFunding, Hint::HqReward { power_cap: None }],
            triggers: &[
                on(Event::Installed, Effect::Load(12)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[click(
                &[Effect::StartRun(Run {
                    target: Target::UnrunCentral,
                    take_on_success: RED_TEAM_PAYOUT,
                    ..Run::ANY
                })],
                |p| Offer {
                    detail: Some(Number(
                        "Take {0}₡ on success",
                        p.credits.min(RED_TEAM_PAYOUT).into(),
                    )),
                    note: Some("Trashed when empty"),
                    cue: Some("run"),
                    badge: Badge::Verb(Key("Run")),
                    ..Offer::new(Key("Run a central you haven’t run this turn"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "smartware_distributor",
        &Definition {
            ai: &[Hint::Setup(crate::ai::Setup::LoadIncome)],
            reactions: &[Reaction::fixed(Event::TurnStarted).only_if(|g| g.credits() > 0)],
            abilities: &[click(&[Effect::Load(3)], |_| Offer {
                detail: Some(Key(
                    "When your turn begins, take 1[credit] from this resource.",
                )),
                stores: Some("credit"),
                ..Offer::new(Number("Place {0}₡", 3))
            })],
            triggers: &[on(Event::TurnStarted, Effect::Take(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "telework_contract",
        &Definition {
            turn_limits: &[TurnLimit::new("Payout", Usage::Source)],
            ai: &[Hint::collect(3)],
            triggers: &[
                on(Event::Installed, Effect::Load(9)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<3>().once()],
            ..Definition::EMPTY
        },
    ),
    (
        "verbal_plasticity",
        &Definition {
            turn_limits: &[TurnLimit::new("Extra card", Usage::BasicDraw).on_owner_turn()],
            ai: &[Hint::ExtraDraw],
            modifiers: &[Modifier::FirstDraw(1)],
            ..Definition::EMPTY
        },
    ),
];
