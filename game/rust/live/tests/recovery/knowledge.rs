//! Credits, piles and winners do not distinguish two copies of the same
//! host or indicate which seat may see a private look.
use super::{Aliases, Game, Side, Value, json, view};

fn handle<'a>(v: &'a Value, aliases: &'a Aliases) -> Option<&'a str> {
    v.as_str()
        .map(|k| aliases.get(k).map(String::as_str).unwrap_or(k))
}

fn seat(g: &Game, side: Side, aliases: &Aliases) -> Value {
    let board = view::recorded(g, side);
    let mut choices = Vec::new();
    for choice in board["choices"].as_array().into_iter().flatten() {
        let mut row = choice.clone();
        row.as_object_mut().unwrap().retain(|k, _| {
            matches!(
                k.as_str(),
                "source" | "id" | "card" | "server" | "valueMessage"
            )
        });
        for key in ["source", "card"] {
            if let Some(uid) = handle(&choice[key], aliases) {
                row[key] = uid.into();
            }
        }
        choices.push(row);
    }
    let mut hosted = Vec::new();
    for server in board["servers"].as_array().unwrap() {
        for ice in server["ice"].as_array().unwrap() {
            for card in ice["hosted"].as_array().into_iter().flatten() {
                hosted.push(json!([
                    handle(&ice["uid"], aliases),
                    ice["id"],
                    handle(&card["uid"], aliases),
                    card["id"]
                ]));
            }
        }
    }
    json!({
        "choices": choices,
        "hosted": hosted,
        "looks": g.looks[side as usize],
        "revealed": g.revealed
    })
}

pub(super) fn information(g: &Game, aliases: &Aliases) -> Value {
    let seats = [Side::Corp, Side::Runner].map(|side| seat(g, side, aliases));
    let suppressed = g
        .rig
        .iter()
        .filter(|p| g.suppressed(p.uid))
        .map(|p| aliases[&g.handle(p)].as_str())
        .collect::<Vec<_>>();
    json!({"seats": seats, "suppressed": suppressed})
}
