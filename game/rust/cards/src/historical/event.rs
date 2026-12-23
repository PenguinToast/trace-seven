use crate::behavior::{
    Branch, Choice, Count, Damage, Decision, Label as Answer, Price, Prompt, when,
};
use crate::selection::{GripInstall, ToGrip};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "deep_data_mining",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::UnusedMemory(4),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mars_for_martians",
        &Definition {
            requires: &[Condition::FirstAction],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    let n = g.count(Count::InstalledResourceSubtype("clan"));
                    g.queue(&[Effect::Draw(n as u8), Effect::GainPerTag])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "high_stakes_job",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            play: &[Effect::StartRun(Run {
                target: Target::WithUnrezzedIce,
                gain_after_success: 12,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "inside_job",
        &Definition {
            run_notes: crate::RunNotes {
                automatic: Some(crate::run::BypassAt::FirstEncounter),
                ..crate::RunNotes::CHOOSE
            },
            play: &[Effect::StartRun(Run::ANY)],
            ..Definition::EMPTY
        },
    ),
    (
        "spear_phishing",
        &Definition {
            run_notes: crate::RunNotes {
                automatic: Some(crate::run::BypassAt::Innermost),
                ..crate::RunNotes::CHOOSE
            },
            play: &[Effect::StartRun(Run::ANY)],
            ..Definition::EMPTY
        },
    ),
    (
        "showing_off",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                extra_access: AccessCount::Bottom,
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ive_had_worse",
        &Definition {
            play: &[Effect::Draw(3)],
            triggers: &[on(Event::NetOrMeatDamageTrash, Effect::Draw(3))],
            ..Definition::EMPTY
        },
    ),
    (
        "data_breach",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                follow_up: Some(crate::FollowUp::RepeatRd { gain: 0 }),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "mobius",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                follow_up: Some(crate::FollowUp::RepeatRd { gain: 4 }),
                ..Run::ANY
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "amped_up",
        &Definition {
            play: &[Effect::GainClicks(3), Effect::DamageCost(Damage::Core, 1)],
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
        "career_fair",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::DiscountInstall {
                review_target: false,
                cards: GripInstall::Resources,
                amount: 3,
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
        "deja_vu",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Heap { first_virus: None })],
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
        "express_delivery",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Top { count: 4, max: 1 })],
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
        "levy_ar_lab_access",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::ShuffleHandAndDiscard),
                on(Event::Played, Effect::Draw(5)),
                when(Event::Played, |_| Decision::Apply(|g| g.remove_from_game())),
            ],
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
        "modded",
        &Definition {
            play: &[Effect::Runner(RunnerEffect::DiscountInstall {
                review_target: false,
                cards: GripInstall::Equipment,
                amount: 3,
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "networking",
        &Definition {
            triggers: &[
                on(
                    Event::Played,
                    Effect::Runner(RunnerEffect::Response(Response::RemoveTags(1))),
                ),
                when(Event::Played, |_| {
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key("Return a card to the grip")),
                        yes: Branch::new(Answer::AnswerWith(Number("{0}₡", 1)), |g| {
                            g.return_to_hand()
                        })
                        .paying(Price::credits(1)),
                        no: Branch::new(Answer::Answer, |_| Ok(())),
                    })
                }),
            ],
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
        "special_order",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Breaker)],
            ..Definition::EMPTY
        },
    ),
    (
        "stimhack",
        &Definition {
            play: &[Effect::StartRun(Run {
                credits: 9,
                ..Run::ANY
            })],
            triggers: &[on(Event::OwnRunEnded, Effect::DamageCost(Damage::Core, 1))],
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
        "uninstall",
        &Definition {
            play: &[Effect::ToGrip(ToGrip::Installed {
                max: 1,
                optional: false,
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
