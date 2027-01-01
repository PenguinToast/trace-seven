use crate::behavior::Immediate;
use crate::shared::prelude::*;

macro_rules! dividends {
    ($amount:literal, $benefit:expr) => {
        &Definition {
            decline_window: Some(crate::reactions::Decline::Copies(Event::DiscardEnded)),
            modifiers: &[Modifier::AgendaPerExcess {
                rate: $amount,
                threshold: None,
            }],
            reactions: &[
                Reaction::excess_placement(),
                Reaction::optional(Event::DiscardEnded, |g| {
                    g.agenda_counter_income()
                        || match $benefit {
                            Dividend::InstallFromArchives => {
                                g.facedown_archive() || g.visible_archive_install()
                            }
                            Dividend::Advance(_) => g.has_installed_card(),
                            // Shuffling can matter even when the search finds nothing.
                            Dividend::FindCard | Dividend::FindOperation => true,
                        }
                })
                .decline_when_unavailable(),
            ],
            triggers: &[
                crate::behavior::when(Event::Scored, |_| {
                    crate::behavior::Decision::Apply(|g| g.set_excess_counters())
                }),
                crate::Trigger::question(Event::DiscardEnded, CorpEffect::SpendDividend($benefit)),
            ],
            ..Definition::EMPTY
        }
    };
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "proprionegation",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| {
                    w.paid == PaidWindow::ApproachServer
                        || (w.paid == PaidWindow::Initiation && w.server != Some("archives"))
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[crate::Trigger::agenda_counters::<1>(Side::Corp)],
            abilities: &[action(
                Cost::Agenda(1),
                &[Effect::Corp(CorpEffect::RedirectArchives)],
                |_| Offer {
                    badge: Badge::Verb(Key("Move")),
                    cue: Some("move"),
                    ..Offer::new(Key("Move the run to the outermost position of Archives"))
                },
            )
            .requires(Requirement::RedirectOutermost(crate::Central::Archives))],
            ..Definition::EMPTY
        },
    ),
    (
        "aggressive_trendsetting",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Extra click",
                crate::limits::Usage::InstalledCorpCardTrashedByRunner,
            )
            .on_opponent_turn()],
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            triggers: &[crate::behavior::when(
                Event::FirstInstalledCorpTrash,
                |ctx| {
                    use crate::behavior::{Branch, Choice, Decision, Label, Price, Prompt};
                    if ctx.stats.runner_clicks == 0 {
                        return Decision::Apply(|g| g.change_next_clicks(1));
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key(
                            "Spend a click to deny the Corp an extra click?",
                        )),
                        yes: Branch::pass(Label::Answer).paying(Price {
                            credits: 0,
                            clicks: 1,
                            power: 0,
                        }),
                        no: Branch::immediate(Label::Answer, Immediate::NextClicks(1)),
                    })
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "next_big_thing",
        &Definition {
            scoring: Some(&crate::behavior::Scoring {
                active: |_, n| n > 0,
                abilities: crate::behavior::AgendaAbilities::AlsoInRunnerScore,
                ..crate::behavior::Scoring::DEFAULT
            }),
            triggers: &[
                crate::Trigger::agenda_counters::<1>(Side::Corp),
                crate::Trigger::agenda_counters::<1>(Side::Runner),
            ],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[
                    Effect::Draw(4),
                    Effect::Corp(CorpEffect::ShuffleUpToFromHand(None)),
                ],
                |_| Offer {
                    detail: Some(Key("Shuffle any number of cards from HQ into R&D.")),
                    cue: Some("draw"),
                    badge: Badge::Verb(Number("Draw {0}", 4)),
                    ..Offer::new(Number("Draw {0} cards", 4))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    ("embedded_reporting", dividends!(2, Dividend::FindOperation)),
    (
        "greenmail",
        &Definition {
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            reactions: &[Reaction::score_credits::<2>()],
            triggers: &[
                on(Event::Scored, Effect::Gain(2)),
                on(Event::Forfeited, Effect::Gain(4)),
            ],
            ..Definition::EMPTY
        },
    ),
    ("off_the_books", dividends!(1, Dividend::FindCard)),
    (
        "project_ingatan",
        dividends!(1, Dividend::InstallFromArchives),
    ),
    ("sericulture_expansion", dividends!(1, Dividend::Advance(2))),
];
