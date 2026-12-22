use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "starlit_knight",
        &Definition {
            ice: Some(Ice {
                extra: Some(crate::ice::ExtraRows {
                    label: "End the run.",
                    instruction: Subroutine::EndRun,
                    count: crate::ice::RowCount::OnEncounter(|g| {
                        if g.threat >= 4 {
                            usize::from(g.tags)
                        } else {
                            0
                        }
                    }),
                }),
                ..ice(&[Subroutine::Tag(1), Subroutine::Tag(1)])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "tree_line",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::StrengthPerAdvancement],
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[Effect::Corp(CorpEffect::AdvanceIce(3))],
                |_| Offer {
                    label: Label::Custom(Source("Expend {0} for 1 credit")),
                    badge: Badge::Hidden,
                    ..Offer::new(Key(
                        "Place 3 advancement counters on 1 installed piece of ice",
                    ))
                },
            )],
            ice: Some(ice(&[Subroutine::Resolve {
                effects: &[Effect::Gain(1), Effect::Corp(CorpEffect::EndRun)],
                credit: true,
                end: true,
            }])),
            ..Definition::EMPTY
        },
    ),
    (
        "virtual_service_agent",
        &Definition {
            triggers: &[on(Event::PassedWithoutDecoder, Effect::Tag(1))],
            ice: Some(ice(&[Subroutine::LoseCredits(1)])),
            ..Definition::EMPTY
        },
    ),
];
