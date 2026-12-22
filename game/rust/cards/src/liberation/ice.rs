use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "phoneutria",
        &Definition {
            triggers: &[crate::behavior::when(Event::PassedIce, |ctx| {
                use crate::behavior::Decision;
                if ctx.stats.grip >= 4 {
                    Decision::Apply(|game| game.tag(1))
                } else {
                    Decision::Done
                }
            })],
            ice: Some(ice(&[Subroutine::Damage(crate::ice::Hit::net(1)); 2])),
            ..Definition::EMPTY
        },
    ),
    (
        "capacitor",
        &Definition {
            strength: Some(|p| if p.tagged() { 2 } else { 0 }),
            triggers: &[crate::behavior::when(Event::Subroutine, |_| {
                crate::behavior::Decision::Apply(|g| {
                    g.gain(Side::Corp, i16::from(g.context().stats.tags))
                })
            })],
            ice: Some(ice(&[
                Subroutine::OnFire(crate::ice::Risk::Credits),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "starlit_knight",
        &Definition {
            ice: Some(Ice {
                extra: Some(crate::ice::ExtraRows {
                    label: Key("End the run."),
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
            strength: Some(|p| p.advancement()),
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
            ice: Some(ice(&[Subroutine::Resolve(&[
                Effect::Gain(1),
                Effect::Corp(CorpEffect::EndRun),
            ])])),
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
