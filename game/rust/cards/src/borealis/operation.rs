use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::orders::Rule;
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

const SHIPMENT: u8 = 4;

const TAG_COST: u8 = 1;
const HIT: u8 = 4;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "mutually_assured_destruction",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(
                crate::orders::Batch::TrashForTags,
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "big_deal",
        &Definition {
            play: &[order(Orders::PlaceOn {
                target: crate::orders::Placement::InstalledThenScore,
                count: 4,
            })],
            remove_after_play: Some(crate::Removal::LeaveGame),
            ..Definition::EMPTY
        },
    ),
    (
        "simulation_reset",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(
                crate::orders::Batch::CycleHq(5),
            ))],
            remove_after_play: Some(crate::Removal::LeaveGame),
            ..Definition::EMPTY
        },
    ),
    (
        "mitosis",
        &Definition {
            warning: Some(Warning::NoInstallFromHq),
            play: &[order(Orders::InstallPair {
                first: None,
                counters: 2,
            })],
            order_rule: Some(&Rule::Install(crate::orders::Install {
                new_remote: true,
                focus: false,
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "backroom_machinations",
        &Definition {
            pay_requires: &[Condition::RemovableTag],
            pay_extra: &[Effect::RemoveTags(1)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Corp, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "trust_operation",
        &Definition {
            requires: &[Condition::RunnerTagged],
            play: &[
                selection(Selection::Installed { margin: 0 }),
                order(Orders::InstallFrom(Origin::Archives)),
            ],
            order_rule: Some(&Rule::TargetThenInstall {
                target: Pick {
                    prompt: "Trash a resource",
                    focus: false,
                    ..Pick::trash(|p| p.faceup && p.card.kind == trace7_catalog::Kind::Resource)
                },
                hint: "Then install and rez a card from Archives for free.",
                install: crate::orders::Install {
                    prompt: "Install and rez from Archives for free",
                    price: crate::orders::InstallPrice::Free,
                    focus: false,
                    optional: false,
                    quote: true,
                    hint: Some(|_| {
                        Some("Choose a server next. If the card can’t be rezzed, reveal it.")
                    }),
                    after: Some(|_| Some(crate::orders::Benefit::RezFree)),
                    ..crate::orders::Install::DEFAULT
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "distributed_tracing",
        &Definition {
            requires: &[Condition::StoleLastTurn(
                "Play only if the Runner stole an agenda during their last turn.",
            )],
            play: &[Effect::Tag(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "end_of_the_line",
        &Definition {
            ai: &[Hint::TaggedDamage {
                damage: HIT,
                spend: TAG_COST,
            }],
            pay_requires: &[Condition::RemovableTag],
            pay_extra: &[Effect::RemoveTags(TAG_COST)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|game| game.damage(HIT.into(), Damage::Meat))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "extract",
        &Definition {
            order_rule: Some(&Rule::Target(Pick {
                owner: Some(Side::Corp),
                optional: true,
                focus: false,
                prompt: "Trash a card for 3 more credits?",
                destination: Destination::TrashFor(3),
                ..Pick::trash(|_| true)
            })),
            play: &[
                Effect::Gain(6),
                selection(Selection::Installed { margin: 0 }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "hypoxia",
        &Definition {
            requires: &[Condition::RunnerTagged],
            triggers: &[
                on(Event::Played, Effect::Damage(Damage::Core, 1)),
                when(Event::Played, |_| {
                    Decision::Apply(|g| {
                        g.change_next_clicks(-1)?;
                        g.remove_from_game(crate::Removal::LeaveGame)
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "nonequivalent_exchange",
        &Definition {
            triggers: &[
                on(Event::Played, Effect::Gain(5)),
                when(Event::Played, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Number("Give both players {0} credits?", 2)),
                        yes: Branch::new(Label::Optional, |g| {
                            g.gain(Side::Runner, 2)?;
                            g.gain(Side::Corp, 2)
                        }),
                        no: Branch::new(Label::Optional, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "shipment_from_vladisibirsk",
        &Definition {
            order_rule: Some(&Rule::Distribution {
                total: SHIPMENT,
                prompt: "Place advancement counter {0} of 4",
                hint: "You can split the counters or keep choosing the same card.",
            }),
            requires: &[Condition::MinimumTags(
                2,
                "Play only if the Runner has at least 2 tags.",
            )],
            play: &[order(Orders::Distribute(SHIPMENT))],
            ..Definition::EMPTY
        },
    ),
];
