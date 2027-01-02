use super::*;

#[test]
fn encounter_bypass_skip_stays_bound_to_the_same_copy_after_a_decline() {
    let mut t = Table::open(
        Runner,
        json!({
            "rig":[{"id":"malandragem","counters":{"power":1}},
            {"id":"malandragem","counters":{"power":2}},{"id":"malandragem","counters":{"power":2}},"cleaver"],
            "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]
        }),
    );
    t.run("rd");
    let g = t.game.trusted_game();
    let spent = g.handle(g.rig.iter().find(|p| p.power == 1).unwrap());
    let first = t.offer(|a| a["card"] == spent && a["mode"] != "skip-encounter");
    t.offer(|a| a["mode"] == "skip-encounter");
    t.resume();
    t.apply(&first);
    // The copies differ. Declining just the focused copy and explicitly
    // skipping its title must remain separate choices on the saved menu.
    let single = t.offer(|a| a["kind"] == "decline" || a["mode"] == "decline");
    let all = t.offer(|a| a["mode"] == "skip-encounter");
    assert_ne!(single["key"], all["key"]);
    let mut skipped = t.cold();
    let joint = Request::parse(Runner, &json!({"key":all["key"]}))
        .unwrap()
        .resolve(&t.meta, &skipped, Runner)
        .unwrap();
    joint.apply(&mut skipped, Runner).unwrap();
    t.timing.clone().settle(&mut skipped).unwrap();
    assert_eq!(skipped.view(Runner).unwrap()["phase"], "encounter-ice");
    t.resume();
    t.apply(&single);
    assert_ne!(t.view(Runner)["focus"]["uid"], spent);
    assert!(
        Request::parse(Runner, &json!({"key":all["key"]}))
            .unwrap()
            .resolve(&t.meta, &t.game, Runner)
            .is_err()
    );
    assert_eq!(
        t.view(Runner)["focus"]["id"],
        "malandragem",
        "{:?}",
        t.menu()
    );
    let skip = t.offer(|a| a["mode"] == "skip-encounter");
    t.private_shortcut(&skip, "Malandragem");
    assert_eq!(t.view(Runner)["phase"], "encounter-ice");
    for game in [&skipped, &t.game] {
        let rig = &game.trusted_game().rig;
        assert_eq!([rig[0].power, rig[1].power, rig[2].power], [1, 2, 2]);
    }
}

fn archives(rig: &[&str], discard: &[&str]) -> Table {
    let mut t = Table::open(
        Runner,
        json!({
            "solutionPool":9,"solutionVersion":11,"rig":rig,
            "corp":{"discard":discard}
        }),
    );
    t.run("archives");
    assert!(t.game.trusted_game().archives_order());
    t
}

#[test]
fn a_private_archives_decline_leaves_the_agenda_and_mavirus_for_access() {
    let mut t = archives(
        &["cupellation"],
        &["mavirus", "hedge_fund", "hedge_fund", "offworld_office"],
    );
    let card = t.offer(|a| a["id"] == "hedge_fund");
    t.resume();
    t.apply(&card);
    assert_eq!(
        t.menu()
            .iter()
            .map(|a| a["access"].clone())
            .collect::<Vec<_>>(),
        ["leave", "ability"]
    );
    let leave = t.offer(|a| a["access"] == "leave");
    t.resume();
    t.apply(&leave);
    let skip = t.offer(|a| a["mode"] == "skip-faceup");
    t.private_shortcut(&skip, "Cupellation");
    let menu = t.menu();
    let visible = |policy: &Timing| {
        policy
            .player_indices(&t.game, Runner)
            .map(|i| menu[i]["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(visible(&t.timing), ["mavirus", "offworld_office"]);
    assert_eq!(
        visible(&Timing::manual()),
        ["mavirus", "hedge_fund", "offworld_office"]
    );
    let first = t.menu().remove(0);
    t.resume();
    t.apply(&first);
    // Pool nine pins the available cards. Current rules keep the final quoted pick.
    t.take(|a| a["id"] == "offworld_office" && a["archives"].is_object());
    t.take(|a| a["access"] == "steal");
    assert_eq!(t.game.trusted_game().runner.points, 2);
    assert_eq!(t.view(Runner)["phase"], "action");
}

#[test]
fn a_tool_price_change_invalidates_the_plan_without_revoking_individual_keys() {
    let mut t = archives(
        &["cupellation", "heliamphora"],
        &["hedge_fund", "ice_wall", "offworld_office"],
    );
    let signed = SignedMenu::new(&t.meta, &t.game, Runner);
    let cards = t
        .game
        .menu(Runner)
        .iter()
        .map(|a| match a {
            Action::Encounter(RunChoice::Archives(card)) => {
                Some((*card, t.game.trusted_game().archives_offer(*card).unwrap()))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let quote = plan::archives_quote(&t.meta, &t.game).unwrap();
    assert_eq!(signed.archive_quote(&cards), quote);
    assert!(board::menu(&t.meta, &t.game, Corp).is_empty());
    assert!(board::view(&t.game, Runner).get("archivesQuote").is_none());
    let menu = t.menu();
    let mut altered = cards.clone();
    altered.reverse();
    for (_, offer) in altered.iter_mut().flatten() {
        offer.tools.reverse();
    }
    assert_eq!(signed.archive_quote(&altered), quote);
    let n = menu.iter().position(|a| a["id"] == "ice_wall").unwrap();
    let m = altered.len() - 1 - n;
    altered[m].as_mut().unwrap().1.tools[0].price += 1;
    let stale = signed.archive_quote(&altered);
    assert_ne!(stale, quote);
    let selected = t.offer(|a| a["id"] == "hedge_fund");
    let key = selected["key"].as_str().unwrap();
    let msg =
        json!({"key":format!("archives/{key}"),"archives":{"quote":stale,"picks":[{"key":key}]}});
    assert!(
        Request::parse(Runner, &msg)
            .unwrap()
            .resolve(&t.meta, &t.game, Runner)
            .is_err()
    );
    assert_eq!(t.menu(), menu);
    t.apply(&selected);
    assert!(!t.menu().is_empty());
}

#[test]
fn declining_cupellation_then_heliamphora_survives_two_hand_offs() {
    let mut t = archives(
        &["cupellation", "heliamphora"],
        &["hedge_fund", "hedge_fund", "offworld_office"],
    );
    let first = t.offer(|a| a["accessSource"] == "cupellation");
    t.resume();
    t.apply(&first);
    let second = t.offer(|a| a["mode"] == "skip-faceup");
    assert_eq!(second["accessSource"], "heliamphora");
    t.resume();
    t.apply(&second);
    t.resume();
    t.take(|a| a["access"] == "steal");
    assert_eq!(t.game.trusted_game().runner.points, 2);
    assert_eq!(t.view(Runner)["phase"], "action");
}

#[test]
fn changing_a_smart_start_cannot_consume_a_pending_response_or_authorize_a_stale_pass() {
    let mut t = Table::open(
        Corp,
        json!({
            "active":"runner","clicks":0,
            "runner":{"hand":["sure_gamble","diesel"]},
            "rig":["self_modifying_code","stoneship_chart_room"],
            "servers":[{"id":"remote1","root":[{"id":"bio_ethics_association","rezzed":true}]}]
        }),
    );
    t.act("end-turn");
    for _ in 0..4 {
        if t.view(Runner)["window"] == "start-window" && t.side() == Runner {
            break;
        }
        t.act("continue");
    }
    assert_eq!(t.view(Runner)["window"], "start-window");
    let pass = t.offer(|a| a["keepTurnPass"] == true);
    let request =
        json!({"key":format!("keep-turn/{}",pass["key"].as_str().unwrap()),"keepTurnPass":true});
    let valid = |t: &Table| {
        Request::parse(Runner, &request)
            .unwrap()
            .resolve(&t.meta, &t.game, Runner)
            .is_ok()
    };
    assert!(valid(&t));
    let actions = t.game.menu(Runner).to_vec();
    for _ in 0..2 {
        t.resume();
        assert_eq!(t.game.menu(Runner), actions);
    }
    t.game.set_start_smart([true, false]);
    assert_eq!(t.side(), Runner);
    assert_eq!(t.game.menu(Runner), actions);
    assert_eq!(t.view(Runner)["window"], "start-window");
    assert!(!t.menu().iter().any(|a| a["keepTurnPass"] == true));
    assert!(!valid(&t));
    // Check the passed boundary before automation can pass on the Corp's behalf.
    t.timing = Timing::manual();
    t.timing.configure(&mut t.game);
    t.act("continue");
    assert_eq!(t.side(), Corp);
}
