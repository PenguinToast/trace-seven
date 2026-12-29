use crate::orders::modes::{Benefit, Count, Menu, ModeId, Progress, RevealSource};
use crate::shared::prelude::*;

fn discounted_install(id: trace7_catalog::PrintId) -> bool {
    let card = id.card();
    card.kind == trace7_catalog::Kind::Hardware
        || card.has_subtype("job")
        || card.has_subtype("connection")
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "hyoubu_institute_absolute_clarity",
        &Definition {
            identity_caption: Some("Reveal a card"),
            modifiers: &[Modifier::RevealIncome(1)],
            turn_limits: &[crate::limits::TurnLimit::new(
                "Reveal bonus",
                crate::limits::Usage::CorpReveal,
            )],
            order_rule: Some(&crate::orders::Rule::Modes(Menu {
                count: Count::One(Some("Reveal from")),
                rows: &[
                    (
                        ModeId::Grip,
                        Benefit::Reveal {
                            from: RevealSource::RandomHand(Side::Runner),
                            effect: "Grip",
                            detail: "1 random card",
                        },
                    ),
                    (
                        ModeId::Stack,
                        Benefit::Reveal {
                            from: RevealSource::TopOfDeck(Side::Runner),
                            effect: "Stack",
                            detail: "Top card",
                        },
                    ),
                ],
                public_trigger: None,
                install: None,
            })),
            abilities: &[action(
                Cost::Click(1),
                &[order(Orders::Modes(Progress::First))],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Hidden,
                    ..Offer::new(Key(
                        "Reveal 1 card from the grip at random or the top card of the stack",
                    ))
                },
            )
            .requires(Requirement::AvailableMode("The grip and stack are empty."))],
            ..Definition::EMPTY
        },
    ),
    (
        "gamenet_where_dreams_are_real",
        &Definition {
            modifiers: &[Modifier::DemandIncome(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "hoshiko_shiro_untold_protagonist",
        &Definition {
            bonuses: crate::bonuses::Bonuses {
                reverse_identity: Some((1, &["digital"])),
                ..crate::bonuses::Bonuses::NONE
            },
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| {
                    w.paid == PaidWindow::Start && w.active == Side::Runner && w.face != 0
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[
                on(Event::TurnStarted, Effect::Draw(1)),
                on(Event::TurnStarted, Effect::Gain(-1)),
                crate::behavior::when(Event::DiscardEnded, |g| {
                    if !g.available {
                        return crate::behavior::Decision::Done;
                    }
                    crate::behavior::Decision::Apply(|g| {
                        if g.flip()? != 0 {
                            g.gain(Side::Runner, 2)?;
                        }
                        Ok(())
                    })
                }),
            ],
            reactions: &[
                Reaction::new(Event::TurnStarted, |g| {
                    if g.runner_credits() == 0 {
                        None
                    } else {
                        OrderHint::draw(g, Side::Runner, 1)
                    }
                })
                .only_if(|g| g.face() != 0)
                .quoted(|_| crate::reactions::Quote::text("Draw 1, then lose 1₡")),
                Reaction::fixed(Event::DiscardEnded)
                    .available_if(|g| g.accessed_this_turn() != (g.face() != 0)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "mirrormorph_endless_iteration",
        &Definition {
            reactions: &[Reaction::when(Event::CorpAction, |g| g.distinct_actions(3))],
            triggers: &[on(
                Event::CorpAction,
                order(Orders::DistinctReward {
                    actions: 3,
                    credits: 1,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "earth_station_sea_headquarters",
        &Definition {
            identity_caption: Some("Flip identity"),
            prompt_alias: Some("Earth Station"),
            modifiers: &[
                Modifier::RemoteLimit(1),
                Modifier::RunTax { hq: 1, remote: 6 },
            ],
            abilities: &[action(Cost::Click(1), &[Effect::SetFace(1)], |_| Offer {
                label: Label::Brief,
                badge: Badge::Hidden,
                ..Offer::new(crate::ability::Text::Alias("Flip {0}"))
            })
            .requires(Requirement::Face(0))],
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| {
                g.face() != 0 && g.attacked("hq")
            })],
            triggers: &[on(Event::SuccessfulRun, Effect::SetFace(0))],
            ..Definition::EMPTY
        },
    ),
    (
        "az_mccaffrey_mechanical_prodigy",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Install discount",
                crate::limits::Usage::Source,
            )],
            bonuses: crate::bonuses::Bonuses {
                first_install_discount: Some(|id| i16::from(discounted_install(id))),
                ..crate::bonuses::Bonuses::NONE
            },
            reactions: &[Reaction::fixed(Event::RunnerCardInstalled)],
            triggers: &[crate::on_print(Event::RunnerCardInstalled, |id| {
                discounted_install(id).then_some(Effect::MarkUsed)
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "lat_ethical_freelancer",
        &Definition {
            triggers: &[crate::Trigger::optional_preview(
                Event::DiscardEnded,
                crate::TurnQuestion::EqualHandsDraw(1),
                None,
                || {
                    use crate::behavior::{Branch, Choice, Label, Prompt};
                    Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Draw a card?")),
                        yes: Branch::steps(Label::Answer, &[Effect::Draw(1)]),
                        no: Branch::steps(Label::Answer, &[]),
                    }
                },
            )],
            // An earlier turn-end effect can make the hand sizes match.
            reactions: &[Reaction::optional(Event::DiscardEnded, |g| {
                g.grip_size() == g.hq_size()
            })],
            ..Definition::EMPTY
        },
    ),
];
