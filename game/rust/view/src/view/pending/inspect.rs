//! Type declarations never inspect the grip. Revealing a hand in the log
//! does not grant ongoing visibility of the individual copies.
use super::*;
use crate::corp_extra::orders::Choice;
use crate::effects::inspect::{eligible, hand_pick};
use trace7_cards::selection::Inspection::{self, *};

pub(super) fn focus(step: Inspection) -> bool {
    matches!(
        step,
        TrashNamed(_)
            | Name(trace7_cards::selection::GripMatch::InspectToTrash)
            | ShuffleHq(_)
            | TrashGrip(_)
            | Name(trace7_cards::selection::GripMatch::Gain(_))
    )
}

fn source(g: &Game, uid: Uid) -> Message {
    g.piece(uid)
        .map_or_else(|| msg("Choose"), |p| message::alias(p.id))
}

pub(super) fn prompt(g: &Game, v: &mut DecisionView, uid: Uid, step: Inspection) -> Message {
    match step {
        AdvanceThenName { .. } => msg("Place 2 advancement counters"),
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
            v.selection
                .picked(g, &g.selected, eligible(g, kind).count());
            Message {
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
            hand_group(g, v, "Shuffle");
            number("Shuffle up to {0} from HQ into R&D", max)
        }
        TrashNamed(_) => msg("Trash a card from the grip"),
        TrashGrip(_) => {
            hand_group(g, v, "Trash");
            msg("Trash a card from the grip")
        }
        RevealGripToTrash(_) | RevealHq(_) => unreachable!("Revealing a hand is atomic"),
    }
}

fn hand_group(g: &Game, v: &mut DecisionView, verb: &str) {
    // Only progress belongs to this seat. Keep even a partially committed
    // selection independent of physical hand positions and handles.
    let count = g.selected.len();
    let limit = count + g.picks_remaining().unwrap_or_default();
    v.selection
        .handles((0..count).map(|i| format!("picked-{i}")).collect(), limit);
    v.selection.group(verb);
}

pub(in crate::view) fn choice(g: &Game, choice: &Choice) -> Value {
    let Some(Effect::Inspect(step)) = g.prompt.map(|p| p.effect) else {
        return Value::Null;
    };
    if let (PayForAdvancement(max), &Choice::Amount(n)) = (step, choice) {
        let preferred = corp::advances_to_score(g, max);
        let mut row = Message {
            fields: json!({"key":"{0}","args":{"0":n.to_string()}}),
        }
        .action("choice");
        row["mode"] = n.into();
        row["amountOffer"] = json!({"value":n,"preferred":preferred==Some(n),"pay":n});
        return row;
    }
    let &Choice::Type(kind) = choice else {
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
    breach::card_type(kind)
}

pub(super) fn target_card(g: &Game, p: &Piece, step: Inspection) -> Value {
    match step {
        AdvanceThenName { .. } | PlacePaid(_) => target(g, p, "select", "advance"),
        Save { .. } => {
            let mut row = actions::select(g, p, "");
            row["pickVerbMessage"] = msg("Pay 3₡").fields;
            row
        }
        _ => {
            let Some(pick) = hand_pick(g, step, p.uid) else {
                return Value::Null;
            };
            let mut row = actions::print_pick(pick.id, pick.kind);
            if let Some(purpose) = pick.purpose {
                row["pickPurpose"] = purpose.into();
            }
            if pick.by_title {
                row["pickByTitle"] = true.into();
            }
            if let Some(verb) = pick.verb {
                row["pickVerbMessage"] = msg(verb).fields;
            }
            row
        }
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
