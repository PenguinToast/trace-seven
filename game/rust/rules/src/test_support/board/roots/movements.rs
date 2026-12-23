//! tests/matches/rootsMovements.test.ts. Assert each chosen physical copy
//! and its destination, including hosted ice, duplicate cards and the R&D order.
use super::*;

mod faction_trash;

#[test]
fn allele_trades_one_physical_copy_from_hq_for_an_archived_card() {
    let mut b = table();
    let root = live(&mut b, "allele_repression", "new");
    let from = hand(&mut b, "ice_wall");
    let to = archived(&mut b, "palisade");
    let duplicate = archived(&mut b, "ice_wall");
    edit(&mut b, root).advancement = 1;
    start(&mut b);
    activate(&mut b, root);
    select(&mut b, root, from);
    select(&mut b, root, to);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, from));
    assert!(has(&b.game.corp.hand, to));
    assert!(has(&b.game.corp.discard, root));
    assert!(has(&b.game.corp.discard, duplicate));
}

#[test]
fn spin_doctor_can_recycle_one_copy_and_decline_the_second_slot() {
    let mut b = table();
    let root = live(&mut b, "spin_doctor", "new");
    let chosen = archived(&mut b, "ice_wall");
    let other = archived(&mut b, "ice_wall");
    start(&mut b);
    activate(&mut b, root);
    select(&mut b, root, chosen);
    if b.game.prompt.is_some_and(|p| p.source == root) {
        decline(&mut b, root);
    }
    finish(&mut b);
    assert!(has(&b.game.corp.deck, chosen));
    assert!(has(&b.game.corp.discard, other));
    assert!(has(&b.game.corp.removed, root));
}

#[test]
fn shannon_draws_from_the_bottom_and_puts_an_archived_agenda_there_without_shuffling() {
    let mut b = table();
    let root = live(&mut b, "shannon_claire", "new");
    let agenda = archived(&mut b, "project_atlas");
    let bottom = b.game.corp.deck.last().unwrap().uid;
    archived(&mut b, "priority_requisition");
    start(&mut b);
    ability(&mut b, root, 0);
    finish(&mut b);
    assert!(has(&b.game.corp.hand, bottom));
    let first = b.game.corp.deck[0].uid;
    ability(&mut b, root, 1);
    answer(&mut b, root, false);
    select(&mut b, root, agenda);
    finish(&mut b);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, agenda);
    assert_eq!(b.game.corp.deck[0].uid, first);
}

#[test]
fn city_hall_plays_consulting_visit_and_the_selected_operation_from_rd() {
    let mut b = table();
    let root = live(&mut b, "mumbad_city_hall", "new");
    let op = top(&mut b, "consulting_visit");
    let take = top(&mut b, "beanstalk_royalties");
    top(&mut b, "ice_wall");
    start(&mut b);
    activate(&mut b, root);
    select(&mut b, root, op);
    assert!(!has(&b.game.corp.deck, op));
    let handle = b.game.uid(take);
    b.choose(|a| a["card"] == handle);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, op));
    assert!(has(&b.game.corp.discard, take));
    assert_eq!(
        b.game.corp.credits,
        8 - piece(&b, op).id.card().cost.unwrap()
    );
}

#[test]
fn la_costa_and_cayambe_advance_only_the_selected_card_here() {
    for (print, first, second) in [
        ("la_costa_grid", "project_atlas", "perfect_recall"),
        ("cayambe_grid", "ice_wall", "palisade"),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let server = site(&b, root);
        let target = install(&mut b, first, &server);
        let other = install(&mut b, second, &server);
        begin(&mut b);
        select(&mut b, root, target);
        finish(&mut b);
        assert_eq!(piece(&b, target).advancement, 1);
        assert_eq!(piece(&b, other).advancement, 0);
    }
}

#[test]
fn end_of_turn_upgrades_move_to_rd_and_resolve_only_their_own_benefits() {
    for print in [
        "mercia_b4ll4rd",
        "isaac_liberdade",
        "adrian_seis",
        "vovo_ozetti",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "hq");
        let ice = install(&mut b, "ice_wall", "rd");
        while b.game.corp.hand.len() > 3 {
            let p = b.game.corp.hand.remove(0);
            b.game.corp.discard.push(p);
        }
        let spare = hand(&mut b, "palisade");
        start(&mut b);
        for _ in 0..3 {
            b.kind("credit");
        }
        b.kind("end-turn");
        let install = print == "mercia_b4ll4rd";
        let advance = print == "isaac_liberdade";
        if install {
            select(&mut b, root, spare);
        }
        during(&mut b, |a| a["server"] == "rd" || a["mode"] == "rd");
        if b.game.phase == Phase::Replace {
            b.choose(|a| a["answer"] == false || a["mode"] == "decline");
        }
        if advance {
            select(&mut b, root, ice);
        }
        finish(&mut b);
        assert_eq!(site(&b, root), "rd", "{print}");
        if install {
            assert_eq!(site(&b, spare), "rd");
        } else {
            assert!(has(&b.game.corp.hand, spare));
        }
        assert_eq!(piece(&b, ice).advancement, i16::from(advance));
    }
}

#[test]
fn adrian_hides_only_himself_on_a_tie_and_only_the_agenda_on_a_mismatch() {
    for tie in [true, false] {
        let mut b = table();
        let root = live(&mut b, "adrian_seis", "new");
        let server = site(&b, root);
        let agenda = install(&mut b, "project_atlas", &server);
        attack(&mut b, root);
        during(&mut b, |a| a["mode"] == i16::from(!tie));
        b.choose(|a| a["mode"] == 0);
        during(&mut b, |a| {
            a["access"] == if tie { "steal" } else { "trash" }
        });
        finish(&mut b);
        assert_eq!(installed(&b, root), tie);
        assert_eq!(has(&b.game.corp.discard, root), !tie);
        assert_eq!(has(&b.game.runner.scored, agenda), tie);
        assert_eq!(installed(&b, agenda), !tie);
    }
}

#[test]
fn project_genesis_conceals_the_selected_reverse_when_dealing_hq() {
    let mut b = with_corp_card("reboot_project_genesis");
    b.card("reboot_cocytus");
    assert_eq!(b.game.corp.hand.len(), 5);
    let runner = crate::view::view(&b.game, Runner, &b.game.actions());
    assert!(!runner.to_string().contains("reboot_cocytus"));
}

#[test]
fn overseer_can_stop_paying_after_the_first_of_three_hq_trashes() {
    let mut b = table();
    let root = live(&mut b, "overseer_matrix", "hq");
    let clan = install(&mut b, "clan_vengeance", "");
    edit(&mut b, clan).power = 3;
    runner(&mut b);
    activate(&mut b, clan);
    answer(&mut b, root, true);
    question(&mut b, root);
    b.choose(|a| a["mode"] == "skip-trashes");
    assert_eq!((b.game.runner.tags, b.game.corp.credits), (1, 4));
    finish(&mut b);
    assert_eq!(
        (
            b.game.corp.hand.len(),
            b.game.runner.tags,
            b.game.corp.credits
        ),
        (2, 1, 4)
    );
}

#[test]
fn test_ground_can_reverse_the_quarantine_discounted_rez() {
    let mut b = table();
    let quarantine = live(&mut b, "quarantine_system", "new");
    let root = live(&mut b, "test_ground", "new");
    let ice = install(&mut b, "palisade", "rd");
    let mut agenda = copy(&mut b, "project_atlas");
    let target = agenda.uid;
    agenda.faceup = true;
    b.game.corp.scored.push(agenda);
    b.game.corp.points = 2;
    edit(&mut b, root).advancement = 1;
    start(&mut b);
    activate(&mut b, quarantine);
    if b.game.actions().contains(&Action::Select(target)) {
        select(&mut b, quarantine, target);
    }
    select(&mut b, quarantine, ice);
    finish(&mut b);
    assert!(piece(&b, ice).rezzed);
    assert_eq!((b.game.corp.points, b.game.corp.credits), (0, 5));
    activate(&mut b, root);
    select(&mut b, root, ice);
    finish(&mut b);
    assert!(!piece(&b, ice).rezzed);
    assert!(piece(&b, quarantine).rezzed);
}

#[test]
fn awakening_centers_discounted_bioroid_is_trashed_when_the_run_ends() {
    let mut b = table();
    let root = live(&mut b, "awakening_center", "new");
    let host = format!("host/{}", b.game.uid(root));
    let ice = install(&mut b, "viktor_1_0", &host);
    attack(&mut b, root);
    select(&mut b, root, ice);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, ice));
    assert_eq!((b.game.corp.credits, b.game.runner.core), (5, 1));
}

#[test]
fn broadcast_square_prevents_the_rez_bad_publicity() {
    let mut b = table();
    let root = install(&mut b, "reality_threedee", "new");
    live(&mut b, "broadcast_square", "new");
    start(&mut b);
    let handle = b.game.uid(root);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
    finish(&mut b);
    assert!(piece(&b, root).rezzed);
    assert_eq!(b.game.bad_pub, 0);
}

#[test]
fn csr_campaign_can_take_or_pass_the_extra_draw_before_the_mandatory_draw() {
    for draw in [true, false] {
        let mut b = table();
        let root = live(&mut b, "csr_campaign", "new");
        begin(&mut b);
        answer(&mut b, root, draw);
        finish(&mut b);
        assert_eq!(b.game.corp.hand.len(), if draw { 7 } else { 6 });
    }
}
