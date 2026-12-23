//! Keep the two labels tied to the Corp's original split. The Runner's
//! second choice applies the complement without renaming it to group A.
use super::*;

use crate::corp_extra::{partition, trash_targets};
use trace7_cards::orders::Clause;

fn instructions(g: &Game) -> trace7_cards::orders::Partition {
    g.prompt
        .and_then(|p| partition(g, p.source))
        .expect("validated split prompt")
}

fn label(g: &Game, clause: &Clause) -> Message {
    if let Some((kind, empty)) = clause.fallback
        && trash_targets(g, kind).next().is_none()
    {
        return msg(empty);
    }
    msg(clause.label)
}

pub(super) fn prompt(g: &Game, v: &mut Value, group: Option<u8>) -> Message {
    v["splitEffects"] = Value::Array(
        instructions(g)
            .clauses()
            .iter()
            .map(|c| label(g, c).fields)
            .collect(),
    );
    if let Some(mask) = group {
        v["splitGroupA"] = mask.into();
        msg("Choose which group applies to you.")
    } else {
        msg("Split the effects. The Runner chooses A or B.")
    }
}

fn heading(g: &Game, mask: u8, name: &str) -> Message {
    let group = Message {
        text: name.to_owned(),
        fields: json!({"key": "{0}", "args": {"0":name}}),
    };
    let selected = instructions(g).group(mask).map(|c| label(g, c));
    match Message::series(selected) {
        Some(effects) => group.join(" — ", effects),
        None => group,
    }
}

pub(super) fn choice(g: &Game, mask: u8, choosing_split: bool) -> Value {
    let mut row = if choosing_split {
        let a = heading(g, mask, "A");
        let b = heading(g, instructions(g).complement(mask), "B");
        let terms = json!({"effect":a.fields,"detail":b.fields});
        let mut row =
            abilities::pair("{effect} · {detail}", "effect", &a, "detail", &b).action("choice");
        row["terms"] = terms;
        row
    } else {
        let first = g
            .prompt
            .is_some_and(|p| p.effect == Effect::Corp(CorpEffect::Partition(Some(mask))));
        heading(g, mask, if first { "A" } else { "B" }).action("choice")
    };
    row["splitMask"] = mask.into();
    row
}
