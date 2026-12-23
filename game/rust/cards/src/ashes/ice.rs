use crate::ice::{Hit, Trash};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "rime",
        &Definition {
            timing: crate::eligibility::Timing {
                local_rez: true,
                encounter_rez: Some(crate::eligibility::EncounterRez::Ice(|ice| {
                    (ice.strength_matters)()
                })),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::IceStrengthHere(1)],
            ice: Some(ice(&[Subroutine::LoseCredits(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "loot_box",
        &Definition {
            ice: Some(ice(&[
                crate::ice::pay_end(2),
                Subroutine::Dynamic(crate::ice::Risk::SelfTrash, |_| {
                    Some(order(Orders::GiveFromStack(3)))
                }),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "konjin",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::Psi(None))],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::ForceEncounter,
                Key("Continue this encounter"),
                Key("Corp may force an encounter with another rezzed ice"),
                &[],
                &[order(Orders::ForceAnotherEncounter)],
            )),
            ice: Some(ice(&[])),
            ..Definition::EMPTY
        },
    ),
    (
        "trebuchet",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ice: Some(ice(&[
                Subroutine::Trash(Trash::INSTALLED),
                Subroutine::Trace(&crate::trace::Trace::new(
                    6,
                    Key("Stop the Runner from stealing or trashing Corp cards this run"),
                    &[Effect::LockAccess],
                )),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "winchester",
        &Definition {
            ice: Some(Ice {
                extra: Some(crate::ice::ExtraRows {
                    label: Key("Trace[3]. If successful, end the run."),
                    count: crate::ice::RowCount::After(|g| {
                        usize::from(g.server_name() == Some("hq"))
                    }),
                    instruction: Subroutine::Trace(&crate::trace::Trace::new(
                        3,
                        Key("End the run"),
                        &[Effect::Corp(CorpEffect::EndRun)],
                    )),
                }),
                ..ice(&[
                    Subroutine::Trace(&crate::trace::Trace::new(
                        4,
                        Key("Trash 1 installed program"),
                        &[order(Orders::TrashInstalled(
                            crate::ice::TrashTarget::Program,
                        ))],
                    )),
                    Subroutine::Trace(&crate::trace::Trace::new(
                        3,
                        Key("Trash 1 installed piece of hardware"),
                        &[order(Orders::TrashInstalled(
                            crate::ice::TrashTarget::Hardware,
                        ))],
                    )),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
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
            ice: Some(crate::Ice {
                chosen_damage: Some((crate::behavior::Damage::Net, 1)),
                ..ice(&[Subroutine::Damage(Hit::net(1)); 3])
            }),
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
