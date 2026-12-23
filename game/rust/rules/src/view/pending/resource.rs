//! Actor-specific prompts for sabotage, replacement breaches and responses.
use super::*;
use crate::resource::{Choice, Pending, Question::*};
use trace7_cards::Response;

pub(super) fn hint(v: &mut Value, m: Message) {
    v["pickHint"] = m.text.into();
    v["pickHintMessage"] = m.fields;
}

pub(super) fn install_prompt(v: &mut Value, discount: i16) -> Message {
    if discount > 0 {
        hint(
            v,
            number("Costs shown include the {0}₡ discount.", discount),
        );
    }
    msg("Choose a card to install")
}

pub(super) fn question<'a>(
    g: &'a Game,
    p: &Pending,
    v: &mut Value,
) -> (Message, Option<&'a Piece>) {
    let source = g.piece(p.source);
    let msg = match &p.question {
        Forfeit => msg("Forfeit an agenda"),
        Sabotage { amount, picked } => {
            let need = amount.saturating_sub(picked.len() + g.corp.deck.len());
            v["pickProgress"] = json!({"picked":picked.iter().map(|id|g.uid(*id)).collect::<Vec<_>>(),"limit":amount.min(&g.corp.hand.len())});
            hint(
                v,
                if need == 0 {
                    msg("Pick from HQ. Any remaining cards come from the top of R&D, unseen.")
                } else if picked.is_empty() {
                    number(
                        "R&D has too few cards. Choose at least {0} from HQ.",
                        need as i64,
                    )
                } else {
                    number(
                        "R&D has too few cards. Choose at least {0} more from HQ.",
                        need as i64,
                    )
                },
            );
            return (
                number("Sabotage {0} · Choose cards to trash", *amount as i64),
                None,
            );
        }
        Offer(Response::DrawSabotage { draw, sabotage }) => {
            msg(&format!("Draw {draw} card and sabotage {sabotage}?"))
        }
        Offer(Response::PowerSabotage(n)) => {
            msg(&format!("Spend 1 power counter to sabotage {n}?"))
        }
        Recover { top: true } => msg("Return a card to the top of your stack"),
        Recover { top: false } => msg("Move one to the bottom of your stack?"),
        Exchange => msg("Trash a card to draw 1"),
        Reveal(_) => {
            hint(
                v,
                msg(
                    "Both players see these cards. This replaces the breach, so you can’t steal an agenda here. The rest stay in order on R&D.",
                ),
            );
            msg("Trash one of these cards")
        }
        Install => return (install_prompt(v, g.runner_state.install_discount), None),
        _ => msg("Choose one effect"),
    };
    (msg, source)
}

pub(super) fn offer(g: &Game, choice: Choice) -> Value {
    let Some(runner::Pending::Resource(p)) = &g.runner_pending else {
        return Value::Null;
    };
    match choice {
        Choice::Card(uid) => {
            let Some(card) = g.piece(uid) else {
                return Value::Null;
            };
            let mut row = match p.question {
                Forfeit => actions::select(g, card, "forfeit"),
                Reveal(n) => {
                    let Some(i) = g.corp.deck.iter().take(n).position(|q| q.uid == uid) else {
                        return Value::Null;
                    };
                    let mut row = printed(card.id).action("choice");
                    row["id"] = card.id.name().into();
                    row["cardPick"] = true.into();
                    row["deckPosition"] = (i + 1).into();
                    row
                }
                Install => actions::pick_install(g, card),
                Recover { .. } => actions::select(g, card, "recover"),
                _ => actions::select(g, card, "trash"),
            };
            if let Recover { top } = p.question {
                let verb = if top { "To top" } else { "To bottom" };
                row["pickVerb"] = verb.into();
                row["pickVerbMessage"] = msg(verb).fields;
            }
            row
        }
        Choice::Accept => actions::answer(true),
        Choice::Decline => {
            let (label, purpose, default) = match &p.question {
                Offer(_) => return actions::answer(false),
                Recover { .. } => (msg("Leave in heap"), "recover", false),
                Sabotage { amount, picked } => {
                    let count = picked.len();
                    let remaining = amount - count;
                    let caption = if count == 0 {
                        number("Trash {0} from R&D", remaining as i64)
                    } else {
                        Message {
                            text: format!("Trash {count} from HQ + {remaining} from R&D"),
                            fields: json!({"key":"Trash {0} from HQ + {1} from R&D","args":{"0":count,"1":remaining}}),
                        }
                    };
                    (caption, "trash", false)
                }
                _ => (msg("Decline"), "trash", true),
            };
            let mut row = label.action("choice");
            row["mode"] = "decline".into();
            row["pickPurpose"] = purpose.into();
            row["defaultDecline"] = default.into();
            row
        }
    }
}
