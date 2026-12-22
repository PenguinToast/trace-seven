use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

const PRICE: i16 = 4;
fn counters(installed_in_hq: bool) -> i16 {
    if installed_in_hq { 2 } else { 3 }
}

pub(crate) const CARDS: crate::Definitions = &[(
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
)];
