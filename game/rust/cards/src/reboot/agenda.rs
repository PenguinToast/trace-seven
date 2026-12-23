use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, Scoring, when};
use crate::historical::agenda::{excess, hades_fragment, income};
use crate::orders::{Amount, Batch, Clause, Partition, Search};
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_accelerated_beta_test",
        &crate::historical::agenda::beta_test::<2>(),
    ),
    (
        "reboot_patent_acquisition",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    let back = trace7_catalog::id("reboot_injunction")
                        .map_err(|_| "Missing reverse print")?;
                    g.queue(&[order(Orders::InstallReverse(Some(back)))])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_psychomagnetic_pulse",
        &Definition {
            partition: Some(Partition::new(&[
                Clause::trash(
                    trace7_catalog::Kind::Program,
                    "Trash 1 installed program",
                    "Nothing to trash",
                ),
                Clause::new("1 core damage", Effect::Damage(Damage::Core, 1)),
                Clause::new("2 net damage", Effect::Damage(Damage::Net, 2)),
                Clause::new(
                    "−2[click] next turn",
                    Effect::Corp(CorpEffect::NextActions(-2)),
                ),
            ])),
            triggers: &[on(Event::Scored, Effect::Corp(CorpEffect::Partition(None)))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_flood_the_zone",
        &Definition {
            hand_events: &[Event::TurnStarted, Event::TurnEnded],
            reactions: &[Reaction::when(Event::TurnStarted, |f| f.revealed_in_hand())],
            triggers: &[
                when(Event::TurnEnded, |_| {
                    Decision::Choose(Choice {
                        side: trace7_catalog::Side::Corp,
                        prompt: Prompt::Source,
                        yes: Branch::new(Label::AnswerWith(Key("Reveal")), |g| {
                            g.queue(&[Effect::Corp(CorpEffect::RevealInHand)])
                        }),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
                on(
                    Event::TurnStarted,
                    Effect::Corp(CorpEffect::ShuffleRevealedFor {
                        credits: 2,
                        draw: 1,
                    }),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_uncanny_compulsion",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::Batch(Batch::StageFacedown(4))),
            )],
            batch: Some(|step| {
                use crate::batches::Plan;
                match step {
                    Batch::StageFacedown(_) => Plan {
                        after: |result, _| {
                            let shuffle = 2.min(result.count()?);
                            let mut steps = smallvec::smallvec![Effect::Corp(CorpEffect::Batch(
                                Batch::ShuffleStaged(shuffle),
                            ))];
                            if result.moved > usize::from(shuffle) {
                                steps.push(Effect::Corp(CorpEffect::Batch(Batch::TopStaged)));
                                steps.push(Effect::Corp(CorpEffect::BottomStaged));
                            }
                            Ok(steps)
                        },
                        ..Plan::DEFAULT
                    },
                    _ => Plan::DEFAULT,
                }
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_oddly_specific_horoscope",
        &Definition {
            scoring: Some(&Scoring::CORP_EFFECT),
            modifiers: &[Modifier::ShowGrip, Modifier::NamedRunnerTax(3)],
            triggers: &[when(Event::Scored, |_| Decision::Name {
                hint: crate::behavior::Naming::Side(Side::Runner),
                historical: true,
                then: |g, id| {
                    g.name_print(id);
                    Ok(())
                },
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_project_oskoreia",
        &Definition {
            scoring: Some(&Scoring::CORP_EFFECT),
            modifiers: &[Modifier::MarkedServerToll(3)],
            reactions: &[Reaction::when(Event::RunStarted, |f| {
                f.attacked_chosen_server()
            })],
            triggers: &[
                on(
                    Event::AgendaScored,
                    Effect::Corp(CorpEffect::ChooseServer { focus: true }),
                ),
                when(Event::RunStarted, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::new(
                            Label::Mode {
                                id: "click",
                                label: Key("spend 1 click"),
                                terms: None,
                            },
                            |_| Ok(()),
                        )
                        .paying(crate::behavior::Price {
                            credits: 0,
                            clicks: 1,
                        }),
                        no: Branch::new(
                            Label::Mode {
                                id: "lose",
                                label: Number("Lose {0}₡", 3),
                                terms: None,
                            },
                            |g| {
                                g.lose_credits(Side::Runner, 3);
                                Ok(())
                            },
                        ),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_adaptive_netbranes",
        &Definition {
            scoring: Some(&Scoring::CORP_EFFECT),
            modifiers: &[Modifier::OtherAdvanceDiscount {
                threshold: 4,
                discount: 1,
            }],
            reactions: &[Reaction::when(Event::RunStarted, |f| {
                f.can_move_advancement()
            })],
            triggers: &[on(
                Event::RunStarted,
                Effect::Corp(CorpEffect::MoveAdvancement(None)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_gish_gallop",
        &Definition {
            modifiers: &[Modifier::InstalledTurnStart],
            reactions: &[Reaction::when(Event::TurnStarted, |f| {
                f.may_score_installed()
            })],
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Source("Score {0}?")),
                    yes: Branch::new(Label::Answer, |g| g.queue(&[Effect::ScoreInstalled])),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_nostalgiologists",
        &Definition {
            order_rule: Some(&crate::orders::Rule::SearchSubtypes(&[
                "transaction",
                "advertisement",
            ])),
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.load_agenda_counters(Side::Corp, 2))
            })],
            abilities: &[action(
                Cost::Agenda(1),
                &[Effect::Corp(CorpEffect::ToHq(
                    Search::RevealMatchingArchives,
                ))],
                |_| Offer {
                    badge: Badge::Verb(Key("Add 1 card from Archives to HQ")),
                    ..Offer::new(Key("Add 1 card from Archives to HQ"))
                },
            )
            .useful_when(Requirement::Archives)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_plausible_deniability",
        &Definition {
            ai: &[crate::ai::Hint::DenyStealForTurn],
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::AccessedUninstalled, |ctx| {
                if ctx.title_protected_before {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        Label::AnswerTerms {
                            cost: &Number("Pay {0}₡", 2),
                            effect: &Key("Can’t steal"),
                        },
                        |g| g.protect_title(),
                    )
                    .paying(crate::behavior::Price::credits(2)),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_project_camb",
        &Definition {
            modifiers: &[Modifier::InstallFaceup, Modifier::AdvanceAtPoints(5)],
            triggers: &[
                on(Event::TurnEnded, Effect::Gain(1)),
                when(Event::TurnEnded, |_| {
                    Decision::Apply(|g| {
                        let context = g.context();
                        g.advance_source(1)?;
                        if context.advancement >= 2 && context.stats.bad_pub > 0 {
                            g.queue(&[Effect::RemoveBadPublicity(1)])?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_zero_waste_agrefineries",
        &Definition {
            scoring: Some(&Scoring::CORP_EFFECT),
            triggers: &[
                on(Event::FirstRunnerDraw, Effect::Gain(1)),
                when(Event::TurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Source,
                        yes: Branch::new(
                            Label::AnswerEffect(crate::ability::Text::Join(
                                &crate::ability::Text::Count("Corp draws {n} card", 1),
                                &crate::ability::Text::Count("Runner draws {n} card", 1),
                            )),
                            |g| g.queue(&[Effect::DrawTogether(1)]),
                        ),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_chronal_retrofitting",
        &Definition {
            scoring: Some(&Scoring::CORP_EFFECT),
            reactions: &[Reaction::when(Event::TurnStarted, |f| {
                f.lost_click_in_run_last_turn()
            })],
            triggers: &[
                when(Event::Scored, |_| {
                    Decision::Apply(|g| {
                        let paid = g.count(crate::behavior::Count::RezzedSubtype("bioroid"));
                        g.gain(Side::Corp, paid)
                    })
                }),
                on(Event::TurnStarted, Effect::GainClicks(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_mindmap_optimization",
        &Definition {
            requirement: Some(|s| -i16::from(s.grip <= 2 && s.core > 0)),
            order_rule: Some(&crate::orders::Rule::TrashFromGrip),
            steal_trash: Some(("Trash a card from the grip", "Trash a card from the grip")),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_project_ares",
        &crate::historical::agenda::ares::<2>(),
    ),
    (
        "reboot_communalink_rollout",
        &Definition {
            modifiers: &[Modifier::MaxRunnerHand(1), Modifier::MaxHandWhileTagged(3)],
            scoring: Some(&Scoring::CORP_EFFECT),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_smear_campaign",
        &Definition {
            ai: &[crate::ai::Hint::DrainGripOnScore],
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    g.lose_credits(Side::Runner, g.context().stats.grip as i16);
                    g.queue(&[Effect::BadPublicity(1)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_power_grid_reroute",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Trash")),
                    yes: Branch::new(Label::Choice(Key("Hardware")), |g| {
                        g.trash_runner_type(trace7_catalog::Kind::Hardware, &[])
                    }),
                    no: Branch::new(Label::Choice(Key("Virtual resources only")), |g| {
                        g.trash_runner_type(trace7_catalog::Kind::Resource, &["virtual"])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_license_acquisition",
        &crate::historical::agenda::license::<2>(),
    ),
    (
        "reboot_helium_3_deposit",
        &crate::historical::agenda::helium::<4>(),
    ),
    (
        "reboot_award_bait",
        &crate::historical::agenda::award_bait::<3>(),
    ),
    (
        "reboot_project_wotan",
        &crate::historical::agenda::wotan::<6>(),
    ),
    (
        "reboot_firmware_updates",
        &crate::historical::agenda::firmware::<5>(),
    ),
    (
        "reboot_utopia_fragment",
        &crate::historical::agenda::utopia::<3>(),
    ),
    (
        "reboot_labyrinthine_servers",
        &crate::historical::agenda::labyrinthine::<5>(),
    ),
    (
        "reboot_ancestral_imager",
        &Definition {
            triggers: &[on(Event::JackedOut, Effect::Damage(Damage::Net, 2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_astroscript_pilot_program",
        &crate::historical::agenda::astro::<true>(),
    ),
    (
        "reboot_encrypted_portals",
        &crate::historical::agenda::portals::<1, 2>(),
    ),
    (
        "reboot_superior_cyberwalls",
        &crate::historical::agenda::cyberwalls::<2, 1>(),
    ),
    (
        "reboot_sentinel_defense_program",
        &crate::historical::agenda::sentinel::<2>(),
    ),
    (
        "reboot_armed_intimidation",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::steps(
                        Label::Choice(Number("{0} meat damage", 5)),
                        &[Effect::Damage(Damage::Meat, 5)],
                    ),
                    no: Branch::steps(Label::Choice(Number("Take {0} tag", 3)), &[Effect::Tag(3)]),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_breaking_news",
        &crate::historical::agenda::breaking_news::<1>(),
    ),
    (
        "reboot_character_assassination",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::TrashResources {
                    count: 2,
                    optional: true,
                    unpreventable: true,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_the_cleaners",
        &crate::historical::agenda::cleaners::<2>(),
    ),
    (
        "reboot_braintrust",
        &Definition {
            scoring: Some(&Scoring {
                overadvance: Some(1),
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Scored, |_| Decision::Apply(excess::<1>))],
            modifiers: &[Modifier::IceRezDiscountPerAgendaCounter(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_corporate_war",
        &Definition {
            ai: &[crate::ai::Hint::ScoreBankThreshold(5)],
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    let pool = g.context().stats.corp_credits;
                    g.gain(Side::Corp, if pool >= 5 { 7 } else { -pool })
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_executive_retreat",
        &Definition {
            triggers: &[
                when(Event::Scored, |_| {
                    Decision::Apply(|g| g.load_agenda_counters(Side::Corp, 2))
                }),
                on(Event::Scored, Effect::ShuffleHandBack),
            ],
            abilities: &[action(Cost::ClickAgenda(1), &[Effect::Draw(5)], |_| {
                Offer {
                    badge: Badge::Verb(Number("Draw {0}", 5)),
                    ..Offer::new(Number("Draw {0} cards", 5))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_fly_on_the_wall",
        &Definition {
            triggers: &[on(Event::Scored, Effect::Tag(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_genetic_resequencing",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Agenda counter")),
                    yes: Branch::new(Label::Optional, |g| {
                        g.add_counters_to_agendas(Side::Corp, 1)
                    }),
                    no: Branch::new(Label::Optional, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_geothermal_fracking",
        &Definition {
            ai: &[Hint::EconomyAction {
                mode: None,
                payout: Payout::Fixed(9),
            }],
            reactions: &[Reaction::fixed(Event::Scored)],
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.load_agenda_counters(Side::Corp, 2))
            })],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[Effect::Gain(9), Effect::BadPublicity(1)],
                |_| Offer {
                    detail: Some(Key("Take 1 bad publicity")),
                    ..Offer::new(Number("Gain {0}₡", 9))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    ("reboot_government_contracts", &income::<2, 5>()),
    ("reboot_hades_fragment", &hades_fragment::<2>()),
    (
        "reboot_market_research",
        &Definition {
            ai: &[crate::ai::Hint::BonusIfTagged],
            scoring: Some(&Scoring {
                points: |printed, _| printed + 2,
                ..Scoring::COUNTER_BONUS
            }),
            triggers: &[when(Event::Scored, |c| {
                if c.stats.tags > 0 {
                    Decision::Apply(|g| g.load_agenda_counters(Side::Corp, 1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_napd_contract",
        &Definition {
            requirement: Some(|s| s.bad_pub.into()),
            steal_fee: 3,
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_priority_requisition",
        &Definition {
            triggers: &[on(Event::Scored, Effect::SelectRezIce(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_restructured_datapool",
        &Definition {
            trace: Some(&Trace::new(3, Number("Give {0} tag", 1), &[Effect::Tag(1)])),
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Trace(Bid::ABILITY)],
                |_| Offer {
                    detail: Some(Number("Give {0} tag", 1)),
                    ..Offer::new(Number("Trace {0}", 3))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_the_future_is_now",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::ToHq(Search::Many {
                    reveal: false,
                    count: 2,
                    optional: true,
                })),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_tgtbt",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(Event::Accessed, Effect::Tag(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_veterans_program",
        &Definition {
            triggers: &[on(Event::Scored, order(Orders::ChooseAmount))],
            amount: Some(&Amount::remove_publicity::<3>(|b| {
                Some(Number("Remove {0} bad publicity?", b.bad_pub.min(3).into()))
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_vulcan_coverup",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Damage(Damage::Meat, 3)),
                on(Event::Stolen, Effect::BadPublicity(1)),
            ],
            ..Definition::EMPTY
        },
    ),
];
