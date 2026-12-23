use crate::ability::cash_out;
use crate::behavior::{Count, Damage, Decision, when};
use crate::shared::prelude::*;

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_it_department",
        &crate::historical::asset::department::<true>(),
    ),
    (
        "reboot_project_genesis",
        &Definition {
            opening_stack: true,
            order_rule: Some(&crate::orders::Rule::ReversePrints(&[
                "reboot_acheron",
                "reboot_cocytus",
                "reboot_phlegethon",
            ])),
            triggers: &[
                on(Event::OpeningStack, order(Orders::ChooseReverse)),
                on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(3))),
                on(Event::TurnStarted, Effect::Countdown),
                on(Event::Emptied, order(Orders::InstallReverse(None))),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_acheron",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_project_genesis")],
            order_rule: Some(&super::ice::FREE_REVERSE),
            triggers: &[
                on(
                    Event::Rezzed,
                    Effect::Corp(CorpEffect::Batch(crate::orders::Batch::RecycleArchives(2))),
                ),
                on(Event::TurnStarted, Effect::Gain(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_thistle",
        &Definition {
            archives_event: Some(Event::AgendaScored),
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                on(
                    Event::InstalledTrashedByRunner,
                    Effect::Damage(Damage::Net, 1),
                ),
                on(
                    Event::AgendaScored,
                    selection(Selection::InstallFromArchives),
                ),
            ],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                reveal: true,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_the_board",
        &crate::historical::asset::executive::<1>(&[Modifier::RunnerPointTax(1)]),
    ),
    (
        "reboot_constellation_protocol",
        &Definition {
            triggers: &[on(
                Event::TurnStarted,
                selection(Selection::Transfer {
                    from: None,
                    to: None,
                }),
            )],
            order_rule: Some(&crate::orders::Rule::Transfer {
                ice_only: true,
                amount_limit: Some((3, "Advancement counters")),
                purposes: false,
                origin: "Advancement counters",
                destination: "Move the advancement to",
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_engagement_metrics",
        &Definition {
            transcript: &crate::TranscriptStyle::POOL_FIRST,
            triggers: &[
                on(Event::Rezzed, Effect::Load(8)),
                on(Event::TurnStarted, Effect::Take(2)),
                on(Event::Emptied, Effect::DelayUntilTurnEnd),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::DelayedTurnEnd, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_recycling_plant",
        &Definition {
            triggers: &[on(Event::TurnStarted, selection(Selection::TrashFromHq))],
            order_rule: Some(&crate::orders::Rule::TrashFromHq {
                prompt: crate::ability::Text::Join(
                    &Key("Trash"),
                    &crate::ability::Text::Join(&Number("Gain {0}₡", 1), &Key("Draw")),
                ),
                optional: true,
                effects: &[Effect::Gain(1), Effect::Draw(1)],
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_cerevue_campaign",
        &Definition {
            ai: &[Hint::DeferredIncome],
            triggers: &[when(Event::TurnEnded, |ctx| {
                if ctx.stats.corp_income {
                    Decision::Done
                } else {
                    Decision::Apply(|g| g.gain(Side::Corp, 2))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_security_subcontract",
        &crate::historical::asset::subcontract::<6>(),
    ),
    (
        "reboot_kaede_ueno",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[
                on(Event::AccessedFromRd, Effect::Damage(Damage::Net, 1)),
                on(Event::AccessedInstalled, Effect::Damage(Damage::Net, 1)),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        g.return_to_hand()?;
                        g.gain(Side::Corp, 2)
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_cdo_portfolio",
        &Definition {
            ai: &[crate::ai::Hint::StartTake(1)],
            transcript: &crate::TranscriptStyle::POOL_FIRST,
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::SourceCredits) > 0 {
                        g.queue(&[Effect::Take(1)])
                    } else {
                        g.queue(&[Effect::Load(1), Effect::OptionalDraw(1)])
                    }
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_nootropics_campaign",
        &Definition {
            ai: &[crate::ai::Hint::StartIncomeIfLargerHq(1)],
            triggers: &[when(Event::TurnStarted, |ctx| {
                match ctx.stats.hq.saturating_sub(ctx.stats.grip) {
                    0 => Decision::Done,
                    1 | 2 => Decision::Apply(|g| g.gain(Side::Corp, 1)),
                    _ => Decision::Apply(|g| g.queue(&[Effect::Gain(1), Effect::OptionalDraw(1)])),
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_director_haas",
        &crate::historical::asset::executive::<1>(&[Modifier::CorpClicks(1)]),
    ),
    (
        "reboot_victoria_jenkins",
        &crate::historical::asset::executive::<1>(&[Modifier::RunnerClicks(-1)]),
    ),
    (
        "reboot_rex_campaign",
        &crate::campaigns::remove_publicity_campaign::<7>(),
    ),
    (
        "reboot_marked_accounts",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::Take(1))],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            abilities: &[click(&[Effect::Load(4)], |_| Offer {
                stores: Some("credit"),
                ..Offer::new(Number("Place {0}₡", 4))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_thomas_haas",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| Effect::Gain(p.advancement.saturating_mul(3)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.advancement) * 3)
                },
            )],
            ..Definition::EMPTY
        },
    ),
];
