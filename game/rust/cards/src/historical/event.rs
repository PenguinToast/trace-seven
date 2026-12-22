use crate::behavior::{Count, Damage, Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "amped_up",
        &Definition {
            play: &[Effect::GainClicks(3), Effect::Damage(Damage::Core, 1)],
            ..Definition::EMPTY
        },
    ),
    (
        "black_hat",
        &Definition {
            trace: Some(&crate::trace::Trace {
                failure: &[Effect::ExtraCentralAccess(2)],
                ..crate::trace::Trace::new(4, Key("Prevent"), &[])
            }),
            play: &[Effect::Trace(crate::trace::Bid::ABILITY)],
            ..Definition::EMPTY
        },
    ),
    (
        "build_script",
        &Definition {
            play: &[Effect::Gain(1), Effect::Draw(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "calling_in_favors",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Runner, g.count(Count::Connections)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "day_job",
        &Definition {
            extra_play_clicks: 3,
            ai: &[Hint::credits(10)],
            play: &[Effect::Gain(10)],
            ..Definition::EMPTY
        },
    ),
    (
        "diesel",
        &Definition {
            play: &[Effect::Draw(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "dirty_laundry",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                gain_after_success: 5,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "early_bird",
        &Definition {
            requires: &[Condition::FirstAction],
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::GainClicks(1), Effect::StartRun(Run::ANY)],
            ..Definition::EMPTY
        },
    ),
    (
        "easy_mark",
        &Definition {
            ai: &[Hint::credits(3)],
            play: &[Effect::Gain(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "exclusive_party",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::Draw(1)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, g.count(Count::CopiesInHeap)))
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "fisk_investment_seminar",
        &Definition {
            requires: &[Condition::FirstAction],
            play: &[Effect::DrawTogether(3)],
            ..Definition::EMPTY
        },
    ),
    (
        "game_day",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let n =
                        (g.count(Count::GripLimit) as usize).saturating_sub(g.context().stats.grip);
                    g.queue(&[Effect::Draw(u8::try_from(n).map_err(|_| "Draw limit")?)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "guinea_pig",
        &Definition {
            play: &[Effect::TrashHand, Effect::Gain(10)],
            ..Definition::EMPTY
        },
    ),
    (
        "hot_pursuit",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            triggers: &[
                on(Event::OwnRunSuccessful, Effect::Gain(9)),
                on(Event::OwnRunSuccessful, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "legwork",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                extra_access: AccessCount::Extra(2),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "lucky_find",
        &Definition {
            ai: &[Hint::credits(9)],
            play: &[Effect::Gain(9)],
            ..Definition::EMPTY
        },
    ),
    (
        "notoriety",
        &Definition {
            requires: &[Condition::AllCentrals],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Runner, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "paper_tripping",
        &Definition {
            requires: &[Condition::FirstAction],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.remove_tags(g.context().stats.tags))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "power_nap",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.gain(Side::Runner, 2 + g.count(Count::DoublesInHeap)))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "process_automation",
        &Definition {
            play: &[Effect::Gain(2), Effect::Draw(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "quality_time",
        &Definition {
            play: &[Effect::Draw(5)],
            ..Definition::EMPTY
        },
    ),
    (
        "the_makers_eye",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::Extra(2),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "windfall",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let Some(print) = g.shuffle_and_top(Side::Runner) else {
                        return Ok(());
                    };
                    let value = match print.card().kind {
                        trace7_catalog::Kind::Event => 0,
                        _ => print.card().cost.unwrap_or_default(),
                    };
                    g.queue(&[Effect::TrashTop, Effect::Gain(value)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
];
