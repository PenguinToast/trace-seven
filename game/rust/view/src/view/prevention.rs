use super::*;
use crate::prevention::{Inspection, Pending};
use trace7_cards::{
    behavior::Damage,
    prevention::{Choice, Cost, TrashPart},
};

pub(super) fn incoming(g: &Game, seat: Side, batch: &Pending) -> Value {
    let kind = match batch.kind {
        Damage::Core => "core",
        Damage::Net => "net",
        Damage::Meat => "meat",
    };
    let mut v =
        json!({"type":kind,"amount":batch.remaining,"prevented":batch.initial-batch.remaining});
    if let Some(uid) = batch.source
        && let Some(p) = g.piece(uid)
    {
        let accessed = g.accessed_card() == Some(uid);
        let visible = if accessed {
            run::access_visible(g, seat)
        } else {
            p.rezzed
                || p.faceup
                || p.id.card().side == seat
                || g.player(p.id.card().side)
                    .resolving
                    .iter()
                    .any(|q| q.uid == uid)
        };
        if visible {
            v["source"] = p.id.name().into()
        }
    }
    v
}

pub(super) fn prompt(b: &Board<'_>, batch: &Pending, v: &mut DecisionView) {
    if let Some(step @ (Inspection::Offer | Inspection::Choose)) = batch.inspection {
        v.focus = b.face(&b.g.corp.identity, Zone::Identity);
        msg(if matches!(step, Inspection::Offer) {
            "Use your identity now?"
        } else {
            "Trash a card from the grip"
        })
        .prompt(v);
        return;
    }
    if let Some(choosing) = &batch.selection {
        if let Some(p) = b.g.piece(choosing.source) {
            v.focus = b.face(p, Zone::Installed);
        }
        let key = match batch.kind {
            Damage::Net => "{n} net damage",
            Damage::Meat => "{n} meat damage",
            Damage::Core => "{n} core damage",
        };
        let n = (batch.remaining - choosing.cards.len()) as i32;
        let hint = Message::from_text(trace7_cards::ability::Text::Count(key, n), None);
        v.selection.hint = Some(hint);
        msg("Trash a card from the grip").prompt(v);
        return;
    }
    let Some((p, offer)) = batch.selection(b.g) else {
        msg("Which damage prevention first?").prompt(v);
        return;
    };
    v.focus = b.face(p, Zone::Installed);
    if batch.choosing_trash && offer.cost == Cost::TrashProgram {
        msg("Choose programs to trash")
    } else if batch.choosing_trash {
        msg("Trash")
    } else if offer.choice == Choice::TrashAmount {
        msg("Damage prevention")
    } else {
        printed(p.id)
    }
    .prompt(v);
}

pub(super) fn action(g: &Game, batch: &Pending, a: &Action) -> Value {
    if let (Some(Inspection::Offer), Action::Answer(yes)) = (batch.inspection, a) {
        let mut row = actions::answer(*yes);
        row["pickPurpose"] = "optional".into();
        return row;
    }
    if let (Some(Inspection::Choose), Action::Select(uid)) = (batch.inspection, a)
        && let Some(p) = g.runner.hand.iter().find(|p| p.uid == *uid)
    {
        let mut row = actions::print_pick(p.id, "select");
        row["pickPurpose"] = "trash".into();
        row["pickByTitle"] = true.into();
        return row;
    }
    if let Action::Select(uid) = a {
        if batch.selection.is_some()
            || (batch.choosing_trash
                && batch
                    .selection(g)
                    .is_some_and(|(_, o)| o.cost == Cost::TrashProgram))
        {
            return g
                .runner
                .hand
                .iter()
                .find(|p| p.uid == *uid)
                .map(|p| actions::select(g, p, "trash"))
                .unwrap_or_default();
        }
        return g
            .rig
            .iter()
            .find(|p| p.uid == *uid)
            .map(|p| actions::select(g, p, if batch.choosing_trash { "trash" } else { "" }))
            .unwrap_or_default();
    }
    let Some((source, offer)) = batch.selection(g) else {
        return Value::Null;
    };
    if let (Cost::PayToKeep(price), Action::Answer(yes)) = (offer.cost, a) {
        let mut row = if *yes {
            number("Pay {0}₡", price)
        } else {
            msg("Trash this card")
        }
        .action("choice");
        row["answer"] = (*yes).into();
        return row;
    }
    let (mut row, amount) = match a {
        Action::Answer(yes) => (actions::answer(*yes), if *yes { offer.limit } else { 0 }),
        Action::Prevent(n) => {
            let caption = if *n == 0 {
                msg("Decline")
            } else if offer.choice == Choice::TrashAmount {
                number("Prevent {0} [trash]", *n as i64)
            } else {
                number("Prevent {0}", *n as i64)
            };
            let mut row = caption.action("choice");
            row["mode"] = (*n).into();
            (row, *n)
        }
        _ => return Value::Null,
    };
    row["pickPurpose"] = "preventDamage".into();
    if amount == 0 {
        return row;
    }
    let n = amount as i64;
    let trash = msg("Trash this card");
    let cost = match offer.cost {
        Cost::Power => number("{0} power", n),
        Cost::Trash | Cost::TrashAndMill => msg("Trash this card"),
        Cost::TrashBatch(parts) => parts
            .iter()
            .map(|part| match part {
                TrashPart::Source => msg("Trash this card"),
                TrashPart::Grip => msg("Trash your grip"),
            })
            .reduce(|cost, next| cost.join(" · ", next))
            .expect("a printed trash payment is nonempty"),
        Cost::TrashProgram => msg("Trash 1 program"),
        Cost::TrashInstalled => number("Trash {0} installed cards", 1),
        Cost::Credits(price) => number("{0}₡", n * i64::from(price)),
        Cost::TrashAndCredits(price) => {
            msg("Trash this card").join(" · ", number("{0}₡", n * i64::from(price)))
        }
        Cost::Free | Cost::PayToKeep(_) => return row,
    };
    let mut terms = json!({"effect":number("Prevent {0}",n).fields, "cost":cost.fields,"prevention":{"amount":amount}});
    if offer.cost == Cost::Power && n == i64::from(source.power) {
        terms["detail"] = trash.fields
    }
    if let Some(detail) = offer.detail {
        terms["detail"] = msg(detail).fields;
    }
    if offer.cost == Cost::TrashAndMill {
        terms["detail"] = number("Trash {0} from the stack", n).fields
    }
    row["terms"] = terms;
    row
}
