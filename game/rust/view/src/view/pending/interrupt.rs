use super::*;
use crate::prevention::interrupt::{cause, copies, paired_damage, tags};
use trace7_cards::selection::Interrupt::{self, *};

pub(super) fn pick(g: &Game, p: &Piece) -> Value {
    let mut row = target(g, p, "select", "trash");
    row["pickVerbMessage"] = msg("Trash").fields;
    row
}

pub(super) fn prompt(g: &Game, source: Uid, rule: Interrupt) -> Message {
    let Some(p) = g.piece(source) else {
        return msg("Choose");
    };
    let name = printed(p.id);
    match rule {
        RemoveToContinue => {
            let source = cause(g, rule).map_or_else(|| msg("The Corp"), |t| printed(t.id));
            let key = "{0} would end the run. Remove {1} from the game to stop this effect only?";
            Message {
                fields: json!({"key":key,"args":{"0":source.fields,"1":name.fields}}),
            }
        }
        TrashToReduce => {
            let base = crate::trace::pending(g).unwrap_or(0);
            let key = "Trash {1} to reduce base trace {0} to 0? The Corp can still boost it.";
            let question = Message {
                fields: json!({"key":key,"args":{"0":base,"1":name.fields}}),
            };
            if let Some(t) = cause(g, rule) {
                printed(t.id).join(" · ", question)
            } else {
                question
            }
        }
        _ => name,
    }
}

pub(super) fn answer(g: &Game, source: Uid, rule: Interrupt, yes: bool) -> Value {
    let Some(p) = g.piece(source) else {
        return actions::answer(yes);
    };
    let label = match rule {
        RemoveToContinue if yes => msg("Remove · continue"),
        RemoveToContinue => nested("Keep {0}", printed(p.id)),
        TrashToReduce if yes => nested("Trash {0}", printed(p.id)),
        TrashToReduce if copies(g, source).nth(1).is_some() => {
            let mut row = msg("Keep all").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row["pickPurpose"] = "trash".into();
            return row;
        }
        TrashToReduce => msg("Keep it"),
        ChooseThreat if yes => msg("Prevent 1 tag"),
        ChooseThreat => nested("Prevent {0}", number("{0} net damage", paired_damage(g))),
        TrashForTrace if yes => {
            let mut row = actions::answer(true);
            let prevent = if paired_damage(g) > 0 {
                msg("Prevent")
            } else {
                let amount = if tags(g) > 0 {
                    usize::from(tags(g))
                } else {
                    g.pending_net()
                };
                number("Prevent {0}", amount as i64)
            };
            let detail = msg("Trace unsuccessful").join(" · ", prevent);
            row["terms"] = json!({"cost":msg("Trash this card").fields,"effect":msg("Trace").fields,"detail":detail.fields});
            return row;
        }
        _ => return actions::answer(yes),
    };
    let mut row = label.action("choice");
    row["answer"] = yes.into();
    row
}
