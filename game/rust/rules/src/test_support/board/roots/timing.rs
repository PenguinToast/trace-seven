use super::*;

fn end(b: &mut Board) {
    for _ in 0..b.game.player(b.game.active).clicks {
        b.kind("credit");
    }
    b.kind("end-turn");
}

fn make_room_in_hq(b: &mut Board) {
    let card = b.game.corp.hand.remove(0);
    b.game.corp.discard.push(card);
}

#[test]
fn daily_quest_pays_only_the_successful_runner_or_the_next_corp_start() {
    for success in [true, false] {
        let mut b = with_corp_card("daily_quest");
        let root = install(&mut b, "daily_quest", "new");
        make_room_in_hq(&mut b);
        start(&mut b);
        let card = b.game.uid(root);
        b.choose(|a| a["kind"] == "rez" && a["card"] == card);
        finish(&mut b);
        assert!(piece(&b, root).rezzed);
        let before = b.game.corp.credits;
        end(&mut b);
        finish(&mut b);
        if success {
            b.run(&site(&b, root));
            finish(&mut b);
        }
        end(&mut b);
        finish(&mut b);
        assert_eq!(
            (b.game.runner.credits, b.game.corp.credits),
            if success {
                (10, before + 3)
            } else {
                (9, before + 6)
            }
        );
    }
}

#[test]
fn nihilo_and_phat_resolve_during_the_same_discard_phase() {
    let mut b = table();
    let nihilo = live(&mut b, "nihilo_agent", "new");
    let phat = live(&mut b, "phat_gioan_baotixita", "new");
    make_room_in_hq(&mut b);
    start(&mut b);
    end(&mut b);
    let card = b.game.uid(phat);
    through(&mut b, |b| {
        b.game.phase == Phase::Action || b.offers().iter().any(|a| a["card"] == card)
    });
    if b.game.phase != Phase::Action {
        b.choose(|a| a["card"] == card);
    }
    finish(&mut b);
    assert_eq!(
        (
            b.game.runner.tags,
            b.game.bad_pub,
            piece(&b, nihilo).power,
            piece(&b, phat).power
        ),
        (1, 1, 2, 1)
    );
}

#[test]
fn cpc_pays_once_per_turn_for_basic_credit_actions() {
    let mut b = with_corp_card("cpc_generator");
    live(&mut b, "cpc_generator", "new");
    runner(&mut b);
    for n in 1..=2 {
        b.kind("credit");
        assert_eq!((b.game.runner.credits, b.game.corp.credits), (5 + n, 6));
    }
}

#[test]
fn tied_kuwinda_trace_adds_power_instead_of_damaging_the_grip() {
    let mut b = table();
    let root = live(&mut b, "kuwinda_k4h1u3", "new");
    begin(&mut b);
    answer(&mut b, root, true);
    finish(&mut b);
    assert!(installed(&b, root));
    assert_eq!((piece(&b, root).power, b.game.runner.hand.len()), (1, 5));
}

#[test]
fn janaina_may_reinstall_her_own_copy_after_collecting_the_payout() {
    ruling!(
        [1034],
        "JK can reinstall herself with a fresh object and empty counters"
    );
    let mut b = table();
    let root = live(&mut b, "janaina_jk_dumont_kindelan", "new");
    start(&mut b);
    activate(&mut b, root);
    select(&mut b, root, root);
    actions::choose_remote(&mut b);
    finish(&mut b);
    assert!(installed(&b, root));
    assert_eq!(
        (
            piece(&b, root).rezzed,
            b.game.corp.credits,
            b.game.corp.clicks
        ),
        (false, 8, 2)
    );
}

#[test]
fn vaporframe_waives_the_price_of_a_second_ice_on_its_own_server() {
    let mut b = table();
    let root = live(&mut b, "vaporframe_fabricator", "new");
    let outer = hand(&mut b, "ice_wall");
    let server = site(&b, root);
    let first = install(&mut b, "palisade", &server);
    start(&mut b);
    activate(&mut b, root);
    select(&mut b, root, outer);
    b.choose(|a| a["server"] == server || a["mode"] == server);
    b.choose(|a| a["answer"] == false || a["mode"] == "decline");
    finish(&mut b);
    assert_eq!(site(&b, outer), server);
    assert!(installed(&b, first));
    assert_eq!((b.game.corp.credits, b.game.corp.clicks), (5, 2));
}

#[test]
fn self_trash_pays_for_damage_publicity_purge_or_stack_trash() {
    for print in [
        "ronin",
        "expose",
        "mavirus",
        "cyberdex_virus_suite",
        "kala_ghoda_real_tv",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let virus = install(&mut b, "leech", "new");
        let top = b.game.runner.deck[0].uid;
        if matches!(print, "expose" | "ronin") {
            edit(&mut b, root).advancement = 4;
        }
        b.game.bad_pub = 5;
        edit(&mut b, virus).virus = 3;
        begin(&mut b);
        if print == "kala_ghoda_real_tv" {
            decline(&mut b, root);
        }
        finish(&mut b);
        activate(&mut b, root);
        finish(&mut b);
        assert!(has(&b.game.corp.discard, root), "{print}");
        match print {
            "ronin" => assert_eq!(b.game.runner.hand.len(), 2),
            "expose" => assert_eq!(b.game.bad_pub, 1),
            "cyberdex_virus_suite" | "mavirus" => assert_eq!(piece(&b, virus).virus, 0),
            "kala_ghoda_real_tv" => assert!(has(&b.game.runner.discard, top)),
            _ => unreachable!(),
        }
    }
}

#[test]
fn judge_spends_a_click_and_credit_and_the_tag_triggers_mr_stone() {
    let mut b = table();
    b.game.runner.tags = 1;
    let judge = live(&mut b, "zealous_judge", "new");
    live(&mut b, "mr_stone", "new");
    start(&mut b);
    activate(&mut b, judge);
    finish(&mut b);
    assert_eq!(
        (
            b.game.runner.tags,
            b.game.runner.hand.len(),
            b.game.corp.clicks,
            b.game.corp.credits
        ),
        (2, 4, 2, 4)
    );
}

#[test]
fn net_analytics_can_draw_after_either_avoiding_or_removing_a_tag() {
    for avoid in [true, false] {
        let mut b = table();
        let analytics = live(&mut b, "net_analytics", "new");
        let surveillance = live(&mut b, "city_surveillance", "new");
        if avoid {
            install(&mut b, "decoy", "new");
        }
        begin_runner(&mut b);
        answer(&mut b, surveillance, true);
        if avoid {
            b.choose(|a| a["answer"] == true);
            assert_eq!(b.game.runner.tags, 0);
        } else {
            finish(&mut b);
            assert_eq!(b.game.runner.tags, 1);
            choose_action(&mut b, Action::RemoveTag);
        }
        answer(&mut b, analytics, true);
        finish(&mut b);
        assert_eq!((b.game.runner.tags, b.game.corp.hand.len()), (0, 6));
    }
}

#[test]
fn storgotic_spends_the_power_earned_from_veras_matching_trash_this_turn() {
    let mut b = table();
    let card = hand(&mut b, "cleaver");
    identity(&mut b, "rene_loup_arcemont_party_animal");
    let vera = live(&mut b, "vera_ivanovna_shuyskaya", "new");
    let root = live(&mut b, "storgotic_resonator", "new");
    let agenda = install(&mut b, "project_atlas", "new");
    edit(&mut b, agenda).advancement = 3;
    start(&mut b);
    let handle = b.game.uid(agenda);
    b.choose(|a| a["kind"] == "score" && a["card"] == handle);
    if b.game.actions().contains(&Action::Select(agenda)) {
        b.choose(|a| a["card"] == handle);
    }
    answer(&mut b, vera, true);
    choose_action(&mut b, Action::Select(card));
    finish(&mut b);
    assert_eq!(piece(&b, root).power, 1);
    assert!(has(&b.game.runner.discard, card));
    activate(&mut b, root);
    finish(&mut b);
    assert_eq!((piece(&b, root).power, b.game.runner.hand.len()), (0, 4));
}
