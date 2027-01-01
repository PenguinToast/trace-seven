//! Copy loops from tests/ai/historicalCorp.test.ts. Drive real encounters
//! and committed decisions. Both the ice choice and row choice are mandatory.
use super::office::*;
use serde_json::json;
use trace7_rules::observation::{PickPurpose, RowAction};
use trace7_rules::{Action, Side::Runner, Uid, cards::ice::Template, id, run::Window};

fn run(t: &mut Office) {
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run("rd".into()));
}

// The original fixture grants an arbitrary printed instruction. Seed the
// corresponding run facts at the save boundary; the rules still enumerate
// and execute every resulting row, including any extra copies.
fn borrow(t: &mut Office, target: Uid, printed: &str, doubled: bool) {
    let mut saved = serde_json::to_value(t.game.run.as_ref().unwrap()).unwrap();
    let row = Template::Printed(id(printed).unwrap(), 0);
    saved["grants"] = json!([{"Borrowed":[target,row]}]);
    if doubled {
        saved["next_copies"] = json!(1);
    }
    t.game.run = Some(serde_json::from_value(saved).unwrap());
}

fn until_copy(t: &mut Office) -> bool {
    for _ in 0..80 {
        let Some(r) = &t.game.run else { return false };
        if matches!(r.phase, Window::CopyIce(_) | Window::CopyRow) {
            return true;
        }
        let menu = t.game.actions();
        let action = menu
            .iter()
            .find(|a| **a == Action::Continue)
            .unwrap_or(&menu[0])
            .clone();
        t.apply(action);
    }
    panic!("unresolved encounter {:?}", t.game.actions());
}

#[test]
fn wormholes_take_orions_exit_on_both_mandatory_menus() {
    for (server, peer) in [("rd", "hq"), ("hq", "rd")] {
        for level in [0, 1, 2] {
            let mut t = Office::new();
            t.level = level;
            t.live("wormhole", server);
            t.live("wormhole", peer);
            let orion = t.live("orion", "archives");
            t.game.active = Runner;
            t.game.side = Runner;
            t.apply(Action::Run(server.into()));
            assert!(until_copy(&mut t));
            let target = t.handle(orion);
            let selected = t.step();
            assert_eq!(selected.card, target);
            assert_eq!(selected.pick_purpose, Some(PickPurpose::CopySub));
            assert!(selected.sub_operation.is_none());
            assert_eq!(selected.id, Some(id("orion").unwrap()));
            assert!(until_copy(&mut t));
            let arrow = t.step();
            assert_eq!(arrow.sub_operation, Some(RowAction::Copy));
            let wire = serde_json::to_value(&arrow).unwrap();
            assert_eq!(wire["pick_purpose"], "fireSub");
            assert_eq!(wire["sub_operation"], "copy");
            assert!(arrow.row.effect.end.is_some());
            assert!(!until_copy(&mut t));
            assert!(t.game.this_turn.successful.is_empty());
        }
    }
}

#[test]
fn closed_wormholes_open_only_when_a_granted_stop_becomes_available() {
    let mut t = Office::new();
    t.live("wormhole", "rd");
    let other = t.live("wormhole", "hq");
    run(&mut t);
    let checkpoint = t.game.clone();
    assert!(!until_copy(&mut t));
    assert!(t.game.this_turn.successful.servers() == ["rd"]);
    t.game = checkpoint;
    t.put("ice_wall", "archives");
    borrow(&mut t, other, "ice_wall", false);
    assert!(until_copy(&mut t));
    // The only eligible ice is selected by the rules' forced-target
    // shortcut. The row is still a genuine decision.
    let v = t.observe();
    assert_eq!(v.focus.as_ref().map(|c| &c.uid), t.handle(other).as_ref());
    assert!(v.offers.iter().any(|o| o.row.effect.copy_sub));
    assert!(t.step().row.effect.end.is_some());
    assert!(!until_copy(&mut t));
    assert!(t.game.this_turn.successful.is_empty());
}

#[test]
fn a_doubled_copy_prefix_keeps_the_two_printed_stops_recognizable() {
    let mut t = Office::new();
    let wall = t.live("ice_wall", "rd");
    let source = t.live("wormhole", "hq");
    t.live("wormhole", "archives");
    run(&mut t);
    borrow(&mut t, wall, "wormhole", true);
    assert!(until_copy(&mut t));
    // Match the reference's direct firing from the granting Wormhole.
    t.game.run.as_mut().unwrap().focus = Some(source);
    let target = t.handle(wall);
    assert_eq!(t.step().card, target);
    let v = t.observe();
    let rows = &v.focus.unwrap().subs;
    assert_eq!(
        rows.iter().map(|r| r.effect.copy_sub).collect::<Vec<_>>(),
        [true, true, false, false]
    );
    let fired = t.step();
    assert_eq!(fired.sub_operation, Some(RowAction::Copy));
    assert!(matches!(fired.sub_index, Some(2 | 3)));
    assert!(!until_copy(&mut t), "must exit within two choices");
    assert!(t.game.this_turn.successful.is_empty());
}

#[test]
fn ravana_narrows_the_next_search_and_escapes_the_wormhole_pair() {
    let mut t = Office::new();
    t.live("wormhole", "rd");
    t.live("wormhole", "hq");
    let ravana = t.live("ravana_1_0", "archives");
    run(&mut t);
    assert!(until_copy(&mut t));
    let target = t.handle(ravana);
    assert_eq!(t.step().card, target);
    assert!(t.step().row.effect.copy_sub);
    assert!(!until_copy(&mut t));
}

#[test]
fn a_repeated_copy_chain_offers_the_live_exit_without_changing_recorded_picks() {
    // One layout has a direct exit. The other offers only copies, so
    // reaching the narrower search requires trying an unvisited edge.
    for destination in ["tree_line", "ravana_1_0"] {
        let mut t = Office::new();
        t.practice = false;
        let first = t.live("wormhole", "rd");
        let other = t.live("wormhole", "hq");
        let exit = t.live(destination, "archives");
        run(&mut t);
        assert!(until_copy(&mut t));
        let mut guard = crate::LoopGuard::default();
        for ice in [other, first] {
            for action in [
                Action::Select(ice),
                Action::Encounter(trace7_rules::run::Choice::Sub(0)),
            ] {
                let v = t.observe();
                let pick = t.game.actions().iter().position(|a| *a == action).unwrap();
                assert!(guard.allowed(&v)[pick]);
                guard.record(&v, pick);
                t.memory = crate::memory_after(&v, &t.memory, t.context(), pick).unwrap();
                t.apply(action);
            }
        }
        let guard: crate::LoopGuard =
            serde_json::from_slice(&serde_json::to_vec(&guard).unwrap()).unwrap();
        t.memory = serde_json::from_slice(&serde_json::to_vec(&t.memory).unwrap()).unwrap();
        assert_eq!(guard, t.memory.visits);
        let mut v = t.observe();
        let mut menu = t.game.actions();
        menu.reverse();
        v.offers.reverse();
        let allowed = guard.allowed(&v);
        let repeat = menu
            .iter()
            .position(|a| *a == Action::Select(other))
            .unwrap();
        let stop = menu
            .iter()
            .position(|a| *a == Action::Select(exit))
            .unwrap();
        assert!(!allowed[repeat]);
        assert!(allowed[stop]);
        assert_eq!(guard.redirect(&v, repeat), Some(stop));
        // A new counter changes the observed position. This is a policy
        // preference, never a restriction on the actual saved decision.
        v.servers
            .iter_mut()
            .flat_map(|s| &mut s.ice)
            .find(|p| p.uid == t.handle(other).unwrap())
            .unwrap()
            .counters
            .power += 1;
        assert!(guard.allowed(&v)[repeat]);
        t.apply(Action::Select(other));
        assert_eq!(t.game.run.as_ref().unwrap().phase, Window::CopyRow);
    }
}

#[test]
fn copies_restricted_by_ice_class_are_not_terminal_rows() {
    let mut t = Office::new();
    t.live("wormhole", "rd");
    let target = t.live("mycoweb", "hq");
    run(&mut t);
    assert!(until_copy(&mut t));
    if matches!(t.game.run.as_ref().unwrap().phase, Window::CopyIce(_)) {
        t.apply(Action::Select(target));
    }
    let v = t.observe();
    assert_eq!(
        v.offers
            .iter()
            .map(|o| o.row.effect.copy_sub)
            .collect::<Vec<_>>(),
        [false, false, true, true]
    );
    assert!(
        v.offers
            .iter()
            .all(|a| a.sub_operation == Some(RowAction::Copy))
    );
    assert!(!t.step().row.effect.copy_sub);
}
