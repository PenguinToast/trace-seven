use crate::behavior::{Decision, when};
use crate::eligibility::{Pass, Timing, Window};
use crate::orders::{Benefit, Rule};
use crate::shared::prelude::*;
use trace7_catalog::Kind;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "cohort_guidance_program",
        &Definition {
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
                smart_rez: Some(|w| w.name == "approach-server" && tagged_elsewhere(w)),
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
            triggers: &[on(Event::TurnStarted, order(Orders::Predict(2)))],
            ..Definition::EMPTY
        },
    ),
    (
        "federal_fundraising",
        &Definition {
            order_rule: Some(&Rule::Reorder(|result| {
                (!result.protected).then_some(Orders::DrawIfBare(result.looked))
            })),
            triggers: &[on(Event::TurnStarted, order(Orders::Look(3)))],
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
                .mode("gain", 0),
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
                .mode("return-resource", 1),
            ],
            ..Definition::EMPTY
        },
    ),
];

fn tagged_elsewhere(w: &Window<'_>) -> bool {
    w.tags > 0 && w.server.is_some() && !w.at_server
}
