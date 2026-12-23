pub(crate) mod trace;

use crate::behavior::{Count, Damage, Decision, Naming, when};
use crate::orders::{Benefit, Filter, Install, Rule, Search};
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

const PICK: Effect = selection(Selection::Installed { margin: 0 });

pub(crate) const fn back_channels<const PER: i16>() -> Definition {
    const {
        Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Side::Corp),
                remote_root: true,
                destination: Destination::AdvancementCredits {
                    per: PER,
                    trash: true,
                },
                ..Pick::trash(|_| true)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        }
    }
}

pub(crate) const fn freelancer(count: u8) -> CorpEffect {
    CorpEffect::TrashResources {
        count,
        optional: true,
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "building_blocks",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::Barrier,
                purpose: false,
                price: crate::orders::InstallPrice::Free,
                reveal: true,
                optional: false,
                prompt: "Barrier",
                after: Some(|_| Some(Benefit::RezFree)),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "friends_in_high_places",
        &Definition {
            play: &[order(Orders::InstallSeveral {
                origin: Origin::Archives,
                left: 2,
            })],
            order_rule: Some(&Rule::Install(Install {
                purpose: false,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "interns",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::HandOrArchives))],
            order_rule: Some(&Rule::Install(Install {
                price: crate::orders::InstallPrice::WaiveCredits,
                optional: false,
                quote: true,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "lateral_growth",
        &Definition {
            play: &[Effect::Gain(4), order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                quote: true,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "priority_construction",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Hand))],
            order_rule: Some(&Rule::Install(Install {
                filter: Filter::Ice,
                price: crate::orders::InstallPrice::FreeAfterSelection,
                remote: true,
                destination: Some("Choose a server"),
                prompt: "Choose ice",
                optional: false,
                purpose: false,
                after: Some(|_| Some(Benefit::Advance(3))),
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "shipment_from_mirrormorph",
        &Definition {
            play: &[order(Orders::InstallSeveral {
                origin: Origin::Hand,
                left: 3,
            })],
            order_rule: Some(&Rule::Install(Install {
                quote: true,
                ..Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "24_7_news_cycle",
        &Definition {
            requires: &[Condition::CanForfeit],
            pay_extra: &[Effect::Corp(CorpEffect::Forfeit {
                count: 1,
                repeat_on_full: false,
            })],
            play: &[Effect::Corp(CorpEffect::RepeatScore { optional: false })],
            ..Definition::EMPTY
        },
    ),
    (
        "aggressive_negotiation",
        &Definition {
            requires: &[Condition::ScoredThisTurn],
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Deck))],
            ..Definition::EMPTY
        },
    ),
    (
        "anonymous_tip",
        &Definition {
            ai: &[Hint::Refill {
                credits: 0,
                draw: 3,
                lose_click: false,
            }],
            play: &[Effect::Draw(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "archived_memories",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Archives))],
            ..Definition::EMPTY
        },
    ),
    (
        "ark_lockdown",
        &Definition {
            triggers: &[when(Event::Played, |_| Decision::Name {
                hint: Naming::Heap,
                historical: true,
                then: |g, named| {
                    g.remove_from_heap(Some(named));
                    Ok(())
                },
            })],
            ..Definition::EMPTY
        },
    ),
    ("back_channels", &back_channels::<3>()),
    (
        "beanstalk_royalties",
        &Definition {
            ai: &[Hint::credits(3)],
            play: &[Effect::Gain(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "best_defense",
        &Definition {
            order_rule: Some(&Rule::Target(Pick::trash(|t| {
                t.faceup && t.card.cost.unwrap_or(0) <= i16::from(t.tags)
            }))),
            play: &[selection(Selection::Installed { margin: 0 })],
            ..Definition::EMPTY
        },
    ),
    (
        "big_brother",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Tag(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "biotic_labor",
        &Definition {
            play: &[Effect::GainClicks(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "blue_level_clearance",
        &Definition {
            play: &[Effect::Gain(5), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "boom",
        &Definition {
            requires: &[Condition::MinimumTags(2, "Requires 2 tags.")],
            play: &[Effect::Damage(Damage::Meat, 7)],
            ..Definition::EMPTY
        },
    ),
    (
        "closed_accounts",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.queue(&[Effect::Corp(CorpEffect::LoseRunnerCredits(
                        g.context().stats.runner_credits,
                    ))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "commercialization",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Choose ice",
                purpose: "",
                owner: Some(Side::Corp),
                destination: Destination::AdvancementCredits {
                    per: 1,
                    trash: false,
                },
                ..Pick::trash(|t| t.card.kind == trace7_catalog::Kind::Ice)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "corporate_shuffle",
        &Definition {
            play: &[Effect::ShuffleHandBack, Effect::Draw(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "cyberdex_trial",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Purge)],
            ..Definition::EMPTY
        },
    ),
    (
        "diversified_portfolio",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, g.count(Count::RootedRemotes)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "economic_warfare",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            triggers: &[when(Event::Played, |ctx| {
                if ctx.stats.runner_credits < 4 {
                    Decision::Done
                } else {
                    Decision::Apply(|g| g.queue(&[Effect::Corp(CorpEffect::LoseRunnerCredits(4))]))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "election_day",
        &Definition {
            requires: &[Condition::OtherCardInHq],
            play: &[Effect::TrashHand, Effect::Draw(5)],
            ..Definition::EMPTY
        },
    ),
    ("enforcing_loyalty", &trace::ENFORCING_LOYALTY),
    (
        "fast_track",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ToHq(Search::Agenda))],
            ..Definition::EMPTY
        },
    ),
    ("foxfire", &trace::FOXFIRE),
    (
        "freelancer",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Corp(freelancer(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "game_changer",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let n =
                        u8::try_from(g.count(Count::RunnerAgendas)).map_err(|_| "Click limit")?;
                    g.gain_clicks(Side::Corp, n)?;
                    g.remove_from_game()
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "green_level_clearance",
        &Definition {
            ai: &[Hint::Refill {
                credits: 3,
                draw: 1,
                lose_click: false,
            }],
            play: &[Effect::Gain(3), Effect::Draw(1)],
            ..Definition::EMPTY
        },
    ),
    ("hard_hitting_news", &trace::HARD_HITTING_NEWS),
    ("hatchet_job", &trace::HATCHET_JOB),
    ("hellion_alpha_test", &trace::hellion_alpha_test::<2>()),
    (
        "heritage_committee",
        &Definition {
            play: &[Effect::Draw(3), selection(Selection::ReturnTop)],
            ..Definition::EMPTY
        },
    ),
    (
        "high_profile_target",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.damage(usize::from(g.context().stats.tags) * 2, Damage::Meat))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hunter_seeker",
        &Definition {
            requires: &[Condition::StoleLastTurn(
                "Requires an agenda stolen last turn.",
            )],
            order_rule: Some(&Rule::Target(Pick {
                owner: None,
                ..Pick::trash(|_| true)
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    (
        "ipo",
        &Definition {
            play: &[Effect::Gain(13)],
            ..Definition::EMPTY
        },
    ),
    (
        "load_testing",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.change_next_clicks(-1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "market_forces",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let stats = g.context().stats;
                    let n = (3 * i16::from(stats.tags)).min(stats.runner_credits);
                    g.queue(&[
                        Effect::Corp(CorpEffect::LoseRunnerCredits(n)),
                        Effect::Gain(n),
                    ])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mass_commercialization",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, 2 * g.count(Count::AdvancedCards)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "medical_research_fundraiser",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.gain(Side::Corp, 8)?;
                    g.gain(Side::Runner, 3)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "midseason_replacements",
        &trace::midseason_replacements::<6>(),
    ),
    (
        "neural_emp",
        &Definition {
            requires: &[Condition::RanLastTurn(
                "The Runner must have run last turn.",
            )],
            play: &[Effect::Damage(Damage::Net, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "peak_efficiency",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, g.count(Count::RezzedIce)))
            })],
            ..Definition::EMPTY
        },
    ),
    ("power_grid_overload", &trace::POWER_GRID_OVERLOAD),
    (
        "product_recall",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Side::Corp),
                destination: Destination::TrashForCost,
                ..Pick::trash(|t| {
                    t.rezzed
                        && matches!(
                            t.card.kind,
                            trace7_catalog::Kind::Asset | trace7_catalog::Kind::Upgrade
                        )
                })
            })),
            play: &[PICK],
            ..Definition::EMPTY
        },
    ),
    ("punitive_counterstrike", &trace::PUNITIVE_COUNTERSTRIKE),
    (
        "restructure",
        &Definition {
            ai: &[Hint::credits(15)],
            play: &[Effect::Gain(15)],
            ..Definition::EMPTY
        },
    ),
    (
        "rework",
        &Definition {
            play: &[Effect::Corp(CorpEffect::ShuffleFromHand(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "scorched_earth",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Damage(Damage::Meat, 4)],
            ..Definition::EMPTY
        },
    ),
    ("sea_source", &trace::SEA_SOURCE),
    (
        "self_growth_program",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[Effect::Corp(CorpEffect::ReturnToGrip(2))],
            ..Definition::EMPTY
        },
    ),
    ("snatch_and_grab", &trace::snatch_and_grab::<3>()),
    (
        "special_report",
        &Definition {
            play: &[Effect::Corp(CorpEffect::RedrawFromHand)],
            ..Definition::EMPTY
        },
    ),
    (
        "stock_buy_back",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, 3 * g.count(Count::RunnerAgendas)))
            })],

            ..Definition::EMPTY
        },
    ),
    (
        "successful_demonstration",
        &Definition {
            requires: &[Condition::UnsuccessfulLastTurn],
            ai: &[Hint::credits(7)],
            play: &[Effect::Gain(7)],
            ..Definition::EMPTY
        },
    ),
    (
        "sweeps_week",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Corp, g.context().stats.grip as i16))
            })],
            ..Definition::EMPTY
        },
    ),
    ("threat_level_alpha", &trace::THREAT_LEVEL_ALPHA),
    (
        "too_big_to_fail",
        &Definition {
            requires: &[Condition::CreditsBelow(10)],
            play: &[Effect::Gain(7), Effect::BadPublicity(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "traffic_accident",
        &Definition {
            requires: &[Condition::MinimumTags(2, "Requires 2 tags.")],
            play: &[Effect::Damage(Damage::Meat, 2)],
            ..Definition::EMPTY
        },
    ),
    ("trojan_horse", &trace::TROJAN_HORSE),
    (
        "under_the_bus",
        &Definition {
            requires: &[Condition::AccessedLastTurn],
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Trash a connection",
                purpose: "",
                ..Pick::trash(|t| {
                    t.faceup
                        && t.card.kind == trace7_catalog::Kind::Resource
                        && t.card.has_subtype("connection")
                })
            })),
            play: &[
                selection(Selection::Installed { margin: 0 }),
                Effect::BadPublicity(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "violet_level_clearance",
        &Definition {
            play: &[Effect::Gain(8), Effect::Draw(4)],
            ..Definition::EMPTY
        },
    ),
    (
        "witness_tampering",
        &Definition {
            amount: Some(
                &crate::orders::Amount::remove_publicity::<2>(|_| {
                    Some(Number("Remove up to {0} bad publicity", 2))
                })
                .confirm_zero(),
            ),
            play: &[order(Orders::ChooseAmount)],
            ..Definition::EMPTY
        },
    ),
];
