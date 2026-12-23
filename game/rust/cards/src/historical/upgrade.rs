use crate::behavior::{Branch, Choice, Count, Damage, Decision, Label as Answer, Prompt, when};
use crate::eligibility::Timing;
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};

const AT_ICE: Timing = Timing {
    smart_rez: Some(|w| w.at_server && w.name == "approach-ice"),
    ..Timing::DEFAULT
};

pub(crate) const EXPERIENTIAL_DATA: Definition = Definition {
    timing: AT_ICE,
    modifiers: &[Modifier::IceStrengthHere(1)],
    ..Definition::EMPTY
};

pub(crate) const RUTHERFORD_GRID: Definition = Definition {
    timing: Timing {
        smart_rez: Some(|w| w.at_server && matches!(w.name, "approach-ice" | "approach-server")),
        ..Timing::DEFAULT
    },
    modifiers: &[Modifier::TraceStrengthHere(2)],
    ..Definition::EMPTY
};

pub(crate) const THREATENED: Timing = Timing {
    smart_rez: Some(|w| w.at_server && w.name == "approach-server"),
    ..Timing::DEFAULT
};

const ACCESS_TRACE: Definition = Definition {
    modifiers: &[Modifier::RevealFromRd],
    triggers: &[on(
        Event::AccessedOutsideArchives,
        Effect::Trace(Bid::ABILITY),
    )],
    ..Definition::EMPTY
};

const SUCCESS_TRACE: Definition = Definition {
    timing: THREATENED,
    triggers: &[on(Event::SuccessfulRun, Effect::Trace(Bid::ABILITY))],
    ..Definition::EMPTY
};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "crisium_grid",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::SuppressSuccess],
            ..Definition::EMPTY
        },
    ),
    (
        "calibration_testing",
        &Definition {
            modifiers: &[Modifier::RemoteOnly],
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                trash: true,
                targets: crate::orders::LocalCards::OtherRoot,
                cost: 0,
                counters: |_| 1,
                prompt: "Place 1 advancement counter",
            }),
            abilities: &[action(
                Cost::TrashAfterSelection,
                &[order(Orders::AdvanceLocal)],
                |_| Offer {
                    label: Label::Custom(Key("Advance")),
                    ..Offer::new(Key("Place 1 advancement counter"))
                },
            )
            .requires(Requirement::OtherRoot { advanceable: false })],
            ..Definition::EMPTY
        },
    ),
    (
        "traffic_analyzer",
        &Definition {
            triggers: &[on(Event::IceRezzedHere, Effect::Trace(Bid::ABILITY))],
            trace: Some(&Trace::new(2, Number("Gain {0}₡", 1), &[Effect::Gain(1)])),
            ..Definition::EMPTY
        },
    ),
    (
        "forced_connection",
        &Definition {
            trace: Some(&Trace::new(3, Key("Take 2 tags"), &[Effect::Tag(2)])),
            ..ACCESS_TRACE
        },
    ),
    (
        "intake",
        &Definition {
            trace: Some(&Trace::new(
                4,
                Key("Return an installed card to the grip"),
                &[selection(Selection::Installed { margin: 0 })],
            )),
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                eligible: |t| {
                    t.faceup
                        && (t.card.kind == trace7_catalog::Kind::Program
                            || t.card.has_subtype("virtual"))
                },
                ..crate::selection::Target::RETURN_TO_GRIP
            })),
            ..ACCESS_TRACE
        },
    ),
    (
        "tempus",
        &Definition {
            trace: Some(&Trace::new(
                3,
                Key("Do 1 core damage"),
                &[Effect::Resolve(Event::Activated)],
            )),
            triggers: &[
                on(Event::AccessedOutsideArchives, Effect::Trace(Bid::ABILITY)),
                when(Event::Activated, |ctx| {
                    if ctx.stats.runner_clicks < 2 {
                        return Decision::Apply(|g| g.damage(1, Damage::Core));
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Source,
                        yes: Branch::new(Answer::Choice(Number("Lose {0} clicks", 2)), |_| Ok(()))
                            .paying(crate::behavior::Price {
                                credits: 0,
                                clicks: 2,
                            }),
                        no: Branch::new(Answer::Choice(Key("Suffer 1 core damage")), |g| {
                            g.damage(1, Damage::Core)
                        }),
                    })
                }),
            ],
            ..ACCESS_TRACE
        },
    ),
    (
        "drone_screen",
        &Definition {
            reactions: &[Reaction::when(Event::RunStarted, |f| f.tagged())],
            triggers: &[on(Event::RunStarted, Effect::Trace(Bid::ABILITY))],
            trace: Some(&Trace::new(
                3,
                Number("{0} meat damage", 1),
                &[Effect::Damage(Damage::Meat, 1)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "fractal_threat_matrix",
        &Definition {
            triggers: &[on(Event::FullBreakHere, Effect::TrashStack(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "manta_grid",
        &Definition {
            timing: THREATENED,
            reactions: &[Reaction::when(Event::SuccessfulRunEndedHere, |f| {
                f.runner_clicks() == 0 || f.runner_credits() < 6
            })],
            triggers: &[when(Event::SuccessfulRunEndedHere, |_| {
                Decision::Apply(|g| g.change_next_clicks(1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "bio_vault",
        &Definition {
            advanceable: true,
            modifiers: &[Modifier::RemoteOnly],
            abilities: &[action(
                Cost::TrashAndAdvance(2),
                &[Effect::Corp(CorpEffect::EndRun)],
                |_| Offer::new(Key("End the run")),
            )
            .requires(Requirement::DuringRun)],
            ..Definition::EMPTY
        },
    ),
    (
        "georgia_emelyov",
        &Definition {
            triggers: &[on(
                Event::FailedRunEndedHere,
                Effect::Damage(Damage::Net, 1),
            )],
            abilities: &[action(
                Cost::Pay(2),
                &[order(Orders::Move { optional: false })],
                |_| Offer {
                    cost: Some(Number("Pay {0}₡", 2)),
                    ..Offer::new(Key("Move"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "panic_button",
        &Definition {
            modifiers: &[Modifier::HqOnly],
            timing: Timing {
                smart_stop: THREATENED.smart_rez,
                ..THREATENED
            },
            abilities: &[action(Cost::Pay(1), &[Effect::Draw(1)], |_| Offer {
                cost: Some(Number("Pay {0}₡", 1)),
                ..Offer::new(Key("Draw 1 card"))
            })
            .requires(Requirement::DuringLocalRun)],
            ..Definition::EMPTY
        },
    ),
    (
        "prisec",
        &Definition {
            triggers: &[when(Event::AccessedInstalled, |_| {
                crate::behavior::paid_trigger(Side::Corp, 2, |g| {
                    g.queue(&[Effect::Tag(1), Effect::Damage(Damage::Meat, 1)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ash_2x3zb9cy",
        &Definition {
            trace: Some(&Trace::new(
                4,
                Source("Access only {0}"),
                &[Effect::AccessOnlySource],
            )),
            ..SUCCESS_TRACE
        },
    ),
    (
        "bernice_mai",
        &Definition {
            trace: Some(&Trace {
                failure: &[Effect::TrashSelf],
                ..Trace::new(5, Number("Give {0} tag", 1), &[Effect::Tag(1)])
            }),
            ..SUCCESS_TRACE
        },
    ),
    (
        "cyberdex_virus_suite",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Purge virus counters?")),
                    yes: Branch::new(Answer::Optional, |g| {
                        g.queue(&[Effect::Corp(CorpEffect::Purge)])
                    }),
                    no: Branch::new(Answer::Optional, |_| Ok(())),
                })
            })],
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[Effect::Corp(CorpEffect::Purge)],
                |_| Offer {
                    badge: Badge::Verb(Key("Purge")),
                    ..Offer::new(Key("Purge virus counters"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "red_herrings",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::StealCreditsHere(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "strongbox",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::StealClicksHere(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "ben_musashi",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::StealNetHere(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "expo_grid",
        &Definition {
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if g.count(Count::RezzedAssetsHere) > 0 {
                        g.gain(Side::Corp, 1)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hokusai_grid",
        &Definition {
            timing: THREATENED,
            triggers: &[on(Event::SuccessfulRun, Effect::Damage(Damage::Net, 1))],
            ..Definition::EMPTY
        },
    ),
    (
        "product_placement",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(Event::AccessedOutsideArchives, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "akitaro_watanabe",
        &Definition {
            timing: Timing {
                smart_rez: Some(|w| {
                    w.at_server && w.name == "approach-ice" && w.approached.is_none()
                }),
                ..Timing::DEFAULT
            },
            modifiers: &[Modifier::IceRezDiscountHere(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "breaker_bay_grid",
        &Definition {
            modifiers: &[Modifier::RootRezDiscountHere(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "underway_grid",
        &Definition {
            timing: AT_ICE,
            modifiers: &[Modifier::NoBypassHere, Modifier::NoExposeHere],
            ..Definition::EMPTY
        },
    ),
    (
        "oaktown_grid",
        &Definition {
            timing: THREATENED,
            modifiers: &[Modifier::RootTrashCostHere(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "sansan_city_grid",
        &Definition {
            modifiers: &[Modifier::AdvancementHere(-1)],
            ..Definition::EMPTY
        },
    ),
    (
        "research_station",
        &Definition {
            modifiers: &[Modifier::HqOnly, Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    ("experiential_data", &EXPERIENTIAL_DATA),
    ("rutherford_grid", &RUTHERFORD_GRID),
];
