use crate::behavior::{Branch, Choice, Damage, Decision, Label, Naming, Price, Prompt, when};
use crate::orders::Rule;
use crate::orders::modes::ModeId;
use crate::orders::modes::{Benefit as Mode, Count, Menu, Progress};
use crate::selection::{Destination, Target as Pick};
use crate::selection::{GripMatch, Inspection};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "kakurenbo",
        &Definition {
            play: &[
                Effect::Corp(CorpEffect::Batch(crate::orders::Batch::TrashHq {
                    max: None,
                    purpose: true,
                })),
                Effect::Corp(CorpEffect::ConcealArchives),
                order(Orders::InstallFrom(Origin::Archives)),
            ],
            remove_after_play: Some(crate::Removal::LeaveGame),
            batch: Some(|_| crate::batches::Plan {
                prompt: Some(crate::ability::Text::Key(
                    "Trash any number of cards from HQ",
                )),
                hint: Some(crate::ability::Text::Key(
                    "All of Archives turns facedown. Then you may install a card from there with 2 advancement counters.",
                )),
                ..crate::batches::Plan::DEFAULT
            }),
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install in the root of a remote server?",
                destination: Some("Choose a remote"),
                decline: Some("Skip install"),
                filter: crate::orders::Filter::Root,
                remote: true,
                after: Some(|_| Some(crate::orders::Benefit::Advance(2))),
                note: Some(crate::ability::Text::Alias(
                    "The card gets 2 advancement counters. Then {0} leaves the game.",
                )),
                focus: false,
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "digital_rights_management",
        &Definition {
            requires: &[
                Condition::RunnerHadTurn("The Runner has not taken a turn yet."),
                Condition::NoSuccessfulHqLastTurn(
                    "Play only if the Runner did not make a successful run on HQ during their last turn.",
                ),
            ],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| {
                    g.prevent_scoring_this_turn();
                    g.queue(&[
                        Effect::Corp(CorpEffect::ToHq(crate::orders::Search::RevealAgenda)),
                        order(Orders::InstallFrom(Origin::Hand)),
                    ])
                })
            })],
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install in the root of a remote server?",
                destination: Some("Choose a remote"),
                decline: Some("Skip install"),
                filter: crate::orders::Filter::Root,
                remote: true,
                focus: false,
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "next_activation_command",
        &Definition {
            requires: &[Condition::NoLockdown],
            modifiers: &[Modifier::AllIceStrength(2), Modifier::IcebreakersOnly],
            ..Definition::EMPTY
        },
    ),
    (
        "napd_cordon",
        &Definition {
            requires: &[Condition::NoLockdown],
            modifiers: &[Modifier::StealTax(4), Modifier::StealTaxPerAdvancement(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "argus_crackdown",
        &Definition {
            requires: &[Condition::NoLockdown],
            reactions: &[Reaction::when(Event::SuccessfulRun, |f| {
                f.protecting_ice() > 0
            })],
            triggers: &[on(Event::SuccessfulRun, Effect::Damage(Damage::Meat, 2))],
            ..Definition::EMPTY
        },
    ),
    (
        "hyoubu_precog_manifold",
        &Definition {
            requires: &[Condition::NoLockdown],
            play: &[Effect::Corp(CorpEffect::ChooseServer { focus: false })],
            modifiers: &[Modifier::ChosenServerReminder(
                "On success here, play a psi game. Different bids end the run.",
            )],
            reactions: &[Reaction::when(Event::SuccessfulRun, |f| {
                f.attacked_chosen_server()
            })],
            triggers: &[on(Event::SuccessfulRun, Effect::Psi(None))],
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::EndRun,
                Key("Run continues"),
                Key("End the run before access"),
                &[],
                &[Effect::Corp(CorpEffect::EndRun)],
            )),
            ..Definition::EMPTY
        },
    ),
    (
        "sync_rerouting",
        &Definition {
            ai: &[crate::ai::Hint::Optional(
                crate::ai::Optional::PayToAvoidTag,
            )],
            requires: &[Condition::NoLockdown],
            triggers: &[when(Event::RunStarted, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Message(Key("Pay 4 credits to avoid 1 tag?")),
                    yes: Branch::new(Label::Optional, |_| Ok(())).paying(Price::credits(4)),
                    no: Branch::new(Label::Optional, |game| game.tag(1)),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "secure_and_protect",
        &Definition {
            play: &[order(Orders::InstallFrom(Origin::Deck))],
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Search R&D for ice",
                pick: Some((
                    "Reveal",
                    Number(
                        "Then choose a central server and install this ice for {0}₡ less.",
                        3,
                    ),
                )),
                destination: Some("Protect a central"),
                filter: crate::orders::Filter::CentralIce,
                price: crate::orders::InstallPrice::Discount(3),
                reveal: true,
                focus: false,
                purpose: false,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "game_over",
        &Definition {
            requires: &[Condition::StoleLastTurn(
                "Play only if the Runner stole an agenda during their last turn.",
            )],
            prompt_alias: Some("Game Over"),
            play: &[
                Effect::Inspect(Inspection::NameInstalled { price: 3 }),
                Effect::BadPublicity(1),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "focus_group",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            play: &[Effect::Inspect(Inspection::Name(
                GripMatch::BuyAdvancements,
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "red_level_clearance",
        &Definition {
            order_rule: Some(&Rule::Modes(Menu {
                public_trigger: None,
                count: Count::TwoDifferent,
                rows: &[
                    (ModeId::GainCredits, Mode::Credits(2)),
                    (ModeId::DrawCards, Mode::Draw(2)),
                    (ModeId::GainClick, Mode::Clicks(1)),
                    (
                        ModeId::InstallNonAgenda,
                        Mode::Install {
                            label: "Install a non-agenda from HQ",
                            empty: "Nothing to install",
                        },
                    ),
                ],
                install: Some(crate::orders::Install {
                    filter: crate::orders::Filter::NonAgenda,
                    optional: false,
                    focus: false,
                    ..crate::orders::Install::DEFAULT
                }),
            })),
            play: &[order(Orders::Modes(Progress::First))],
            ..Definition::EMPTY
        },
    ),
    (
        "fully_operational",
        &Definition {
            ai: &[crate::ai::Hint::ProtectedRemoteIncome],
            order_rule: Some(&Rule::Modes(Menu {
                public_trigger: None,
                count: Count::RepeatPerDefendedRemote(
                    "Choose once, then once per remote with ice and a card in its root",
                ),
                rows: &[
                    (ModeId::GainCredits, Mode::Credits(2)),
                    (ModeId::DrawCards, Mode::Draw(2)),
                ],
                install: None,
            })),
            play: &[order(Orders::Modes(Progress::First))],
            ..Definition::EMPTY
        },
    ),
    (
        "complete_image",
        &Definition {
            timing: crate::eligibility::Timing {
                damage_threat: Some(|p| p.can_draw),
                ..crate::eligibility::Timing::DEFAULT
            },
            requires: &[Condition::SuccessfulLastTurn, Condition::RunnerPoints(3)],
            triggers: &[when(Event::Played, |_| Decision::Name {
                hint: Naming::Side(Side::Runner),
                historical: false,
                then: |game, named| game.damage_and_repeat_on_hit(1, Damage::Net, named),
            })],

            ..Definition::EMPTY
        },
    ),
    (
        "scapenet",
        &Definition {
            requires: &[Condition::SuccessfulLastTurn],
            trace: Some(&crate::trace::Trace::new(
                7,
                Key("Remove 1 installed chip or virtual card from the game"),
                &[selection(Selection::Installed { margin: 0 })],
            )),
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Remove a chip or virtual card",
                purpose: "",
                focus: false,
                destination: Destination::Removed,
                ..Pick::trash(|t| {
                    t.faceup && (t.card.has_subtype("chip") || t.card.has_subtype("virtual"))
                })
            })),
            play: &[Effect::Trace(crate::trace::Bid::ABILITY)],
            ..Definition::EMPTY
        },
    ),
];
