//! Purge previews and public counter removals on both sides.
use super::*;

fn purge_position(servers: Value, rig: Value) -> Value {
    let mut pos = position(servers, rig);
    pos["side"] = "corp".into();
    pos["clicks"] = 3.into();
    pos
}
fn removed(t: &Table, seat: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| {
            f.view(seat)["events"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["kind"] == "purge")
                .map(|e| e["removed"].clone())
                .collect::<Vec<_>>()
        })
        .collect()
}

// corpTiming:69
#[test]
fn an_empty_purge_spends_three_clicks_and_consumes_the_first_purge_trigger() {
    let mut t = Table::position(purge_position(
        json!([{"id":"remote1","root":[{"id":"cyberdex_sandbox","counters":{"advancement":4}}]}]),
        json!(["conduit"]),
    ));
    let g = t.game.trusted_game();
    let sandbox = g.server("remote1").unwrap().root[0].uid;
    assert_eq!(view::action(g, &Action::Purge)["emptyPurge"], true);
    t.step(Action::Purge);
    let g = t.game.trusted_game();
    assert_eq!(g.corp.clicks, 0);
    assert!(g.this_turn.purged);
    assert_eq!(removed(&t, "corp"), [json!([])]);
    t.step(Action::Score(sandbox));
    let g = t.game.trusted_game();
    for yes in [true, false] {
        assert!(g.actions().contains(&Action::Answer(yes)));
        let row = view::action(g, &Action::Answer(yes));
        assert_eq!(row["answer"], yes);
        assert_eq!(row["emptyPurge"] == true, yes, "{row}");
    }
    let credits = g.corp.credits;
    t.step(Action::Answer(true));
    assert_eq!(t.game.trusted_game().corp.credits, credits);
    assert_eq!(removed(&t, "runner"), [json!([]), json!([])]);
}

// corpTiming:90
#[test]
fn purges_report_actual_virus_removal_even_on_unrezzed_ice() {
    for corp in [true, false] {
        let mut t = Table::position(if corp {
            purge_position(
                json!([{"id":"hq","ice":[{"id":"palisade","rezzed":false,"counters":{"virus":2}}]}]),
                json!([]),
            )
        } else {
            purge_position(json!([]), json!([{"id":"conduit","counters":{"virus":2}}]))
        });
        let g = t.game.trusted_game();
        let target = if corp {
            g.server("hq").unwrap().ice[0].uid
        } else {
            g.rig[0].uid
        };
        let uid = g.uid(target);
        assert!(view::action(g, &Action::Purge).get("emptyPurge").is_none());
        t.step(Action::Purge);
        assert_eq!(t.game.trusted_game().piece(target).unwrap().virus, 0);
        for seat in BOTH {
            assert_eq!(removed(&t, seat), [json!([{"uid":uid,"amount":2}])]);
        }
    }
}

// corpTiming:107
#[test]
fn the_virus_count_and_the_purge_effect_are_separate() {
    for income in [true, false] {
        let mut pos = purge_position(json!([{"id":"hq","ice":["karuna"]}]), json!([]));
        if income {
            pos["corp"]["scored"] = json!(["cyberdex_sandbox"]);
        } else {
            pos["servers"][0]["ice"][0] = json!({"id":"karuna","hosted":["physarum_entangler"]});
        }
        let mut t = Table::position(pos);
        let g = t.game.trusted_game();
        let credits = g.corp.credits;
        assert!(view::action(g, &Action::Purge).get("emptyPurge").is_none());
        t.step(Action::Purge);
        let g = t.game.trusted_game();
        if income {
            assert_eq!(g.corp.credits, credits + 4);
        } else {
            assert!(
                g.runner
                    .discard
                    .iter()
                    .any(|p| p.id.name() == "physarum_entangler")
            );
        }
        assert_eq!(removed(&t, "runner"), [json!([])]);
        assert!(!g.has_purge_effect());
    }
}
