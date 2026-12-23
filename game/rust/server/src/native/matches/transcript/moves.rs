//! A return keeps the public, pre-move handle. Only the owner receives
//! the new hand handle. Returning a facedown card does not reveal its name.
use super::*;
use trace7_live::manual::{Kind, Location};

fn named(mut event: Value, source: Option<Source>) -> Value {
    if let Some(card) = source {
        event["source"] = card.print.name().into();
    }
    event
}

pub(super) fn write(w: &mut Writer<'_>, entry: &JournalEntry) {
    let source = w.origin(entry);
    match &entry.fact {
        Fact::Shuffled(side) => {
            w.silent(entry, named(json!({"kind":"shuffle","side":side}), source));
        }
        Fact::HandToDeck(card) | Fact::DiscardedFromHand(card) => {
            let side = card.print.card().side;
            let discard = matches!(entry.fact, Fact::DiscardedFromHand(_));
            let mut event = named(
                json!({"kind":"transfer","side":side,"from":"hand",
                    "destination":if discard { "discard" } else { "deck" }}),
                source,
            );
            // The heap is public. The pre-move grip handle is not.
            if discard && side == Side::Runner {
                event["id"] = card.print.name().into();
            }
            if w.has_view(side) {
                event["handUid"] = w.uid(*card).into();
            }
            w.silent(entry, event);
        }
        Fact::ToHand {
            card,
            from,
            revealed,
        } => {
            let side = card.print.card().side;
            let mut event = named(json!({"side":side}), source);
            if w.has_view(side) {
                event["handUid"] = w.uid(*card).into();
            }
            if *revealed {
                event["revealed"] = true.into();
            }
            if matches!(from, Location::Discard) {
                event["kind"] = "recover".into();
                let name = if !side.is_corp() || w.has_view(side) || *revealed {
                    title(*card)
                } else {
                    language::msg("a facedown card")
                };
                let mut msg = if side.is_corp() {
                    json!({"key":"Returned {card} from {server} to {server2}",
                        "args":{"card":name,"server":site("archives"),"server2":site("hq")}})
                } else {
                    json!({"key":"Returned {card} from the heap to the grip","args":{"card":name}})
                };
                if let Some(source) = source {
                    msg =
                        json!({"key":"@join","args":{"0":title(source),"1":msg,"separator":" · "}});
                }
                w.record(entry, row("other", Some(side), msg), event);
            } else {
                event["kind"] = "transfer".into();
                event["destination"] = "hand".into();
                event["from"] = if matches!(from, Location::Resolving) {
                    "aside"
                } else {
                    from.zone()
                }
                .into();
                w.silent(entry, event);
            }
        }
        Fact::Returned {
            card,
            hand,
            public,
            reported,
        } => {
            let side = card.print.card().side;
            let mut event = named(
                json!({"kind":"return","side":side,"uid":w.uid(*card),
                    "destination":if hand.is_some() { "hand" } else { "deck" }}),
                source,
            );
            let private = if *reported {
                w.has_view(side)
            } else {
                w.discloses(side)
            };
            if !reported && !private && !w.public_swap(*card) {
                return;
            }
            if private && let Some(hand) = hand {
                event["handUid"] = w.uid(*hand).into();
            }
            let known = *public || private;
            if known {
                event["id"] = card.print.name().into();
            }
            if !reported {
                return w.silent(entry, event);
            }
            let via = source.filter(|p| !known || p.print != card.print);
            let name = if known {
                title(*card)
            } else {
                language::msg(match (card.print.card().kind == Kind::Ice, via.is_some()) {
                    (true, true) => "unrezzed ice",
                    (true, false) => "Unrezzed ice",
                    (false, true) => "a facedown card",
                    (false, false) => "A facedown card",
                })
            };
            let msg = match (side, hand, via) {
                (Side::Corp, _, Some(c)) => json!({"key":"{card} returned {card2} to {server}",
                    "args":{"card":title(c),"card2":name,"server":site(if hand.is_some() { "hq" } else { "rd" })}}),
                (Side::Corp, _, None) => json!({"key":"{card} returned to {server}",
                    "args":{"card":name,"server":site(if hand.is_some() { "hq" } else { "rd" })}}),
                (Side::Runner, None, Some(c)) => {
                    json!({"key":"{card} returned {card2} to the stack",
                    "args":{"card":title(c),"card2":name}})
                }
                (Side::Runner, None, None) => {
                    json!({"key":"{card} returned to the stack","args":{"card":name}})
                }
                (Side::Runner, Some(_), Some(c)) => {
                    json!({"key":"{card} returned {card2} to the grip",
                    "args":{"card":title(c),"card2":name}})
                }
                (Side::Runner, Some(_), None) => {
                    json!({"key":"{card} returned to the grip","args":{"card":name}})
                }
            };
            w.record(entry, row("other", None, msg), event);
        }
        _ => unreachable!("not a card movement"),
    }
}
