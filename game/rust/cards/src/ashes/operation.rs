use crate::behavior::{Damage, Decision, Naming, when};
use crate::orders::Rule;
use crate::orders::modes::{Benefit as Mode, Count, Menu, Progress};
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "red_level_clearance",
        &Definition {
            order_rule: Some(&Rule::Modes(Menu {
                public_trigger: None,
                count: Count::TwoDifferent,
                rows: &[
                    ("gain-2-credits", Mode::Credits(2)),
                    ("draw-2-cards", Mode::Draw(2)),
                    ("gain-1-click", Mode::Clicks(1)),
                    (
                        "install-a-non-agenda",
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
            order_rule: Some(&Rule::Modes(Menu {
                public_trigger: None,
                count: Count::RepeatPerDefendedRemote(
                    "Choose once, then once per remote with ice and a card in its root",
                ),
                rows: &[
                    ("gain-2-credits", Mode::Credits(2)),
                    ("draw-2-cards", Mode::Draw(2)),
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
