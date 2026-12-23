use crate::CompanionSpend;
use crate::behavior::{Branch, Choice, Decision, Label, Price, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const CASTS_PAYOUT: i16 = 2;
const DREAMNET_DRAW: u8 = 1;
const COMPANION_UPKEEP: i16 = 3;

const COMPANION: Definition = Definition {
    reactions: &[
        Reaction::fixed(Event::TurnStarted),
        Reaction::fixed(Event::Stolen),
        Reaction::when(Event::DiscardEnded, |g| g.credits() >= COMPANION_UPKEEP),
    ],
    ai: &[Hint::RunFunding],
    ..Definition::EMPTY
};
const fn companion_credits(spend: CompanionSpend) -> Modifier {
    Modifier::CompanionCredits {
        spend,
        upkeep: COMPANION_UPKEEP,
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "cybertrooper_talut",
        &Definition {
            modifiers: &[Modifier::Link(1)],
            reactions: &[Reaction::fixed(Event::NonAiBreakerInstalled)],
            triggers: &[crate::on_subject(Event::NonAiBreakerInstalled, |uid| {
                Effect::TurnStrength(uid, 2)
            })],
            ..Definition::EMPTY
        },
    ),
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
            modifiers: &[companion_credits(CompanionSpend::ProgramAbilityDuringRun)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                on(Event::DiscardEnded, Effect::CompanionUpkeep),
            ],
            ..COMPANION
        },
    ),
    (
        "paladin_poemu",
        &Definition {
            ai: &[],
            modifiers: &[companion_credits(CompanionSpend::NonConnectionInstall)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                on(
                    Event::DiscardEnded,
                    Effect::Runner(RunnerEffect::TrashInstalled),
                ),
            ],
            ..COMPANION
        },
    ),
    (
        "mystic_maemi",
        &Definition {
            ai: &[],
            modifiers: &[companion_credits(CompanionSpend::Event)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                when(Event::DiscardEnded, |ctx| {
                    if ctx.stats.grip == 0 {
                        return Decision::Apply(|g| g.trash_source());
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(crate::ability::Text::Source(
                            "Trash a random grip card to keep {0}?",
                        )),
                        yes: Branch::new(Label::Optional, |g| g.trash_random_grip()),
                        no: Branch::new(Label::Optional, |g| g.trash_source()),
                    })
                }),
            ],
            ..COMPANION
        },
    ),
    (
        "fencer_fueno",
        &Definition {
            modifiers: &[companion_credits(CompanionSpend::AfterSuccess)],
            triggers: &[
                on(Event::TurnStarted, Effect::Load(1)),
                on(Event::Stolen, Effect::Load(1)),
                when(Event::DiscardEnded, |ctx| {
                    if ctx.stats.runner_credits < 1 {
                        return Decision::Apply(|g| g.trash_source());
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::NumberAndSource("Pay {0} credit to keep {1}?", 1),
                        yes: Branch::new(Label::Optional, |_| Ok(())).paying(Price::credits(1)),
                        no: Branch::new(Label::Optional, |g| g.trash_source()),
                    })
                }),
            ],
            ..COMPANION
        },
    ),
];
