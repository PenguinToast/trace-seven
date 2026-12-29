//! Render the accepted instruction from the original rules decision.
//! A displayed action can abbreviate the costs. No label, key or sibling
//! determines the quantity, target or scope of an answer.
use super::*;
use crate::terms::{AccessReply, Reply};

pub(super) fn access(g: &Game, c: &runner::Choice) -> Option<Value> {
    let (source, answer) = g.access_reply(c)?;
    let n = answer.extra();
    let mut row = match answer {
        AccessReply::Free(yes) => return Some(actions::answer(yes)),
        AccessReply::Power(_) => {
            let label = g
                .piece(source)
                .and_then(|p| g.ability_text(p)?.access_amounts?.amounts.get(n as usize));
            if let Some(label) = label {
                msg(label)
            } else if n == 0 {
                msg("None")
            } else {
                number("Spend {0}", n)
            }
        }
        AccessReply::Virus(_) => access_gain(n),
    }
    .action("choice");
    row["mode"] = n.into();
    if matches!(answer, AccessReply::Virus(_))
        && n >= 4
        && g.piece(source).is_some_and(|p| g.viruses(p) == n + 1)
    {
        row["amountOffer"] = json!({"value":n,"preferred":true});
    }
    Some(row)
}

fn access_gain(n: i16) -> Message {
    Message {
        fields: json!({"key":"Access {0}","args":{"0":format!("+{n}")}}),
    }
}

pub fn reply_instruction(g: &Game, a: &Action) -> Option<Value> {
    match g.reply(a)? {
        Reply::Access(_)
        | Reply::Deposit(_)
        | Reply::Skip(_)
        | Reply::Amount(_)
        | Reply::Prevent(_) => None,
        _ => {
            let mut row = action(g, a);
            let label = row.get_mut("labelMessage")?;
            label["key"].is_string().then(|| label.take())
        }
    }
}
