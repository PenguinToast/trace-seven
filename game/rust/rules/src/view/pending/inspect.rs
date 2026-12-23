//! Type declarations never inspect the grip. Revealing a hand in the log
//! does not grant ongoing visibility of the individual copies.
use super::*;
use crate::effects::inspect::{eligible, types};
use trace7_cards::selection::Inspection::{self, *};

pub(super) fn focus(step: Inspection) -> bool {
    matches!(
        step,
        ShuffleHq(_) | TrashGrip(_) | Name(trace7_cards::selection::GripMatch::Gain(_))
    )
}

fn source(g: &Game, uid: Uid) -> Message {
    g.piece(uid)
        .map_or_else(|| msg("Choose"), |p| message::alias(p.id))
}

pub(super) fn prompt(g: &Game, v: &mut Value, uid: Uid, step: Inspection) -> Message {
    match step {
        AdvanceThenName { .. } => msg("Place 2 advancement counters"),
        Name(_) if g.pool_version < 6 && !focus(step) => msg("Choose a Runner card type"),
        Name(_) => msg("Choose a card type"),
        PayForAdvancement(_) => msg("Pay for how many advancements?"),
        PlacePaid(n) => number("Place {0} advancement counters", n),
        NameInstalled { .. } => nested(
            "{0} · Trash which type? Icebreakers are safe. The Runner can pay 3₡ per card to save it.",
            source(g, uid),
        ),
        Save { kind, .. } => {
            let group = msg(match kind {
                Kind::Hardware => "hardware",
                Kind::Resource => "resources",
                Kind::Event => "events",
                _ => "programs",
            });
            let title = source(g, uid);
            let key = "{1} · Save any {0} for 3₡ each?";
            resource::hint(
                v,
                msg("Pay as you choose. Any you don’t save are trashed. Icebreakers are safe."),
            );
            v["pickProgress"] = json!({
                "limit":eligible(g,kind).count(),
                "picked": g.selected.iter().map(|&uid|g.uid(uid)).collect::<Vec<_>>(),
            });
            Message {
                text: key.replace("{1}", &title.text).replace("{0}", &group.text),
                fields: json!({"key":key,"args":{"0":group.fields,"1":title.fields}}),
            }
        }
        ShuffleGrip { .. } => {
            if let Some(selected) = g.selected.first().and_then(|uid| g.piece(*uid)) {
                resource::hint(
                    v,
                    nested(
                        "{0} selected. Choose one more or finish.",
                        printed(selected.id),
                    ),
                );
            }
            msg("Shuffle up to 2 cards into the stack?")
        }
        ShuffleHq(max) => {
            pick_group(g, v, "Shuffle");
            number("Shuffle up to {0} from HQ into R&D", max)
        }
        TrashGrip(_) => {
            pick_group(g, v, "Trash");
            msg("Trash a card from the grip")
        }
        RevealGripToTrash(_) | RevealHq(_) => unreachable!("Revealing a hand is atomic"),
    }
}

pub(in crate::view) fn amount(g: &Game, n: i16) -> Value {
    let Some(Effect::Inspect(step)) = g.prompt.map(|p| p.effect) else {
        return Value::Null;
    };
    if let PayForAdvancement(max) = step {
        let preferred = corp::advances_to_score(g, max);
        let mut row = Message {
            text: n.to_string(),
            fields: json!({"key":"{0}","args":{"0":n.to_string()}}),
        }
        .action("choice");
        row["mode"] = n.into();
        row["amountOffer"] = json!({"value":n,"preferred":preferred==Some(n),"pay":n});
        return row;
    }
    let Some(&kind) = types(g, step).get(n as usize) else {
        return Value::Null;
    };
    if matches!(step, NameInstalled { .. }) {
        let count = eligible(g, kind).count() as i64;
        let mut row = msg(kind.name())
            .join(" · ", number("{0}", count))
            .action("choice");
        row["mode"] = kind.name().into();
        row["terms"] = json!({
            "effect":msg(kind.name()).fields,
            "detail":number(if count==1{"{0} card"}else{"{0} cards"},count).fields,
        });
        return row;
    }
    if g.pool_version < 6 && !focus(step) {
        return msg(kind.name()).action("choice");
    }
    breach::card_type(Some(kind))
}

pub(super) fn target_card(g: &Game, p: &Piece, step: Inspection) -> Value {
    match step {
        AdvanceThenName { .. } | PlacePaid(_) => target(g, p, "select", "advance"),
        Save { .. } => {
            let mut row = actions::select(g, p, "");
            row["pickVerb"] = "Pay 3₡".into();
            row["pickVerbMessage"] = msg("Pay 3₡").fields;
            row
        }
        ShuffleGrip { .. } => {
            let mut row = printed(p.id).action("choice");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            row["pickByTitle"] = true.into();
            row
        }
        TrashGrip(_) => {
            let mut row = target(g, p, "select", "trash");
            row["pickVerb"] = "Trash".into();
            row["pickVerbMessage"] = msg("Trash").fields;
            row
        }
        ShuffleHq(_) => {
            let mut row = target(g, p, "select", "");
            row["pickVerb"] = "Shuffle".into();
            row["pickVerbMessage"] = msg("Shuffle").fields;
            row
        }
        _ => Value::Null,
    }
}

pub(super) fn decline(g: &Game, step: Inspection) -> Value {
    let mut row = match step {
        Save { kind, .. } => number(
            "Trash {0} remaining",
            eligible(g, kind).count().saturating_sub(g.selected.len()) as i64,
        ),
        ShuffleGrip { .. } => msg(if g.selected.is_empty() {
            "Shuffle none"
        } else {
            "Shuffle 1"
        }),
        ShuffleHq(_) | TrashGrip(_) => msg("Decline"),
        _ => return Value::Null,
    }
    .action("choice");
    row["mode"] = "decline".into();
    if !matches!(step, ShuffleGrip { .. }) {
        row["defaultDecline"] = matches!(step, ShuffleHq(_) | TrashGrip(_)).into();
        if matches!(step, TrashGrip(_)) {
            row["pickPurpose"] = "trash".into();
        }
    }
    row
}
