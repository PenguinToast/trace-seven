use crate::behavior::{Branch, Choice, Count, Damage::Net, Decision, Label, Prompt, when};
use crate::ice::{
    ExtraRows, Hit, InstallFrom, Penalty, RowCount, Strength, Subroutine::*, Trash as TrashTarget,
    pay_end,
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
            OptionalInstall(InstallFrom::Hq),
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
