use crate::ability::Text;
use crate::behavior::{Damage, Decision, paid_trigger, when};
use crate::campaigns::{income, public_question};
use crate::reactions::Quote;
use crate::shared::prelude::*;

const ANTHILL_PAYOUT: i16 = 4;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "byte",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::AccessedOutsideArchives, |_| {
                paid_trigger(Side::Corp, 4, |g| {
                    g.queue(&[Effect::Tag(1), Effect::Damage(Damage::Net, 3)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "idiosyncresis",
        &Definition {
            timing: crate::eligibility::Timing {
                uses_advancement_at_start: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            advanceable: true,
            triggers: &[when(Event::TurnStarted, |c| {
                let n = c.advancement as i32;
                public_question(
                    Text::Numbers("Trash to gain {0} and drain {1}?", 3 * n, 2 * n),
                    |g| {
                        let n = g.context().advancement;
                        let gain = i16::try_from(3 * n).map_err(|_| "Credit limit")?;
                        let drain = i16::try_from(2 * n).map_err(|_| "Credit limit")?;
                        g.queue(&[
                            Effect::TrashSelf,
                            Effect::Gain(gain),
                            Effect::Corp(CorpEffect::LoseRunnerCredits(drain)),
                        ])
                    },
                )
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "otto_campaign",
        &Definition {
            ai: &[Hint::DeferredIncome],
            reactions: &[crate::shared::campaign_order::<2, 0>().quoted(|g| {
                if g.credits() > 2 {
                    return income(2);
                }
                Quote {
                    parts: smallvec::smallvec![
                        Text::Signed("{0}₡", g.credits().into()),
                        Key("Trash this card"),
                        Text::Signed("{0}[click]", 2),
                    ],
                    income: None,
                    review: Some(g.credits()),
                }
            })],
            triggers: &[
                on(Event::Rezzed, Effect::Load(6)),
                on(Event::TurnStarted, Effect::Take(2)),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::GainClicks(2)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "anthill_excavation_contract",
        &Definition {
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                if g.credits() <= ANTHILL_PAYOUT {
                    return None;
                }
                OrderHint::draw(g, Side::Corp, 1)
            })],
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::Rezzed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(ANTHILL_PAYOUT)),
                on(Event::TurnStarted, Effect::Draw(1)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "public_access_plaza",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted).quoted(|_| income(1))],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                when(Event::TrashedRezzedByRunner, |ctx| {
                    if ctx.stats.threat >= 2 {
                        Decision::Apply(|game| game.tag(1))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
