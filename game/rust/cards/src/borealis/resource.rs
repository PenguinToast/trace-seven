use super::CORE_COST;
use crate::ability::{ExtraCost, PassCoverage};
use crate::behavior::{Decision, when};
use crate::eligibility::Timing;
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "dr_nuka_vrolyck",
        &Definition {
            triggers: &[
                on(Event::Installed, Effect::Runner(RunnerEffect::Power(2))),
                on(Event::Emptied, Effect::TrashSelf),
            ],
            abilities: &[action(Cost::ClickPower(1), &[Effect::Draw(3)], |_| Offer {
                detail: Some(Key("Trashed after the last power counter")),
                cue: Some("draw"),
                badge: Badge::Hidden,
                dynamic: Some("resource-action"),
                ..Offer::new(Number("Draw {0} cards", 3))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "light_the_fire",
        &Definition {
            run_notes: crate::RunNotes {
                server_prompt: "Run a remote",
                ..crate::RunNotes::STANDARD
            },
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::StartRun(Run {
                    target: Target::Remote,
                    suppress_root: true,
                    ..Run::ANY
                })],
                |_| Offer {
                    cue: Some("run"),
                    dynamic: Some("resource-action"),
                    detail: Some(Key("Root cards lose abilities · Trash them on success")),
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Run a remote"))
                },
            )
            .pay_extra(&ExtraCost {
                effects: CORE_COST,
                label: Number("{0} core damage", 1),
            })],
            triggers: &[when(Event::OwnRunSuccessful, |_| {
                Decision::Apply(|g| g.trash_attacked_root())
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stoneship_chart_room",
        &Definition {
            timing: Timing {
                smart_stop: Some(|w| match w.name {
                    "start-window" if w.active == Side::Runner => {
                        w.mode == Some("charge") && w.runner.charge_at_start()
                    }
                    "start-window" => {
                        w.mode == Some("draw") && w.stack > 0 && w.runner.turn_start_threat()
                    }
                    "end-window" => w.active == Side::Runner && w.stack > 0,
                    "response" => w.stack > 0,
                    "approach-ice" => w.stack > 0 && w.runner.encounter_effect(),
                    "approach-server" => w.mode == Some("charge") || w.stack > 0,
                    _ => false,
                }),
                ..Timing::DEFAULT
            },
            abilities: &[
                action(Cost::TrashAndPay(0), &[Effect::Draw(2)], |_| Offer {
                    cue: Some("draw"),
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Draw {0} cards", 2))
                })
                .mode("draw", 0)
                .keep_pass(PassCoverage::BeforeDraw),
                action(
                    Cost::TrashAndPay(0),
                    &[Effect::Runner(RunnerEffect::Charge { optional: false })],
                    |_| Offer {
                        cue: Some("charge"),
                        cost: Some(Key("Trash this card")),
                        badge: Badge::Hidden,
                        ..Offer::new(Key("Charge an installed card"))
                    },
                )
                .requires(Requirement::CanCharge)
                .mode("charge", 1)
                .keep_pass(PassCoverage::BeforeDraw),
            ],
            ..Definition::EMPTY
        },
    ),
];
