//! Runner-only choices from the stack and heap. Deck positions carry
//! information, so this is deliberately separate from public pile cards.
use super::*;
use trace7_cards::selection::RunnerPile::{self, *};

pub(super) fn focus(rule: RunnerPile) -> bool {
    matches!(rule, Look(_))
}

fn purpose(rule: RunnerPile) -> &'static str {
    match rule {
        Look(_) | BottomProgram => "discard",
        RecoverOne | RecycleDifferent(_) => "recover",
    }
}

pub(super) fn option(g: &Game, p: &Piece, rule: RunnerPile) -> Value {
    let mut row = target(g, p, "select", purpose(rule));
    let verb = match rule {
        Look(_) => {
            if let Some(index) = g.runner.deck.iter().position(|q| q.uid == p.uid) {
                row["deckPosition"] = (index + 1).into();
            }
            Some("Move to bottom")
        }
        _ => {
            row["pickByTitle"] = true.into();
            matches!(rule, RecycleDifferent(_)).then_some("Shuffle")
        }
    };
    if let Some(verb) = verb {
        row["pickVerb"] = verb.into();
        row["pickVerbMessage"] = msg(verb).fields;
    }
    row
}

pub(super) fn decline(rule: RunnerPile) -> Value {
    let keep = matches!(rule, Look(_));
    let mut row = msg(if keep { "Keep on top" } else { "Decline" }).action("choice");
    row["mode"] = "decline".into();
    row["defaultDecline"] = (!keep).into();
    row["pickPurpose"] = purpose(rule).into();
    row
}

pub(super) fn prompt(g: &Game, v: &mut Value, source: Uid, rule: RunnerPile) -> Message {
    let (prompt, hint) = match rule {
        Look(_) => (
            "Put one on the bottom of the stack?",
            msg("Then draw 2 cards."),
        ),
        RecoverOne => return msg("Return a card to the grip"),
        BottomProgram => return msg("Put a program on the bottom of the stack?"),
        RecycleDifferent(_) => {
            pick_group(g, v, "Shuffle");
            v["pickGroup"]["distinct"] = true.into();
            let card = g
                .piece(source)
                .map_or_else(|| msg("this card"), |p| printed(p.id));
            (
                "Shuffle up to five different cards into the stack",
                nested(
                    "Choose one copy per title. Remove {0} from the game afterward.",
                    card,
                ),
            )
        }
    };
    v["pickHint"] = hint.text.into();
    v["pickHintMessage"] = hint.fields;
    msg(prompt)
}
