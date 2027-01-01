//! tests/matches/rootsLocks.test.ts. Exercise the same physical target on
//! either side of a lock leaving play, including the intervening access.
use super::*;

fn offered(b: &Board, target: Uid) -> bool {
    let handle = b.game.uid(target);
    b.offers().iter().any(|a| a["card"] == handle)
}

fn trash_root(b: &mut Board, root: Uid) {
    b.run(&site(b, root));
    during(b, |a| a["access"] == "trash");
    finish(b);
    assert!(has(&b.game.corp.discard, root));
}

fn rez(b: &mut Board, root: Uid) {
    let handle = b.game.uid(root);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
    assert!(piece(b, root).rezzed);
}

#[test]
fn the_news_now_hour_blocks_currents_only_while_in_play() {
    let mut b = table();
    let root = live(&mut b, "the_news_now_hour", "new");
    let current = hand(&mut b, "employee_strike");
    b.game.runner.credits = 15;
    runner(&mut b);
    assert!(!offered(&b, current));
    trash_root(&mut b, root);
    let handle = b.game.uid(current);
    b.choose(|a| a["card"] == handle && a["kind"] == "play");
    finish(&mut b);
    assert!(!has(&b.game.runner.hand, current));
}

#[test]
fn trashing_blacklist_unlocks_clone_chip_for_the_same_program_in_the_heap() {
    let mut b = table();
    let root = live(&mut b, "blacklist", "new");
    let chip = install(&mut b, "clone_chip", "");
    let program = super::super::identity::discard(&mut b, "cleaver");
    b.game.runner.credits = 15;
    runner(&mut b);
    assert!(!crate::runner::heap_installable(&b.game, program));
    trash_root(&mut b, root);
    assert!(crate::runner::heap_installable(&b.game, program));
    activate(&mut b, chip);
    if offered(&b, program) {
        let handle = b.game.uid(program);
        b.choose(|a| a["card"] == handle);
    }
    finish(&mut b);
    assert!(has(&b.game.rig, program));
}

#[test]
fn trashing_malia_restores_the_selected_resource_and_its_printed_action() {
    let mut b = table();
    let account = install(&mut b, "liberated_account", "");
    let root = live(&mut b, "malia_z0l0k4", "new");
    if b.game.prompt.is_some() {
        select(&mut b, root, account);
    }
    runner(&mut b);
    assert!(!offered(&b, account));
    trash_root(&mut b, root);
    let before = b.game.runner.credits;
    assert!(offered(&b, account));
    activate(&mut b, account);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, before + 4);
}

#[test]
fn wardens_first_subroutine_fires_before_eli_ends_the_run() {
    let mut b = table();
    let root = live(&mut b, "warden_fatuma", "new");
    let server = site(&b, root);
    live(&mut b, "eli_1_0", &server);
    attack(&mut b, root);
    finish(&mut b);
    assert_eq!(b.game.runner.clicks, 2);
    assert!(b.game.this_turn.successful.is_empty());
}

#[test]
fn trieste_blocks_a_breaker_but_allows_spending_a_click_on_eli() {
    let mut b = table();
    let ice = live(&mut b, "eli_1_0", "rd");
    let breaker = install(&mut b, "corroder", "");
    let root = live(&mut b, "trieste_model_bioroids", "new");
    if b.game.prompt.is_some() {
        select(&mut b, root, ice);
    }
    attack(&mut b, ice);
    through(&mut b, |b| {
        b.offers().iter().any(|a| a["kind"] == "runner-ability")
    });
    let handle = b.game.uid(breaker);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["card"] == handle && !a["breakQuote"].is_null())
    );
    b.kind("runner-ability");
    b.choose(|a| a["subIndex"] == 1);
    assert!(b.game.run.as_ref().unwrap().subs[1].broken);
    assert_eq!(b.game.runner.clicks, 2);
}

#[test]
fn front_company_can_only_be_rezzed_on_the_corp_turn() {
    let mut b = table();
    let root = install(&mut b, "front_company", "new");
    b.game.corp.credits = 20;
    b.hold(Corp, "approach-ice");
    let server = site(&b, root);
    install(&mut b, "ice_wall", &server);
    attack(&mut b, root);
    through(&mut b, |b| b.offers().iter().any(|a| a["kind"] == "rez"));
    let handle = b.game.uid(root);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["kind"] == "rez" && a["card"] == handle)
    );
    finish(&mut b);
    for _ in 0..3 {
        b.kind("credit");
    }
    b.kind("end-turn");
    finish(&mut b);
    assert_eq!(b.game.active, Corp);
    rez(&mut b, root);
}

#[test]
fn zealous_judge_needs_a_first_tag_before_rez_and_can_then_give_a_second() {
    let mut b = table();
    let judge = install(&mut b, "zealous_judge", "new");
    let drago = live(&mut b, "drago_ivanov", "new");
    edit(&mut b, drago).advancement = 2;
    b.game.corp.credits = 20;
    start(&mut b);
    assert!(!offered(&b, judge));
    activate(&mut b, drago);
    assert_eq!(b.game.runner.tags, 1);
    rez(&mut b, judge);
    finish(&mut b);
    activate(&mut b, judge);
    finish(&mut b);
    assert_eq!(b.game.runner.tags, 2);
}
