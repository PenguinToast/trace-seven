use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const PRICE: i16 = 4;
fn counters(installed_in_hq: bool) -> i16 {
    if installed_in_hq { 2 } else { 3 }
}

const MOVE_AT_END: crate::Trigger = on(Event::TurnEnded, order(Orders::Move));
fn before_turn_end(w: &crate::eligibility::Window<'_>) -> bool {
    w.name == "end-window" && w.active == Side::Corp
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "vovo_ozetti",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_rez: Some(before_turn_end),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[
                Modifier::IceRezDiscountHere(2),
                Modifier::RootRezDiscountAtThreat {
                    minimum: 4,
                    amount: 2,
                },
            ],
            triggers: &[MOVE_AT_END],
            ..Definition::EMPTY
        },
    ),
    (
        "isaac_liberdade",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_rez: Some(|w| before_turn_end(w) || (w.at_server && w.advanced_ice_ahead)),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::AdvancedIceStrengthHere(2)],
            triggers: &[
                MOVE_AT_END,
                on(
                    Event::UpgradeMoved,
                    selection(Selection::OfferFirstAdvancement),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_holo_man",
        &Definition {
            turn_limits: &[TurnLimit::new("Place advancement counters", Usage::Source)],
            triggers: &[crate::Trigger::question(
                Event::TurnStarted,
                CorpEffect::Orders(Orders::Move),
            )],
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                cost: PRICE,
                counters,
                prompt: "Place advancement counters",
            }),
            abilities: &[action(
                Cost::ClickThenPay(PRICE),
                &[order(Orders::AdvanceLocal)],
                |p| Offer {
                    badge: Badge::Hidden,
                    detail: Some(Key("Choose a card in this server’s root or protecting it.")),
                    ..Offer::new(Number(
                        "Place {0} advancement counters",
                        counters(p.installed_hq).into(),
                    ))
                },
            )
            .once()],
            ..Definition::EMPTY
        },
    ),
];
