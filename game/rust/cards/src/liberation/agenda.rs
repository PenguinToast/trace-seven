use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

use crate::orders::{Benefit, Install, Rule};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "lightning_laboratory",
        &Definition {
            decline_window: Some(crate::reactions::Decline::Copies(Event::RunStarted)),
            triggers: &[
                crate::Trigger::agenda_counters::<1>(Side::Corp),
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
                    w.paid == PaidWindow::End
                        || w.approach_cards > w.hq
                        || w.paid == PaidWindow::ApproachServer
                            && matches!(w.server, Some("hq" | "rd" | "archives"))
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[
                crate::Trigger::agenda_counters::<2>(Side::Corp),
                when(Event::Stolen, |ctx| {
                    if ctx.stats.archives == 0 {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key("Recover a card?")),
                        yes: Branch::steps(
                            Label::Answer,
                            &[Effect::Corp(CorpEffect::ToHq(
                                crate::orders::Search::FromArchives,
                            ))],
                        ),
                        no: Branch::pass(Label::Answer),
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
                    yes: Branch::steps(
                        Label::Answer,
                        const { &[order(Orders::InstallFrom(Origin::Deck))] },
                    ),
                    no: Branch::pass(Label::Answer),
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
            )
            .requires(Requirement::InstallFromHq)],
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
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: false,
                prompt: |_| Some(Key("How many cards?")),
                purpose: crate::selection::PickPurpose::Draw,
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
            ai: &[crate::ai::Hint::ShuffleFromRunnerScore],
            scoring: Some(&crate::behavior::Scoring {
                score_effect: Some(Side::Runner),
                abilities: crate::behavior::AgendaAbilities::OnlyInRunnerScore,
                ..crate::behavior::Scoring::DEFAULT
            }),
            triggers: &[
                on(Event::Stolen, Effect::Tag(1)),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.shuffle_self_into_rd())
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
            triggers: &[crate::Trigger::optional(Event::AgendaScored, || Choice {
                side: Side::Corp,
                prompt: Prompt::Message(Key("Do 1 core damage?")),
                yes: Branch::steps(Label::Answer, &[Effect::Damage(Damage::Core, 1)]),
                no: Branch::steps(Label::Answer, &[]),
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stoke_the_embers",
        &Definition {
            order_rule: Some(&Rule::Placement(crate::orders::PlacementOffer {
                prompt: |n| Number("Place {0} advancement counters", n.into()),
                purpose: Some(crate::selection::PickPurpose::Advance),
            })),
            triggers: &[
                on(Event::Scored, order(Orders::PlaceAnywhere(1))),
                on(Event::Scored, Effect::Gain(3)),
                crate::Trigger::optional(Event::InstalledOutsideHq, || Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Source("Reveal {0}?")),
                    yes: Branch::reveal_then(
                        const { &[order(Orders::PlaceAnywhere(1)), Effect::Gain(2)] },
                    ),
                    no: Branch::pass(Label::Answer),
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
