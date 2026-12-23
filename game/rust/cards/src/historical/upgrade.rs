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

const SUCCESS_TRACE: Definition = Definition {
    timing: THREATENED,
    triggers: &[on(Event::SuccessfulRun, Effect::Trace(Bid::ABILITY))],
    ..Definition::EMPTY
};

pub(crate) const CARDS: crate::Definitions = &[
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
