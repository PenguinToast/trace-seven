//! An install offer is a promise about one copy and its price. Verify the
//! signed answer after the same cold handoff that a reconnect would use.
use super::*;

fn installed(t: &Table, uid: u32) -> bool {
    t.game.trusted_game().rig.iter().any(|p| p.uid == uid)
}

#[test]
fn a_paid_install_needs_a_separate_selection_unless_the_copy_was_quoted() {
    for hosted in [false, true] {
        let runner = if hosted {
            json!({"credits":8})
        } else {
            json!({"identity":"arissana_rocha_nahu_street_artist","hand":["cleaver"],"credits":8})
        };
        let rig = if hosted {
            json!([{"id":"madani","hosted":["cleaver"]}])
        } else {
            json!([])
        };
        let mut t = Table::open(
            Runner,
            json!({"runner":runner,"rig":rig,
            "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]}),
        );
        let g = t.game.trusted_game();
        let (source, program) = if hosted {
            (&g.rig[0], &g.hosted[0])
        } else {
            (&g.runner.identity, &g.runner.hand[0])
        };
        let source = g.uid(source.uid);
        let uid = program.uid;
        t.take(|a| a["kind"] == "run" && a["server"] == "rd");
        let ability = t.offer(|a| a["card"] == source);
        if hosted {
            let label = &ability["labelMessage"];
            assert_eq!(
                label["args"]["0"]["args"]["0"]["args"]["0"]["args"]["0"],
                "Cleaver"
            );
            assert_eq!(label["args"]["0"]["args"]["1"]["args"]["0"], 3);
        }
        let balance = t.game.trusted_game().runner.credits;
        t.apply(&ability);
        t.resume();
        if !hosted {
            let g = t.game.trusted_game();
            assert_eq!(g.runner.credits, balance);
            assert_eq!(g.runner.hand[0].uid, uid);
            let install = t.offer(|a| a["card"] == g.uid(uid));
            assert_eq!(install["installCost"], 3);
            assert!(t.game.menu(Corp).is_empty());
            t.apply(&install);
        }
        assert!(installed(&t, uid));
        assert_eq!(t.game.trusted_game().runner.credits, balance - 3);
    }
}

#[test]
fn the_price_limits_discount_and_console_replacement_to_the_revealed_cards() {
    let mut t = Table::open(
        Runner,
        json!({
            "runner":{"hand":["the_price"],"credits":6,"discard":["carnivore"],
                "deck":["overclock","sure_gamble","cleaver","carnivore"]},
            "rig":["masterwork_v37"]
        }),
    );
    let g = t.game.trusted_game();
    let original = g.rig[0].uid;
    let title = &g.rig[0].id.card().title;
    let old = g.uid(g.runner.discard[0].uid);
    let replacement = g.runner.deck[3].uid;
    let price = g.uid(g.runner.hand[0].uid);
    t.play("the_price");
    t.resume();
    let g = t.game.trusted_game();
    let balance = g.runner.credits;
    assert_eq!(t.view(Runner)["focus"]["uid"], price);
    assert!(!t.menu().iter().any(|a| a["card"] == old));
    let install = t.offer(|a| a["id"] == "carnivore");
    assert_eq!(install["installCost"], 1);
    assert_eq!(install["replaces"], json!([title]));
    assert_eq!(t.offer(|a| a["id"] == "cleaver")["installCost"], 0);
    assert!(t.game.menu(Corp).is_empty());
    t.apply(&install);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, balance - 1);
    assert!(installed(&t, replacement));
    assert!(g.runner.discard.iter().any(|p| p.uid == original));
}

#[test]
fn the_only_eligible_install_still_requires_consent_before_losing_a_console() {
    let mut t = Table::open(
        Runner,
        json!({
            "runner":{"hand":["rigging_up","carnivore"],"credits":6},
            "rig":["masterwork_v37"]
        }),
    );
    let g = t.game.trusted_game();
    let old = g.rig[0].uid;
    let new = g.runner.hand[1].uid;
    let title = &g.rig[0].id.card().title;
    t.play("rigging_up");
    t.resume();
    assert_eq!(t.menu().len(), 1);
    let install = t.offer(|a| a["id"] == "carnivore");
    assert_eq!(install["replaces"], json!([title]));
    assert!(installed(&t, old));
    t.apply(&install);
    assert!(installed(&t, new));
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == old)
    );
}

#[test]
fn the_double_operation_quotes_the_installed_agenda_only_at_its_actual_site() {
    let mut t = Table::open(
        Corp,
        json!({
            "corp":{"hand":["retirement_plan"],"discard":["nico_campaign"],"credits":8},
            "servers":[{"id":"remote1","root":["offworld_office"]}]
        }),
    );
    let g = t.game.trusted_game();
    let candidate = g.corp.discard[0].uid;
    let clicks = g.corp.clicks;
    let installed = &g.server("remote1").unwrap().root[0];
    let (old, title) = (installed.uid, &installed.id.card().title);
    let op = t.offer(|a| a["id"] == "retirement_plan" && a["kind"] == "play");
    assert_eq!(op["clickCost"], 2);
    t.apply(&op);
    t.resume();
    let site = t.offer(|a| a["server"] == "remote1");
    assert_eq!(site["installCost"], 0);
    assert_eq!(site["replaces"], json!([title]));
    assert!(t.offer(|a| a["server"] == "new").get("replaces").is_none());
    assert!(t.game.menu(Runner).is_empty());
    t.apply(&site);
    let g = t.game.trusted_game();
    assert_eq!(g.corp.clicks, clicks - 2);
    assert!(
        g.server("remote1")
            .unwrap()
            .root
            .iter()
            .any(|p| p.uid == candidate)
    );
    assert!(g.corp.discard.iter().any(|p| p.uid == old));
}

#[test]
fn two_copies_share_a_distinct_title_limit_but_only_the_chosen_copy_moves() {
    let mut t = Table::open(
        Runner,
        json!({
            "runner":{"hand":["harmony_ar_therapy"],"discard":["cleaver","cleaver","unity"]}
        }),
    );
    let g = t.game.trusted_game();
    let chosen = g.runner.discard[0].uid;
    let other = g.runner.discard[1].uid;
    let slot = g.uid(chosen);
    t.play("harmony_ar_therapy");
    assert_eq!(
        t.view(Runner)["pickProgress"],
        json!({"picked":[],"limit":2})
    );
    t.take(|a| a["card"] == slot);
    t.resume();
    assert_eq!(
        t.view(Runner)["pickProgress"],
        json!({"picked":[slot],"limit":2})
    );
    assert!(t.view(Corp).get("pickProgress").is_none());
    assert!(!t.menu().iter().any(|a| a["id"] == "cleaver"));
    t.act("choice");
    assert!(t.view(Runner).get("pickProgress").is_none());
    let g = t.game.trusted_game();
    assert!(g.runner.deck.iter().any(|p| p.uid == chosen));
    assert!(g.runner.discard.iter().any(|p| p.uid == other));
}
