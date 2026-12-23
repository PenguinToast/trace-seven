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

/// Historical full-hand reveals (and reveals with one card withheld)
/// listed the cards in hand order. Today's journal and both seats get
/// the same prints in canonical order. Deck reveals stay positional.
pub(super) fn verify(
    resolved: &Game,
    restored: &Game,
    aliases: &Aliases,
    before: &Value,
    expected: &Value,
) {
    use trace7_rules::{Location, Occurrence};
    let mut expected = expected.clone();
    assert_eq!(
        resolved.revealed, restored.revealed,
        "reveal changed on restore"
    );
    // A random sample from HQ or grip is already in an independent,
    // intentional order. Do not normalize it as a full-hand disclosure.
    if restored.revealed.len() > 1
        && before["cursor"] == json!(restored.random_index)
        && resolved.activity().events.iter().any(|entry| {
            matches!(&entry.fact,
                Occurrence::Reveal { from: Some(Location::Hand), ids, .. }
                if ids == &restored.revealed)
        })
    {
        let owner = restored.revealed[0].card().side.name();
        let hand = before[format!("{owner}.hand")].as_array().unwrap();
        assert!(hand.len().abs_diff(restored.revealed.len()) <= 1);
        for seat in expected["seats"].as_array_mut().unwrap() {
            let prints = seat["revealed"].as_array_mut().unwrap();
            assert_eq!(prints.len(), restored.revealed.len());
            // Check the original private sequence, including multiplicity,
            // before comparing the anonymous disclosure at this boundary.
            let mut prior = hand.iter();
            for print in prints.iter() {
                assert!(
                    prior.any(|p| p == print || &p[0] == print),
                    "missing {print} in {owner}'s hand"
                );
            }
            prints.sort_unstable_by(|a, b| a.as_str().unwrap().cmp(b.as_str().unwrap()));
        }
    }
    assert_eq!(information(restored, aliases), expected, "knowledge");
}
