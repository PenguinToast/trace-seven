use crate::behavior::{
    Branch, Choice, Count, Decision, Detail, Label as Answer, ModeTerms, Prompt, when,
};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "shred",
        &Definition {
            play: &[Effect::StartRun(Run::ANY)],
            run_notes: crate::RunNotes {
                first_stop_price: Some("First Corp stop"),
                ..crate::RunNotes::CHOOSE
            },
            ..Definition::EMPTY
        },
    ),
    (
        "illumination",
        &Definition {
            play: &[Effect::StartRun(Run {
                target: Target::Rd,
                ..Run::ANY
            })],
            triggers: &[on(
                Event::OwnTargetSuccessful,
                Effect::Runner(crate::RunnerEffect::DiscountInstall {
                    cards: crate::selection::GripInstall::UpTo(3),
                    amount: 1,
                    review_target: false,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "charm_offensive",
        &Definition {
            play: &[ARCHIVES],
            modifiers: &[Modifier::RememberArchivedCopies],
            triggers: &[on(
                Event::OwnRunEnded,
                Effect::RunnerPile(crate::selection::RunnerPile::TrashArchivedCopy),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "lie_low",
        &Definition {
            triggers: &[when(Event::Played, |ctx| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Choose one effect")),
                    yes: Branch::new(
                        Answer::Mode {
                            id: "draw",
                            label: Key("Draw 4 cards"),
                            terms: None,
                        },
                        |g| g.queue(&[Effect::Draw(4)]),
                    ),
                    no: Branch::new(
                        Answer::Mode {
                            id: "remove-tags",
                            label: Key(if ctx.stats.tags == 0 {
                                "Remove tags · no tags"
                            } else {
                                "Remove up to 2 tags"
                            }),
                            terms: if ctx.stats.tags > 0 {
                                None
                            } else {
                                Some(&ModeTerms {
                                    effect: Key("Remove up to 2 tags"),
                                    detail: Detail::Text(Key("No tags")),
                                    credit_gain: false,
                                    damage: None,
                                })
                            },
                        },
                        |g| g.queue(&[Effect::ChooseTags(crate::selection::TagOffer::Amount(2))]),
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "scrounge",
        &Definition {
            heap_install: Some(&crate::ability::HeapInstall {
                accepts: |id| id.card().kind == trace7_catalog::Kind::Program,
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
