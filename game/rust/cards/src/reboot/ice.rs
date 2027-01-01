use crate::ability::Text;
use crate::behavior::Immediate;
use crate::behavior::{Branch, Choice, Count, Damage, Decision, Label as Answer, Prompt, when};
use crate::combat::Impact;
use crate::ice::{Hit, Risk};

pub(super) const FREE_REVERSE: crate::orders::Rule =
    crate::orders::Rule::Install(crate::orders::Install {
        price: crate::orders::InstallPrice::Free,
        after: Some(|_| Some(crate::orders::Benefit::RezFree)),
        optional: false,
        ..crate::orders::Install::DEFAULT
    });

fn turn_over(name: &str) -> Result<Effect, &'static str> {
    let reverse = trace7_catalog::id(name).map_err(|_| "Missing reverse print")?;
    Ok(Effect::TurnOver {
        reverse,
        attach_to: None,
    })
}
use crate::ice::Subroutine::{EndRun, Resolve, RunnerGain};
use crate::shared::prelude::*;

fn anglerfish(advancement: usize) -> Option<Impact> {
    (advancement > 0).then_some(Impact::Damage(Damage::Net, 1))
}

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_thicket",
        &Definition {
            modifiers: &[Modifier::BreakWithGrip],
            ice: Some(ice(&[Subroutine::EndRun, Subroutine::EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_dark_pool",
        &Definition {
            order_rule: Some(&crate::orders::Rule::PlayFromDeck {
                subtype: Some("transaction"),
                reveal: false,
            }),
            strength: Some(|p| p.corp_credits() / 10),
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Search R&D?")),
                    yes: Branch::steps(
                        Answer::Answer,
                        const {
                            &[order(Orders::PlayOperations {
                                origin: Origin::Deck,
                                remaining: 1,
                            })]
                        },
                    ),
                    no: Branch::pass(Answer::Answer),
                })
            })],
            ice: Some(ice(&[
                Subroutine::OnFire(Risk::None),
                Subroutine::end_if(|g| g.corp_credits >= 20),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_injunction",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_patent_acquisition")],
            order_rule: Some(&FREE_REVERSE),
            ice: Some(ice(&[EndRun; 2])),
            abilities: &[click(&[Effect::Resolve(Event::Activated)], |_| {
                Offer::new(Key("Add to score area"))
            })],
            triggers: &[when(Event::Activated, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_cocytus",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_project_genesis")],
            order_rule: Some(&FREE_REVERSE),
            ice: Some(ice(&[Subroutine::Damage(Hit::net(2))])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_bowstring",
        &Definition {
            modifiers: &[Modifier::ReplacesForfeit],
            ice: Some(ice(&[crate::ice::pay_end(3)])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_bouncer",
        &Definition {
            triggers: &[crate::ice::Instruction::fire_on_rez_unless(
                "fracter",
                &[Effect::FirePrinted(0), Effect::FirePrinted(1)],
            )],
            ice: Some(ice(&[Subroutine::Gain(2), EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_talent_scout",
        &Definition {
            reactions: &[Reaction::when(Event::TurnStarted, |g| g.tagged())],
            triggers: &[
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| g.queue(&[turn_over("reboot_red_carpet")?]))
                }),
                when(Event::Subroutine, |g| {
                    const STOP_STEPS: &[Effect] = &[Effect::Corp(CorpEffect::EndRun)];
                    if g.cannot_pay_tag {
                        return Decision::Apply(|g| g.queue(STOP_STEPS));
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::steps(
                            crate::behavior::BranchChoice::EndRun(Key("End the run")),
                            STOP_STEPS,
                        ),
                        no: Branch::immediate(
                            crate::behavior::BranchChoice::Tag,
                            Immediate::UnpreventableTag(1),
                        ),
                    })
                }),
            ],
            ice: Some(ice(&[
                Subroutine::OnFire(Risk::ConditionalEndAndTag),
                Subroutine::LoseClicks(1),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_red_carpet",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_talent_scout")],
            triggers: &[when(Event::Subroutine, |g| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::pass(crate::behavior::BranchChoice::Pay { show_effect: false })
                        .paying(crate::behavior::Price::credits(crate::tag_amount(
                            g.stats.effective_tags,
                        ))),
                    no: Branch::steps(
                        crate::behavior::BranchChoice::EndRun(Key("End the run")),
                        &[Effect::Corp(CorpEffect::EndRun)],
                    ),
                })
            })],
            ice: Some(ice(&[
                Subroutine::Tag(1),
                Subroutine::Tag(1),
                Subroutine::OnFire(Risk::ConditionalEnd),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_almenara",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::LoadPower(1))),
                when(Event::PassedIce, |g| {
                    const POWER: u8 = 1;
                    const CREDITS: i16 = 1;
                    if g.power < i16::from(POWER) {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Source,
                        yes: Branch::steps(
                            Answer::AnswerTerms {
                                effect: &Key("Give 1 tag"),
                                cost: &Text::Join(
                                    &Text::Count("{n} power counter", POWER as i32),
                                    &Number("Pay {0}₡", CREDITS as i32),
                                ),
                            },
                            &[Effect::Tag(1)],
                        )
                        .paying_ability(CREDITS)
                        .spending_power(POWER),
                        no: Branch::steps(Answer::Answer, &[]),
                    })
                }),
            ],
            ice: Some(ice(&[EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_vulcan_1_0",
        &Definition {
            triggers: &[when(Event::PassedFullyBroken, |_| {
                Decision::Apply(|g| g.queue(&[turn_over("reboot_mind_maze")?]))
            })],
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[Subroutine::Damage(Hit::core(1)); 2])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_mind_maze",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_vulcan_1_0")],
            strength: Some(|g| -g.grip()),
            ice: Some(ice(&[EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_caterpillar",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::LoadPower(3))),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        let power = g.count(Count::SourcePower);
                        if power <= 1 {
                            g.queue(&[Effect::ClearPower, turn_over("reboot_monarch")?])
                        } else {
                            g.queue(&[Effect::Corp(CorpEffect::ChangePower(-1))])
                        }
                    })
                }),
            ],
            ice: Some(ice(&[Subroutine::LoseCredits(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_monarch",
        &Definition {
            modifiers: &[
                Modifier::FrontPrint("reboot_caterpillar"),
                Modifier::CannotLower,
            ],
            ice: Some(ice(&[
                Subroutine::Damage(Hit::net(1)),
                EndRun,
                Subroutine::Damage(Hit::net(1)),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_foxtrot",
        &Definition {
            reactions: &[Reaction::on_run(Event::RunStarted, |run| run.run_event())],
            triggers: &[crate::Trigger::queue(Event::RunStarted, |_| {
                Ok(smallvec::smallvec![turn_over("reboot_blockade")?])
            })],
            ice: Some(ice(&[
                Subroutine::Trace(&crate::trace::Trace::new(
                    4,
                    Key("Give 1 tag"),
                    &[Effect::Tag(1)],
                )),
                Subroutine::Trace(&crate::trace::Trace::new(
                    3,
                    crate::ability::Text::Count("{n} meat damage", 2),
                    &[Effect::Damage(Damage::Meat, 2)],
                )),
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_blockade",
        &Definition {
            modifiers: &[Modifier::FrontPrint("reboot_foxtrot")],
            ice: Some(ice(&[EndRun; 3])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_anklebiter",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            order_rule: Some(&crate::orders::Rule::Target(
                crate::selection::Target::RETURN_TO_GRIP,
            )),
            ice: Some(ice(&[
                Resolve(&[selection(Selection::Installed { margin: 0 })]),
                EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_snoop",
        &crate::historical::ice::reveal_grip_trace::<5>(),
    ),
    (
        "reboot_data_hound",
        &crate::historical::ice::order_stack_trace::<6>(),
    ),
    ("reboot_draco", &crate::historical::ice::power_trace::<3>()),
    (
        "reboot_matrix_analyzer",
        &crate::historical::ice::advance_trace::<4>(),
    ),
    (
        "reboot_tenuki",
        &Definition {
            ice: Some(ice(&[Subroutine::Copy(crate::ice::CopyScope::Ap)])),
            ..Definition::EMPTY
        },
    ),
    ("reboot_chum", &crate::historical::ice::delay_damage::<4>()),
    (
        "reboot_checkpoint",
        &crate::historical::ice::pending_trace::<7>(),
    ),
    (
        "reboot_anglerfish",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::Encountered, |_| {
                Decision::Apply(|g| {
                    if let Some(hit) = anglerfish(g.context().advancement) {
                        g.clear_advancements()?;
                        hit.apply(g)?;
                    }
                    Ok(())
                })
            })],
            ice: Some(Ice {
                encounter_impact: Some(anglerfish),
                ..ice(&[Resolve(&[
                    Effect::Damage(Damage::Net, 1),
                    Effect::AddAdvancement(1),
                ])])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_curator",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::RunAssetTrashTax(2))],
            ice: Some(ice(&[Resolve(&[Effect::LoseClicksOrEnd(1)])])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_troll",
        &crate::historical::ice::toll_on_encounter::<3>(),
    ),
    (
        "reboot_burke_bugs",
        &crate::historical::ice::runner_program_trace::<4>(),
    ),
    (
        "reboot_waldemar_1_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 1,
                extra: Some(crate::ice::ExtraRows {
                    label: Key("End the run."),
                    instruction: EndRun,
                    count: crate::ice::RowCount::Before(|p| {
                        p.rezzed_subtype("bioroid").min(6) as usize
                    }),
                }),
                ..ice(&[])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_tmi",
        &Definition {
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::DerezSelf],
                ..crate::trace::Trace::new(3, Key("Rez"), &[])
            }),
            triggers: &[on(Event::Rezzed, Effect::Trace(crate::trace::Bid::ABILITY))],
            ice: Some(ice(&[EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_sagittarius",
        &Definition {
            ice: Some(ice(&[Subroutine::Trace(&crate::trace::Trace::repeated(
                4,
                &Key("Trash 1 installed program"),
                &[order(Orders::TrashInstalled(
                    crate::ice::TrashTarget::Program,
                ))],
            ))])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_gemini",
        &Definition {
            ice: Some(ice(&[Subroutine::Trace(&crate::trace::Trace::repeated(
                4,
                &Key("Do 1 net damage"),
                &[Effect::Damage(Damage::Net, 1)],
            ))])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_doublespeak",
        &Definition {
            modifiers: &[Modifier::BreakRequiresInstalled("decoder")],
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ice: Some(ice(&[Subroutine::Trace(&crate::trace::Trace::new(
                6,
                Key("End the run"),
                &[Effect::Corp(CorpEffect::EndRun)],
            ))])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_tulpa",
        &Definition {
            strength: Some(|g| if g.lost_click() { 2 } else { 0 }),
            ice: Some(ice(&[EndRun])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_kyuudoka",
        &Definition {
            rez_cost: Some(crate::rez::Cost::FORFEIT),
            ice: Some(ice(&[
                Resolve(&[Effect::OptionalDraw(1)]),
                Subroutine::Damage(crate::ice::Hit::net(1)),
                Subroutine::Damage(crate::ice::Hit::net(1)),
                EndRun,
            ])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_mastiff",
        &Definition {
            ice: Some(ice(&[Subroutine::PayOr {
                credits: 1,
                penalty: crate::ice::Penalty::NetDamage(1),
            }; 3])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_kwolek",
        &Definition {
            modifiers: &[Modifier::NoBypass],
            strength: Some(|g| if g.installed_subtype("ai") > 0 { 4 } else { 0 }),
            ice: Some(Ice {
                rez_adjustment: Some(|g| {
                    if g.installed_subtype("fracter") > 0 {
                        -4
                    } else {
                        0
                    }
                }),
                ..ice(&[EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_billboard",
        &Definition {
            ice: Some(Ice {
                rez_adjustment: Some(|g| {
                    if g.rezzed_subtype("advertisement") > 0 {
                        -2
                    } else {
                        0
                    }
                }),
                ..ice(&[Resolve(&[
                    Effect::Gain(1),
                    Effect::Corp(CorpEffect::EndRun),
                ])])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_hudson_1_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 1,
                ..ice(&[Resolve(&[Effect::LimitRunAccess(0)]); 2])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_data_mine",
        &Definition {
            ice: Some(ice(&[Resolve(&[
                Effect::Damage(Damage::Net, 2),
                Effect::TrashSelf,
            ])])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_little_engine",
        &Definition {
            ice: Some(ice(&[EndRun, EndRun, RunnerGain(4)])),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_snickerdoodle",
        &Definition {
            ice: Some(ice(&[
                Resolve(&[Effect::Gain(3), Effect::OptionalDraw(1)]),
                Resolve(&[Effect::Tag(1), Effect::TrashSelf]),
            ])),
            ..Definition::EMPTY
        },
    ),
];
