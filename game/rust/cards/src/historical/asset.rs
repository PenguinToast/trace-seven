use crate::ability::{PassCoverage, cash_out};
use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, paid_trigger, when};
use crate::eligibility::Timing;
use crate::shared::prelude::*;

const fn earn<const CLICKS: u8, const AMOUNT: u8>() -> Definition {
    Definition {
        ai: const {
            &[Hint::EconomyAction {
                mode: None,
                payout: Payout::Fixed(AMOUNT),
            }]
        },
        abilities: const {
            &[if CLICKS == 1 {
                click(&[Effect::Gain(AMOUNT as i16)], |_| {
                    Offer::gain(AMOUNT.into())
                })
            } else {
                action(Cost::Click(CLICKS), &[Effect::Gain(AMOUNT as i16)], |_| {
                    Offer::gain(AMOUNT.into())
                })
            }]
        },
        ..Definition::EMPTY
    }
}

fn may_draw(_: &crate::behavior::Context) -> Decision {
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::Message(Key("Draw a card?")),
        yes: Branch::new(Label::Purpose("draw"), |g| g.queue(&[Effect::Draw(1)])),
        no: Branch::new(Label::Purpose("draw"), |_| Ok(())),
    })
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "zealous_judge",
        &Definition {
            rez_restriction: Some(|s| (s.tags == 0).then_some("The Runner must be tagged.")),
            abilities: &[action(Cost::ClickAndPay(1), &[Effect::Tag(1)], |_| {
                Offer::new(Number("Give {0} tag", 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "elizas_toybox",
        &Definition {
            abilities: &[action(Cost::Click(3), &[Effect::RezFree], |_| Offer {
                badge: Badge::Verb(Key("Rez")),
                ..Offer::new(Key("Rez for free"))
            })
            .requires(Requirement::UnrezzedCard)],
            ..Definition::EMPTY
        },
    ),
    (
        "net_analytics",
        &Definition {
            triggers: &[
                when(Event::TagAvoided, may_draw),
                when(Event::RunnerRemovedTag, may_draw),
            ],
            reactions: &[
                crate::campaigns::optional_draw_order(Event::TagAvoided),
                crate::campaigns::optional_draw_order(Event::RunnerRemovedTag),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dedicated_response_team",
        &Definition {
            timing: Timing {
                smart_rez: Some(|window| window.name == "approach-server"),
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::SuccessfulRunEnded,
                Effect::Damage(Damage::Meat, 2),
            )],
            reactions: &[Reaction::new(Event::SuccessfulRunEnded, |_| None).only_if(|g| g.tagged())],
            ..Definition::EMPTY
        },
    ),
    (
        "hostile_infrastructure",
        &Definition {
            triggers: &[on(
                Event::CorpCardTrashedByRunner,
                Effect::Damage(Damage::Net, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ronald_five",
        &Definition {
            triggers: &[on(
                Event::CorpCardTrashedByRunner,
                Effect::LoseClicks(Side::Runner, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "rex_campaign",
        &crate::campaigns::remove_publicity_campaign::<5>(),
    ),
    (
        "public_support",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(3))),
                on(Event::TurnStarted, Effect::Countdown),
                when(Event::Emptied, |_| {
                    Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "urban_renewal",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(3))),
                on(Event::TurnStarted, Effect::Countdown),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::Damage(Damage::Meat, 4)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "city_surveillance",
        &Definition {
            triggers: &[when(Event::OpponentTurnStarted, |g| {
                if g.stats.runner_credits < 1 {
                    return Decision::Apply(|g| g.tag(1));
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Number("Avoid {0} tag?", 1)),
                    yes: Branch::new(Label::TakeTags(1), |g| g.tag(1)),
                    no: Branch::new(Label::Pay, |_| Ok(()))
                        .paying(crate::behavior::Price::credits(1)),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "breached_dome",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[
                on(Event::Accessed, Effect::Damage(Damage::Meat, 1)),
                on(Event::Accessed, Effect::TrashStack(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "ghost_branch",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::AccessedInstalled, |g| {
                if g.advancement == 0 && g.skip_ineffective {
                    Decision::Done
                } else {
                    paid_trigger(Side::Corp, 0, |g| {
                        g.tag(u8::try_from(g.context().advancement).map_err(|_| "Tag limit")?)
                    })
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "project_junebug",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::AccessedInstalled, |g| {
                if g.advancement == 0 && g.skip_ineffective {
                    Decision::Done
                } else {
                    paid_trigger(Side::Corp, 1, |g| {
                        g.damage(2 * g.context().advancement, Damage::Net)
                    })
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "news_team",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Choose one effect")),
                    yes: Branch::new(Label::Choice(Key("Take 2 tags")), |g| g.tag(2)),
                    no: Branch::new(
                        Label::Choice(crate::ability::Text::Count("{n} agenda point", -1)),
                        |g| g.add_to_score(Side::Runner, -1),
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "snare",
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
        "aryabhata_tech",
        &Definition {
            triggers: &[
                on(Event::SuccessfulTrace, Effect::Gain(1)),
                on(
                    Event::SuccessfulTrace,
                    Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "cybernetics_court",
        &Definition {
            modifiers: &[Modifier::MaxHand(4)],
            ..Definition::EMPTY
        },
    ),
    (
        "echo_chamber",
        &Definition {
            abilities: &[action(
                Cost::Click(3),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Score")),
            )],
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "edge_of_world",
        &Definition {
            triggers: &[when(Event::AccessedInstalled, |_| {
                crate::behavior::paid_trigger(Side::Corp, 3, |g| {
                    g.damage(
                        g.count(crate::behavior::Count::ProtectingIce) as usize,
                        Damage::Core,
                    )
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "encryption_protocol",
        &Definition {
            modifiers: &[Modifier::InstalledTrashCost(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "false_flag",
        &Definition {
            advanceable: true,
            abilities: &[action(
                Cost::ClickAdvance(7),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Score")),
            )],
            triggers: &[
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.add_to_score(Side::Corp, 3))
                }),
                when(Event::Accessed, |_| {
                    Decision::Apply(|g| {
                        let count = u8::try_from(g.context().advancement / 2)
                            .map_err(|_| "Too many tags")?;
                        g.tag(count)
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "gene_splicer",
        &Definition {
            advanceable: true,
            abilities: &[action(
                Cost::ClickAdvance(3),
                &[Effect::Resolve(Event::Activated)],
                |_| Offer::new(Key("Score")),
            )],
            triggers: &[
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
                }),
                when(Event::Accessed, |_| {
                    Decision::Apply(|g| g.damage(g.context().advancement, Damage::Net))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "haas_arcology_ai",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::AdvanceUnrezzedOnly],
            abilities: &[
                action(Cost::ClickAdvance(1), &[Effect::GainClicks(2)], |_| Offer {
                    cost: Some(Number("Spend {0} advancement counters", 1)),
                    ..Offer::new(Key("Gain 2 clicks"))
                })
                .once(),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mr_stone",
        &Definition {
            triggers: &[on(Event::RunnerTagged, Effect::Damage(Damage::Meat, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "server_diagnostics",
        &Definition {
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(2)),
                on(Event::IceInstalled, Effect::TrashSelf),
            ],
            ..Definition::EMPTY
        },
    ),
    ("adonis_campaign", &crate::shared::campaign::<12, 3, 0>()),
    (
        "alix_t4lb07",
        &Definition {
            triggers: &[on(
                Event::CorpInstalled,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[cash_out(
                Cost::ClickAndTrash(1),
                |p| Effect::Gain(p.power.saturating_mul(2)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.power) * 2)
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "bio_ethics_association",
        &Definition {
            timing: Timing {
                threatens_start: Some(|w| w.unprotected_root),
                ..Timing::DEFAULT
            },
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.in_unprotected_root() {
                        g.damage(1, Damage::Net)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("capital_investors", &earn::<1, 2>()),
    (
        "commercial_bankers_group",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.in_unprotected_root() {
                        g.gain(Side::Corp, 3)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    ("eve_campaign", &crate::shared::campaign::<16, 2, 0>()),
    (
        "grndl_refinery",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::ClickAndTrash(1),
                |p| Effect::Gain(p.advancement.saturating_mul(4)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.advancement) * 4)
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "cpc_generator",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Income",
                crate::limits::Usage::Source,
            )],
            reactions: &[Reaction::when(Event::RunnerCreditAction, |g| !g.used())],
            triggers: &[when(Event::RunnerCreditAction, |_| {
                Decision::Apply(|g| {
                    g.mark_used()?;
                    g.gain(Side::Corp, 1)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "honeyfarm",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(
                Event::Accessed,
                Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "illegal_arms_factory",
        &Definition {
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(1)),
                on(Event::TurnStarted, Effect::Draw(1)),
                on(Event::TrashedRezzedByRunner, Effect::BadPublicity(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "jackson_howard",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| w.name == "approach-server" && w.at_server),
                smart_rez: Some(|w| w.name == "approach-server" && w.at_server),
                ..Timing::DEFAULT
            },
            abilities: &[
                action(Cost::Click(1), &[Effect::Draw(2)], |_| Offer {
                    badge: Badge::Verb(Number("Draw {0}", 2)),
                    ..Offer::new(Number("Draw {0} cards", 2))
                })
                .ordered(0),
                action(
                    Cost::RemoveSelf,
                    &[Effect::Corp(CorpEffect::Recycle(3))],
                    |_| Offer {
                        badge: Badge::Verb(Key("Shuffle")),
                        ..Offer::new(Number("Shuffle up to {0} from Archives into R&D", 3))
                    },
                )
                .mode("shuffle", 1)
                .keep_pass(PassCoverage::Counters),
            ],
            ..Definition::EMPTY
        },
    ),
    ("launch_campaign", &crate::shared::campaign::<6, 2, 0>()),
    (
        "marked_accounts",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::Take(1))],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            abilities: &[click(&[Effect::Load(3)], |_| Offer {
                stores: Some("credit"),
                ..Offer::new(Number("Place {0}₡", 3))
            })],
            ..Definition::EMPTY
        },
    ),
    ("melange_mining_corp", &earn::<3, 7>()),
    (
        "mental_health_clinic",
        &Definition {
            modifiers: &[Modifier::MaxRunnerHand(1)],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "ngo_front",
        &Definition {
            advanceable: true,
            abilities: &[
                action(Cost::TrashAndAdvance(1), &[Effect::Gain(5)], |_| {
                    Offer::new(Number("Gain {0} credits", 5))
                })
                .ordered(0),
                action(Cost::TrashAndAdvance(2), &[Effect::Gain(8)], |_| {
                    Offer::new(Number("Gain {0} credits", 8))
                })
                .mode("two-counters", 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pad_campaign",
        &Definition {
            ai: &[Hint::DeferredIncome],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[on(Event::TurnStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "palana_agroplex",
        &Definition {
            triggers: &[on(Event::TurnStarted, Effect::DrawTogether(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "private_contracts",
        &Definition {
            ai: &[Hint::collect(2)],
            triggers: &[
                on(Event::Rezzed, Effect::Load(14)),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[collect::<2>()],
            ..Definition::EMPTY
        },
    ),
    (
        "rashida_jaheem",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(Label::Answer, |g| {
                        g.queue(&[Effect::TrashSelf, Effect::Gain(3), Effect::Draw(3)])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reality_threedee",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::BadPublicity(1)),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        g.gain(Side::Corp, if g.context().stats.tags > 0 { 2 } else { 1 })
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "reversed_accounts",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::ClickAndTrash(1),
                |p| {
                    Effect::Corp(CorpEffect::LoseRunnerCredits(
                        p.advancement.saturating_mul(4),
                    ))
                },
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(crate::ability::Text::Credits(
                        "Runner loses {credits}",
                        p.runner_credits.min(p.advancement.saturating_mul(4)),
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ronin",
        &Definition {
            advanceable: true,
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::Damage(Damage::Net, 3)],
                |_| Offer {
                    badge: Badge::Verb(Key("Net damage")),
                    ..Offer::new(Number("Deal {0} net damage", 3))
                },
            )
            .requires(Requirement::Advancement(4))],
            ..Definition::EMPTY
        },
    ),
    (
        "shock",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(Event::Accessed, Effect::Damage(Damage::Net, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "thomas_haas",
        &Definition {
            advanceable: true,
            abilities: &[cash_out(
                Cost::TrashAndAdvance(0),
                |p| Effect::Gain(p.advancement.saturating_mul(2)),
                |p| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::gain(i32::from(p.advancement) * 2)
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "turtlebacks",
        &Definition {
            triggers: &[on(Event::RemoteCreated, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
];
