use crate::shared::prelude::*;
use crate::{
    Central,
    behavior::{Decision, when},
};

fn campus_face(central: Central) -> u8 {
    match central {
        Central::Hq => 1,
        Central::Rd => 2,
        Central::Archives => 3,
    }
}

fn inspect_order(g: &dyn crate::reactions::Facts) -> Option<OrderHint> {
    Some(if g.rd_size() == 0 {
        OrderHint::NO_TARGETS
    } else {
        OrderHint::CHOICE
    })
}

fn inspect_rd(_: &crate::behavior::Context) -> crate::behavior::Decision {
    crate::behavior::Decision::Apply(|g| {
        g.runner_look(Side::Corp);
        Ok(())
    })
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "editorial_division_ad_nihilum",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "R&D search",
                crate::limits::Usage::Source,
            )],
            order_rule: Some(&crate::orders::Rule::FindAndReveal {
                prompt: "Reveal a card",
                shuffle_only: false,
                eligible: |card| {
                    card.kind != trace7_catalog::Kind::Agenda
                        && ["black ops", "gray ops", "liability"]
                            .iter()
                            .any(|name| card.has_subtype(name))
                },
            }),
            triggers: &[crate::behavior::when(Event::FirstBadPublicity, |_| {
                use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Search R&D?")),
                    yes: Branch::steps(
                        Label::Answer,
                        const { &[selection(Selection::SearchMatching)] },
                    ),
                    no: Branch::pass(Label::Answer),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hiram_0mission_svensson_shadow_of_the_past",
        &Definition {
            reactions: &[
                Reaction::new(Event::HardwareInstalled, inspect_order),
                Reaction::new(Event::RunnerTrashedHardware, inspect_order),
            ],
            triggers: &[
                crate::behavior::when(Event::HardwareInstalled, inspect_rd),
                crate::behavior::when(Event::RunnerTrashedHardware, inspect_rd),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "melies_u_only_the_brightest",
        &Definition {
            order_rule: Some(&crate::orders::Rule::SecretCentral {
                face: campus_face,
                prompt: "Secretly choose a campus",
                hint: "Secret campus. If the first successful central run is here, you may trash the top of R&D to recover a card.",
            }),
            reactions: &[
                Reaction::new(Event::TurnEnded, |_| {
                    Some(OrderHint {
                        group: Some(crate::reactions::Group::Assignment),
                        ..OrderHint::FIXED
                    })
                }),
                Reaction::when(Event::SuccessfulCentral, |g| g.face() == 0),
                Reaction::when(Event::RunnerActionPhaseEnded, |g| g.face() == 0),
            ],
            triggers: &[
                crate::Trigger::question(
                    Event::TurnEnded,
                    CorpEffect::Orders(Orders::SecretCentral),
                ),
                when(Event::SuccessfulCentral, |_| {
                    Decision::Apply(|g| {
                        let campus = g.reveal_central().unwrap_or(Central::Hq);
                        let reveal = Effect::SetFace(campus_face(campus));
                        if g.running_on(campus) {
                            g.queue(&[reveal, Effect::Resolve(Event::AfterReveal)])
                        } else {
                            g.queue(&[reveal])
                        }
                    })
                }),
                when(Event::AfterReveal, |facts| {
                    crate::shared::top_rd_question(
                        facts,
                        "Trash {0} from R&D?",
                        &[
                            Effect::TrashTopRd,
                            Effect::Corp(CorpEffect::ToHq(crate::orders::Search::Recover)),
                        ],
                    )
                }),
                on(Event::RunnerActionPhaseEnded, Effect::Gain(1)),
                on(Event::RunnerTurnEnded, Effect::SetFace(0)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "virtual_intelligence_p_i_you_can_call_me_vic",
        &Definition {
            identity_caption: Some("Draw 1 · −1 tag"),
            turn_limits: &[crate::limits::TurnLimit::new(
                "Once per turn",
                crate::limits::Usage::Source,
            )],
            ai: &[Hint::ExtraDraw],
            abilities: &[action(
                Cost::ClickAndPay(1),
                &[
                    Effect::Draw(1),
                    Effect::Runner(RunnerEffect::Response(Response::RemoveTags(1))),
                ],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Draw 1 · −1 tag"))
                },
            )
            .once()],
            ..Definition::EMPTY
        },
    ),
];
