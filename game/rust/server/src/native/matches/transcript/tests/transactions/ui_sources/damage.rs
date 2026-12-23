use super::*;
use DamageType::{Core, Meat, Net};

/// The reference cases issue instructions from unrezzed and private copies
/// independently of their printed timings. Resolve real damage effects and
/// their interruptions in a legal pass window.
pub(super) fn hits(
    grip: &[&str],
    protection: bool,
    queue: impl FnOnce(&Game) -> Vec<(Uid, DamageType, u16)>,
) -> Table {
    let mut t = table(
        "corp",
        json!({"hand":["neurospike"]}),
        json!({"hand":grip,"deck":["diesel","mayfly"]}),
        json!([{"id":"hq","ice":[{"id":"karuna","rezzed":true}]},
               {"id":"rd","ice":[{"id":"karuna","rezzed":true}]},
               {"id":"remote1","root":[{"id":"urtica_cipher","rezzed":false}]}]),
    );
    if protection {
        t = table(
            "corp",
            json!({"hand":["neurospike"]}),
            json!({"hand":grip}),
            json!([{"id":"rd","ice":[{"id":"karuna","rezzed":true}]},
               {"id":"remote1","root":[{"id":"prana_condenser","rezzed":true}]}]),
        );
    }
    edit(&mut t, |g| {
        g.begin_recording();
        for (uid, kind, n) in queue(g).into_iter().rev() {
            g.effects(Corp, uid, &[Effect::Damage(kind, n)]).unwrap();
        }
    });
    t.apply(Action::Continue);
    t
}

fn karuna(g: &Game) -> Uid {
    g.server("rd").unwrap().ice[0].uid
}

#[test]
fn prevention_records_the_remaining_hit_and_never_creates_a_fully_prevented_one() {
    let mut t = hits(&["sure_gamble", "diesel"], true, |g| {
        vec![(karuna(g), Net, 2), (karuna(g), Net, 1)]
    });
    let g = t.game.trusted_game();
    let handle = g.uid(karuna(g));
    for seat in AUDIENCES {
        assert!(events(&t, seat, "damage").is_empty());
        assert_eq!(
            t.frames.last().unwrap().view(seat)["incomingDamage"],
            json!({"type":"net","source":"karuna","amount":2,"prevented":0}),
            "{seat}"
        );
    }
    t.step(Action::Answer(true));
    t.step(Action::Answer(true));
    let lost = &t.game.trusted_game().runner.discard;
    assert_eq!(lost.len(), 1);
    for seat in AUDIENCES {
        let damage = events(&t, seat, "damage");
        assert_eq!(damage.len(), 1, "{seat}: {damage:?}");
        assert_eq!(damage[0]["amount"], 1);
        assert_eq!(damage[0]["source"], "karuna");
        assert_eq!(damage[0]["sourceUid"], handle);
        assert_eq!(damage[0]["lost"][0]["id"], lost[0].id.name());
        let prevented = events(&t, seat, "prevent");
        assert_eq!(prevented.len(), 2);
        for (event, remaining) in prevented.iter().zip([1, 0]) {
            assert_eq!(event["id"], "prana_condenser");
            assert_eq!(
                event["damage"],
                json!({"type":"net","prevented":1,"remaining":remaining})
            );
        }
        assert!(
            t.frames
                .last()
                .unwrap()
                .view(seat)
                .get("incomingDamage")
                .is_none()
        );
    }
}

#[test]
fn damage_names_the_public_ice_copy_but_never_identifies_hq_or_the_hidden_root_to_opponents() {
    let t = hits(&["sure_gamble"; 3], false, |g| {
        vec![
            (karuna(g), Net, 1),
            (g.server("remote1").unwrap().root[0].uid, Net, 1),
            (g.corp.hand[0].uid, Net, 1),
        ]
    });
    let g = t.game.trusted_game();
    for seat in AUDIENCES {
        let damage = events(&t, seat, "damage");
        assert_eq!(damage.len(), 3);
        let owns = matches!(seat, "corp" | "omni");
        assert_eq!(damage[0]["sourceUid"], g.uid(karuna(g)));
        assert_eq!(
            damage[1]["source"].as_str(),
            owns.then_some("urtica_cipher"),
            "{seat} {damage:?}"
        );
        assert_eq!(
            damage[1]["sourceUid"].as_str(),
            owns.then(|| g.uid(g.server("remote1").unwrap().root[0].uid))
                .as_deref()
        );
        assert_eq!(damage[2]["source"].as_str(), owns.then_some("neurospike"));
        assert!(damage[2].get("sourceUid").is_none());
    }
}

#[test]
fn interrupting_damage_shows_only_the_threat_to_waiting_viewers() {
    let mut t = hits(&["sure_gamble"], true, |g| {
        vec![(g.corp.hand[0].uid, Net, 1)]
    });
    for seat in AUDIENCES {
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(v["incomingDamage"]["amount"], 1);
        assert_eq!(
            v["incomingDamage"]["source"].as_str(),
            matches!(seat, "corp" | "omni").then_some("neurospike"),
            "{seat}"
        );
    }
    t.step(Action::Answer(true));
    for seat in ["public", "runner"] {
        assert!(events(&t, seat, "damage").is_empty());
        assert!(
            !t.frames.last().unwrap().view(seat)["events"]
                .to_string()
                .contains("neurospike")
        );
    }
}

#[test]
fn the_lethal_hit_owns_the_result_and_redacts_its_hidden_source() {
    let t = hits(&["sure_gamble"], false, |g| {
        vec![(karuna(g), Net, 1), (g.corp.hand[0].uid, Net, 1)]
    });
    for seat in AUDIENCES {
        let damage = events(&t, seat, "damage");
        assert_eq!(damage.len(), 2);
        assert_eq!(damage[0]["lethal"], false);
        assert_eq!(damage[0]["lost"][0]["id"], "sure_gamble");
        assert_eq!(damage[1]["lethal"], true);
        assert_eq!(damage[1]["lost"], json!([]));
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(
            damage[1]["source"].as_str(),
            matches!(seat, "corp" | "omni").then_some("neurospike"),
            "{seat}"
        );
        assert_eq!(v["flatline"]["kind"], "damage");
        assert_eq!(v["flatline"]["source"], damage[1]["source"]);
        // An effect from HQ never announces a physical ability. Even the
        // Corp and omniscient replay receive only its title as the cause.
        assert!(damage[1].get("action").is_none(), "{seat}");
        assert!(v.get("resultAction").is_none(), "{seat}");
        let cause = &damage[1]["cause"];
        if matches!(seat, "corp" | "omni") {
            assert_eq!(cause, &json!({"kind":"card","id":"neurospike"}), "{seat}");
        } else {
            assert_eq!(cause, &json!({"kind":"hidden"}), "{seat}");
        }
    }
}

#[test]
fn losses_keep_distinct_original_grip_handles_even_after_a_redraw() {
    let t = hits(&["sure_gamble"; 3], false, |g| vec![(karuna(g), Meat, 2)]);
    let prior = t.game.trusted_game().runner.discard.clone();
    assert_eq!(prior.len(), 2);
    let original = events(&t, "runner", "damage");
    let lost = original[0]["lost"].as_array().unwrap();
    assert_eq!(lost.len(), 2);
    assert_ne!(lost[0]["uid"], lost[1]["uid"]);
    assert!(lost.iter().all(|l| l["uid"].is_string()));
    for seat in ["public", "corp"] {
        let damage = events(&t, seat, "damage");
        assert_eq!(
            damage[0]["lost"],
            json!([{"id":"sure_gamble"},{"id":"sure_gamble"}])
        );
    }
    let mut g = t.game.trusted_game().clone();
    let other = g.runner.hand[0].uid;
    g.trash(other).unwrap();
    let mut recovered = g.runner.discard.remove(0);
    g.rotate(&mut recovered);
    assert_ne!(g.handle(&recovered), lost[0]["uid"]);
    g.runner.hand.push(recovered);
    g.draw(Runner, 2).unwrap();
    assert_eq!(g.runner.hand.len(), 3);
    assert_eq!(events(&t, "runner", "damage"), original);
    let single = hits(&["conduit"], false, |g| vec![(karuna(g), Core, 1)]);
    let damage = events(&single, "runner", "damage");
    assert_eq!(damage[0]["type"], "core");
    assert_eq!(damage[0]["lost"][0]["id"], "conduit");
}

/// Vary only which HQ card issued the instruction. The seats have identical
/// positions and event histories except for the private origin. Table checks
/// every event against the authenticated restore before returning a frame.
#[test]
fn changing_the_private_lethal_source_cannot_change_the_public_transcript_or_event_ids() {
    let hit = |slot: usize| {
        let mut t = table(
            "corp",
            json!({"hand":["neurospike","hedge_fund"]}),
            json!({"hand":[]}),
            json!([]),
        );
        edit(&mut t, |g| {
            g.begin_recording();
            g.effects(Corp, g.corp.hand[slot].uid, &[Effect::Damage(Net, 1)])
                .unwrap();
        });
        t.apply(Action::Continue);
        t
    };
    let first = hit(0);
    let second = hit(1);
    let a = first.frames.last().unwrap();
    let b = second.frames.last().unwrap();
    for viewer in AUDIENCES {
        let one = a.view(viewer);
        let two = b.view(viewer);
        if matches!(viewer, "public" | "runner") {
            assert_eq!(one, two, "A private slot changed the {viewer} view");
        }
        for (v, name) in [(&one, "neurospike"), (&two, "hedge_fund")] {
            let hit = v["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|event| event["kind"] == "damage")
                .unwrap();
            assert_eq!(hit["lethal"], true);
            assert!(hit.get("action").is_none());
            assert!(hit.get("sourceUid").is_none());
            assert!(v.get("resultAction").is_none());
            assert_eq!(v["resultCause"]["kind"], "event");
            assert!(v["resultCause"]["event"].as_str().is_some());
            assert_eq!(v["resultCause"]["event"], hit["eventId"]);
            assert!(
                v["logMessages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| row["cause"] == v["resultCause"] && row.get("action").is_none())
            );
            if matches!(viewer, "corp" | "omni") {
                assert_eq!(hit["cause"], json!({"kind":"card","id":name}));
                assert_eq!(v["flatline"]["source"], name);
            } else {
                assert_eq!(hit["cause"], json!({"kind":"hidden"}));
                assert!(v["flatline"].get("source").is_none());
            }
        }
    }
}
