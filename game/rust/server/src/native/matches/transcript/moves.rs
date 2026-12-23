//! A return keeps the public, pre-move handle. Only the owner receives
//! the new hand handle. Returning a facedown card does not reveal its name.
use super::*;
use trace7_live::manual::{Kind, Location, ShuffleBatch};

fn named(mut event: Value, source: Option<PrintId>) -> Value {
    if let Some(card) = source {
        event["source"] = card.name().into();
    }
    event
}

fn shuffle(side: Side, source: Option<PrintId>, batch: ShuffleBatch) -> Value {
    let (hand, n) = match batch {
        ShuffleBatch::Hand(n) => (true, n),
        ShuffleBatch::Discard(n) => (false, n),
        ShuffleBatch::Hosted(n) => {
            let Some(host) = source else {
                return language::msg("Runner shuffles the stack");
            };
            let key = if n == 1 {
                "{card} shuffled {n} hosted card into the stack"
            } else {
                "{card} shuffled {n} hosted cards into the stack"
            };
            return json!({"key": key, "args": {"card": printed_title(host), "n": n}});
        }
    };
    let who = if source.is_some() {
        "{card}"
    } else {
        seat(side)
    };
    let mut args = json!({});
    if let Some(source) = source {
        args["card"] = printed_title(source);
    }
    let destination = if side.is_corp() {
        let key = if n == 0 { "server" } else { "server2" };
        args[key] = site("rd");
        format!("{{{key}}}")
    } else {
        "the stack".to_owned()
    };
    let key = if n == 0 {
        format!("{who} shuffles {destination}")
    } else {
        args["n"] = n.into();
        let pile = if side.is_corp() {
            args["server"] = site(if hand { "hq" } else { "archives" });
            "{server}"
        } else if hand {
            "the grip"
        } else {
            "the heap"
        };
        let noun = if n == 1 { "card" } else { "cards" };
        format!("{who} shuffles {{n}} {noun} from {pile} into {destination}")
    };
    if args.as_object().unwrap().is_empty() {
        language::msg(&key)
    } else {
        json!({"key":key, "args":args})
    }
}

pub(super) fn write(w: &mut Writer<'_>, entry: &JournalEntry) {
    let source = w.disclosure(entry).print();
    match &entry.fact {
        Fact::IceSwap { side, from } => {
            let [a, b] = from.as_ref();
            if a.host.is_some() || b.host.is_some() {
                let msg = language::msg(&format!("{} swaps hosted ice", seat(*side)));
                w.record(
                    entry,
                    row("ice", Some(*side), attributed(msg, source)),
                    json!({"kind":"effect","type":"board"}),
                );
                for (card, host) in [(a.card, b.host), (b.card, a.host)] {
                    let mut detail = json!({"kind":"move","uid":w.subject_uid(entry, card)});
                    if let Some(host) = host {
                        detail["host"] = w.subject_uid(entry, host).into();
                    }
                    w.detail(detail);
                }
            } else {
                let msg = if a.server == b.server {
                    json!({"key":format!("{} swaps ice on {{server}}",seat(*side)),
                        "args":{"server":site(&a.server)}})
                } else {
                    json!({"key":format!("{} swaps ice between {{server}} and {{server2}}",seat(*side)),
                        "args":{"server":site(&a.server),"server2":site(&b.server)}})
                };
                w.record(entry, row("ice",Some(*side),attributed(msg,source)),
                    json!({"kind":"iceSwap","side":side,"first":w.subject_uid(entry, a.card),"second":w.subject_uid(entry, b.card)}));
            }
        }
        Fact::SetAside { side, ids, batch } => {
            let cards = card_list(ids);
            let message = if *batch {
                json!({"key":"@join","args":{"0":language::msg("Set aside faceup"),
                    "1":cards,"separator":" · "}})
            } else {
                json!({"key":"Set aside {card}","args":{"card":cards}})
            };
            let ids: Vec<_> = ids.iter().map(|id| id.name()).collect();
            w.record(
                entry,
                row("other", None, message),
                json!({"kind":"aside","side":side,"ids":ids,"from":"deck"}),
            );
        }
        Fact::Shuffled { side, batch } => {
            let mut event = named(json!({"kind":"shuffle","side":side}), source);
            let Some(batch) = *batch else {
                return w.silent(entry, event);
            };
            let placement = match batch {
                ShuffleBatch::Hand(n) => Some(("hand", n)),
                ShuffleBatch::Discard(n) => Some(("discard", n)),
                ShuffleBatch::Hosted(_) => None,
            };
            if let Some((from, count)) = placement.filter(|(_, n)| *n != 0) {
                event["from"] = from.into();
                event["count"] = count.into();
            }
            let message = shuffle(*side, source, batch);
            w.record(entry, row("other", Some(*side), message), event);
        }
        Fact::DiscardToDeck(side) => {
            w.silent(
                entry,
                named(
                    json!({"kind":"transfer","side":side,"from":"discard","destination":"deck"}),
                    source,
                ),
            );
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
            if let Some(uid) = w.hand_uid(entry) {
                event["handUid"] = uid.into();
            }
            w.silent(entry, event);
        }
        Fact::ToHand {
            card,
            from,
            public,
            revealed,
        } => {
            let side = card.print.card().side;
            let mut event = named(json!({"side":side}), source);
            if let Some(uid) = w.hand_uid(entry) {
                event["handUid"] = uid.into();
            }
            if *revealed {
                event["revealed"] = true.into();
            }
            if matches!(from, Location::Discard) {
                event["kind"] = "recover".into();
                // The owner gets the title. A public observer needs the
                // redacted recovery message even when the seat captions
                // differ, so project this fact for each audience.
                let name = if *public || w.discloses(side) {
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
                    msg = json!({"key":"@join","args":{"0":printed_title(source),"1":msg,"separator":" · "}});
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
            from,
            hand,
            public,
            reported,
        } => {
            let side = card.print.card().side;
            let mut event = named(
                json!({"kind":"return","side":side,"uid":w.subject_uid(entry, *card),
                    "destination":if hand.is_some() { "hand" } else { "deck" }}),
                source,
            );
            // The old hosted slot was visible to everyone. For a private
            // swap even the existence of the hand movement can be secret.
            let swap = !reported && hand.is_some();
            // An unrevealed return has a public caption of its own. It
            // cannot be recovered by intersecting two different messages.
            let private = if swap || (*reported && !*public) {
                w.discloses(side)
            } else {
                w.has_view(side)
            };
            if swap && !private && !w.public_swap(*card) {
                return;
            }
            if let Some(uid) = w.hand_uid(entry) {
                event["handUid"] = uid.into();
            }
            let known = *public || private;
            if known {
                event["id"] = card.print.name().into();
            }
            if !reported {
                return w.silent(entry, event);
            }
            let via = source.filter(|p| !known || *p != card.print);
            let name = if known {
                title(*card)
            } else {
                // Only the board position identifies unrezzed ice. A
                // facedown holding must never disclose its printed type.
                let ice =
                    matches!(from, Location::Installed(_)) && card.print.card().kind == Kind::Ice;
                language::msg(match (ice, via.is_some()) {
                    (true, true) => "unrezzed ice",
                    (true, false) => "Unrezzed ice",
                    (false, true) => "a facedown card",
                    (false, false) => "A facedown card",
                })
            };
            let msg = match (side, hand, via) {
                (Side::Corp, _, Some(c)) => json!({"key":"{card} returned {card2} to {server}",
                    "args":{"card":printed_title(c),"card2":name,"server":site(if hand.is_some() { "hq" } else { "rd" })}}),
                (Side::Corp, _, None) => json!({"key":"{card} returned to {server}",
                    "args":{"card":name,"server":site(if hand.is_some() { "hq" } else { "rd" })}}),
                (Side::Runner, None, Some(c)) => {
                    json!({"key":"{card} returned {card2} to the stack",
                    "args":{"card":printed_title(c),"card2":name}})
                }
                (Side::Runner, None, None) => {
                    json!({"key":"{card} returned to the stack","args":{"card":name}})
                }
                (Side::Runner, Some(_), Some(c)) => {
                    json!({"key":"{card} returned {card2} to the grip",
                    "args":{"card":printed_title(c),"card2":name}})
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
