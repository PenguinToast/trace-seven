//! The server chosen in a paid action or a turn-start ability is independent
//! of the next server visited, and of the physical card selected on access.
use super::*;
use run::Choice as Run;

fn surveillance(b: &mut Board, server: &str, tags: u16, count: i16) -> Uid {
    let source = rig(b, "counter_surveillance");
    b.game.runner.tags = tags;
    ability(b, source);
    route(b, server);
    through(b, |b| {
        b.game
            .actions()
            .contains(&Action::Runner(Pick::Amount(count)))
    });
    amount(b, count);
    source
}

// auditRigServers:8
#[test]
fn a_paid_single_access_steals_in_hq_or_archives() {
    for site in ["hq", "archives"] {
        let mut b = table();
        let prize = if site == "hq" {
            hand(&mut b, "project_atlas")
        } else {
            discard(&mut b, "project_atlas")
        };
        let source = surveillance(&mut b, site, 1, 1);
        if site == "archives" {
            exact(&mut b, Action::Encounter(Run::Archives(prize)));
        }
        finish(&mut b);
        assert!(has(&b.game.runner.scored, prize));
        assert_eq!(b.game.runner.credits, 29);
        assert!(has(&b.game.runner.discard, source));
    }
}

// auditRigChoices:375
#[test]
fn all_tags_are_paid_for_even_when_fewer_accesses_are_taken() {
    for count in [0, 1] {
        let mut b = table();
        top(&mut b, "project_atlas");
        top(&mut b, "project_atlas");
        let p = surveillance(&mut b, "rd", 2, count);
        finish(&mut b);
        assert_eq!(b.game.runner.credits, 28);
        assert!(has(&b.game.runner.discard, p));
        assert_eq!(b.game.runner.scored.len(), count as usize);
    }
}

// auditRigTargets:249
#[test]
fn the_archives_picker_names_only_rezzed_roots_and_limits_the_agenda_selection() {
    for take_atlas in [true, false] {
        let mut b = table();
        let atlas = discard(&mut b, "project_atlas");
        let takeover = discard(&mut b, "hostile_takeover");
        let secret = install(&mut b, "ash_2x3zb9cy", "archives");
        let visible = live(&mut b, "corporate_troubleshooter", "archives");
        let (target, left) = if take_atlas {
            (atlas, takeover)
        } else {
            (takeover, atlas)
        };
        surveillance(&mut b, "archives", 1, 1);
        let menu = b.game.actions();
        let offers = b.offers();
        let root = |uid| {
            &offers[menu
                .iter()
                .position(|a| *a == Action::Encounter(Run::Root(uid)))
                .unwrap()]
        };
        let slots = &b
            .game
            .servers
            .iter()
            .find(|s| s.id == "archives")
            .unwrap()
            .root;
        let slot = |uid| {
            let i = slots.iter().position(|p| p.uid == uid).unwrap();
            serde_json::json!({"key":"@join","args":{"separator":" · ","0":crate::view::server_message("archives"),"1":{"key":"root {0}","args":{"0":i+1}}}})
        };
        assert_eq!(root(secret)["labelMessage"], slot(secret));
        assert_eq!(
            root(visible)["labelMessage"]["args"]["0"],
            crate::view::printed_title(piece(&b, visible).id)
        );
        assert_eq!(root(visible)["labelMessage"]["args"]["1"], slot(visible));
        assert!(
            !serde_json::to_string(&offers)
                .unwrap()
                .contains("ash_2x3zb9cy")
        );
        exact(&mut b, Action::Encounter(Run::Archives(target)));
        finish(&mut b);
        assert_eq!(b.game.runner.scored.len(), 1);
        assert!(has(&b.game.runner.scored, target));
        assert!(has(&b.game.corp.discard, left));
        assert_eq!(b.game.runner.credits, 29);
    }
}

// auditRigServers:20
#[test]
fn only_the_first_chosen_central_breach_is_replaced_by_income_or_draws() {
    for name in ["patron", "security_testing"] {
        for site in ["archives", "rd"] {
            let mut b = table();
            rig(&mut b, name);
            let p = if site == "rd" {
                top(&mut b, "hostile_takeover")
            } else {
                discard(&mut b, "hostile_takeover")
            };
            start(&mut b);
            assign(&mut b, Some(site));
            finish(&mut b);
            b.run(site);
            finish(&mut b);
            assert!(b.game.runner.scored.is_empty());
            assert_eq!(
                b.game.runner.credits,
                if name == "security_testing" { 32 } else { 30 }
            );
            assert_eq!(
                b.game.runner.hand.len(),
                if name == "patron" { 2 } else { 0 }
            );
            b.run(site);
            finish(&mut b);
            assert!(has(&b.game.runner.scored, p));
        }
    }
}

// auditRigServers:35
#[test]
fn a_contract_pays_for_the_chosen_central_only() {
    for site in ["hq", "archives"] {
        let mut b = table();
        let p = hand(&mut b, "temujin_contract");
        play(&mut b, p);
        assign(&mut b, Some(site));
        finish(&mut b);
        let credits = b.game.runner.credits;
        b.run("rd");
        finish(&mut b);
        assert_eq!(b.game.runner.credits, credits);
        b.run(site);
        finish(&mut b);
        assert_eq!(b.game.runner.credits, credits + 4);
        assert_eq!(piece(&b, p).credits, 16);
    }
}

// auditRigServers:48
#[test]
fn severnius_trashes_both_selected_cards_to_access_both_hq_agendas() {
    let mut b = table();
    let source = rig(&mut b, "severnius_stim_implant");
    let a = hand(&mut b, "sure_gamble");
    let c = hand(&mut b, "corroder");
    hand(&mut b, "hostile_takeover");
    hand(&mut b, "project_atlas");
    ability(&mut b, source);
    amount(&mut b, 2);
    take(&mut b, a);
    take(&mut b, c);
    route(&mut b, "hq");
    finish(&mut b);
    assert_eq!(b.game.runner.points, 3);
    assert!(has(&b.game.runner.discard, a) && has(&b.game.runner.discard, c));
}

// auditRigServers:59
#[test]
fn bankhar_replaces_only_the_selected_servers_end_the_run() {
    for chosen in [Some("archives"), Some("remote1"), None] {
        let mut b = table();
        rig(&mut b, "tsakhia_bankhar_gantulga");
        let prize = install(&mut b, "hostile_takeover", "new");
        hand(&mut b, "sure_gamble");
        let servers = ["hq", "rd", "archives", "remote1"];
        for server in servers {
            live(&mut b, "ice_wall", server);
        }
        start(&mut b);
        assign(&mut b, chosen);
        finish(&mut b);
        for server in servers {
            b.run(server);
            finish(&mut b);
            assert_eq!(
                b.game
                    .this_turn
                    .successful
                    .servers()
                    .iter()
                    .any(|s| s == server),
                chosen == Some(server),
                "{chosen:?} {server}"
            );
        }
        assert_eq!(b.game.runner.hand.len(), usize::from(chosen.is_none()));
        assert_eq!(has(&b.game.runner.scored, prize), chosen == Some("remote1"));
    }
}

// auditRigServers:78
#[test]
fn declining_top_hat_keeps_the_extra_interface_access() {
    let mut b = table();
    rig(&mut b, "top_hat");
    rig(&mut b, "r_d_interface");
    top(&mut b, "project_atlas");
    top(&mut b, "hostile_takeover");
    b.run("rd");
    through(&mut b, |b| chooser(b).is_some());
    decline(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.points, 3);
}

// auditRigServers:101
#[test]
fn no_one_home_blocks_the_tag_and_leaves_all_three_snare_damage() {
    let mut b = table();
    let p = rig(&mut b, "no_one_home");
    for _ in 0..3 {
        hand(&mut b, "sure_gamble");
    }
    hand(&mut b, "snare");
    b.run("hq");
    through(&mut b, |b| {
        b.game.side == Corp && b.game.actions().contains(&Action::Answer(true))
    });
    yes(&mut b);
    yes(&mut b);
    exact(&mut b, Action::Bid(0));
    exact(&mut b, Action::Bid(0));
    yes(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, p));
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(b.game.runner.tags, 0);
    assert!(b.game.winner.is_none());
}

// auditRigServers:111
#[test]
fn a_rabbit_hole_search_can_fail_while_the_copy_stays_in_the_stack() {
    let mut b = table();
    let p = hand(&mut b, "rabbit_hole");
    let duplicate = top(&mut b, "rabbit_hole");
    let handle = piece(&b, duplicate).handle;
    play(&mut b, p);
    yes(&mut b);
    decline(&mut b);
    finish(&mut b);
    assert!(installed(&b, p));
    assert!(has(&b.game.runner.deck, duplicate));
    assert_ne!(piece(&b, duplicate).handle, handle);
    assert_eq!(b.game.runner.credits, 28);
}

// auditRigServers:120
#[test]
fn declined_deep_red_leaves_rook_unhosted_and_preserves_the_click() {
    let mut b = table();
    rig(&mut b, "deep_red");
    live(&mut b, "ice_wall", "rd");
    let rook = hand(&mut b, "rook");
    begin_install(&mut b, rook);
    decline(&mut b);
    finish(&mut b);
    assert!(installed(&b, rook));
    assert_eq!(piece(&b, rook).host, None);
    assert_eq!(b.game.runner.clicks, 4);
}

// auditRigServers:131
#[test]
fn gamedragon_keeps_its_existing_host_and_only_that_strength_bonus() {
    let mut b = table();
    let wall = rig(&mut b, "corroder");
    let gate = rig(&mut b, "gordian_blade");
    let before = [strength(&b, wall), strength(&b, gate)];
    let dragon = hand(&mut b, "gamedragon_pro");
    play(&mut b, dragon);
    take(&mut b, wall);
    finish(&mut b);
    start(&mut b);
    decline(&mut b);
    finish(&mut b);
    assert_eq!(piece(&b, dragon).host, Some(wall));
    assert_eq!(
        [strength(&b, wall), strength(&b, gate)],
        [before[0] + 1, before[1]]
    );
}

// auditRigServers:143
#[test]
fn patchwork_preserves_a_declined_discount_for_another_install() {
    let mut b = table();
    rig(&mut b, "patchwork");
    let wall = hand(&mut b, "corroder");
    let gate = hand(&mut b, "gordian_blade");
    let cost = hand(&mut b, "sure_gamble");
    play(&mut b, wall);
    decline(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.hand, cost));
    assert_eq!(b.game.runner.credits, 28);
    play(&mut b, gate);
    take(&mut b, cost);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, cost));
    assert_eq!(b.game.runner.credits, 26);
}
