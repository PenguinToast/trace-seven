use crate::behavior::{Branch, Choice, Count, Damage::Net, Decision, Label, Prompt, when};
use crate::ice::{
    CoreOffer, ExtraRows, Hit, InstallFrom, Penalty, RowCount, Strength, Subroutine::*,
    Trash as TrashTarget, pay_end,
};
use crate::shared::prelude::*;

const fn printed(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(ice(rows)),
        ..Definition::EMPTY
    }
}

const fn bioroid(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(Ice {
            break_clicks: 1,
            ..ice(rows)
        }),
        ..Definition::EMPTY
    }
}

const fn armored(rows: &'static [Subroutine]) -> Definition {
    Definition {
        advanceable: true,
        strength: Some(|p| p.advancement()),
        ..printed(rows)
    }
}

const fn double_bioroid(rows: &'static [Subroutine]) -> Definition {
    Definition {
        ice: Some(Ice {
            break_clicks: 2,
            break_count: 2,
            ..ice(rows)
        }),
        ..Definition::EMPTY
    }
}

const CORE: Subroutine = Damage(Hit::core(1));
const TAGGED_END: Subroutine = EndIf(|g| g.tags > 0);
const TRASH_PROGRAM: Subroutine = Trash(TrashTarget::PROGRAM);
const TRASH_RESOURCE: Subroutine = Trash(TrashTarget::RESOURCE);
const TRASH_HARDWARE: Subroutine = Trash(TrashTarget::HARDWARE);
const TRASH_OWN: Subroutine = Trash(TrashTarget::OWN);
const TRASH_OWN_PROGRAM: Subroutine = Trash(TrashTarget::RUNNER_PROGRAM);
const STOP: Effect = Effect::Corp(CorpEffect::EndRun);
const MOVE_INSTALLED: Subroutine = Resolve(&[selection(Selection::Installed { margin: 0 })]);
const GAIN_AND_END: Subroutine = Resolve(&[Effect::Gain(2), STOP]);

use crate::ice::{Pick as TargetCard, Risk};

const fn zed<const DAMAGE: u8>() -> Subroutine {
    Dynamic(Risk::Core(DAMAGE), |p| {
        p.broke_with_clicks()
            .then_some(Effect::Damage(Core, DAMAGE))
    })
}

const fn variable(instruction: Subroutine, label: Text, count: RowCount) -> Definition {
    Definition {
        ice: Some(Ice {
            extra: Some(ExtraRows {
                instruction,
                label,
                count,
            }),
            ..ice(&[])
        }),
        ..Definition::EMPTY
    }
}

const fn repeated_end(count: fn(&dyn Strength) -> usize) -> Definition {
    variable(EndRun, Key("End the run."), RowCount::Before(count))
}

const fn space(rows: &'static [Subroutine]) -> Definition {
    Definition {
        advanceable: true,
        ice: Some(Ice {
            rez_adjustment: Some(|p| -3 * p.advancement()),
            ..ice(rows)
        }),
        ..Definition::EMPTY
    }
}

use crate::ability::Text;
use crate::behavior::Damage::Core;
use crate::trace::Trace as Contest;

const fn trace_tag<const BASE: i16>() -> Subroutine {
    const {
        Trace(&Contest::new(
            BASE,
            Key("Give the Runner 1 tag."),
            &[Effect::Tag(1)],
        ))
    }
}
const fn trace_end<const BASE: i16>() -> Subroutine {
    const {
        Trace(&Contest::new(
            BASE,
            Key("End the run"),
            &[Effect::Corp(crate::CorpEffect::EndRun)],
        ))
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "architect",
        &Definition {
            modifiers: &[Modifier::ImmuneToTrash],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                prompt: "Install a card",
                price: crate::orders::InstallPrice::WaiveCredits,
                ..crate::orders::Install::DEFAULT
            })),
            ..printed(&[
                Resolve(&[order(Orders::InstallFrom(Origin::Top(5)))]),
                Install(InstallFrom::HqOrArchives),
            ])
        },
    ),
    (
        "hortum",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::NoAiBreak(3)],
            triggers: &[when(Event::Subroutine, |ctx| {
                if ctx.advancement < 3 {
                    Decision::Apply(|g| g.queue(&[STOP]))
                } else {
                    Decision::Apply(|g| {
                        g.queue(&[
                            Effect::Corp(CorpEffect::ToHq(crate::orders::Search::UpTo(2))),
                            STOP,
                        ])
                    })
                }
            })],
            ..printed(&[
                Dynamic(Risk::None, |p| {
                    Some(Effect::Gain(if p.advancement() >= 3 { 4 } else { 1 }))
                }),
                OnFire(Risk::EndRun),
            ])
        },
    ),
    (
        "authenticator",
        &Definition {
            triggers: &[when(Event::Encountered, |ctx| {
                if ctx.cannot_pay_tag || !ctx.can_bypass {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Text::Join(&Key("Take 1 tag"), &Key("Bypass"))),
                    yes: Branch::new(Label::Answer, |g| {
                        g.queue(&[Effect::UnpreventableTag(1), Effect::Bypass])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..printed(&[Gain(2), EndRun])
        },
    ),
    (
        "chiyashi",
        &Definition {
            triggers: &[when(Event::EachBreak, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::InstalledRunnerSubtype("ai")) > 0 {
                        g.queue(&[Effect::TrashStack(2)])?;
                    }
                    Ok(())
                })
            })],
            ..printed(&[Damage(Hit::net(2)), Damage(Hit::net(2)), EndRun])
        },
    ),
    (
        "inazuma",
        &printed(&[
            Resolve(&[Effect::PreventNextBreak]),
            Resolve(&[Effect::PreventJackUntilEncounter]),
        ]),
    ),
    (
        "data_loop",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::StackFromGrip(2))],
            ..printed(&[TAGGED_END, EndRun])
        },
    ),
    (
        "nightdancer",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    g.change_next_clicks(1)?;
                    g.queue(&[Effect::LoseClicks(Side::Runner, 1)])
                })
            })],
            ..printed(&[OnFire(Risk::None); 2])
        },
    ),
    (
        "nerine_2_0",
        &double_bioroid(&[Resolve(&[Effect::Damage(Core, 1), Effect::OptionalDraw(1)]); 2]),
    ),
    (
        "hudson_1_0",
        &bioroid(&[Resolve(&[Effect::LimitRunAccess(1)]); 2]),
    ),
    ("tl_dr", &printed(&[CopyNextRows])),
    (
        "wotan",
        &printed(&[
            Dynamic(Risk::EndUnless, |_| {
                Some(Effect::SpendOr {
                    clicks: 2,
                    penalty: Penalty::EndRun,
                })
            }),
            pay_end(3),
            Trash(TrashTarget {
                alternative: crate::ice::TrashChoice::PayOrEnd { explicit: true },
                ..TrashTarget::RUNNER_PROGRAM
            }),
            CoreOrEnd(CoreOffer::Suffer),
        ]),
    ),
    (
        "fairchild",
        &printed(&[
            pay_end(4),
            pay_end(4),
            Trash(TrashTarget {
                alternative: crate::ice::TrashChoice::PayOrEnd { explicit: false },
                ..TrashTarget::OWN
            }),
            CoreOrEnd(CoreOffer::Deal(Side::Runner)),
        ]),
    ),
    (
        "bloodletter",
        &printed(&[Trash(TrashTarget {
            alternative: crate::ice::TrashChoice::Mill(2),
            ..TrashTarget::RUNNER_PROGRAM
        })]),
    ),
    (
        "marker",
        &Definition {
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("End the run.")),
                instruction: EndRun,
            }),
            ..printed(&[GrantNextIce])
        },
    ),
    (
        "gyri_labyrinth",
        &printed(&[Resolve(&[Effect::ReduceGripLimit(2)])]),
    ),
    (
        "lockdown",
        &printed(&[Resolve(&[Effect::PreventRunnerDraw])]),
    ),
    ("rsvp", &printed(&[Resolve(&[Effect::PreventRunSpending])])),
    (
        "enforcer_1_0",
        &Definition {
            rez_cost: Some(crate::rez::Cost::FORFEIT),
            ..bioroid(&[
                TRASH_PROGRAM,
                CORE,
                Trash(TrashTarget {
                    target: crate::ice::TrashTarget::Console,
                    ..TrashTarget::INSTALLED
                }),
                TrashAll(crate::ice::TrashTarget::VirtualResource),
            ])
        },
    ),
    (
        "tithonium",
        &Definition {
            rez_cost: Some(crate::rez::Cost::Forfeit {
                discount: Some(i16::MAX),
                prompt: "Forfeit an agenda",
                verb: true,
            }),
            modifiers: &[Modifier::CannotHost],
            triggers: &[on(Event::Rezzed, Effect::TrashHosted)],
            ..printed(&[
                TRASH_PROGRAM,
                TRASH_PROGRAM,
                Trash(TrashTarget {
                    alternative: crate::ice::TrashChoice::ThenEnd,
                    ..TrashTarget::RESOURCE
                }),
            ])
        },
    ),
    (
        "sensei",
        &Definition {
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key("End the run.")),
                instruction: EndRun,
            }),
            ..printed(&[GrantOtherIce])
        },
    ),
    (
        "archer",
        &Definition {
            rez_cost: Some(crate::rez::Cost::FORFEIT),
            ..printed(&[
                Gain(2),
                Trash(TrashTarget::PROGRAM),
                Trash(TrashTarget::PROGRAM),
                EndRun,
            ])
        },
    ),
    (
        "bailiff",
        &Definition {
            triggers: &[on(Event::EachBreak, Effect::Gain(1))],
            ..printed(&[EndRun])
        },
    ),
    ("hunter", &printed(&[trace_tag::<3>()])),
    ("shadow", &armored(&[Gain(2), trace_tag::<3>()])),
    (
        "turnpike",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::Corp(crate::CorpEffect::LoseRunnerCredits(1)),
            )],
            ..printed(&[trace_tag::<5>()])
        },
    ),
    (
        "veritas",
        &printed(&[Gain(2), LoseCredits(2), trace_tag::<2>()]),
    ),
    (
        "gutenberg",
        &Definition {
            strength: Some(|p| if p.server_name() == Some("rd") { 3 } else { 0 }),
            ..printed(&[trace_tag::<7>()])
        },
    ),
    (
        "resistor",
        &Definition {
            strength: Some(|p| p.tags()),
            ..printed(&[trace_end::<4>()])
        },
    ),
    (
        "muckraker",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..printed(&[
                trace_tag::<1>(),
                trace_tag::<2>(),
                trace_tag::<3>(),
                TAGGED_END,
            ])
        },
    ),
    (
        "viper",
        &printed(&[
            Trace(&Contest::new(
                3,
                Key("The Runner loses [click]."),
                &[Effect::LoseClicks(trace7_catalog::Side::Runner, 1)],
            )),
            trace_end::<3>(),
        ]),
    ),
    (
        "caduceus",
        &printed(&[
            Trace(&Contest::new(
                3,
                Number("Gain {0} credits", 3),
                &[Effect::Gain(3)],
            )),
            trace_end::<2>(),
        ]),
    ),
    (
        "executive_functioning",
        &printed(&[Trace(&Contest::new(
            4,
            Key("Do 1 core damage"),
            &[Effect::Damage(Core, 1)],
        ))]),
    ),
    (
        "ichi_1_0",
        &bioroid(&[
            TRASH_PROGRAM,
            TRASH_PROGRAM,
            Trace(&Contest::new(
                1,
                Text::Join(&Key("Do 1 core damage"), &Key("Give the Runner 1 tag.")),
                &[Effect::Damage(Core, 1), Effect::Tag(1)],
            )),
        ]),
    ),
    ("heimdall_1_0", &bioroid(&[CORE, EndRun, EndRun])),
    ("viktor_1_0", &bioroid(&[CORE, EndRun])),
    ("zed_1_0", &bioroid(&[zed::<1>(), zed::<1>()])),
    (
        "zed_2_0",
        &double_bioroid(&[TRASH_HARDWARE, TRASH_HARDWARE, zed::<2>()]),
    ),
    ("markus_1_0", &bioroid(&[TRASH_OWN, EndRun])),
    (
        "owl",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Program",
                detail: Some("Top of stack"),
                purpose: "",
                destination: crate::selection::Destination::Stack,
                ..crate::selection::Target::trash(|t| {
                    t.faceup && t.card.kind == trace7_catalog::Kind::Program
                })
            })),
            ..printed(&[MOVE_INSTALLED])
        },
    ),
    (
        "sandman",
        &Definition {
            order_rule: Some(&crate::orders::Rule::Target(
                crate::selection::Target::RETURN_TO_GRIP,
            )),
            ..printed(&[MOVE_INSTALLED; 2])
        },
    ),
    ("fairchild_1_0", &bioroid(&[PayOrTrash(1); 2])),
    (
        "fairchild_2_0",
        &double_bioroid(&[PayOrTrash(2), PayOrTrash(2), CORE]),
    ),
    (
        "fairchild_3_0",
        &Definition {
            ice: Some(Ice {
                break_clicks: 3,
                break_count: 3,
                ..ice(&[
                    PayOrTrash(3),
                    PayOrTrash(3),
                    CoreOrEnd(CoreOffer::Deal(Side::Corp)),
                ])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "crick",
        &Definition {
            strength: Some(|p| {
                if p.server_name() == Some("archives") {
                    3
                } else {
                    0
                }
            }),
            ..printed(&[Install(InstallFrom::Archives)])
        },
    ),
    (
        "minelayer",
        &printed(&[Install(InstallFrom::FreeIceFromHq)]),
    ),
    (
        "turing",
        &Definition {
            strength: Some(|p| if p.protects_remote() { 3 } else { 0 }),
            modifiers: &[Modifier::NoAiBreak(0)],
            ..printed(&[Dynamic(Risk::EndUnless, |_| {
                Some(Effect::SpendOr {
                    clicks: 3,
                    penalty: Penalty::EndRun,
                })
            })])
        },
    ),
    (
        "tsurugi",
        &printed(&[
            CorpPayToContinue(1),
            Damage(Hit::net(1)),
            Damage(Hit::net(1)),
            Damage(Hit::net(1)),
        ]),
    ),
    (
        "whirlpool",
        &printed(&[Resolve(&[Effect::PreventJackOut, Effect::TrashSelf])]),
    ),
    (
        "tyrant",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::AdvanceRezzedOnly],
            ..repeated_end(|p| p.advancement() as usize)
        },
    ),
    (
        "woodcutter",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::AdvanceRezzedOnly],
            ..variable(
                Damage(Hit::net(1)),
                Key("Do 1 net damage"),
                RowCount::Before(|p| p.advancement() as usize),
            )
        },
    ),
    ("tribunal", &printed(&[TRASH_OWN; 3])),
    (
        "machicolation_a",
        &printed(&[
            TRASH_PROGRAM,
            TRASH_PROGRAM,
            TRASH_HARDWARE,
            Resolve(&[Effect::Corp(CorpEffect::LoseRunnerCredits(3)), STOP]),
        ]),
    ),
    (
        "machicolation_b",
        &printed(&[
            TRASH_RESOURCE,
            TRASH_RESOURCE,
            Damage(Hit::net(1)),
            Resolve(&[Effect::LoseClicks(Side::Runner, 1), STOP]),
        ]),
    ),
    (
        "weir",
        &printed(&[
            LoseClicks(1),
            Resolve(&[Effect::IcePick(TargetCard::TrashGrip)]),
        ]),
    ),
    (
        "hailstorm",
        &printed(&[Resolve(&[Effect::IcePick(TargetCard::RemoveHeap)]), EndRun]),
    ),
    (
        "tapestry",
        &printed(&[
            LoseClicks(1),
            Resolve(&[Effect::OptionalDraw(1)]),
            Resolve(&[Effect::IcePick(TargetCard::TopFromHq)]),
        ]),
    ),
    (
        "lab_dog",
        &printed(&[Trash(TrashTarget {
            chooser: Side::Runner,
            trash_source: true,
            ..TrashTarget::HARDWARE
        })]),
    ),
    (
        "swordsman",
        &Definition {
            modifiers: &[Modifier::NoAiBreak(0)],
            ..printed(&[
                Trash(TrashTarget {
                    target: crate::ice::TrashTarget::AiProgram,
                    ..TrashTarget::PROGRAM
                }),
                Damage(Hit::net(1)),
            ])
        },
    ),
    (
        "conundrum",
        &Definition {
            strength: Some(|p| if p.installed_subtype("ai") > 0 { 3 } else { 0 }),
            ..printed(&[TRASH_OWN_PROGRAM, LoseClicks(1), EndRun])
        },
    ),
    (
        "bulwark",
        &Definition {
            triggers: &[
                on(Event::Rezzed, Effect::BadPublicity(1)),
                when(Event::Encountered, |_| {
                    Decision::Apply(|g| {
                        if g.count(Count::InstalledRunnerSubtype("ai")) > 0 {
                            g.gain(Side::Corp, 2)?;
                        }
                        Ok(())
                    })
                }),
            ],
            ..printed(&[TRASH_OWN_PROGRAM, GAIN_AND_END, GAIN_AND_END])
        },
    ),
    (
        "universal_connectivity_fee",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let tagged = g.context().stats.tags > 0;
                    let amount = if tagged {
                        g.context().stats.runner_credits
                    } else {
                        1
                    };
                    g.lose_credits(Side::Runner, amount);
                    if tagged {
                        g.trash_source()?;
                    }
                    Ok(())
                })
            })],
            ..printed(&[OnFire(Risk::Credits)])
        },
    ),
    (
        "hydra",
        &printed(&[
            Dynamic(Risk::DamageOrTag(3), |p| {
                Some(if p.tagged() {
                    Effect::Damage(Net, 3)
                } else {
                    Effect::Tag(1)
                })
            }),
            Dynamic(Risk::CreditsOrTag, |p| {
                Some(if p.tagged() {
                    Effect::Gain(5)
                } else {
                    Effect::Tag(1)
                })
            }),
            Dynamic(Risk::EndOrTag, |p| {
                Some(if p.tagged() { STOP } else { Effect::Tag(1) })
            }),
        ]),
    ),
    (
        "mausolus",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    if g.context().advancement >= 3 {
                        g.queue(&[Effect::Tag(1), STOP])
                    } else {
                        g.tag(1)
                    }
                })
            })],
            ..printed(&[
                Dynamic(Risk::None, |p| {
                    Some(Effect::Gain(if p.advancement() >= 3 { 3 } else { 1 }))
                }),
                Dynamic(Risk::Damage(1), |p| {
                    Some(Effect::Damage(
                        Net,
                        if p.advancement() >= 3 { 3 } else { 1 },
                    ))
                }),
                OnFire(Risk::ConditionalEndAndTag),
            ])
        },
    ),
    ("rototurret", &printed(&[TRASH_PROGRAM, EndRun])),
    ("neural_katana", &printed(&[Damage(Hit::net(3))])),
    ("wall_of_thorns", &printed(&[Damage(Hit::net(2)), EndRun])),
    (
        "tollbooth",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::PayIfAbleOrEndRun(3))],
            ..printed(&[EndRun])
        },
    ),
    ("hadrians_wall", &armored(&[EndRun, EndRun])),
    ("ice_wall", &armored(&[EndRun])),
    ("enigma", &printed(&[LoseClicks(1), EndRun])),
    ("wall_of_static", &printed(&[EndRun])),
    ("janus_1_0", &bioroid(&[CORE; 4])),
    ("hourglass", &printed(&[LoseClicks(1); 3])),
    ("eli_1_0", &bioroid(&[EndRun; 2])),
    ("bastion", &printed(&[EndRun])),
    ("quandary", &printed(&[EndRun])),
    ("rainbow", &printed(&[EndRun])),
    ("fire_wall", &armored(&[EndRun])),
    ("pachinko", &printed(&[TAGGED_END; 2])),
    ("spiderweb", &printed(&[EndRun; 3])),
    ("cobra", &printed(&[TRASH_PROGRAM, Damage(Hit::net(2))])),
    ("vanilla", &printed(&[EndRun])),
    ("battlement", &printed(&[EndRun; 2])),
    ("envelope", &printed(&[Damage(Hit::net(1)), EndRun])),
    (
        "data_mine",
        &printed(&[Resolve(&[Effect::Damage(Net, 1), Effect::TrashSelf])]),
    ),
    (
        "pop_up_window",
        &Definition {
            triggers: &[on(Event::Encountered, Effect::Gain(1))],
            ..printed(&[pay_end(1)])
        },
    ),
    ("datapike", &printed(&[MandatoryPayment(2), EndRun])),
    (
        "next_bronze",
        &Definition {
            strength: Some(|p| p.rezzed_subtype("next")),
            ..printed(&[EndRun])
        },
    ),
    (
        "grim",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..printed(&[TRASH_PROGRAM])
        },
    ),
    (
        "ireress",
        &variable(
            LoseCredits(1),
            Text::Credits("Runner loses {credits}", 1),
            RowCount::Before(|p| p.bad_publicity()),
        ),
    ),
    (
        "paper_wall",
        &Definition {
            triggers: &[on(Event::FullBreak, Effect::TrashSelf)],
            ..printed(&[EndRun])
        },
    ),
    (
        "fenris",
        &Definition {
            triggers: &[on(Event::Rezzed, Effect::BadPublicity(1))],
            ..printed(&[CORE, EndRun])
        },
    ),
    (
        "curtain_wall",
        &Definition {
            strength: Some(|p| if p.protecting_outermost() { 4 } else { 0 }),
            ..printed(&[EndRun; 3])
        },
    ),
    (
        "wraparound",
        &Definition {
            strength: Some(|p| {
                if p.installed_subtype("fracter") == 0 {
                    7
                } else {
                    0
                }
            }),
            ..printed(&[EndRun])
        },
    ),
    (
        "hive",
        &Definition {
            ice: Some(Ice {
                lose_rows: Some(|p| p.corp_points().max(0) as usize),
                ..ice(&[EndRun; 5])
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "komainu",
        &variable(
            Damage(Hit::net(1)),
            Number("Deal {0} net damage", 1),
            RowCount::OnEncounter(|g| g.grip),
        ),
    ),
    (
        "pup",
        &printed(
            &[PayOr {
                credits: 1,
                penalty: Penalty::NetDamage(1),
            }; 2],
        ),
    ),
    (
        "guard",
        &Definition {
            modifiers: &[Modifier::NoBypass],
            ..printed(&[EndRun])
        },
    ),
    (
        "next_silver",
        &repeated_end(|p| p.rezzed_subtype("next") as usize),
    ),
    (
        "lotus_field",
        &Definition {
            modifiers: &[Modifier::CannotLower],
            ..printed(&[EndRun])
        },
    ),
    (
        "iq",
        &Definition {
            strength: Some(|p| p.hand() as i16),
            ice: Some(Ice {
                rez_adjustment: Some(|p| p.hand() as i16),
                ..ice(&[EndRun])
            }),
            ..Definition::EMPTY
        },
    ),
    ("ashigaru", &repeated_end(|p| p.hand())),
    ("asteroid_belt", &space(&[EndRun])),
    ("nebula", &space(&[TRASH_PROGRAM])),
    (
        "cortex_lock",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Apply(|g| {
                    let n = g.count(Count::UnusedMemory);
                    if n > 0 {
                        g.damage(n as usize, Net)?;
                    }
                    Ok(())
                })
            })],
            ..printed(&[OnFire(crate::ice::Risk::Damage(4))])
        },
    ),
    (
        "errand_boy",
        &Definition {
            triggers: &[when(Event::Subroutine, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Source,
                    yes: Branch::new(
                        Label::Mode {
                            id: "credit",
                            label: crate::ability::Text::Number("Gain {0}₡", 1),
                            terms: None,
                        },
                        |g| g.gain(Side::Corp, 1),
                    ),
                    no: Branch::new(
                        Label::Mode {
                            id: "draw",
                            label: crate::ability::Text::Key("Draw 1 card"),
                            terms: None,
                        },
                        |g| g.queue(&[Effect::Draw(1)]),
                    ),
                })
            })],
            ..printed(&[OnFire(crate::ice::Risk::None); 3])
        },
    ),
    (
        "negotiator",
        &Definition {
            modifiers: &[Modifier::BreakWithCredits(2)],
            ..printed(&[Gain(2), TRASH_PROGRAM])
        },
    ),
    (
        "meru_mati",
        &Definition {
            strength: Some(|p| if p.server_name() == Some("hq") { 3 } else { 0 }),
            ..printed(&[EndRun])
        },
    ),
    ("little_engine", &printed(&[EndRun, EndRun, RunnerGain(5)])),
    (
        "quicksand",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            strength: Some(|p| p.power()),
            ..printed(&[EndRun])
        },
    ),
    ("tour_guide", &repeated_end(|p| p.rezzed_assets())),
    (
        "special_offer",
        &printed(&[Resolve(&[Effect::Gain(5), Effect::TrashSelf])]),
    ),
    (
        "brainstorm",
        &variable(
            CORE,
            Key("Do 1 core damage"),
            RowCount::OnEncounter(|g| g.grip),
        ),
    ),
    (
        "dna_tracker",
        &printed(
            &[Resolve(&[
                Effect::Damage(Net, 1),
                Effect::Corp(CorpEffect::LoseRunnerCredits(2)),
            ]); 3],
        ),
    ),
    (
        "kakugo",
        &Definition {
            triggers: &[on(Event::PassedIce, Effect::Damage(Net, 1))],
            ..printed(&[EndRun])
        },
    ),
    (
        "seidr_adaptive_barrier",
        &Definition {
            strength: Some(|p| p.protecting_count() as i16),
            ..printed(&[EndRun])
        },
    ),
    (
        "self_adapting_code_wall",
        &Definition {
            modifiers: &[Modifier::CannotLower],
            ..printed(&[EndRun])
        },
    ),
    (
        "next_opal",
        &variable(
            Install(InstallFrom::Hq),
            Key("You may install 1 card from HQ."),
            RowCount::Before(|p| p.rezzed_subtype("next") as usize),
        ),
    ),
    ("najja_1_0", &bioroid(&[EndRun; 2])),
    ("endless_eula", &printed(&[pay_end(1); 6])),
    (
        "aimor",
        &printed(&[Resolve(&[Effect::TrashStack(3), Effect::TrashSelf])]),
    ),
    (
        "watchtower",
        &printed(&[Resolve(&[Effect::Corp(CorpEffect::ToHq(
            crate::orders::Search::Unrestricted,
        ))])]),
    ),
    (
        "data_ward",
        &Definition {
            triggers: &[on(
                Event::Encountered,
                Effect::PayOr {
                    credits: 3,
                    penalty: Penalty::Tag,
                },
            )],
            ..printed(&[TAGGED_END; 4])
        },
    ),
    (
        "heimdall_2_0",
        &double_bioroid(&[
            CORE,
            Resolve(&[
                Effect::Damage(crate::behavior::Damage::Core, 1),
                Effect::Corp(CorpEffect::EndRun),
            ]),
            EndRun,
        ]),
    ),
    ("red_tape", &printed(&[Strengthen(3)])),
    (
        "eli_2_0",
        &double_bioroid(&[Resolve(&[Effect::OptionalDraw(1)]), EndRun, EndRun]),
    ),
    (
        "masvingo",
        &Definition {
            advanceable: true,
            triggers: &[on(Event::Rezzed, Effect::AddAdvancement(1))],
            ..repeated_end(|p| p.advancement() as usize)
        },
    ),
    (
        "next_diamond",
        &Definition {
            ice: Some(Ice {
                rez_adjustment: Some(|p| -p.rezzed_subtype("next")),
                ..ice(&[CORE, CORE, Trash(TrashTarget::INSTALLED)])
            }),
            ..Definition::EMPTY
        },
    ),
];
