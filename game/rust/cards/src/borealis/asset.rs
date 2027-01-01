use crate::ability::Text;
use crate::behavior::{
    Branch, Choice, Context, Damage, Decision, Detail, Label, ModeTerms, Prompt, Victory, when,
};
use crate::campaigns::{income, public_question};
use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};
use crate::reactions::Quote;
use crate::shared::prelude::*;

const REAPER_DAMAGE: u8 = 2;
const TRASH_FOR_NET: crate::TurnQuestion = crate::TurnQuestion::TrashForNetDamage(REAPER_DAMAGE);
const BLADDERWORT_INCOME: i16 = 1;
const DAMAGE_THRESHOLD: i16 = 4;

const fn grip_choice(event: Event) -> crate::reactions::Reaction {
    Reaction::optional(event, |facts| facts.grip_size() > 0)
        .quoted(|_| Quote::text("You may reveal the grip and trash 1 card."))
}
pub(crate) const CARDS: crate::Definitions = &[
    (
        "moon_pool",
        &Definition {
            batch: Some(|step| {
                use crate::{batches::Plan, orders::Batch};
                match step {
                    Batch::TrashHq { .. } => Plan {
                        hint: Some(Text::Key(
                            "Next, shuffle up to 2 facedown cards from Archives into R&D. Each agenda revealed lets you place 1 advancement counter.",
                        )),
                        ..Plan::DEFAULT
                    },
                    Batch::RevealFacedownAndShuffle(_) => Plan {
                        prompt: Some(Text::Key("Reveal up to 2 facedown cards from Archives")),
                        hint: Some(Text::Key(
                            "Shuffle them into R&D. For each agenda you reveal, you may place 1 advancement counter.",
                        )),
                        after: |result, _| {
                            let total = u8::try_from(
                                result
                                    .targets
                                    .iter()
                                    .filter(|p| p.id.card().kind == trace7_catalog::Kind::Agenda)
                                    .count(),
                            )
                            .map_err(|_| "Too many agendas")?;
                            Ok((total > 0)
                                .then_some(Effect::Corp(CorpEffect::SelectCards(
                                    crate::Selection::AwardAdvancement {
                                        total,
                                        remaining: total,
                                    },
                                )))
                                .into_iter()
                                .collect())
                        },
                        ..Plan::DEFAULT
                    },
                    _ => Plan::DEFAULT,
                }
            }),
            timing: Timing {
                smart_rez: Some(|w| {
                    w.paid == PaidWindow::ApproachServer
                        && match w.server {
                            Some("hq") => true,
                            Some("archives") => w.runner.facedown_in_archives(),
                            Some("rd") => w.hq > 0 || w.runner.facedown_in_archives(),
                            _ => false,
                        }
                }),
                smart_stop: Some(|w| {
                    (w.paid == PaidWindow::Start && (w.rd == 0 || w.early_advance))
                        || (w.paid == PaidWindow::ApproachServer
                            && (w.at_server || matches!(w.server, Some("hq" | "rd" | "archives"))))
                }),
                ..Timing::DEFAULT
            },
            abilities: &[action(
                Cost::RemoveSelf,
                &[
                    Effect::Corp(CorpEffect::Batch(crate::orders::Batch::TrashHq {
                        max: Some(2),
                        purpose: true,
                    })),
                    Effect::Corp(CorpEffect::Batch(
                        crate::orders::Batch::RevealFacedownAndShuffle(2),
                    )),
                ],
                |_| Offer {
                    cue: Some("remove"),
                    badge: Badge::Verb(Key("Remove")),
                    detail: Some(Number(
                        "Reveal and shuffle up to {0} facedown cards from Archives into R&D. You may place 1 advancement counter per agenda.",
                        2,
                    )),
                    ..Offer::new(Number("Trash up to {0} cards from HQ", 2))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "vera_ivanovna_shuyskaya",
        &Definition {
            timing: Timing {
                before_steal: true,
                smart_rez: Some(|w| w.may_steal && w.grip > 0),
                ..Timing::DEFAULT
            },
            reactions: &[
                grip_choice(Event::AgendaScored),
                grip_choice(Event::AgendaStolen),
            ],
            triggers: &[
                on(Event::AgendaScored, selection(Selection::RevealGrip)),
                on(Event::AgendaStolen, selection(Selection::RevealGrip)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "trieste_model_bioroids",
        &Definition {
            modifiers: &[Modifier::PreventBreakMarked],
            timing: Timing {
                encounter_rez: Some(crate::eligibility::EncounterRez::Remote(|ice| {
                    ice.rezzed && (ice.has_subtype)("bioroid")
                })),
                smart_rez: Some(|w| {
                    w.paid == PaidWindow::ApproachIce
                        && w.approached
                            .is_some_and(|id| id.card().has_subtype("bioroid"))
                }),
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::Rezzed,
                selection(Selection::Installed { margin: 0 }),
            )],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Choose a rezzed bioroid",
                purpose: crate::selection::PickPurpose::Unspecified,
                owner: Some(Side::Corp),
                destination: crate::selection::Destination::MarkWhileRezzed {
                    ice_subtype: Some("bioroid"),
                },
                ..crate::selection::Target::trash(|c| {
                    c.rezzed && c.card.kind == trace7_catalog::Kind::Ice
                })
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "svyatogor_excavator",
        &Definition {
            triggers: &[crate::Trigger::question(
                Event::TurnStarted,
                CorpEffect::SelectCards(Selection::Installed { margin: 0 }),
            )],
            reactions: &[Reaction::optional(Event::TurnStarted, |g| g.has_target())],
            order_rule: Some(&crate::orders::Rule::Target(crate::selection::Target {
                prompt: "Trash another card for {0} credits?",
                owner: Some(Side::Corp),
                optional: true,
                destination: crate::selection::Destination::TrashForQuoted(3),
                ..crate::selection::Target::trash(|q| !q.source)
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "gaslight",
        &Definition {
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                crate::TurnQuestion::TrashForOperation,
                |_| {
                    public_question(
                        Source("Trash {0} to search for an operation?"),
                        Branch::steps(
                            Label::Answer,
                            const { &[Effect::TrashSelf, selection(Selection::SearchMatching)] },
                        ),
                    )
                },
            )],
            order_rule: Some(&crate::orders::Rule::FindAndReveal {
                shuffle_only: true,
                prompt: "Reveal an operation",
                eligible: |c| c.kind == trace7_catalog::Kind::Operation,
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "superdeep_borehole",
        &Definition {
            triggers: &[
                when(Event::Rezzed, |_| {
                    Decision::Apply(|g| g.change_bad_publicity_counters(6, None))
                }),
                on(Event::TurnStarted, Effect::BadPublicity(1)),
                when(Event::TurnStarted, |_| {
                    Decision::Apply(|g| {
                        g.change_bad_publicity_counters(
                            -1,
                            Some(|_, remaining| {
                                Ok((remaining == 0).then_some(Victory {
                                    winner: Side::Corp,
                                    reason: "superdeep_borehole",
                                }))
                            }),
                        )
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "dr_vientiane_keeling",
        &Definition {
            timing: Timing {
                smart_rez: Some(|w| {
                    w.paid == PaidWindow::Response
                        && w.active == Side::Runner
                        && w.runner_clicks == 0
                        && w.runner.grip_at_limit()
                }),
                ..Timing::DEFAULT
            },
            modifiers: &[Modifier::MaxRunnerHandPerPower(-1)],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            triggers: &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::ChangePower(1))),
                on(Event::TurnStarted, Effect::Corp(CorpEffect::ChangePower(1))),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "hostile_architecture",
        &Definition {
            ai: &[crate::ai::Hint::GlobalThreat],
            turn_limits: &[TurnLimit::new(
                "Meat damage",
                Usage::InstalledCorpCardTrashedByRunner,
            )],
            timing: Timing {
                smart_rez: Some(|w| {
                    w.paid == PaidWindow::ApproachServer && w.runner.can_trash_first_corp_card()
                }),
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::FirstInstalledCorpTrash,
                Effect::Damage(Damage::Meat, 2),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "bladderwort",
        &Definition {
            timing: Timing {
                threatens_start: Some(|w| w.corp_credits < DAMAGE_THRESHOLD),
                ..Timing::DEFAULT
            },
            triggers: &[crate::economy::start::Payout::Fixed {
                credits: BLADDERWORT_INCOME,
                after: |g, before| {
                    if before < DAMAGE_THRESHOLD {
                        g.damage(1, Damage::Net)?;
                    }
                    Ok(())
                },
            }
            .trigger()],
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                (g.corp_credits() >= DAMAGE_THRESHOLD).then_some(OrderHint::FIXED)
            })
            .quoted(|g| {
                let short = DAMAGE_THRESHOLD - g.corp_credits();
                let note = if short > 0 {
                    Text::Nested(
                        "Gain 1₡. {0}",
                        "1 net damage if resolved now. Gaining {0}₡ first stops the damage.",
                        Some(short.into()),
                    )
                } else {
                    Text::Nested("Gain 1₡. {0}", "No damage above 4₡.", None)
                };
                Quote {
                    parts: smallvec::smallvec![note],
                    income: (short <= 0).then_some(BLADDERWORT_INCOME),
                    review: None,
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reaper_function",
        &Definition {
            timing: Timing {
                threatens_start: Some(|_| true),
                ..Timing::DEFAULT
            },
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                TRASH_FOR_NET,
                |_| {
                    let hit = TRASH_FOR_NET.trash_damage(0).expect("fixed net damage");
                    public_question(
                        Number("Trash to do {0} net damage?", REAPER_DAMAGE.into()),
                        Branch::resolved_steps(Label::Answer, [Effect::TrashSelf, hit]),
                    )
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "refuge_campaign",
        &Definition {
            ai: &[Hint::DeferredIncome],
            triggers: &[on(Event::TurnStarted, Effect::Gain(2))],
            reactions: &[Reaction::fixed(Event::TurnStarted).quoted(|_| income(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "ubiquitous_vig",
        &Definition {
            timing: crate::eligibility::Timing {
                uses_advancement_at_start: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            advanceable: true,
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    let count =
                        i16::try_from(g.context().advancement).map_err(|_| "Advancement limit")?;
                    g.gain(Side::Corp, count)
                })
            })],
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                (!g.pending_advancement()).then_some(crate::reactions::Hint::FIXED)
            })
            .quoted(|g| {
                let amount = g.advancement();
                if g.pending_advancement() {
                    Quote {
                        parts: smallvec::smallvec![Text::Number(
                            "Gain {0}₡ now. Each advancement on this card is worth 1₡.",
                            amount.into()
                        )],
                        income: None,
                        review: None,
                    }
                } else {
                    income(amount)
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "chekist_scion",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::AccessedInstalled, |_| {
                Decision::Apply(|game| {
                    let count =
                        u16::try_from(game.context().advancement + 1).map_err(|_| "Tag limit")?;
                    game.tag(count)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "drago_ivanov",
        &Definition {
            ai: &[crate::ai::Hint::GlobalThreat],
            advanceable: true,
            timing: Timing {
                smart_stop: Some(|_| false),
                ..Timing::DEFAULT
            },
            abilities: &[action(Cost::Advancement(2), &[Effect::Tag(1)], |_| Offer {
                badge: Badge::Verb(Key("Tag")),
                cue: Some("tag"),
                ..Offer::new(Number("Give {0} tag", 1))
            })
            .requires(Requirement::OwnTurn)],
            ..Definition::EMPTY
        },
    ),
    (
        "nightmare_archive",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, nightmare_archive)],
            ..Definition::EMPTY
        },
    ),
];

fn nightmare_archive(_: &Context) -> Decision {
    use crate::combat::Impact;
    Decision::Choose(Choice {
        side: Side::Runner,
        prompt: Prompt::Source,
        yes: Branch::impact(
            crate::behavior::BranchChoice::Mode {
                id: "score",
                label: Key("Add to score area · −1 point"),
                terms: Some(&ModeTerms {
                    effect: Key("Add to your score area"),
                    detail: Detail::Count("{n} agenda point", -1),
                    credit_gain: false,
                    damage: None,
                }),
            },
            Impact::AddToScore(Side::Runner, -1),
        ),
        no: Branch::remove_then(
            crate::behavior::BranchChoice::Mode {
                id: "damage",
                label: Key("Suffer 1 core damage"),
                terms: Some(&ModeTerms {
                    effect: Key("Suffer 1 core damage"),
                    detail: Detail::Text(Key("Remove from game")),
                    credit_gain: false,
                    damage: Some((Damage::Core, 1)),
                }),
            },
            crate::Removal::Cleanup,
            Impact::Damage(Damage::Core, 1),
        ),
    })
}
