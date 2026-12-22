use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const CASTS_PAYOUT: i16 = 2;
const DREAMNET_DRAW: u8 = 1;
const TAKA_UPKEEP: i16 = 3;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "daily_casts",
        &Definition {
            reactions: &[crate::shared::campaign_order::<CASTS_PAYOUT, 0>()],
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::Installed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(CASTS_PAYOUT)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dreamnet",
        &Definition {
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| w.name == "approach-server" && w.first_success),
                ..crate::eligibility::Timing::DEFAULT
            },
            turn_limits: &[TurnLimit::new("Successful run bonus", Usage::SuccessfulRun)],
            reactions: &[Reaction::new(Event::FirstSuccessfulRun, |g| {
                OrderHint::draw(g, Side::Runner, DREAMNET_DRAW)
            })],
            triggers: &[
                on(Event::FirstSuccessfulRun, Effect::Draw(DREAMNET_DRAW)),
                on(
                    Event::FirstSuccessfulRun,
                    Effect::Runner(RunnerEffect::Response(Response::DigitalOrLink {
                        link: 2,
                        gain: 1,
                    })),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "penumbral_toolkit",
        &Definition {
            ai: &[Hint::RunFunding],
            modifiers: &[Modifier::RunCredits, Modifier::DiscountAfterHq(2)],
            triggers: &[
                on(Event::Installed, Effect::Load(4)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_class_act",
        &Definition {
            turn_limits: &[TurnLimit::new("Draw selection", Usage::RunnerDraw)],
            observes: |change, g| {
                change == Change::BeforeDraw(Side::Runner) && !g.runner_has_drawn()
            },
            modifiers: &[Modifier::FilterFirstDraw],
            triggers: &[on(Event::InstallationTurnEnded, Effect::Draw(4))],
            ..Definition::EMPTY
        },
    ),
    (
        "trickster_taka",
        &Definition {
            reactions: &[
                Reaction::fixed(Event::TurnStarted),
                Reaction::fixed(Event::Stolen),
                Reaction::when(Event::DiscardEnded, |g| g.credits() >= TAKA_UPKEEP),
            ],
            ai: &[Hint::RunFunding],
            modifiers: &[Modifier::CompanionCredits {
                ability: trace7_catalog::Kind::Program,
                run_only: true,
                upkeep: TAKA_UPKEEP,
            }],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                on(Event::DiscardEnded, Effect::CompanionUpkeep),
            ],
            ..Definition::EMPTY
        },
    ),
];
