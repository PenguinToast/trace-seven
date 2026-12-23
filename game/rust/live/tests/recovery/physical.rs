//! Check physical copies independently of the public names and mutable
//! handles. The checkpoint import assigns each physical copy its own uid.
use super::{Game, Piece, Side, Value, json, view};

pub(super) fn verify(g: &Game, names: &[String], expected: &Value) {
    for (zone, value) in expected.as_object().unwrap() {
        let pile: &[Piece] = match zone.as_str() {
            "corp.discard" => &g.corp.discard,
            "corp.hand" => &g.corp.hand,
            "corp.scored" => &g.corp.scored,
            "runner.scored" => &g.runner.scored,
            "marked" => {
                let marks = g
                    .runner_state
                    .marked_ice
                    .iter()
                    .filter_map(|&(source, target)| {
                        Some([&names[source as usize], &names[target? as usize]])
                    })
                    .collect::<Vec<_>>();
                assert_eq!(&json!(marks), value, "marked ice");
                continue;
            }
            "penalty" => {
                let (effect, uid) = super::pending_subject(g);
                assert_eq!(effect, "penalty");
                assert_eq!(&names[uid as usize], value);
                continue;
            }
            "runner.hand" => &g.runner.hand,
            "runner.discard" => &g.runner.discard,
            "rig" => &g.rig,
            "rd" => &g.corp.deck[..g.corp.deck.len().min(3)],
            "hosts" => {
                let mut hosts = json!({});
                for (uid, name) in names.iter().enumerate() {
                    if let Some(host) = g.piece(uid as u32).and_then(|p| p.host) {
                        hosts[name] = json!(names[host as usize]);
                    }
                }
                assert_eq!(&hosts, value, "hosts");
                continue;
            }
            "servers" => {
                let boards = [Side::Corp, Side::Runner].map(|s| view::recorded(g, s));
                for row in value.as_array().unwrap() {
                    let site = g.server(row[0].as_str().unwrap()).unwrap();
                    let key = row[1].as_str().unwrap();
                    let slot = row[2].as_u64().unwrap() as usize;
                    let p = match key {
                        "ice" => &site.ice[slot],
                        "root" => &site.root[slot],
                        _ => panic!("unknown server zone {key}"),
                    };
                    assert_eq!(names[p.uid as usize], row[3]);
                    assert_eq!(p.faceup, row[4]);
                    assert_eq!(p.runner_seen, row[5]);
                    for (i, board) in boards.iter().enumerate() {
                        let area = board["servers"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|s| s["id"] == row[0])
                            .unwrap();
                        let card = &area[key][slot];
                        assert_eq!(card["id"], row[6 + i][0], "{key} seat {i} face");
                        assert_eq!(card["seenId"], row[6 + i][1], "{key} seat {i} memory");
                    }
                }
                continue;
            }
            _ => panic!("unknown physical copy zone {zone}"),
        };
        let ids = pile
            .iter()
            .map(|p| &names[p.uid as usize])
            .collect::<Vec<_>>();
        assert_eq!(&json!(ids), value, "physical copies in {zone}");
    }
}
