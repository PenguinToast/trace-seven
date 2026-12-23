//! Granted operations must keep separate causes across choices and saves.
use super::*;

fn history(t: &Table, viewer: &str, field: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|f| f.view(viewer)[field].as_array().unwrap().clone())
        .collect()
}

#[test]
fn plutus_grants_the_play_but_only_the_corp_sees_the_drawn_copies() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"corp","active":"runner","clicks":0,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
            "discard":["predictive_planogram"],"deck":["hedge_fund","ice_wall","tithe","palisade","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"plutus","rezzed":true}]}]
    }));
    let g = t.game.trusted_game();
    let op = g.corp.discard[0].uid;
    let three: Vec<_> = g.corp.deck.iter().take(3).map(|p| p.uid).collect();
    t.step(Action::EndTurn);
    t.step(Action::Select(op));
    t.step(Action::Answer(false));
    let g = t.game.trusted_game();
    assert!(g.corp.removed.iter().any(|p| p.uid == op));
    assert!(
        three
            .iter()
            .all(|&uid| g.corp.hand.iter().any(|p| p.uid == uid))
    );
    let handles: Vec<_> = three.iter().map(|&uid| g.uid(uid)).collect();
    for viewer in ["runner", "corp", "public"] {
        assert!(
            t.lines(viewer)
                .contains(&"corp plays Predictive Planogram · Plutus".to_owned()),
            "{viewer} {:?}",
            t.lines(viewer)
        );
        let events = history(&t, viewer, "events");
        let play = events.iter().find(|e| e["kind"] == "play").unwrap();
        let draw = events
            .iter()
            .find(|e| e["kind"] == "draw" && e["count"] == 3)
            .unwrap();
        assert_eq!(draw["source"], "predictive_planogram");
        assert_eq!(draw["action"], play["action"]);
        assert_eq!(draw["cause"]["playEvent"], play["eventId"]);
        assert_eq!(
            draw.get("uids").cloned(),
            (viewer == "corp").then(|| json!(handles))
        );
    }
}

fn pair(via_grant: bool) -> Table {
    let first = if via_grant {
        "sudden_commandment"
    } else {
        "mitosis"
    };
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,
            "hand":[first,"mitosis","urtica_cipher","offworld_office"],
            "deck":["hedge_fund","ice_wall","tithe","palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}
    }));
    let [played, granted, installed] =
        std::array::from_fn(|i| t.game.trusted_game().corp.hand[i].uid);
    t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==played));
    if via_grant {
        t.step(Action::Select(granted));
    }
    t.step(Action::Select(installed));
    t
}

#[test]
fn a_granted_mitosis_owns_both_the_hidden_install_and_its_delayed_counters() {
    let mut t = pair(true);
    t.step(Action::Answer(false));
    for viewer in ["corp", "runner", "omni", "public"] {
        let events = history(&t, viewer, "events");
        let play = |print: &str| {
            events
                .iter()
                .find(|e| e["kind"] == "play" && e["id"] == print)
                .unwrap()
        };
        let grant = play("sudden_commandment");
        let op = play("mitosis");
        let placed = events.iter().find(|e| e["kind"] == "install").unwrap();
        assert_eq!(placed["source"], "mitosis");
        assert_eq!(
            placed.get("id").cloned(),
            matches!(viewer, "corp" | "omni").then(|| json!("urtica_cipher"))
        );
        let cause =
            |e: &Value| json!({"kind":"card","id":e["id"],"uid":e["uid"],"playEvent":e["eventId"]});
        let rows = history(&t, viewer, "logMessages");
        let actual: Vec<_> = rows[rows.len() - 3..]
            .iter()
            .map(|l| l["cause"].clone())
            .collect();
        assert_eq!(actual, [cause(grant), cause(op), cause(op)], "{viewer}");
        let lines = t.lines(viewer);
        assert!(
            lines.ends_with(&[
                "corp plays Mitosis · Sudden Commandment".into(),
                "Corp installs a card in Server 1 · Mitosis".into(),
                "Corp places 2 advancement counters on a facedown card · Mitosis".into(),
            ]),
            "{viewer} {lines:?}"
        );
    }
}

#[test]
fn the_first_install_is_named_privately_and_advanced_when_the_second_is_declined() {
    let mut t = pair(false);
    let frame = t.frames.last().unwrap();
    assert!(
        frame.view("corp")["pickHintMessage"]
            .to_string()
            .contains("Urtica Cipher")
    );
    for viewer in ["runner", "public"] {
        let board = frame.view(viewer);
        assert!(board.get("pickHintMessage").is_none());
        assert!(!board.to_string().contains("Urtica Cipher"));
    }
    let g = t.game.trusted_game();
    let trap = &g.server("remote1").unwrap().root[0];
    let uid = trap.uid;
    let op = g
        .corp
        .resolving
        .iter()
        .find(|p| p.id.name() == "mitosis")
        .unwrap()
        .uid;
    assert_eq!(trap.advancement, 0);
    t.step(Action::Answer(false));
    let g = t.game.trusted_game();
    assert_eq!(g.piece(uid).unwrap().advancement, 2);
    assert!(g.score_locks.iter().any(|l| l.target == Some(uid)));
    let handle = g.uid(uid);
    assert!(
        !t.last()[0]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "rez" && a["card"] == handle)
    );
    let choices = &t.frames.last().unwrap().view("public")["choices"];
    assert!(
        choices.as_array().is_some_and(|rows| rows
            .iter()
            .any(|r| r["source"] == g.uid(op) && r["card"] == handle)),
        "{choices}"
    );
    assert!(!choices.to_string().contains("urtica_cipher"));
}

#[test]
fn only_the_attacked_root_is_marked_for_each_authorized_view() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"],"hand":["diesel","corroder"]},
        "servers":[{"id":"remote1","root":["urtica_cipher"],"ice":["palisade"]},{"id":"remote2","root":["offworld_office"]}],
        "rig":["light_the_fire"]
    }));
    let g = t.game.trusted_game();
    let ice = g.uid(g.server("remote1").unwrap().ice[0].uid);
    t.step(Action::Ability {
        uid: g.rig[0].uid,
        index: 0,
    });
    t.step(Action::Runner(trace7_rules::runner::Choice::Run(
        "remote1".into(),
    )));
    assert!(t.game.trusted_game().run.is_some());
    for viewer in ["corp", "runner", "public"] {
        let v = t.frames.last().unwrap().view(viewer);
        let servers = v["servers"].as_array().unwrap();
        let attacked = servers.iter().find(|s| s["id"] == "remote1").unwrap();
        let other = servers.iter().find(|s| s["id"] == "remote2").unwrap();
        assert_eq!(
            attacked["root"][0]["suppressed"],
            json!({"source":"light_the_fire","until":"run"}),
            "{viewer}"
        );
        assert_eq!(
            attacked["root"][0]["id"].as_str(),
            (viewer == "corp").then_some("urtica_cipher")
        );
        assert_eq!(attacked["ice"][0]["uid"], ice);
        assert!(attacked["ice"][0].get("suppressed").is_none());
        assert!(other["root"][0].get("suppressed").is_none());
    }
}

#[test]
fn a_second_purge_can_remove_new_virus_counters_without_earning_the_first_purge_income() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"mavirus","rezzed":true}]},
          {"id":"remote2","root":[{"id":"cyberdex_sandbox","counters":{"advancement":trace7_rules::id("cyberdex_sandbox").unwrap().card().advancement.unwrap()}}]}],
        "rig":["pelangi"]
    }));
    let g = t.game.trusted_game();
    let source = g.server("remote1").unwrap().root[0].uid;
    let agenda = g.server("remote2").unwrap().root[0].uid;
    t.step(Action::Ability {
        uid: source,
        index: 0,
    });
    // The reference installs Pelangi between purges. Keep that fixture
    // change separate from the two moves whose receipts we are testing.
    let mut next = t.game.trusted_game().clone();
    next.generation = 0;
    let amount = 2;
    next.rig[0].virus = amount;
    let handle = next.uid(next.rig[0].uid);
    let credits = next.corp.credits;
    t.game = ManualMatch::opened(next);
    t.step(Action::Score(agenda));
    if t.game.menu(Corp).contains(&Action::Select(agenda)) {
        t.apply(Action::Select(agenda));
    }
    t.step(Action::Answer(true));
    let g = t.game.trusted_game();
    assert_eq!(g.rig[0].virus, 0);
    assert_eq!(g.corp.credits, credits);
    let effects: Vec<_> = history(&t, "runner", "events")
        .into_iter()
        .filter(|e| e["kind"] == "purge")
        .map(|e| e["removed"].clone())
        .collect();
    assert_eq!(
        effects,
        [json!([]), json!([{"uid":handle,"amount":amount}])]
    );
}

#[test]
fn the_paid_break_hint_and_turn_restriction_share_the_originating_ice() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]},
            {"id":"rd","ice":[{"id":"f2p","rezzed":true},{"id":"hakarl_1_0","rezzed":false}]}],
        "rig":[{"id":"pelangi","counters":{"virus":2}}]
    }));
    let g = t.game.trusted_game();
    let ice = g.server("rd").unwrap().ice[0].uid;
    let hakarl = g.server("rd").unwrap().ice[1].uid;
    let pay = g.server("remote1").unwrap().root[0].uid;
    let pelangi = g.rig[0].uid;
    t.step(Action::Run("rd".into()));
    t.choose(|a| matches!(a,Action::Rez{uid,..} if *uid==hakarl));
    t.step(Action::Select(pay));
    // The reference starts a separate encounter with the inner ice.
    let mut g = t.game.trusted_game().clone();
    assert!(!g.piece(pay).unwrap().rezzed);
    let run = g.run.as_mut().unwrap();
    run.position = 1;
    run.ice = Some(ice);
    for _ in 0..12 {
        if g.actions().contains(&Action::Ability {
            uid: pelangi,
            index: 0,
        }) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(Action::Ability {
        uid: pelangi,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Runner(trace7_rules::runner::Choice::Subtype(
        "bioroid".into(),
    )))
    .unwrap();
    for _ in 0..8 {
        if g.side == Runner {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let v = view::view(&g, Runner, &g.actions());
    let lock = v["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["source"] == g.uid(hakarl))
        .unwrap();
    let hints = crate::native::matches::hints::explain(&v, &g).unwrap();
    let reason = &hints[g.uid(ice)][0]["reason"];
    assert_eq!(reason["key"], "@join", "{hints}");
    assert_eq!(
        reason["args"]["0"],
        view::printed_title(g.piece(hakarl).unwrap().id)
    );
    assert_eq!(reason["args"]["separator"], "\n");
    assert_eq!(reason["args"]["1"], lock["effectMessage"]);
    let effect = lock["effectMessage"]["key"].as_str().unwrap();
    assert!(
        t.lines("runner").iter().any(|s| s.contains(effect)),
        "{:?}",
        t.lines("runner")
    );
}

#[test]
fn switching_twice_does_not_identify_a_hidden_card_in_an_observer_view_or_preparation() {
    use crate::native::matches::{Match, Timing, test_seats};
    use trace7_rules::run::Window;
    crate::native::KEY.get_or_init(|| [42; 32]);
    let m: Match = serde_json::from_value(json!({
        "id":"quoted","title":"Swap","seed":"seed","at":10,"room":"abc",
        "revision":7,"branch":1,"head":7,"score":{},"seats":test_seats()
    }))
    .unwrap();
    for (phase, manual) in [
        (Window::EncounterIce, false),
        (Window::EncounterIce, true),
        (Window::Movement, false),
        (Window::Movement, true),
    ] {
        let mut first_offer = None;
        for same in [false, true] {
            let mut t = Table::position(json!({
                "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"],
                    "hand":["tithe","whitespace"],"scored":[{"id":"project_yagi_uda","counters":{"agenda":2}}]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"deck":["sure_gamble"]},
                "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]
            }));
            t.step(Action::Run("rd".into()));
            let mut g = t.game.trusted_game().clone();
            let old = g.server("rd").unwrap().ice[0].uid;
            let other = g.corp.hand[1].uid;
            let first = g.corp.hand[0].uid;
            let source = g.corp.scored[0].uid;
            for _ in 0..12 {
                if g.side == Corp && g.window() == Some("encounter-ice") {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            let r = g.run.as_mut().unwrap();
            r.subs[0].fired = true;
            r.phase = phase;
            assert_eq!(view::view(&g, Runner, &[])["run"]["ice"], g.uid(old));
            g.generation = 0;
            t.game = ManualMatch::opened(g);
            t.game.set_priority([manual, false], false, false);
            let second = if same { old } else { other };
            for (outgoing, incoming) in [(old, first), (first, second)] {
                t.step(Action::Ability {
                    uid: source,
                    index: 0,
                });
                if manual {
                    assert_eq!(t.game.menu(Corp), [Action::Select(outgoing)]);
                    t.apply(Action::Select(outgoing));
                }
                // The occupied slot is forced. Both HQ replacements must
                // remain available, even when the old copy is one of them.
                let menu = t.game.menu(Corp);
                assert_eq!(menu.len(), 2);
                for card in &t.game.trusted_game().corp.hand {
                    assert!(menu.contains(&Action::Select(card.uid)));
                }
                t.apply(Action::Select(incoming));
                assert_eq!(t.game.trusted_game().side, Runner);
                assert!(t.game.menu(Runner).contains(&Action::Answer(true)));
                t.apply(Action::Answer(false));
            }
            let g = t.game.trusted_game();
            for viewer in ["runner", "public"] {
                let v = t.frames.last().unwrap().view(viewer);
                let face = &v["servers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|s| s["id"] == "rd")
                    .unwrap()["ice"][0];
                assert_eq!(face["uid"], g.uid(second));
                assert!(face.get("id").is_none());
                assert!(v["run"].get("ice").is_none());
            }
            let mut out = json!({});
            Timing::smart().expose_preparation(&m, &t.game, Runner, &mut out);
            let prompt = out.get("prepare").unwrap_or_else(|| {
                panic!(
                    "missing preparation at {:?} {:?} {:?}",
                    g.phase_name(),
                    g.window(),
                    g.side
                )
            });
            assert!(prompt.get("ice").is_none());
            if let Some(other) = first_offer {
                assert_eq!(*prompt, other);
            }
            first_offer = Some(prompt.clone());
        }
    }
}
