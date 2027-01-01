//! Session-visible declarations and reasons. Real requests resume at each step.
use super::paid::{at_ice, hint_list};
use super::*;
use trace7_live::manual::Game;
use trace7_rules::{cards::Central, corp_extra::orders::Choice as Order};

const TRIESTE: &str = "trieste_model_bioroids";
const LOCK: &str = "next_activation_command";
fn restricted(ice: &str, rig: Value) -> Game {
    let mut g = at_ice(
        "hq",
        json!([
            {"id":"hq","ice":[ice]},
            {"id":"remote1","root":[{"id":TRIESTE,"rezzed":true}]},
            {"id":"rd","ice":["palisade"]}
        ]),
        rig,
    );
    let source = g.server("remote1").unwrap().root[0].uid;
    let target = g.server("hq").unwrap().ice[0].uid;
    g.rez_marks.push((source, target));
    g
}
fn lockdown(g: &mut Game) {
    let mut p = g.corp.deck.pop().unwrap();
    p.id = trace7_rules::id(LOCK).unwrap();
    p.faceup = true;
    g.corp.resolving.push(p);
}
fn reasons(g: &Game, source: u32) -> Vec<Value> {
    hint_list(g, source)
        .into_iter()
        .filter(|a| a["kind"] == "break")
        .map(|a| a["reason"].clone())
        .collect()
}

fn mentions(message: &Value, name: &str) -> bool {
    let title = view::printed_title(trace7_rules::id(name).unwrap());
    fn has(v: &Value, title: &Value) -> bool {
        v == title
            || v["args"]
                .as_object()
                .is_some_and(|args| args.values().any(|v| has(v, title)))
    }
    has(message, &title)
}

// persistentChoices:10
#[test]
fn an_ice_target_log_uses_the_public_location_of_a_facedown_card() {
    let mut pos = position(
        json!([{"id":"hq","ice":[{"id":"ansel_1_0","rezzed":false}]}]),
        json!([]),
    );
    pos["runner"]["hand"] = json!(["boomerang"]);
    let mut t = Table::position(pos);
    let ice = t.game.trusted_game().server("hq").unwrap().ice[0].uid;
    t.choose(|a| matches!(a, Action::Install { .. }));
    let pick = Action::Runner(RunnerChoice::Pick(ice));
    if t.game.menu(Runner).contains(&pick) {
        t.apply(pick);
    }
    let public = t.frames.last().unwrap().view("public");
    assert_eq!(public["choices"][0]["card"], t.game.trusted_game().uid(ice));
    assert!(!public["choices"].to_string().contains("ansel_1_0"));
    assert!(public["servers"][0]["ice"][0]["id"].is_null());
    let lines = t.lines("public");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("Boomerang targets HQ · ice 1"),
        "{lines:?}"
    );
}

#[test]
fn hidden_hosted_ice_has_distinct_marks_without_disclosing_either_face() {
    for print in ["boomerang", "femme_fatale"] {
        let mut pos = position(
            json!([{"id":"hq","root":[{"id":"awakening_center","rezzed":true}],
                "ice":[{"id":"viktor_1_0","rezzed":false},{"id":"eli_1_0","rezzed":false}]}]),
            json!([]),
        );
        pos["runner"]["hand"] = json!([print]);
        let mut g = Table::position(pos).game.trusted_game().clone();
        let site = g.server_mut("hq").unwrap();
        let host = site.root[0].uid;
        let children = std::mem::take(&mut site.ice);
        let target = children[1].uid;
        for mut child in children {
            child.host = Some(host);
            site.root.push(child);
        }
        let label = g.uid(target);
        let mut t = Table::new(ManualMatch::opened(g));
        let install = t.advance_to(|a| matches!(a, Action::Install { .. }));
        let g = t.game.trusted_game();
        assert!(view::action(g, &install)["playWarningMessage"].is_null());
        let observed = g.observe(Runner, t.game.menu(Runner)).unwrap();
        let offer = observed
            .offers
            .iter()
            .find(|o| o.card.as_ref() == Some(&g.uid(g.runner.hand[0].uid)))
            .unwrap();
        assert!(!offer.play_warning);
        t.apply(install);
        let pick = Action::Runner(RunnerChoice::Pick(target));
        let g = t.game.trusted_game();
        let picks: Vec<_> = t
            .game
            .menu(Runner)
            .iter()
            .filter(|a| matches!(a, Action::Runner(RunnerChoice::Pick(_))))
            .map(|a| view::action(g, a))
            .collect();
        assert_eq!(picks.len(), 2);
        assert_ne!(picks[0]["labelMessage"], picks[1]["labelMessage"]);
        assert!(picks.iter().all(|a| a["id"].is_null()));
        t.apply(pick);
        let g = t.game.trusted_game();
        assert_eq!(
            g.observe(g.side, t.game.menu(g.side)).unwrap().rig[0]
                .marked_ice
                .as_ref(),
            Some(&label)
        );
        for viewer in ["runner", "public", "corp"] {
            let v = t.frames.last().unwrap().view(viewer);
            assert_eq!(v["choices"][0]["card"], label);
            let lines = t.lines(viewer);
            assert!(
                lines
                    .last()
                    .unwrap()
                    .ends_with("targets Hosted on HQ · root 1 · ice 2"),
                "{lines:?}"
            );
            if viewer != "corp" {
                for name in ["viktor_1_0", "eli_1_0"] {
                    assert!(!v.to_string().contains(name));
                }
            }
        }
    }
}

// persistentChoices:45
#[test]
fn the_breaker_hint_cites_the_ice_source_even_after_it_leaves_play() {
    let mut g = at_ice(
        "hq",
        json!([{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["hafrun"]}]),
        json!(["cleaver"]),
    );
    let target = g.rig[0].uid;
    let mut source = g
        .servers
        .iter_mut()
        .find(|s| s.id == "rd")
        .unwrap()
        .ice
        .pop()
        .unwrap();
    let lock = trace7_rules::run::BreakLock {
        source: (&source).into(),
        target: (&g.rig[0]).into(),
    };
    source.faceup = true;
    source.rezzed = false;
    g.corp.discard.push(source);
    g.run.as_mut().unwrap().prevent_breaks(lock);
    assert!(mentions(&reasons(&g, target)[0], "hafrun"));
    g.trash(target).unwrap();
    assert!(g.run.as_ref().unwrap().break_lock(target).is_none());
}

// persistentChoices:69
#[test]
fn subtype_mismatch_precedes_an_external_break_lock() {
    let g = restricted(
        "bran_1_0",
        json!(["carmen",{"id":"revolver","counters":{"power":2}}]),
    );
    let all = g
        .rig
        .iter()
        .flat_map(|p| reasons(&g, p.uid))
        .collect::<Vec<_>>();
    assert_eq!(all.len(), 3, "{all:?}");
    for reason in all {
        assert_eq!(reason["key"], "Wrong ice subtype.");
    }
}

// persistentChoices:83
#[test]
fn a_physical_link_mismatch_precedes_a_general_lockdown() {
    let mut g = at_ice(
        "rd",
        json!([{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["palisade"]}]),
        json!(["boomerang", "botulus", "slap_vandal"]),
    );
    let other = g.server("hq").unwrap().ice[0].uid;
    let source = g.rig[0].uid;
    g.runner_state.marked_ice.push((source, Some(other)));
    for p in &mut g.rig[1..] {
        p.host = Some(other);
        p.virus = 1;
    }
    lockdown(&mut g);
    for p in &g.rig {
        let options = hint_list(&g, p.uid);
        let expected = if p.host.is_some() {
            "Only on the ice hosting this card."
        } else {
            "Only on the chosen ice."
        };
        assert_eq!(
            options.first().and_then(|v| v["reason"]["key"].as_str()),
            Some(expected),
            "{} {options:?}",
            p.id.name()
        );
    }
}

// persistentChoices:97
#[test]
fn a_targeted_lock_precedes_a_lockdown_but_does_not_disable_the_ice_itself() {
    let mut g = restricted("ansel_1_0", json!(["carmen", "boomerang"]));
    let guard = g.server("remote1").unwrap().root[0].uid;
    let ice = g.run.as_ref().unwrap().ice.unwrap();
    let tool = g.rig[1].uid;
    let blade = g.rig[0].uid;
    g.runner_state.marked_ice.push((tool, Some(ice)));
    lockdown(&mut g);
    let denied = |g: &Game| hint_list(g, tool)[0]["reason"].clone();
    assert!(mentions(&denied(&g), TRIESTE), "{:?}", denied(&g));
    assert!(mentions(&reasons(&g, blade)[0], TRIESTE));
    let printed = reasons(&g, ice).remove(0);
    assert!(mentions(&printed, LOCK) && !mentions(&printed, TRIESTE));
    g.piece_mut(guard).unwrap().rezzed = false;
    assert_eq!(denied(&g), printed);
    let gap = reasons(&g, blade).remove(0);
    assert!(
        mentions(&gap, LOCK) && !mentions(&gap, "ansel_1_0"),
        "{gap}"
    );
    assert_eq!(trace7_rules::run::strength(&g, ice), Some(6));
    assert!(gap.to_string().contains("Requires strength"));
    let increase = 6 - trace7_rules::run::strength(&g, blade).unwrap();
    g.run.as_mut().unwrap().strengthen(ice, -increase);
    assert!(reasons(&g, blade).is_empty());
}

// persistentChoices:138
#[test]
fn the_secret_campus_is_visible_only_to_corp_and_omni_until_revealed() {
    let views = [(Central::Hq, 1), (Central::Archives, 3)].map(|(campus, face)| {
        let mut pos = position(json!([]), json!([]));
        pos["corp"]["identity"] = "melies_u_only_the_brightest".into();
        pos["active"] = "corp".into();
        pos["clicks"] = 0.into();
        let mut t = Table::position(pos);
        t.step(Action::EndTurn);
        t.step(Action::CorpChoice(Order::Server(campus)));
        while t
            .game
            .menu(t.game.trusted_game().side)
            .contains(&Action::Continue)
            && !t.game.menu(Runner).contains(&Action::Run("hq".into()))
        {
            t.apply(Action::Continue);
        }
        let frame = t.frames.last().unwrap();
        let [corp, runner, public, omni] = ALL.map(|seat| frame.view(seat));
        assert_eq!(
            corp["choices"][0]["server"],
            campus.id(),
            "{:?} {}",
            t.game.trusted_game().secret_server,
            corp["choices"]
        );
        assert_eq!(omni["choices"], corp["choices"]);
        assert!(public["choices"].is_null() && runner["choices"].is_null());
        let before_run = t.frames.len();
        t.step(Action::Run("hq".into()));
        play(&mut t, |_, _| None);
        let after = t.frames.last().unwrap();
        assert!(after.view("corp")["choices"].is_null());
        assert_eq!(after.view("public")["corp"]["identity"]["face"], face);
        for audience in ALL {
            let mut flips = 0;
            for frame in &t.frames[before_run..] {
                let v = frame.view(audience);
                for receipt in v["boardReceipts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|detail| detail["kind"] == "flip")
                {
                    flips += 1;
                    assert_eq!(v["corp"]["identity"]["face"], face);
                    assert!(
                        v["events"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|event| event["eventId"] == receipt["event"])
                    );
                }
            }
            assert_eq!(flips, 1, "{audience}");
        }
        (runner, public)
    });
    assert_eq!(views[0], views[1]);
}
