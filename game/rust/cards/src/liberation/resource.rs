use crate::ability::Text;
use crate::limits::{TurnLimit, Usage};
use crate::selection::trade::{Area, Payment, Trade};
use crate::shared::prelude::*;

const ARCHIVES_TAG: Text = Number("Take {0} tag", 1);
const CREW_REDUCTION: i16 = 2;
const CREW_TRASH_PRICE: i16 = 2;
const CREW_TRASH_LIMIT: i16 = 0;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "debbie_downtown_moreira",
        &Definition {
            run_notes: crate::RunNotes {
                server_prompt: "Run a server",
                ..crate::RunNotes::STANDARD
            },
            triggers: &[
                crate::behavior::when(Event::Installed, |g| {
                    use crate::behavior::Decision;
                    if g.available {
                        Decision::Apply(|g| g.queue(&[Effect::Load(2)]))
                    } else {
                        Decision::Done
                    }
                }),
                on(Event::RunEventPlayed, Effect::Load(1)),
            ],
            reactions: &[
                Reaction::fixed(Event::Installed).available_if(|g| g.threat() >= 4),
                Reaction::fixed(Event::RunEventPlayed),
            ],
            hosted_credits: Some(|use_for| matches!(use_for, crate::bonuses::Spend::OwnRun)),
            abilities: &[click(&[Effect::StartRun(Run::ANY)], |_| Offer {
                dynamic: Some("resource-action"),
                badge: Badge::Verb(Key("Run")),
                cue: Some("run"),
                detail: Some(Key("You can spend hosted credits during this run.")),
                ..Offer::new(Key("Run any server"))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "hannah_wheels_pilintra",
        &Definition {
            turn_limits: &[TurnLimit::new("Remote run", Usage::Source)],
            run_notes: crate::RunNotes {
                server_prompt: "Run a remote",
                ..crate::RunNotes::STANDARD
            },
            abilities: &[
                click(
                    &[
                        Effect::GainClicks(1),
                        Effect::StartRun(Run {
                            target: Target::Remote,
                            ..Run::ANY
                        }),
                    ],
                    |_| Offer {
                        dynamic: Some("resource-action"),
                        badge: Badge::Hidden,
                        cue: Some("run"),
                        regain_clicks: true,
                        detail: Some(Text::Join(
                            &Key("Once per turn"),
                            &Key("Take 1 tag if the run is unsuccessful."),
                        )),
                        ..Offer::new(Key("Run a remote"))
                    },
                )
                .once()
                .mode("run", 0)
                .identified(0),
                action(
                    Cost::ClickAndTrash(1),
                    &[Effect::GainClicks(2), Effect::RemoveTags(1)],
                    |_| Offer {
                        cue: Some("trash"),
                        badge: Badge::Hidden,
                        cost: Some(Key("trash this card")),
                        dynamic: Some("resource-action"),
                        label: Label::Custom(Key(
                            "Spend 1 click and trash to gain 2 clicks and remove 1 tag",
                        )),
                        ..Offer::new(Text::Nested(
                            "Gain {0} and remove 1 tag",
                            "{0}[click]",
                            Some(2),
                        ))
                    },
                )
                .mode("extra-clicks", 1)
                .identified(1),
            ],
            reactions: &[Reaction::when(Event::OwnRunEnded, |g| g.unsuccessful_run())],
            triggers: &[on(Event::OwnRunEnded, Effect::Tag(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "eru_ayase_pessoa",
        &Definition {
            run_notes: crate::RunNotes {
                commitment: Some(ARCHIVES_TAG),
                ..crate::RunNotes::STANDARD
            },
            turn_limits: &[TurnLimit::new("Archives run", Usage::Source)],
            abilities: &[action(
                Cost::Click(1),
                &[
                    Effect::UnpreventableTag(1),
                    Effect::StartRun(Run {
                        target: Target::Archives,
                        ..Run::ANY
                    }),
                ],
                |_| Offer {
                    dynamic: Some("resource-action"),
                    cue: Some("run"),
                    badge: Badge::Hidden,
                    cost: Some(ARCHIVES_TAG),
                    detail: Some(Text::Series(&[
                        Key("Once per turn"),
                        Text::Nested("Breach {0} instead", "R&D", None),
                        Text::Separated(" → ", &Number("Threat {0}", 3), &Number("Access +{0}", 1)),
                    ])),
                    ..Offer::new(Key("Run Archives"))
                },
            )
            .once()],
            modifiers: &[Modifier::BreachInstead {
                from: crate::Central::Archives,
                to: crate::Central::Rd,
                extra: 0,
            }],
            reactions: &[Reaction::fixed(Event::RdBreach).on_breach(crate::Central::Archives, 3)],
            triggers: &[on(
                Event::RdBreach,
                Effect::Runner(RunnerEffect::ExtraAccess(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "amelia_earhart",
        &Definition {
            timing: crate::eligibility::Timing {
                charge_at_start: Some(2),
                ..crate::eligibility::Timing::DEFAULT
            },
            reactions: &[
                Reaction::when(Event::TurnStarted, |g| g.power() >= 3),
                Reaction::fixed(Event::CentralAccessEnded).only_if(|g| g.access_count() >= 3),
            ],
            triggers: &[
                on(
                    Event::CentralAccessEnded,
                    Effect::Runner(RunnerEffect::Power(1)),
                ),
                crate::Trigger::preview(
                    Event::TurnStarted,
                    crate::TurnQuestion::TrashForCreditLoss(10),
                    |_| {
                        use crate::behavior::{Branch, Choice, Decision, Label, Prompt};
                        Decision::Choose(Choice {
                            side: Side::Runner,
                            prompt: Prompt::Message(Source("Trash {0} to drain 10 credits?")),
                            yes: Branch::steps(
                                Label::Answer,
                                &[Effect::TrashSelf, Effect::GainFor(Side::Corp, -10)],
                            ),
                            no: Branch::new(Label::Answer, |_| Ok(())),
                        })
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "manuel_lattes_de_moura",
        &Definition {
            modifiers: &[Modifier::SelfTrashTaxAtThreat {
                threat: 3,
                amount: 1,
            }],
            ..Definition::extra_central_while_tagged::<1>()
        },
    ),
    (
        "valentina_ferreira_carvalho",
        &Definition {
            rewards: Some(crate::selection::Rewards {
                prompt: None,
                options: &[
                    crate::selection::Reward::new(
                        crate::modes::Key::Gain,
                        Number("Gain {0}₡", 2),
                        Effect::Gain(2),
                    ),
                    crate::selection::Reward::new(
                        crate::modes::Key::RemoveTags,
                        Key("Remove 1 tag"),
                        Effect::RemoveTags(1),
                    )
                    .if_tagged(),
                    crate::selection::Reward::decline(None),
                ],
            }),
            reactions: &[Reaction::fixed(Event::RunnerRemovedTag)],
            triggers: &[
                on(Event::RunnerRemovedTag, Effect::Gain(1)),
                crate::behavior::when(Event::Installed, |g| {
                    use crate::behavior::Decision;
                    if !g.stats.corp_turn && g.stats.threat >= 3 {
                        Decision::Apply(|g| g.queue(&[Effect::Runner(RunnerEffect::Reward)]))
                    } else {
                        Decision::Done
                    }
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "lago_paranoa_shelter",
        &Definition {
            ai: &[crate::ai::Hint::Optional(crate::ai::Optional::MillToDraw(
                1,
            ))],
            turn_limits: &[TurnLimit::new("Draw on root install", Usage::RootInstalled)],
            triggers: &[crate::behavior::when(Event::FirstRootInstall, |g| {
                use crate::behavior::{Decision, optional_trigger};
                if !g.available {
                    return Decision::Done;
                }
                optional_trigger(
                    Side::Runner,
                    Key("Trash the top of your stack to draw a card?"),
                    |g| {
                        g.queue(&[
                            Effect::TrashStack {
                                by: Side::Runner,
                                count: 1,
                            },
                            Effect::Draw(1),
                        ])
                    },
                )
            })],
            reactions: &[Reaction::optional(Event::FirstRootInstall, |g| {
                g.has_stack()
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "juli_moreira_lee",
        &Definition {
            turn_limits: &[TurnLimit::new("Click refund", Usage::ResourceAction)],
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(4))),
                on(Event::FirstResourceAction, Effect::GainClicks(1)),
                on(
                    Event::FirstResourceAction,
                    Effect::Runner(RunnerEffect::DepletePower(1)),
                ),
            ],
            reactions: &[Reaction::when(Event::FirstResourceAction, |g| {
                g.power() > 0
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "urban_art_vernissage",
        &Definition {
            trade: Some(&Trade {
                accepts: |id| id.card().has_subtype("trojan") && !id.card().has_subtype("virus"),
                payment: Payment::ReturnToGrip,
                purpose: "recover",
                ..Trade::trash(
                    Area::OtherInstalled,
                    "Return a non-virus trojan to the grip?",
                    &[Effect::Store(2)],
                )
            }),
            hosted_credits: Some(|spend| matches!(spend, crate::bonuses::Spend::Install(_))),
            reactions: &[Reaction::optional(Event::TurnStarted, |g| g.can_trade())],
            triggers: &[crate::Trigger::question_effect(
                Event::TurnStarted,
                Effect::Runner(RunnerEffect::TradeRig),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "beatriz_friere_gonzalez",
        &Definition {
            abilities: &[action(
                Cost::Click(2),
                &[Effect::StartRun(Run {
                    target: Target::Hq,
                    ..Run::ANY
                })],
                |_| Offer {
                    quick: Some(Quick::Clicks),
                    cue: Some("run"),
                    dynamic: Some("resource-action"),
                    detail: Some(Text::Join(
                        &Text::Nested("Breach {0} instead", "R&D", None),
                        &Number("Access +{0}", 1),
                    )),
                    ..Offer::new(Key("Run HQ"))
                },
            )],
            modifiers: &[Modifier::BreachInstead {
                from: crate::Central::Hq,
                to: crate::Central::Rd,
                extra: 1,
            }],
            ..Definition::EMPTY
        },
    ),
    (
        "arruaceiras_crew",
        &Definition {
            timing: crate::eligibility::Timing::ice_removal(&[
                crate::eligibility::IceRemoval::ReduceOnce(CREW_REDUCTION),
                crate::eligibility::IceRemoval::Trash {
                    price: CREW_TRASH_PRICE,
                    threshold: CREW_TRASH_LIMIT,
                },
            ]),
            turn_limits: &[TurnLimit::new("Strength reduction", Usage::Source)],
            abilities: &[
                encounter(Cost::TakeTags(1), Encounter::Weaken(CREW_REDUCTION), |_| {
                    Offer {
                        label: Label::Custom(Key("Take 1 tag to give the ice −2 strength")),
                        badge: Badge::Hidden,
                        detail: Some(Key("Once per turn")),
                        note: Some("Until this encounter ends"),
                        cue: Some("weaken"),
                        ..Offer::new(Number("Ice gets −{0} strength", i32::from(CREW_REDUCTION)))
                    }
                })
                .once()
                .mode("weaken", 0)
                .identified(0),
                encounter(
                    Cost::TrashAndPay(CREW_TRASH_PRICE),
                    Encounter::TrashIce {
                        maximum: CREW_TRASH_LIMIT,
                    },
                    |_| Offer {
                        detail: Some(Number("Strength {0} or less", i32::from(CREW_TRASH_LIMIT))),
                        cue: Some("trash"),
                        badge: Badge::Hidden,
                        ..Offer::new(Key("Trash the encountered ice"))
                    },
                )
                .mode("trash", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "friend_of_a_friend",
        &Definition {
            ai: &[
                crate::ai::Hint::EconomyAction {
                    mode: Some("take-tag"),
                    payout: crate::ai::Payout::Fixed(9),
                },
                crate::ai::Hint::EconomyAction {
                    mode: Some("remove-tag"),
                    payout: crate::ai::Payout::Fixed(5),
                },
            ],
            abilities: &[
                action(
                    Cost::ClickAndTrash(1),
                    &[
                        Effect::Gain(5),
                        Effect::Runner(RunnerEffect::Response(Response::RemoveTags(1))),
                    ],
                    |_| Offer {
                        detail: Some(Number("Remove {0} tag", 1)),
                        badge: Badge::Hidden,
                        dynamic: Some("resource-action"),
                        ..Offer::gain(5)
                    },
                )
                .mode("remove-tag", 0)
                .identified(0),
                action(
                    Cost::ClickAndTrash(1),
                    &[Effect::Gain(9), Effect::Tag(1)],
                    |_| Offer {
                        detail: Some(Number("Take {0} tag", 1)),
                        badge: Badge::Hidden,
                        dynamic: Some("resource-action"),
                        ..Offer::gain(9)
                    },
                )
                .requires(Requirement::Untagged)
                .mode("take-tag", 1)
                .identified(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "pretty_mary_da_silva",
        &Definition {
            triggers: &[on(
                Event::RdMultiAccess,
                Effect::Runner(RunnerEffect::ExtraMultiAccess),
            )],
            ..Definition::EMPTY
        },
    ),
];
