//! Anonymous R&D positions are visible only as prints. Corp orders use
//! its own handles, and every remaining position keeps a distinct action.
use super::*;
use trace7_cards::selection::Instead::{self, *};

pub(super) fn position(g: &Game, p: &Piece, side: Side) -> Value {
    let Some(i) = g.corp.deck.iter().position(|card| card.uid == p.uid) else {
        return Value::Null;
    };
    let mut row = if side == Side::Corp {
        actions::select(g, p, "order")
    } else {
        let mut printed = printed(p.id).action("choice");
        printed["id"] = p.id.name().into();
        printed["cardPick"] = true.into();
        printed
    };
    row["deckPosition"] = (i + 1).into();
    row
}

pub(super) fn order(g: &Game, v: &mut Value, side: Side, count: u8) -> Message {
    let picked: Vec<_> = if side == Side::Corp {
        g.selected.iter().map(|uid| g.uid(*uid)).collect()
    } else {
        Vec::new()
    };
    let ordered: Vec<_> = g
        .selected
        .iter()
        .filter_map(|uid| {
            g.corp
                .deck
                .iter()
                .take(usize::from(count))
                .find(|p| p.uid == *uid)
                .map(|p| p.id.name())
        })
        .collect();
    v["pickGroup"] = json!({"commit":"Apply order","commitMessage":msg("Apply order").fields});
    v["pickProgress"] = json!({"picked":picked,"limit":count,"orderedPrints":ordered});
    if g.selected.is_empty() {
        msg("Which card goes on top of R&D?")
    } else {
        number(
            "Which card goes in position {0}?",
            g.selected.len() as i64 + 1,
        )
    }
}

pub(super) fn question(g: &Game, v: &mut Value, source: Uid, rule: Instead) -> Message {
    match rule {
        Transfer { .. } | PayToDrain => g
            .piece(source)
            .map_or_else(|| msg("Choose"), |p| printed(p.id)),
        TrashPerClick => msg("Trash from HQ"),
        RevealHq => msg("Reveal").join(" · ", msg("HQ")),
        TrashTopRd(_) => msg("Choose cards to trash"),
        ShuffleUnadvancedRoot | ShuffleRoot => msg("Shuffle into R&D"),
        HeapProgram => msg("Install a program from your heap?"),
        OrderRd(_) => msg("Reorder R&D instead of breaching it"),
        RevealAndTrash { .. } => msg("Choose a card type"),
        SwapPairs(None) => msg("Choose ice"),
        SwapPairs(Some(_)) => msg("Choose another piece of ice"),
        RevealToMill(_) => {
            pick_group(g, v, "Reveal");
            msg("Reveal")
        }
        OrderHand => {
            pick_group(g, v, "Apply order");
            msg("Apply order")
        }
        RemoveAdvancement { target: None, .. } => msg("Advancement counters"),
        RemoveAdvancement {
            target: Some(_), ..
        } => g
            .piece(source)
            .map_or_else(|| msg("Choose"), |p| printed(p.id)),
        RestoreAndTrash(_) => {
            pick_group(g, v, "Return");
            msg("HQ")
        }
        TrashRoot => unreachable!("Root trash does not require a choice"),
    }
}

pub(super) fn select(g: &Game, p: &Piece, rule: Instead) -> Value {
    match rule {
        TrashTopRd(_) => {
            let mut row = printed(p.id).action("select");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            row["pickByTitle"] = true.into();
            row["pickPurpose"] = "trash".into();
            row
        }
        ShuffleUnadvancedRoot => target(g, p, "select", ""),
        HeapProgram => {
            let mut row = actions::pick_install(g, p);
            row["pickByTitle"] = true.into();
            row
        }
        SwapPairs(_) => target(g, p, "select", ""),
        RevealToMill(_) => {
            let mut row = actions::select(g, p, "");
            row["pickVerb"] = "Reveal".into();
            row["pickVerbMessage"] = msg("Reveal").fields;
            row
        }
        OrderHand => {
            let mut row = actions::select(g, p, "order");
            row["pickVerb"] = "Apply order".into();
            row["pickVerbMessage"] = msg("Apply order").fields;
            row
        }
        RemoveAdvancement { .. } => target(g, p, "select", ""),
        RestoreAndTrash(_) => {
            let mut row = actions::select(g, p, "");
            row["pickVerb"] = "Return".into();
            row
        }
        _ => Value::Null,
    }
}

pub(super) fn answer(rule: Instead, yes: bool) -> Value {
    match rule {
        RemoveAdvancement { .. } | SwapPairs(_) | RevealToMill(_) => {
            let done = rule == SwapPairs(None);
            let mut row = msg(if done { "Done" } else { "Decline" }).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = (!done).into();
            row
        }
        Transfer { tags: 0, .. } => msg("Decline").action("choice"),
        Transfer { .. } | PayToDrain => {
            let mut row = msg("Breach HQ").action("choice");
            row["mode"] = "breach".into();
            row
        }
        TrashPerClick => msg("Breach HQ").action("choice"),
        HeapProgram => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["pickPurpose"] = "install".into();
            row["defaultDecline"] = true.into();
            row
        }
        ShuffleUnadvancedRoot => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = true.into();
            row
        }
        _ => actions::answer(yes),
    }
}

pub(super) fn card_type(kind: Option<Kind>) -> Value {
    let Some(kind) = kind else { return Value::Null };
    let label = match kind {
        Kind::Asset => "Asset",
        Kind::Ice => "Ice",
        Kind::Operation => "Operation",
        Kind::Upgrade => "Upgrade",
        Kind::Agenda => "Agenda",
        Kind::Event => "Event",
        Kind::Program => "Program",
        Kind::Hardware => "Hardware",
        Kind::Resource => "Resource",
        Kind::Identity => "Identity",
    };
    msg(label).action("choice")
}

fn opaque(text: String) -> Message {
    Message {
        fields: json!({"key":"{0}","args":{"0":text}}),
        text,
    }
}

pub(super) fn amount(g: &Game, rule: Instead, n: i16) -> Value {
    let max = run::replacement::maximum(g, rule);
    let loss = || {
        let credits = format!("{}₡", n.min(g.corp.credits));
        Message {
            text: format!("Corp loses {credits}"),
            fields: json!({"key":"Corp loses {credits}","args":{"credits":credits}}),
        }
    };
    let (label, preferred, preview) = match rule {
        Transfer {
            multiplier, tags, ..
        } => {
            let gain = || number("Gain {0}₡", n * i16::from(multiplier));
            let label = if tags == 0 {
                opaque(n.to_string())
            } else {
                gain().join(" · ", msg("Take 2 tags"))
            };
            let detail = if tags == 0 {
                gain()
            } else {
                gain().join(" · ", msg("Take 2 tags"))
            };
            (label, n == max, loss().join(" · ", detail))
        }
        PayToDrain => {
            let label = number("{0}₡", n).join(" · ", number("{0} tag", i16::from(n > 0)));
            let pay = number("Pay {0}₡", n);
            let preview = if n == 0 {
                pay
            } else {
                Message::series([pay, loss(), msg("Take 1 tag")].into_iter()).expect("nonempty")
            };
            (label, n == max.min(g.corp.credits), preview)
        }
        TrashPerClick => {
            let label = number(if n == 1 { "{0} click" } else { "{0} clicks" }, n);
            let count = usize::try_from(n).unwrap_or(0).min(g.corp.hand.len());
            let preview = if count == 0 {
                opaque(format!("{n}[click]")).join(" · ", number("Trash {0} from HQ", 0))
            } else {
                Message {
                    text: format!("{n}[click] · Trash {count} at random"),
                    fields: json!({"key":"{0}[click] · Trash {1} at random","args":{"0":n,"1":count}}),
                }
            };
            (
                label,
                n as usize == (max as usize).min(g.corp.hand.len()),
                preview,
            )
        }
        RevealAndTrash { .. } => return card_type(run::replacement::named(n)),
        RemoveAdvancement { .. } => {
            let mut row = number("Remove {0}", n).action("choice");
            row["mode"] = n.into();
            return row;
        }
        _ => return Value::Null,
    };
    let mut row = label.action("choice");
    if rule != TrashPerClick {
        row["mode"] = n.into();
    }
    row["amountOffer"] =
        json!({"value":n,"preferred":preferred,"preview":preview.fields,"replaces":true});
    row
}
