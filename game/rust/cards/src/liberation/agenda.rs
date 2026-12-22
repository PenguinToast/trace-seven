use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "oracle_thinktank",
        &Definition {
            scoring: Some(&crate::behavior::Scoring {
                score_effect: Some(Side::Runner),
                ability_area: Some(Side::Runner),
                ..crate::behavior::Scoring::DEFAULT
            }),
            triggers: &[
                on(Event::Stolen, Effect::Tag(1)),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.shuffle_from_score())
                }),
            ],
            abilities: &[action(
                Cost::ClickRemoveTag,
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    badge: Badge::Verb(Key("Recover")),
                    cue: Some("return"),
                    ..Offer::new(Key("Shuffle this agenda into R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "fujii_asset_retrieval",
        &Definition {
            triggers: &[
                on(
                    Event::Scored,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
                on(
                    Event::Stolen,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "salvo_testing",
        &Definition {
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            triggers: &[when(Event::AgendaScored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Do 1 core damage?")),
                    yes: Branch::new(Label::Answer, |game| game.damage(1, Damage::Core)),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stoke_the_embers",
        &Definition {
            triggers: &[
                on(Event::Scored, order(Orders::Place(1))),
                on(Event::Scored, Effect::Gain(3)),
                when(Event::InstalledOutsideHq, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Source("Reveal {0}?")),
                        yes: Branch::new(Label::Answer, |game| {
                            game.reveal_source()?;
                            game.queue(&[order(Orders::Place(1)), Effect::Gain(2)])
                        }),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
