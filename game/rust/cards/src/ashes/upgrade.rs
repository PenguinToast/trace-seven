use crate::behavior::{Branch, Choice, Confirmation, Decision, Label, Prompt, when};
use crate::orders::modes::ModeId;
use crate::orders::modes::{Benefit, Count, Menu, Progress};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "letheia_nisei",
        &Definition {
            prompt_alias: Some("Letheia Nisei"),
            run_notes: crate::run::RunNotes {
                first_approach: Some("Psi game on first approach"),
                ..crate::run::RunNotes::STANDARD
            },
            triggers: &[
                on(Event::FirstApproachHere, Effect::Psi(None)),
                when(Event::WonApproachContest, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key(
                            "Send the Runner back outside this server? They can jack out or approach again.",
                        )),
                        yes: Branch::steps(
                            Label::AnswerWith(crate::ability::Text::Source("Trash {0}")),
                            &[
                                Effect::TrashSelf,
                                Effect::RedirectOutside(crate::ice::Outside::Same),
                                Effect::OfferJackOut { named: true },
                            ],
                        ),
                        no: Branch::new(Label::AnswerWith(Key("Keep upgrade")), |_| Ok(())),
                    })
                }),
            ],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::RepeatIce,
                Key("Continue toward the server"),
                crate::ability::Text::Alias("Corp may trash {0} to send the Runner back outside"),
                &[],
                &[Effect::Resolve(Event::WonApproachContest)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "ganked",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(
                Event::AccessedOutsideArchives,
                selection(Selection::EncounterLocalIce),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "tranquility_home_grid",
        &Definition {
            modifiers: &[Modifier::RemoteOnly],
            turn_limits: &[crate::limits::TurnLimit::new(
                "Install bonus",
                crate::limits::Usage::RootInstall,
            )],
            order_rule: Some(&crate::orders::Rule::Modes(Menu {
                count: Count::One(None),
                rows: &[
                    (ModeId::Gain, Benefit::Credits(2)),
                    (ModeId::Draw, Benefit::Draw(1)),
                ],
                install: None,
                public_trigger: Some(Event::FirstRootInstallHere),
            })),
            triggers: &[on(
                Event::FirstRootInstallHere,
                order(Orders::Modes(Progress::First)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reduced_service",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_rez: Some(|w| {
                    w.paid == PaidWindow::End && w.active == Side::Corp && w.corp_credits > 0
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::RunTollPerPower {
                credits: 2,
                clicks: 0,
            }],
            triggers: &[
                on(Event::Rezzed, order(Orders::ChooseAmount)),
                on(
                    Event::SuccessfulCentral,
                    Effect::Corp(CorpEffect::ChangePower(-1)),
                ),
            ],
            reactions: &[Reaction::fixed(Event::SuccessfulCentral).only_if(|p| p.power() > 0)],
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: true,
                numeric: true,
                prompt: |_| Some(Key("Pay for power counters")),
                purpose: crate::selection::PickPurpose::Unspecified,
                limit: |b| b.credits.min(4),
                preferred: |b, _| {
                    let extra =
                        (b.runner_credits - b.run_fee).div_euclid(b.run_fee_per_power.max(1));
                    extra.saturating_add(1).clamp(0, b.credits.min(4))
                },
                quote: |_, n| crate::orders::Quote {
                    label: None,
                    pay: Some(n),
                    remove_tags: 0,
                    then: smallvec::smallvec![Effect::Corp(CorpEffect::ChangePower(n))],
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "cold_site_server",
        &Definition {
            modifiers: &[Modifier::RunTollPerPower {
                credits: 1,
                clicks: 1,
            }],
            triggers: &[on(Event::TurnStarted, Effect::ClearPower)],
            reactions: &[Reaction::fixed(Event::TurnStarted)],
            abilities: &[click(&[Effect::Corp(CorpEffect::ChangePower(1))], |_| {
                Offer {
                    badge: Badge::Verb(Key("+1 power")),
                    cue: Some("charge"),
                    stores: Some("power"),
                    ..Offer::new(Key("Add 1 power counter"))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "cayambe_grid",
        &Definition {
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                Some(if g.unprotected_root() {
                    OrderHint::NO_TARGETS
                } else {
                    OrderHint::ASSIGNMENT
                })
            })],
            triggers: &[
                crate::Trigger::question(
                    Event::TurnStarted,
                    CorpEffect::SelectCards(Selection::AdvanceProtectingIce),
                ),
                on(Event::ApproachServer, Effect::PayPerAdvancedIce(2)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "increased_drop_rates",
        &Definition {
            ai: &[crate::ai::Hint::Optional(
                crate::ai::Optional::TagToKeepBadPublicity,
            )],
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key(
                        "Take 1 tag to keep the Corp from removing 1 bad publicity?",
                    )),
                    yes: Branch::new(Confirmation::Optional, |g| g.unpreventable_tag(1)),
                    no: Branch::new(Confirmation::Optional, |g| {
                        g.queue(&[Effect::RemoveBadPublicity(1)])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "la_costa_grid",
        &Definition {
            timing: crate::eligibility::Timing {
                changes_advancement_at_start: Some(|f| f.target_at_same_server()),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::RemoteOnly],
            triggers: &[crate::Trigger::question(
                Event::TurnStarted,
                CorpEffect::SelectCards(Selection::AdvanceRoot),
            )],
            ..Definition::EMPTY
        },
    ),
];
