use crate::ability::Text;
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "beatriz_friere_gonzalez",
        &Definition {
            abilities: &[action(
                Cost::Click(2),
                &[Effect::StartRun(Run {
                    target: Target::Hq,
                    ..Run::ANY
                })],
                |_| Offer {
                    quick: Some(Quick::Clicks),
                    cue: Some("run"),
                    dynamic: Some("resource-action"),
                    detail: Some(Text::Join(
                        &Text::Nested("Breach {0} instead", "R&D", None),
                        &Number("Access +{0}", 1),
                    )),
                    ..Offer::new(Key("Run HQ"))
                },
            )],
            modifiers: &[Modifier::BreachInstead {
                from: crate::Central::Hq,
                to: crate::Central::Rd,
                extra: 1,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "arruaceiras_crew",
        &Definition {
            turn_limits: &[TurnLimit::new("Strength reduction", Usage::Source)],
            abilities: &[
                encounter(Cost::TakeTags(1), Encounter::Weaken(2), |_| Offer {
                    label: Label::Custom(Key("Take 1 tag to give the ice −2 strength")),
                    badge: Badge::Hidden,
                    detail: Some(Key("Once per turn")),
                    note: Some("Until this encounter ends"),
                    cue: Some("weaken"),
                    ..Offer::new(Number("Ice gets −{0} strength", 2))
                })
                .once()
                .mode("weaken", 0),
                encounter(
                    Cost::TrashAndPay(2),
                    Encounter::TrashIce { maximum: 0 },
                    |_| Offer {
                        detail: Some(Number("Strength {0} or less", 0)),
                        cue: Some("trash"),
                        badge: Badge::Hidden,
                        ..Offer::new(Key("Trash the encountered ice"))
                    },
                )
                .mode("trash", 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "friend_of_a_friend",
        &Definition {
            abilities: &[
                action(
                    Cost::ClickAndTrash(1),
                    &[
                        Effect::Gain(5),
                        Effect::Runner(RunnerEffect::Response(Response::RemoveTags(1))),
                    ],
                    |_| Offer {
                        detail: Some(Number("Remove {0} tag", 1)),
                        badge: Badge::Hidden,
                        dynamic: Some("resource-action"),
                        ..Offer::gain(5)
                    },
                )
                .mode("remove-tag", 0),
                action(
                    Cost::ClickAndTrash(1),
                    &[Effect::Gain(9), Effect::Tag(1)],
                    |_| Offer {
                        detail: Some(Number("Take {0} tag", 1)),
                        badge: Badge::Hidden,
                        dynamic: Some("resource-action"),
                        ..Offer::gain(9)
                    },
                )
                .requires(Requirement::Untagged)
                .mode("take-tag", 1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pretty_mary_da_silva",
        &Definition {
            triggers: &[on(
                Event::RdMultiAccess,
                Effect::Runner(RunnerEffect::ExtraMultiAccess),
            )],
            ..Definition::EMPTY
        },
    ),
];
