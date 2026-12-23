use crate::shared::prelude::*;

use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "hype_machine",
        &Definition {
            modifiers: &[Modifier::RezDiscountAfterAgenda(6)],
            timing: Timing {
                smart_rez: Some(|w| w.name == "end-window" && !w.first_agenda),
                smart_stop: Some(|w| match w.name {
                    "start-window" => w.active == Side::Corp && w.early_advance,
                    "approach-server" => w.at_server,
                    _ => false,
                }),
                ..Timing::DEFAULT
            },
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                targets: crate::orders::LocalCards::AdvanceableRoot,
                trash: true,
                cost: 0,
                counters: |_| 1,
                prompt: "Place 1 advancement counter",
            }),
            abilities: &[action(
                Cost::TrashAfterSelection,
                &[order(Orders::AdvanceLocal)],
                |_| Offer {
                    badge: Badge::Hidden,
                    detail: Some(Key(
                        "Choose another card you can advance in this server’s root.",
                    )),
                    ..Offer::new(Key("Place 1 advancement counter"))
                },
            )
            .requires(Requirement::OtherRoot { advanceable: true })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_red_room",
        &Definition {
            modifiers: &[Modifier::CentralOnly],
            turn_limits: &[TurnLimit::new("Power gain", Usage::FirstAgenda)],
            timing: Timing {
                smart_rez: Some(|w| w.first_agenda && w.may_steal),
                before_steal: true,
                smart_stop: Some(|w| w.name == "approach-server"),
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::FirstAgenda,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[
                action(Cost::Power(1), &[Effect::Corp(CorpEffect::EndRun)], |_| {
                    Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Key("End the run"))
                    }
                })
                .requires(Requirement::DuringOtherRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "flagship",
        &Definition {
            modifiers: &[
                Modifier::HqOrRdOnly,
                Modifier::SuppressSuccess,
                Modifier::LimitOtherAccess,
            ],
            ..Definition::EMPTY
        },
    ),
];
