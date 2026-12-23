use crate::behavior::{Branch, Choice, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "cold_site_server",
        &Definition {
            modifiers: &[Modifier::RunTollPerPower {
                credits: 1,
                clicks: 1,
            }],
            triggers: &[on(Event::TurnStarted, Effect::Corp(CorpEffect::ClearPower))],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            abilities: &[click(&[Effect::Corp(CorpEffect::ChangePower(1))], |_| {
                Offer {
                    badge: Badge::Verb(Key("+1 power")),
                    cue: Some("charge"),
                    stores: Some("power"),
                    ..Offer::new(Key("Add 1 power counter"))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "cayambe_grid",
        &Definition {
            triggers: &[
                on(
                    Event::TurnStarted,
                    selection(Selection::AdvanceProtectingIce),
                ),
                on(Event::ApproachServer, Effect::PayPerAdvancedIce(2)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "increased_drop_rates",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key(
                        "Take 1 tag to keep the Corp from removing 1 bad publicity?",
                    )),
                    yes: Branch::new(Label::Optional, |g| g.unpreventable_tag(1)),
                    no: Branch::new(Label::Optional, |g| {
                        g.queue(&[Effect::RemoveBadPublicity(1)])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "la_costa_grid",
        &Definition {
            modifiers: &[Modifier::RemoteOnly],
            triggers: &[on(Event::TurnStarted, selection(Selection::AdvanceRoot))],
            ..Definition::EMPTY
        },
    ),
];
