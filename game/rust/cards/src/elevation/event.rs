use crate::behavior::{
    Branch, Choice, Count, Decision, Detail, Label as Answer, ModeTerms, Prompt, when,
};
use crate::shared::prelude::*;

const RITUAL_DRAW: Count = Count::RunnerClicks;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "shred",
        &Definition {
            play: &[Effect::StartRun(Run::ANY)],
            reactions: &[Reaction {
                quote: Some(|g| {
                    use crate::reactions::Quote;
                    let n = g.attacked_root_size();
                    if n == 0 {
                        return Quote::text("Empty root. The Corp can end the run for free.");
                    }
                    if n > g.hq_size() {
                        return Quote::text("Too few HQ cards for the Corp to pay. Keep running.");
                    }
                    let key = if n == 1 {
                        "To end the run, Corp must reveal and trash {0} random card from HQ."
                    } else {
                        "To end the run, Corp must reveal and trash {0} random cards from HQ."
                    };
                    Quote {
                        parts: smallvec::smallvec![Number(key, n as i32)],
                        income: None,
                        review: None,
                    }
                }),
                ..Reaction::when(Event::WouldEndRun, |g| g.own_run() && !g.attempted_stop())
            }],
            triggers: &[when(Event::WouldEndRun, |ctx| {
                use crate::ability::Text::Nested;
                let Ok(n) = u16::try_from(ctx.attacked_root_size) else {
                    return Decision::Apply(|g| g.prevent_run_end());
                };
                let (prompt, pay) = if n == 0 {
                    (
                        Prompt::Message(Source(
                            "The root is empty. {0} costs you no HQ cards. Let the run end?",
                        )),
                        Key("Let the run end"),
                    )
                } else {
                    let unit = if n == 1 {
                        "{0} random HQ card"
                    } else {
                        "{0} random HQ cards"
                    };
                    (
                        Prompt::MessageAndSource(
                            "Reveal and trash {0} to get past {1}? That’s one card for each in the root.",
                            Number(unit, n.into()),
                        ),
                        Nested("Reveal and trash {0}", unit, Some(n.into())),
                    )
                };
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt,
                    yes: Branch::new(Answer::AnswerWith(pay), |_| Ok(()))
                        .revealing_and_trashing_hq(n),
                    no: Branch::new(Answer::AnswerWith(Key("Let the run continue")), |g| {
                        g.prevent_run_end()
                    }),
                })
            })],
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
            ai: &[crate::ai::Hint::ClearOrDraw { tags: 2, cards: 4 }],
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
                            label: Key(if ctx.stats.removable_tags == 0 {
                                "Remove tags · no tags"
                            } else {
                                "Remove up to 2 tags"
                            }),
                            terms: if ctx.stats.removable_tags > 0 {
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
            ai: &[crate::ai::Hint::DrawBy(RITUAL_DRAW)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.queue(&[Effect::Draw(g.count(RITUAL_DRAW) as u8)]))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "transfer_of_wealth",
        &Definition {
            ai: &[crate::ai::Hint::SuccessTransfer {
                maximum: 3,
                multiplier: 2,
                tags: 1,
            }],
            play: &[Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            })],
            triggers: &[when(Event::OwnTargetSuccessful, |_| {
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
