use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

use crate::orders::{Benefit, Install, Rule};

const OUTSIDE_HQ_COUNTERS: u8 = 1;
const OUTSIDE_HQ_CREDITS: i16 = 2;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "lightning_laboratory",
        &Definition {
            decline_window: Some(crate::reactions::Decline::Copies(Event::RunStarted)),
            triggers: &[
                when(Event::Scored, |_| {
                    Decision::Apply(|g| g.load_agenda_counters(Side::Corp, 1))
                }),
                on(
                    Event::RunStarted,
                    Effect::Corp(CorpEffect::LeaseAttackedIce(2)),
                ),
            ],
            reactions: &[Reaction::when(Event::RunStarted, |f| f.agenda() > 0)],
            ..Definition::EMPTY
        },
    ),
    (
        "sisyphus_protocol",
        &Definition {
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            turn_limits: &[crate::limits::TurnLimit::new(
                "Repeat encounter",
                crate::limits::Usage::Source,
            )],
            modifiers: &[Modifier::FirstPassOf(&["code gate", "sentry"])],
            triggers: &[crate::on_subject(Event::FirstPassOfSubtype, |ice| {
                Effect::Corp(CorpEffect::PayOrTrashForEncounter { ice, price: 1 })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stegodon_mk_iv",
        &Definition {
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            turn_limits: &[crate::limits::TurnLimit::new(
                "Derez for 1 credit",
                crate::limits::Usage::Source,
            )],
            modifiers: &[Modifier::BreakerStrengthAfterIceDerez(-2)],
            reactions: &[
                Reaction::optional(Event::RunStarted, |f| f.other_rezzed_ice())
                    .only_if(|f| !f.used()),
            ],
            triggers: &[on(
                Event::RunStarted,
                Effect::Corp(CorpEffect::DerezOtherIceForCredits(1)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_basalt_spire",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Archives recovery",
                crate::limits::Usage::AgendaCounter,
            )],
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| {
                    w.name == "end-window"
                        || w.approach_cards > w.hq
                        || w.name == "approach-server"
                            && matches!(w.server, Some("hq" | "rd" | "archives"))
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[
                when(Event::Scored, |_| {
                    Decision::Apply(|g| g.load_agenda_counters(Side::Corp, 2))
                }),
                when(Event::Stolen, |ctx| {
                    if ctx.stats.archives == 0 {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key("Recover a card?")),
                        yes: Branch::new(Label::Answer, |g| {
                            g.queue(&[Effect::Corp(CorpEffect::ToHq(
                                crate::orders::Search::FromArchives,
                            ))])
                        }),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
            ],
            abilities: &[action(
                Cost::Agenda(1),
                &[
                    Effect::TrashTop,
                    Effect::Corp(CorpEffect::ToHq(crate::orders::Search::FromArchives)),
                ],
                |_| Offer {
                    badge: Badge::Verb(Key("Trash top")),
                    cue: Some("return"),
                    cost: Some(crate::ability::Text::Plus(
                        &crate::ability::Text::Count("{n} agenda counter", 1),
                        &Key("Trash the top card of R&D"),
                    )),
                    ..Offer::new(Key("Add 1 card from Archives to HQ"))
                },
            )
            .once()
            .requires(Requirement::Rd)],
            ..Definition::EMPTY
        },
    ),
    (
        "see_how_they_run",
        &Definition {
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::CoreInsteadOfNet,
                Key("Do 1 net damage"),
                Key("Do 1 core damage"),
                &[Effect::Damage(Damage::Net, 1)],
                &[Effect::Damage(Damage::Core, 1)],
            )),
            triggers: &[
                on(Event::Scored, Effect::Tag(1)),
                on(Event::Scored, Effect::Psi(None)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "eminent_domain",
        &Definition {
            order_rule: Some(&Rule::InstallOrExpend {
                install: Install {
                    prompt: "Install and rez for free",
                    price: crate::orders::InstallPrice::Free,
                    after: Some(|_| Some(Benefit::RezFree)),
                    ..Install::DEFAULT
                },
                expend: Install {
                    prompt: "Install and rez with 5 credits off",
                    price: crate::orders::InstallPrice::Split(5),
                    optional: false,
                    ..Install::DEFAULT
                },
            }),
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Search R&D to install and rez a card?")),
                    yes: Branch::new(Label::Answer, |g| {
                        g.queue(&[order(Orders::InstallFrom(Origin::Deck))])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[order(Orders::InstallFrom(Origin::Hand))],
                |_| Offer {
                    badge: Badge::Hidden,
                    cue: Some("install"),
                    ..Offer::new(Key(
                        "Install and rez 1 card from HQ, paying a total of 5₡ less",
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "slash_and_burn_agriculture",
        &Definition {
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[order(Orders::PlaceOn {
                    count: 2,
                    target: crate::orders::Placement::Advanceable,
                })],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key(
                        "Place 2 advancement counters on 1 installed card that you can advance",
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "kingmaking",
        &Definition {
            ai: &[crate::ai::Hint::DrawForAgenda(1)],
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: false,
                prompt: |_| Some(Key("How many cards?")),
                purpose: "draw",
                limit: |_| 3,
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: Some(Key(["0", "1", "2", "3"][n as usize])),
                    pay: None,
                    remove_tags: 0,
                    then: smallvec::smallvec![
                        Effect::Draw(n as u8),
                        order(Orders::AddAgenda(crate::orders::AgendaSource::Hand {
                            max_points: 1
                        }))
                    ],
                },
            }),
            triggers: &[on(Event::Scored, order(Orders::ChooseAmount))],
            ..Definition::EMPTY
        },
    ),
    (
        "oracle_thinktank",
        &Definition {
            scoring: Some(&crate::behavior::Scoring {
                score_effect: Some(Side::Runner),
                ability_area: Some(Side::Runner),
                ..crate::behavior::Scoring::DEFAULT
            }),
            triggers: &[
                on(Event::Stolen, Effect::Tag(1)),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.shuffle_from_score())
                }),
            ],
            abilities: &[action(
                Cost::ClickRemoveTag,
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    badge: Badge::Verb(Key("Recover")),
                    cue: Some("return"),
                    ..Offer::new(Key("Shuffle this agenda into R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "fujii_asset_retrieval",
        &Definition {
            ai: &[crate::ai::Hint::OnStealDamage {
                base: 2,
                per_corp_copy: false,
            }],
            triggers: &[
                on(
                    Event::Scored,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
                on(
                    Event::Stolen,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "salvo_testing",
        &Definition {
            decline_window: Some(crate::reactions::Decline::Copies(Event::AgendaScored)),
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            triggers: &[when(Event::AgendaScored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Do 1 core damage?")),
                    yes: Branch::new(Label::Answer, |game| game.damage(1, Damage::Core)),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stoke_the_embers",
        &Definition {
            order_rule: Some(&Rule::Placement(crate::orders::PlacementOffer {
                prompt: |n| Number("Place {0} advancement counters", n.into()),
                purpose: Some("advance"),
            })),
            ai: &[crate::ai::Hint::OutsideHqBonus {
                counters: OUTSIDE_HQ_COUNTERS,
                credits: OUTSIDE_HQ_CREDITS,
            }],
            triggers: &[
                on(Event::Scored, order(Orders::PlaceAnywhere(1))),
                on(Event::Scored, Effect::Gain(3)),
                when(Event::InstalledOutsideHq, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Source("Reveal {0}?")),
                        yes: Branch::new(Label::Answer, |game| {
                            game.reveal_source()?;
                            game.queue(&[
                                order(Orders::PlaceAnywhere(OUTSIDE_HQ_COUNTERS)),
                                Effect::Gain(OUTSIDE_HQ_CREDITS),
                            ])
                        }),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
