//! Exercise the last paid advancement before each access or activation.
use super::*;

fn advance(print: &str, counters: i16) -> (Board, Uid) {
    let mut b = table();
    let root = install(&mut b, print, "new");
    b.game.corp.credits = 20;
    edit(&mut b, root).advancement = counters - 1;
    start(&mut b);
    choose_action(&mut b, Action::Advance(root));
    assert_eq!(piece(&b, root).advancement, counters);
    assert_eq!(b.game.corp.credits, 19);
    (b, root)
}

fn access(b: &mut Board, root: Uid) {
    // The reference directly accesses the advanced card. Use a real run
    // without a discard phase that could change the cards in HQ.
    act(b, Runner);
    b.run(&site(b, root));
}

#[test]
fn unrezzed_ambushes_count_the_final_advance_and_charge_their_access_cost() {
    for (print, count, tags, damage, fee) in [
        ("false_flag", 3, 1, 0, 0),
        ("gene_splicer", 2, 0, 2, 0),
        ("ghost_branch", 2, 2, 0, 0),
        ("chekist_scion", 1, 2, 0, 0),
        ("project_junebug", 2, 0, 4, 1),
        ("urtica_cipher", 1, 0, 3, 0),
        ("cerebral_overwriter", 2, 0, 2, 3),
    ] {
        let (mut b, root) = advance(print, count);
        let grip = b.game.runner.hand.len();
        access(&mut b, root);
        if matches!(
            print,
            "ghost_branch" | "project_junebug" | "cerebral_overwriter"
        ) {
            answer(&mut b, root, true);
        }
        finish(&mut b);
        let r = &b.game.runner;
        assert_eq!((r.tags, r.hand.len()), (tags, grip - damage), "{print}");
        assert_eq!(r.core, if print == "cerebral_overwriter" { 2 } else { 0 });
        assert_eq!(b.game.corp.credits, 19 - fee);
    }
}

#[test]
fn each_paid_ambush_moves_every_eligible_rig_card_and_no_others() {
    for (print, fee) in [
        ("neurostasis", 3),
        ("shattered_remains", 1),
        ("aggressive_secretary", 2),
    ] {
        let (mut b, root) = advance(print, 2);
        let program = install(&mut b, "mimic", "");
        let hardware = install(&mut b, "e3_feedback_implants", "");
        access(&mut b, root);
        answer(&mut b, root, true);
        for (uid, eligible) in [
            (program, print != "shattered_remains"),
            (hardware, print != "aggressive_secretary"),
        ] {
            if eligible && installed(&b, uid) {
                select(&mut b, root, uid);
            }
        }
        finish(&mut b);
        let r = &b.game.runner;
        assert_eq!(b.game.corp.credits, 19 - fee);
        match print {
            "neurostasis" => assert!(has(&r.deck, program) && has(&r.deck, hardware)),
            "shattered_remains" => assert!(installed(&b, program) && has(&r.discard, hardware)),
            _ => assert!(has(&r.discard, program) && installed(&b, hardware)),
        }
    }
}

#[test]
fn plan_b_limits_eligible_agendas_and_runs_the_score_effect() {
    let (mut b, root) = advance("plan_b", 2);
    let small = hand(&mut b, "hostile_takeover");
    let big = hand(&mut b, "project_atlas");
    access(&mut b, root);
    question(&mut b, root);
    assert!(!offered(&b, big));
    select(&mut b, root, small);
    finish(&mut b);
    assert!(has(&b.game.corp.scored, small));
    assert_eq!((b.game.corp.points, b.game.bad_pub), (1, 1));
}

#[test]
fn the_runner_can_decline_or_accept_the_advanced_sakai_replacement() {
    let (mut b, root) = advance("toshiyuki_sakai", 2);
    let trap = hand(&mut b, "urtica_cipher");
    let server = site(&b, root);
    access(&mut b, root);
    select(&mut b, root, trap);
    assert!(has(&b.game.corp.hand, root));
    assert_eq!(site(&b, trap), server);
    assert!(installed(&b, trap) && !piece(&b, trap).rezzed);
    assert_eq!(piece(&b, trap).advancement, 2);
    for accept in [false, true] {
        let mut branch = b.reopen();
        assert_eq!(branch.game.side, Runner);
        identity::boolean(&mut branch, accept);
        finish(&mut branch);
        assert_eq!(branch.game.runner.hand.len(), if accept { 1 } else { 5 });
    }
}

#[test]
fn allele_swaps_the_selected_copies_and_test_ground_derezzes_only_one_ice() {
    let (mut b, root) = advance("allele_repression", 1);
    let out = b.game.corp.hand[0].uid;
    let back = archived(&mut b, "hedge_fund");
    rez(&mut b, root);
    activate(&mut b, root);
    select(&mut b, root, out);
    if b.game.prompt.is_some() {
        select(&mut b, root, back);
    }
    assert!(has(&b.game.corp.discard, out) && has(&b.game.corp.hand, back));

    let (mut b, root) = advance("test_ground", 1);
    let ice = live(&mut b, "ice_wall", "hq");
    let other = live(&mut b, "ice_wall", "rd");
    b.present();
    finish(&mut b);
    rez(&mut b, root);
    activate(&mut b, root);
    select(&mut b, root, ice);
    assert!(!piece(&b, ice).rezzed && piece(&b, other).rezzed);
}

#[test]
fn test_ground_offers_protecting_ice_before_the_root_and_keeps_the_target_on_restore() {
    let (mut b, ground) = advance("test_ground", 1);
    let hq = live(&mut b, "palisade", "hq");
    let inner = live(&mut b, "ansel_1_0", "rd");
    let grid = live(&mut b, "manta_grid", "rd");
    let outer = live(&mut b, "tithe", "rd");
    let remote = live(&mut b, "regolith_mining_license", "new");
    b.present();
    finish(&mut b);
    rez(&mut b, ground);
    activate(&mut b, ground);

    let targets = [hq, inner, outer, grid, remote];
    assert_eq!(b.game.actions(), targets.map(Action::Select));
    for target in [outer, grid] {
        let mut branch = b.reopen();
        select(&mut branch, ground, target);
        for uid in targets {
            assert_eq!(piece(&branch, uid).rezzed, uid != target);
        }
    }
}

#[test]
fn two_advancements_cash_out_at_the_printed_price() {
    for (print, clicks, gain) in [
        ("thomas_haas", 0, 4),
        ("grndl_refinery", 1, 8),
        ("charlotte_cacador", 0, 3),
        ("reversed_accounts", 1, 0),
    ] {
        let (mut b, root) = advance(print, 2);
        b.game.runner.credits = 10;
        rez(&mut b, root);
        let before = b.game.corp.credits;
        activate(&mut b, root);
        finish(&mut b);
        assert_eq!(
            (b.game.corp.clicks, b.game.corp.credits),
            (2 - clicks, before + gain),
            "{print}"
        );
        assert_eq!(
            b.game.runner.credits,
            if print == "reversed_accounts" { 2 } else { 10 }
        );
        assert!(has(&b.game.corp.discard, root));
    }
}

#[test]
fn gene_splicer_and_false_flag_score_only_after_the_last_required_counter() {
    for (print, needed, points) in [("gene_splicer", 3, 1), ("false_flag", 7, 3)] {
        let (mut b, root) = advance(print, needed - 1);
        rez(&mut b, root);
        assert!(abilities(&b, root).is_empty());
        choose_action(&mut b, Action::Advance(root));
        activate(&mut b, root);
        assert!(has(&b.game.corp.scored, root));
        assert_eq!((b.game.corp.points, b.game.corp.clicks), (points, 0));
    }
}

#[test]
fn drago_costs_two_advancements_and_cannot_tag_in_a_runner_run_window() {
    let (mut b, root) = advance("drago_ivanov", 4);
    rez(&mut b, root);
    activate(&mut b, root);
    assert_eq!(
        (
            b.game.runner.tags,
            piece(&b, root).advancement,
            b.game.corp.clicks
        ),
        (1, 2, 2)
    );
    top(&mut b, "hedge_fund");
    act(&mut b, Runner);
    explicit(&mut b, Action::Run("rd".into()));
    pass_without_ability(&mut b, root);
}
