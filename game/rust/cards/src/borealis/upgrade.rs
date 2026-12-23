use crate::ability::Text::Nested;
use crate::behavior::{Branch, Choice, Damage, Decision, Label as Answer, Price, Prompt, when};
use crate::shared::prelude::*;

const GRID_COUNTERS: u8 = 2;

fn purge_window(w: &crate::eligibility::Window<'_>) -> bool {
    w.runner.purge_before(w.name)
}

fn access_damage(ctx: &crate::behavior::Context) -> Decision {
    if ctx.rezzed {
        Decision::Apply(|g| g.damage(1, Damage::Net))
    } else {
        Decision::Done
    }
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "zato_city_grid",
        &Definition {
            timing: crate::eligibility::Timing {
                before_approach: true,
                smart_rez: Some(|w| {
                    w.name == "approach-ice" && w.at_server && w.approached.is_some()
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::RemoteOnly],
            triggers: &[crate::on_subject(Event::EncounteredHere, |ice| {
                selection(Selection::FireAndTrash(ice))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "nanisivik_grid",
        &Definition {
            // For ordering only the presence of facedown cards matters. Their type stays private.
            reactions: &[Reaction::optional(Event::ServerReached, |f| {
                f.facedown_archive()
            })],
            triggers: &[on(
                Event::ServerReached,
                selection(Selection::RevealArchivedIce),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mavirus",
        &Definition {
            ai: &[crate::ai::Hint::RezzedAccessDamage {
                amount: 1,
                credits: 0,
            }],
            timing: crate::eligibility::Timing {
                smart_rez: Some(purge_window),
                smart_stop: Some(purge_window),
                purge_bluff: true,
                access_benefit: Some(crate::eligibility::AccessBenefit::Purge),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::RevealFromRd],
            abilities: &[action(
                Cost::TrashAndAdvance(0),
                &[Effect::Corp(CorpEffect::Purge)],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Purge virus counters"))
                },
            )],
            triggers: &[
                when(Event::Accessed, |ctx| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(if ctx.rezzed {
                            Source("Purge virus counters? {0} does 1 net damage either way.")
                        } else {
                            Key("Purge virus counters?")
                        }),
                        yes: Branch::new(Answer::PurposeChoice("purge", Key("Purge")), |g| {
                            g.queue(&[
                                Effect::Corp(CorpEffect::Purge),
                                Effect::Resolve(Event::Activated),
                            ])
                        }),
                        no: Branch::new(Answer::PurposeChoice("purge", Key("Decline")), |g| {
                            g.queue(&[Effect::Resolve(Event::Activated)])
                        }),
                    })
                }),
                when(Event::Activated, access_damage),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "vladisibirsk_city_grid",
        &Definition {
            advanceable: true,
            turn_limits: &[crate::limits::TurnLimit::new(
                "Move advancement counters",
                crate::limits::Usage::Source,
            )],
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                targets: crate::orders::LocalCards::AdvanceableRoot,
                cost: 0,
                counters: crate::orders::LocalAdvancement::Transfer(GRID_COUNTERS),
                prompt: "Move counters to another card",
            }),
            timing: crate::eligibility::Timing {
                after_discard_move: Some(2),
                smart_stop: Some(|w| match w.name {
                    "end-window" => w.active == Side::Runner,
                    "start-window" => w.active == Side::Corp && w.early_advance,
                    "approach-server" => w.at_server,
                    _ => false,
                }),
                smart_bluff: Some(|w| {
                    w.name == "end-window"
                        && w.active == Side::Runner
                        && w.advancement >= 2
                        && w.other_hidden_root
                        && !w.used
                }),
                smart_rez: Some(|w| {
                    w.name == "end-window"
                        && w.active == Side::Runner
                        && w.advancement >= 2
                        && (w.other_hidden_root || w.other_advanceable_root)
                        && !w.used
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            abilities: &[action(
                Cost::Advancement(GRID_COUNTERS),
                &[order(Orders::AdvanceLocal), Effect::MarkUsed],
                |_| Offer {
                    label: Label::Custom(Key("Move 2 advancement counters")),
                    badge: Badge::Verb(Key("Move")),
                    cost: Some(Number("Spend {0} advancement counters", 2)),
                    detail: Some(Nested(
                        "Once per turn · {0}",
                        "Choose another card you can advance in this server’s root.",
                        None,
                    )),
                    cue: Some("move"),
                    ..Offer::new(Number("Place {0} counters", 2))
                },
            )
            .once_by_effect()
            .requires(Requirement::OtherRoot { advanceable: true })],
            ..Definition::EMPTY
        },
    ),
    (
        "yakov_erikovich_avdakov",
        &Definition {
            reactions: &[Reaction::fixed(Event::InstalledCorpTrashHere)],
            triggers: &[on(Event::InstalledCorpTrashHere, Effect::Gain(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "mr_hendrik",
        &Definition {
            ai: &[crate::ai::Hint::AccessOrClicks { credits: 2 }],
            triggers: &[
                when(Event::AccessedInstalled, |ctx| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Nested(
                            "Pay 2₡ to do 1 core damage? {0}",
                            if ctx.stats.runner_clicks > 0 {
                                "The Runner can lose all remaining clicks to prevent it."
                            } else {
                                "The Runner has no clicks left."
                            },
                            None,
                        )),
                        yes: Branch::new(
                            Answer::PurposeChoice("optional", Number("Pay {0}₡", 2)),
                            |g| g.queue(&[Effect::Resolve(Event::Activated)]),
                        )
                        .paying(Price::credits(2)),
                        no: Branch::new(
                            Answer::PurposeChoice("optional", Key("Skip damage")),
                            |_| Ok(()),
                        ),
                    })
                }),
                when(Event::Activated, |ctx| {
                    let clicks = ctx.stats.runner_clicks;
                    if clicks == 0 {
                        return Decision::Apply(|g| g.damage(1, Damage::Core));
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(Key(
                            "Lose all remaining clicks to prevent 1 core damage?",
                        )),
                        yes: Branch::new(
                            Answer::PreventForClicks {
                                clicks,
                                kind: Damage::Core,
                                amount: 1,
                            },
                            |g| {
                                g.lose_clicks(Side::Runner, g.context().stats.runner_clicks)?;
                                g.prevented_damage(Side::Runner, 1, Damage::Core)
                            },
                        ),
                        no: Branch::new(
                            Answer::AnswerWith(Key(if ctx.stats.grip == 0 {
                                "Take 1 · flatline"
                            } else {
                                "Take 1 core damage"
                            })),
                            |g| g.damage(1, Damage::Core),
                        ),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "djupstad_grid",
        &Definition {
            triggers: &[on(Event::ScoredFromServer, Effect::Damage(Damage::Core, 1))],
            ..Definition::EMPTY
        },
    ),
];
