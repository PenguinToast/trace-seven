use crate::behavior::{Count, Damage, Decision, when};
use crate::historical::operation::trace;
use crate::orders::modes::ModeId;
use crate::orders::modes::{Benefit as Mode, Count as Modes, Menu, Progress};
use crate::orders::{Benefit, Filter, Install, InstallPrice, Rule, Search};
use crate::shared::prelude::*;

const CLEARANCE_LIMIT: u8 = 3;
const CLEARANCE_TYPE: &str = "next";

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_accelerated_diagnostics",
        &crate::historical::operation::play_top::<2>(),
    ),
    (
        "reboot_crunch_time",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                use crate::behavior::{Branch, Choice, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        Label::Mode {
                            id: "deck",
                            label: Key("R&D"),
                            terms: None,
                        },
                        |g| {
                            g.queue(&[Effect::Corp(CorpEffect::ToHq(Search::IceUnder {
                                cost: 6,
                                archives: false,
                            }))])
                        },
                    ),
                    no: Branch::new(
                        Label::Mode {
                            id: "discard",
                            label: Key("Archives"),
                            terms: None,
                        },
                        |g| {
                            g.queue(&[Effect::Corp(CorpEffect::ToHq(Search::IceUnder {
                                cost: 6,
                                archives: true,
                            }))])
                        },
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_next_level_clearance",
        &Definition {
            ai: &[crate::ai::Hint::AdvanceFromIce {
                subtype: CLEARANCE_TYPE,
                max: CLEARANCE_LIMIT,
            }],
            play: &[Effect::Corp(CorpEffect::Batch(
                crate::orders::Batch::TrashRezzed {
                    max: Some(CLEARANCE_LIMIT),
                },
            ))],
            batch: Some(|_| crate::batches::Plan {
                prompt: Some(crate::ability::Text::Key("Trash ice")),
                ice_subtype: Some(CLEARANCE_TYPE),
                after: |result, _| {
                    Ok((result.moved > 0)
                        .then_some(order(Orders::PlaceOn {
                            target: crate::orders::Placement::Installed,
                            count: result.count()?,
                        }))
                        .into_iter()
                        .collect())
                },
                ..crate::batches::Plan::DEFAULT
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_mise_en_place",
        &Definition {
            order_rule: Some(&Rule::Modes(Menu {
                public_trigger: None,
                count: Modes::TwoDifferent,
                rows: &[
                    (
                        ModeId::Draw,
                        Mode::DrawThenShuffleHand("Draw 1, then shuffle 1 from HQ into R&D"),
                    ),
                    (ModeId::Reinstall, Mode::ReinstallIce),
                    (ModeId::Arrange, Mode::ArrangeRd(3)),
                    (ModeId::Purge, Mode::PayToPurge(1)),
                ],
                install: Some(Install {
                    filter: Filter::Ice,
                    optional: false,
                    focus: false,
                    price: InstallPrice::WaiveCredits,
                    after: Some(|_| Some(Benefit::RezFree)),
                    ..Install::DEFAULT
                }),
            })),
            play: &[order(Orders::Modes(Progress::First))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_double_down",
        &Definition {
            triggers: &[crate::on_subject(Event::AgendaScored, |agenda| {
                order(Orders::TrashForScoredAdvancement(agenda))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_rate_hike",
        &Definition {
            play: &[order(Orders::PriceSearch)],
            ..Definition::EMPTY
        },
    ),
    ("reboot_patch", &crate::historical::operation::patch::<3>()),
    (
        "reboot_due_diligence",
        &Definition {
            requires: &[Condition::RunnerTagged],
            order_rule: Some(&crate::orders::Rule::PlayFromDeck {
                subtype: Some("gray ops"),
                reveal: false,
            }),
            play: &[order(Orders::PlayOperations {
                origin: Origin::Deck,
                remaining: 1,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_precognition",
        &Definition {
            play: &[Effect::OrderRd {
                side: Side::Corp,
                count: 7,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_predictive_algorithm",
        &Definition {
            modifiers: &[Modifier::StealTax(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_retrospective",
        &Definition {
            ai: &[Hint::credits(7), Hint::IncomePerScoredTitle],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.gain(
                        Side::Corp,
                        7 + g.count(Count::DistinctScoredTitles(Side::Corp)),
                    )
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_24_7_news_cycle",
        &Definition {
            ai: &[crate::ai::Hint::ReplayScore(3)],
            // A partial forfeit still resolves, but cannot repeat a score.
            play: &[Effect::Corp(CorpEffect::Forfeit {
                count: 3,
                repeat_on_full: true,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_aggressive_negotiation",
        &Definition {
            requires: &[Condition::ScoredThisTurn],
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Many {
                reveal: false,
                count: 2,
                optional: false,
            }))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_back_channels",
        &crate::historical::operation::back_channels::<4>(),
    ),
    (
        "reboot_freelancer",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Corp(crate::historical::operation::freelancer(4))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_rework",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ShuffleUpToFromHand(Some(3)))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_big_brother",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Tag(4)],
            ..Definition::EMPTY
        },
    ),
    ("reboot_blue_level_clearance", &super::refill::<6, 2>()),
    (
        "reboot_carrington_flare",
        &Definition {
            requires: &[Condition::RanLastTurn(
                "The Runner must have run last turn.",
            )],
            triggers: &[
                on(Event::Played, Effect::Damage(Damage::Net, 2)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.remove_from_game(crate::Removal::Cleanup))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_corporate_shuffle",
        &Definition {
            play: &[Effect::ShuffleHandBack, Effect::Draw(6)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_election_day",
        &Definition {
            requires: &[Condition::OtherCardInHq],
            play: &[Effect::TrashHand, Effect::Draw(6)],
            ..Definition::EMPTY
        },
    ),
    ("reboot_green_level_clearance", &super::refill::<3, 2>()),
    (
        "reboot_hellion_alpha_test",
        &trace::hellion_alpha_test::<5>(),
    ),
    (
        "reboot_medical_research_fundraiser",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::Gain(8)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, 2))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_microtransactions",
        &Definition {
            ai: &[Hint::credits(8), Hint::DeductGrip],
            triggers: &[
                on(Event::Played, Effect::Gain(8)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| {
                        let stats = g.context().stats;
                        g.gain(Side::Corp, -stats.corp_credits.min(stats.grip as i16))
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_midseason_replacements",
        &trace::midseason_replacements::<3>(),
    ),
    (
        "reboot_natural_monopoly",
        &Definition {
            ai: &[Hint::credits(20)],
            play: &[Effect::Gain(20)],
            ..Definition::EMPTY
        },
    ),
    ("reboot_snatch_and_grab", &trace::snatch_and_grab::<4>()),
    (
        "reboot_successful_demonstration",
        &Definition {
            requires: &[Condition::UnsuccessfulLastTurn],
            ai: &[Hint::credits(8)],
            play: &[Effect::Gain(8)],
            ..Definition::EMPTY
        },
    ),
];
