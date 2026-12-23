use crate::behavior::{Count, Decision, when};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "scrounge",
        &Definition {
            heap_install: Some(&crate::ability::HeapInstall {
                discount: 0,
                prompt: "Choose a card to install",
                trade_hint: None,
            }),
            play: &[
                Effect::Runner(RunnerEffect::InstallProgramFromHeap),
                Effect::RunnerPile(crate::selection::RunnerPile::BottomProgram),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "clean_getaway",
        &Definition {
            run_notes: crate::RunNotes::CHOOSE,
            reactions: &[Reaction::fixed(Event::SuccessfulRun)],
            play: &[Effect::StartRun(Run::ANY)],
            triggers: &[on(Event::SuccessfulRun, Effect::Gain(6))],
            ..Definition::EMPTY
        },
    ),
    (
        "maintenance_access",
        &Definition {
            play: &[ARCHIVES],
            run_notes: crate::RunNotes {
                redirect: Some(&crate::Redirect::Forced {
                    from: crate::Central::Archives,
                    to: crate::Central::Hq,
                }),
                ..crate::RunNotes::STANDARD
            },
            ..Definition::EMPTY
        },
    ),
    (
        "ritual",
        &Definition {
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.queue(&[Effect::Draw(g.count(Count::RunnerClicks) as u8)]))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "transfer_of_wealth",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            triggers: &[when(Event::OwnRunSuccessful, |_| {
                Decision::Apply(|g| {
                    let loss = g.lose_credits(Side::Corp, 3);
                    g.queue(&[Effect::Tag(1), Effect::Gain(2 * loss)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
];

const ARCHIVES: Effect = Effect::StartRun(Run {
    target: Target::Archives,
    ..Run::ANY
});
