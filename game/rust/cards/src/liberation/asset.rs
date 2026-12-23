use crate::behavior::{Decision, when};
use crate::eligibility::{Pass, Timing, Window};
use crate::orders::{Benefit, Rule};
use crate::shared::prelude::*;
use trace7_catalog::Kind;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "hearts_and_minds",
        &Definition {
            timing: crate::eligibility::Timing {
                changes_advancement_at_start: Some(|f| f.can_shift_advancement()),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[Reaction::optional(Event::TurnStarted, |f| {
                f.can_shift_advancement()
            })],
            triggers: &[
                on(
                    Event::TurnStarted,
                    selection(Selection::Transfer {
                        from: None,
                        to: None,
                    }),
                ),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        if g.in_unprotected_root() {
                            g.queue(&[selection(Selection::OfferAdvancement)])?;
                        }
                        Ok(())
                    })
                }),
            ],
            order_rule: Some(&crate::orders::Rule::Transfer {
                ice_only: false,
                amount_limit: None,
                purposes: true,
                origin: "Move 1 advancement from a card?",
                destination: "Move the advancement to",
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "charlotte_cacador",
        &Definition {
            advanceable: true,
            timing: Timing {
                funds_rez: true,
                smart_stop: Some(|w| {
                    w.name == "approach-server" && w.runner.approach_funding(w.uid)
                }),
                uses_advancement_at_start: true,
                ..Timing::DEFAULT
            },
            reactions: &[Reaction::optional(Event::TurnStarted, |f| {
                f.advancement() > 0
            })],
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                crate::TurnQuestion::SpendAdvancementForCreditsAndDraw(1, 4, 1),
                |ctx| {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    if ctx.advancement == 0 {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key("Remove an advancement to gain 4 and draw 1?")),
                        yes: Branch::new(Label::PublicPurpose("draw"), |g| {
                            g.spend_advancement(1)?;
                            g.queue(&[Effect::Gain(4), Effect::Draw(1)])
                        }),
                        no: Branch::new(Label::PublicPurpose("draw"), |_| Ok(())),
                    })
                },
            )],
            abilities: &[action(Cost::TrashAndAdvance(1), &[Effect::Gain(3)], |_| {
                Offer {
                    cue: Some("credits"),
                    badge: Badge::Verb(Key("Trash")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::gain(3)
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "janaina_jk_dumont_kindelan",
        &Definition {
            transcript: &crate::TranscriptStyle::POOL_FIRST,
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[
                on(Event::TurnStarted, Effect::Load(3)),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| {
                        g.return_to_hand()?;
                        g.queue(&[crate::orders::order(Orders::InstallFrom(Origin::Hand))])
                    })
                }),
            ],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            abilities: &[action(
                Cost::Click(1),
                &[Effect::TakeAll, Effect::Resolve(Event::Activated)],
                |p| Offer {
                    cost: Some(Key("Return this card to HQ")),
                    detail: Some(Key("You may install 1 card from HQ.")),
                    badge: Badge::Verb(Key("Return")),
                    credit_gain: true,
                    cue: Some("credits"),
                    ..Offer::new(Number("Take {0}₡", p.credits.into()))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "front_company",
        &Definition {
            turn_limits: &[
                crate::limits::TurnLimit::new(
                    "Remote restriction",
                    crate::limits::Usage::RunStarted,
                ),
                crate::limits::TurnLimit::new(
                    "Archives damage",
                    crate::limits::Usage::Run("archives"),
                ),
            ],
            modifiers: &[Modifier::FirstRunCentralOnly],
            rez_restriction: Some(|s| (!s.corp_turn).then_some("Only during your turn.")),
            timing: Timing {
                smart_rez: Some(|w| w.name == "end-window"),
                ..Timing::DEFAULT
            },
            reactions: &[Reaction::optional(Event::FirstArchivesRun, |f| {
                f.unprotected_root()
            })],
            triggers: &[when(Event::FirstArchivesRun, |_| {
                Decision::Apply(|g| {
                    if g.in_unprotected_root() {
                        g.damage(2, crate::behavior::Damage::Net)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "cybersand_harvester",
        &Definition {
            ai: &[Hint::collect(u8::MAX)],
            timing: Timing {
                smart_stop: Some(|w| {
                    w.name == "approach-server" && w.runner.approach_funding(w.uid)
                }),
                ..Timing::DEFAULT
            },
            hosted_credits: Some(|spend| {
                matches!(spend, crate::bonuses::Spend::CorpInstall { .. })
            }),
            reactions: &[Reaction::fixed(Event::IceRezzed)],
            triggers: &[on(Event::IceRezzed, Effect::Load(2))],
            abilities: &[crate::ability::cash_out(
                Cost::TrashAndAdvance(0),
                |p| Effect::Gain(p.credits),
                |p| Offer {
                    badge: Badge::Verb(Key("Cash out")),
                    cost: Some(Key("Trash this card")),
                    ..Offer::gain(i32::from(p.credits))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "cohort_guidance_program",
        &Definition {
            timing: crate::eligibility::Timing {
                changes_advancement_at_start: Some(|f| f.facedown_archive()),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[on(Event::TurnStarted, selection(Selection::TrashOrReveal))],
            order_rule: Some(&Rule::TrashOrReveal {
                trash: &[Effect::Gain(2), Effect::Draw(1)],
                reveal: &[order(Orders::PlaceOn {
                    count: 1,
                    target: crate::orders::Placement::Installed,
                })],
                trash_hint: "Trash from HQ to gain 2₡ and draw 1.",
                reveal_hint: "Turn a card faceup in Archives to place 1 advancement.",
            }),
            reactions: &[Reaction::optional(Event::TurnStarted, |g| {
                g.has_hq_or_facedown_archive()
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "behold",
        &Definition {
            ai: &[crate::ai::Hint::AccessTags { cost: 4, tags: 2 }],
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::AccessedOutsideArchives, |_| {
                crate::behavior::paid_trigger(Side::Corp, 4, |g| g.tag(2))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "b_1001",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| w.name == "approach-server" || !w.passed_tag),
                smart_rez: Some(|w| w.end_run() && tagged_elsewhere(w)),
                on_pass: Some(|w| tagged_elsewhere(w).then_some(Pass::UntilNextTag)),
                ..Timing::DEFAULT
            },
            abilities: &[
                action(Cost::RemoveTag, &[Effect::Corp(CorpEffect::EndRun)], |_| {
                    Offer::new(Key("End the run"))
                })
                .requires(Requirement::OtherServer),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "balanced_coverage",
        &Definition {
            order_rule: Some(&Rule::Prediction {
                kinds: &[
                    Kind::Agenda,
                    Kind::Asset,
                    Kind::Ice,
                    Kind::Operation,
                    Kind::Upgrade,
                    Kind::Program,
                    Kind::Resource,
                    Kind::Hardware,
                    Kind::Event,
                    Kind::Identity,
                ],
                prompt: "Predict the type of the top card of R&D",
            }),
            triggers: &[crate::Trigger::question(
                Event::TurnStarted,
                CorpEffect::Orders(Orders::Predict(2)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "federal_fundraising",
        &Definition {
            ai: &[crate::ai::Hint::OptionalStartDraw(1)],
            order_rule: Some(&Rule::Reorder(|result| {
                (!result.protected).then_some(Orders::DrawIfBare(result.looked))
            })),
            triggers: &[crate::Trigger::question(
                Event::TurnStarted,
                CorpEffect::Orders(Orders::Look(3)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_powers_that_be",
        &Definition {
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install a card from HQ or Archives?",
                price: crate::orders::InstallPrice::Free,
                after: None,
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[on(
                Event::AgendaScored,
                order(Orders::InstallFrom(Origin::HandOrArchives)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "wage_workers",
        &Definition {
            ai: &[Hint::TrashPriority, Hint::RepeatClick(3)],
            reactions: &[Reaction::fixed(Event::CorpAction).only_if(|g| g.action_count() == 3)],
            triggers: &[on(Event::CorpAction, Effect::GainClicks(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "warm_reception",
        &Definition {
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install a card from HQ?",
                price: crate::orders::InstallPrice::Standard,
                after: Some(|_| Some(Benefit::PreventScore)),
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[
                on(Event::TurnStarted, order(Orders::InstallFrom(Origin::Hand))),
                // The install above can itself protect this server.
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|game| {
                        if game.in_unprotected_root() {
                            game.queue(&[order(Orders::DerezWithSource)])?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "working_prototype",
        &Definition {
            reactions: &[Reaction::fixed(Event::CardRezzed)],
            ai: &[Hint::EconomyAction {
                mode: Some("gain"),
                payout: Payout::Fixed(3),
            }],
            triggers: &[on(
                Event::CardRezzed,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[
                action(Cost::ClickPower(1), &[Effect::Gain(3)], |_| Offer {
                    badge: Badge::Verb(Number("Gain {0}", 3)),
                    cue: Some("credits"),
                    ..Offer::gain(3)
                })
                .mode("gain", 0)
                .identified(0),
                action(
                    Cost::ClickPower(5),
                    &[Effect::Gain(6), order(Orders::ReturnResource)],
                    |p| Offer {
                        badge: Badge::Verb(Number("Gain {0}", 6)),
                        cue: Some("return"),
                        detail: Some(Key(if p.runner_resource {
                            "Put an installed resource on top of the Runner’s stack."
                        } else {
                            "No installed resource to return"
                        })),
                        ..Offer::gain(6)
                    },
                )
                .mode("return-resource", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
];

fn tagged_elsewhere(w: &Window<'_>) -> bool {
    w.tags > 0 && w.server.is_some() && !w.at_server
}
