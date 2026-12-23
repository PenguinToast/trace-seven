use crate::batches::Plan;
use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::orders::{Batch, Rule};
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

const SHIPMENT: u8 = 4;
const BACKROOM_POINTS: i16 = 1;

const TAG_COST: u8 = 1;
const HIT: u8 = 4;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "mutually_assured_destruction",
        &Definition {
            play: &[Effect::Corp(CorpEffect::Batch(Batch::TrashRezzed {
                max: None,
            }))],
            batch: Some(|_| Plan {
                focus: false,
                prompt: Some(crate::ability::Text::Key("Choose rezzed cards to trash")),
                hint: Some(crate::ability::Text::Key(
                    "Give the Runner 1 tag for each card trashed.",
                )),
                after: |result, _| {
                    Ok((result.moved > 0)
                        .then_some(Effect::Tag(
                            u16::try_from(result.moved).map_err(|_| "Tag limit")?,
                        ))
                        .into_iter()
                        .collect())
                },
                ..Plan::DEFAULT
            }),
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
            play: &[Effect::Corp(CorpEffect::Batch(Batch::TrashHq {
                max: Some(5),
                purpose: true,
            }))],
            batch: Some(|step| match step {
                Batch::TrashHq { .. } => Plan {
                    hint: Some(crate::ability::Text::Key(
                        "Then shuffle that many cards from Archives into R&D and draw that many.",
                    )),
                    // An empty selection still shuffles R&D.
                    after: |result, _| {
                        let n = result.count()?;
                        let mut steps = smallvec::smallvec![Effect::Corp(CorpEffect::Batch(
                            Batch::RecycleArchives(n)
                        ))];
                        if n > 0 {
                            steps.push(Effect::Draw(n));
                        }
                        Ok(steps)
                    },
                    ..Plan::DEFAULT
                },
                Batch::RecycleArchives(n) => Plan {
                    hint: Some(crate::ability::Text::NumberAndSource(
                        "Then draw {0} and remove {1} from the game.",
                        n.into(),
                    )),
                    ..Plan::DEFAULT
                },
                _ => Plan::DEFAULT,
            }),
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
            ai: &[crate::ai::Hint::PlayPoints(BACKROOM_POINTS)],
            triggers: &[when(Event::Played, |_| {
                Decision::Apply(|g| g.add_to_score(Side::Corp, BACKROOM_POINTS))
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
            timing: crate::eligibility::Timing {
                damage_threat: Some(|p| p.removable_tags > 0 && p.grip < usize::from(HIT)),
                ..crate::eligibility::Timing::DEFAULT
            },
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
            timing: crate::eligibility::Timing {
                damage_threat: Some(|p| p.removable_tags > 0 && p.grip == 0),
                ..crate::eligibility::Timing::DEFAULT
            },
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
            ai: &[crate::ai::Hint::SharedIncome(2)],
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
