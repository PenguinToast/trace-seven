//! Each action goes through an authenticated frame before the next choice.
//! Inspect the public and seat histories separately from the private deck.
use super::*;

const VIEWERS: [&str; 4] = ["runner", "corp", "public", "omni"];

fn accessed(ice: &str, tool: &str) -> Table {
    Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":4,"deck":[ice,"hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"]},
        "rig":[tool]
    }))
}

fn until(t: &mut Table, stop: impl Fn(&[Action]) -> bool) {
    for _ in 0..48 {
        let g = t.game.trusted_game();
        let menu = t.game.menu(g.side);
        if stop(menu) {
            return;
        }
        let next = [
            Action::Continue,
            Action::Answer(true),
            Action::Bid(0),
            Action::Encounter(RunChoice::Leave),
            Action::Answer(false),
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .or_else(|| menu.first().cloned())
        .unwrap_or_else(|| panic!("no answer in {} ({:?})", g.phase_name(), g.winner));
        t.apply(next);
    }
    panic!("encounter stalled");
}

fn finish(t: &mut Table) {
    for _ in 0..48 {
        let g = t.game.trusted_game();
        if g.run.is_none() {
            return;
        }
        let menu = t.game.menu(g.side);
        let next = [
            Action::Continue,
            Action::Encounter(RunChoice::Leave),
            Action::Bid(0),
            Action::Answer(false),
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .or_else(|| menu.first().cloned())
        .unwrap();
        t.apply(next);
    }
    panic!("run did not end");
}

fn hidden(t: &Table) -> String {
    let g = t.game.trusted_game();
    g.handle(&g.corp.deck[0])
}

fn first_row(t: &mut Table, previous: Option<&str>) -> String {
    let g = t.game.trusted_game();
    let run = g.run.as_ref().unwrap();
    let ice = g.uid(run.ice.unwrap());
    let handles = [g.row_handle(run.row_id(0).unwrap())];
    let index =
        crate::native::matches::selective::offered(&t.game, |o| o["breakQuote"]["ice"] == ice);
    let action = t.game.menu(Runner)[index].clone();
    if let Some(stale) = previous {
        assert_ne!(ice, stale);
        assert!(t.game.check_break(Runner, index, stale, &handles).is_err());
    }
    t.game.check_break(Runner, index, &ice, &handles).unwrap();
    t.submit(action, binding(&t.game), Some((&ice, &handles)));
    ice
}

fn assert_break(v: &Value, print: &str, uid: &str) {
    let event = v["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "run" && e["break"].is_object())
        .unwrap();
    assert_eq!(event["break"]["ice"], json!({"uid":uid,"id":print}));
    assert_eq!(event["break"]["indices"], json!([0]));
}

// historicalIce:568
#[test]
fn archangel_trace_and_result_reference_only_the_encounter_copy() {
    let mut t = accessed("archangel", "corroder");
    let physical = hidden(&t);
    t.step(Action::Run("rd".into()));
    until(&mut t, |a| a.contains(&Action::Bid(0)));
    let uid = t.last()[Corp as usize]["run"]["ice"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(uid, physical);
    for viewer in VIEWERS {
        let v = t.frames.last().unwrap().view(viewer);
        assert_eq!(v["run"]["ice"], uid, "{viewer}");
        assert_eq!(v["traceBid"]["uid"], uid, "{viewer}");
        if viewer != "omni" {
            assert!(!v.to_string().contains(&physical), "{viewer}");
        }
    }
    finish(&mut t);
    assert_eq!(hidden(&t), physical);
    for viewer in VIEWERS {
        let trace = t
            .frames
            .iter()
            .map(|f| f.view(viewer))
            .find_map(|v| {
                v["events"]
                    .as_array()?
                    .iter()
                    .find(|e| e["kind"] == "trace")
                    .cloned()
            })
            .unwrap();
        assert_eq!(trace["id"], "archangel", "{viewer}");
        assert_eq!(trace["uid"], uid, "{viewer}");
        assert_eq!(trace["action"]["uid"], uid, "{viewer}");
    }
    let g = t.game.trusted_game();
    assert!(g.runner.hand.iter().any(|p| p.id.name() == "corroder"));
    assert!(g.run.is_none());
}

// historicalIce:607
#[test]
fn the_hosted_bioroid_reveals_its_rows_only_after_rez_and_retains_a_click_break() {
    let mut t = Table::position(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":1,"turns":2,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":9,"hand":["viktor_1_0"],"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"],"hand":["sure_gamble"]},
        "servers":[{"id":"rd","root":[{"id":"awakening_center","rezzed":true}]}]
    }));
    let g = t.game.trusted_game();
    let target = g.corp.hand[0].uid;
    t.choose(|a|matches!(a,Action::Install{uid,server:Some(s),..} if *uid==target&&s.starts_with("host/")));
    until(&mut t, |a| a.contains(&Action::Run("rd".into())));
    t.step(Action::Run("rd".into()));
    assert!(!t.last()[Runner as usize].to_string().contains("viktor_1_0"));
    until(&mut t, |a| a.contains(&Action::Select(target)));
    t.step(Action::Select(target));
    until(&mut t, |a| {
        a.iter()
            .any(|a| matches!(a, Action::Encounter(RunChoice::ClickBreak(_))))
    });
    let g = t.game.trusted_game();
    let clicks = g.runner.clicks;
    assert_eq!(g.run.as_ref().unwrap().subs.len(), 2);
    let uid = first_row(&mut t, None);
    for viewer in VIEWERS {
        let v = t.frames.last().unwrap().view(viewer);
        assert_eq!(v["runner"]["clicks"], clicks - 1);
        assert_break(&v, "viktor_1_0", &uid);
        let face = v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["root"].as_array().into_iter().flatten())
            .flat_map(|p| p["hosted"].as_array().into_iter().flatten())
            .find(|p| p["uid"] == uid)
            .unwrap();
        assert_eq!(face["subs"][0]["broken"], true);
        assert_ne!(face["subs"][1]["broken"], true);
    }
    finish(&mut t);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.core, 0);
    assert!(g.run.is_none());
}

// historicalIce:636
#[test]
fn successive_herald_accesses_reject_the_hidden_and_previous_break_targets() {
    let mut t = accessed("herald", "gordian_blade");
    let physical = hidden(&t);
    let mut previous = physical.clone();
    for _ in 0..2 {
        t.step(Action::Run("rd".into()));
        until(&mut t, |a| {
            a.iter()
                .any(|a| matches!(a, Action::Encounter(RunChoice::Break { .. })))
        });
        let before = t.game.trusted_game().runner.credits;
        let uid = first_row(&mut t, Some(&previous));
        assert_ne!(uid, physical);
        for viewer in VIEWERS {
            let v = t.frames.last().unwrap().view(viewer);
            if viewer != "omni" {
                assert!(!v.to_string().contains(&physical), "{viewer}");
            }
            assert_eq!(v["runner"]["credits"], before - 1);
            let ice = &v["run"]["temporaryIce"];
            assert_eq!(ice["id"], "herald");
            assert_eq!(ice["uid"], uid);
            assert_eq!(ice["subs"][0]["broken"], true);
            assert_ne!(ice["subs"][1]["broken"], true);
            assert_break(&v, "herald", &uid);
        }
        finish(&mut t);
        assert_eq!(hidden(&t), physical);
        previous = uid;
    }
}
