use crate::ice::{Hit, Trash};
use crate::shared::prelude::*;

const CHOSEN_HIT: Subroutine = Subroutine::Damage(Hit {
    after: crate::ice::AfterDamage::ExtraIfChosenType(1),
    ..Hit::net(1)
});

pub(crate) const CARDS: crate::Definitions = &[
    (
        "engram_flush",
        &Definition {
            order_rule: Some(&crate::orders::Rule::CardType {
                effect: "Each grip reveal on this ice lets the Corp trash 1 card of this type.",
            }),
            triggers: &[on(Event::Encountered, order(Orders::ChooseCardType))],
            ice: Some(ice(
                &[Subroutine::Resolve(&[order(Orders::TrashRevealedType)]); 2],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "saisentan",
        &Definition {
            order_rule: Some(&crate::orders::Rule::CardType {
                effect: "Net damage from these subroutines does 1 more net damage if it trashes this type.",
            }),
            triggers: &[on(Event::Encountered, order(Orders::ChooseCardType))],
            ice: Some(ice(&[CHOSEN_HIT; 3])),
            ..Definition::EMPTY
        },
    ),
    (
        "colossus",
        &Definition {
            advanceable: true,
            strength: Some(|p| p.advancement()),
            ice: Some(ice(&[
                Subroutine::Dynamic(crate::ice::Risk::Tag, |p| {
                    Some(Effect::Tag(if p.advancement() >= 3 { 2 } else { 1 }))
                }),
                Subroutine::Dynamic(crate::ice::Risk::Trash, |p| {
                    Some(selection(Selection::TrashKinds {
                        kind: trace7_catalog::Kind::Program,
                        next: (p.advancement() >= 3).then_some(trace7_catalog::Kind::Resource),
                    }))
                }),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "f2p",
        &Definition {
            modifiers: &[Modifier::BreakWithCredits(2), Modifier::BreakWhileUntagged],
            order_rule: Some(&crate::orders::Rule::Target(
                crate::selection::Target::RETURN_TO_GRIP,
            )),
            ice: Some(ice(&[
                Subroutine::Resolve(&[selection(Selection::Installed { margin: 0 })]),
                Subroutine::Tag(1),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "akhet",
        &Definition {
            advanceable: true,
            strength: Some(|p| if p.advancement() >= 3 { 3 } else { 0 }),
            modifiers: &[Modifier::LimitPrintedBreaks {
                limit: 1,
                advancement: 3,
            }],
            ice: Some(ice(&[
                Subroutine::Resolve(&[Effect::Gain(1), Effect::IcePick(crate::ice::Pick::Advance)]),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "gold_farmer",
        &Definition {
            triggers: &[on(
                Event::EachPrintedBreak,
                Effect::Corp(CorpEffect::LoseRunnerCredits(1)),
            )],
            ice: Some(ice(&[crate::ice::pay_end(3), crate::ice::pay_end(3)])),
            ..Definition::EMPTY
        },
    ),
    (
        "drafter",
        &Definition {
            ice: Some(ice(&[
                Subroutine::Resolve(&[Effect::Corp(CorpEffect::ToHq(
                    crate::orders::Search::OptionalArchives,
                ))]),
                Subroutine::Install(crate::ice::InstallFrom::FreeFromHqOrArchives),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "hagen",
        &Definition {
            strength: Some(|p| -p.icebreakers()),
            ice: Some(ice(&[
                Subroutine::Trash(Trash {
                    target: crate::ice::TrashTarget::NonSpecialistProgram,
                    ..Trash::INSTALLED
                }),
                Subroutine::EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "congratulations",
        &Definition {
            triggers: &[
                on(Event::PassedIce, Effect::Gain(1)),
                crate::behavior::when(Event::Subroutine, |_| {
                    crate::behavior::Decision::Apply(|g| {
                        g.gain(Side::Corp, 2)?;
                        g.gain(Side::Runner, 1)
                    })
                }),
            ],
            ice: Some(ice(&[Subroutine::OnFire(crate::ice::Risk::Credits)])),
            ..Definition::EMPTY
        },
    ),
    (
        "afshar",
        &Definition {
            modifiers: &[Modifier::LimitHqBreaks(1)],
            ice: Some(ice(&[Subroutine::LoseCredits(2), Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "sandstone",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::AddVirus(1))],
            strength: Some(|p| -p.viruses()),
            ice: Some(ice(&[Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "tyr",
        &Definition {
            modifiers: &[Modifier::NextClickOnClickBreak(1)],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[
                    Subroutine::Damage(Hit::core(2)),
                    Subroutine::Trash(Trash {
                        gain: 3,
                        ..Trash::INSTALLED
                    }),
                    Subroutine::EndRun,
                ])
            }),
            ..Definition::EMPTY
        },
    ),
];
