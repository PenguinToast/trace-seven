//! Resolve a stable instruction against the catalog. Only public display
//! data crosses the wire, never a private row token or journal ordinal.
use super::*;
use crate::run::cascade::{Change, Line, Prevented};
use trace7_cards::behavior::Damage;

fn label_message(row: &Line) -> Option<Value> {
    let replacement = row
        .replacement
        .and_then(definition)
        .and_then(|d| d.assignment);
    let mut sub = cards::resolved_sub(
        row.instruction.print(),
        row.instruction.lookup()?,
        replacement,
        row.no_end,
    );
    Some(sub["labelMessage"].take())
}

pub fn fired_message(g: &Game, receipt: crate::EventId) -> Option<Value> {
    let row = g
        .cascades()
        .flat_map(|c| &c.rows)
        .find(|r| r.receipt == Some(receipt))?;
    label_message(row)
}

fn damage(kind: Damage) -> &'static str {
    match kind {
        Damage::Net => "net",
        Damage::Meat => "meat",
        Damage::Core => "core",
    }
}

fn project_line(row: &Line) -> Value {
    let label = label_message(row).unwrap_or_else(|| msg("Subroutine").fields);
    let mut v = json!({"labelMessage":label,"status":row.status});
    if !row.effects.is_empty() {
        v["effects"] = Value::Array(
            row.effects
                .iter()
                .map(|&e| match e {
                    Change::Credits {
                        side,
                        before,
                        after,
                    } => json!({"kind":"credits","side":side.name(),"before":before,"after":after}),
                    Change::Tags { before, after } => {
                        json!({"kind":"tags","side":"runner","before":before,"after":after})
                    }
                    Change::Damage { kind, amount } => {
                        json!({"kind":"damage","type":damage(kind),"amount":amount})
                    }
                    Change::EndRun => json!({"kind":"endRun"}),
                })
                .collect(),
        );
    }
    if !row.prevented.is_empty() {
        v["prevented"]=Value::Array(row.prevented.iter().map(|&e|match e{
            Prevented::Damage{source,kind,amount}=>json!({"kind":"damage","source":source.name(),"type":damage(kind),"amount":amount}),
            Prevented::EndRun{source}=>json!({"kind":"endRun","source":source.name()}),
        }).collect());
    }
    v
}

pub(super) fn project(g: &Game) -> Vec<Value> {
    let mut rows = vec![];
    for c in g.cascades() {
        let uid = g.journal_handle(c.ice);
        let id = c.ice.print.name();
        let mut value = json!({"seq":c.seq,"owner":"legacy","complete":c.complete,
            "ice":{"uid":uid,"id":id},"rows":c.rows.iter().map(project_line).collect::<Vec<_>>()});
        if c.standalone {
            value["standalone"] = true.into();
        }
        if let Some(firing) = c.firing {
            value["action"] = json!({"kind":"subroutine","key":g.journal_action(firing.origin.invocation),"uid":uid,"id":id});
        }
        rows.push(value);
    }
    rows
}
