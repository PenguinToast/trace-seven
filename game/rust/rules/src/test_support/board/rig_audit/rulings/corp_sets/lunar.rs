use super::*;

// lunarCorp:11
#[test]
fn corp_scoring_does_not_remove_a_corp_current_but_replacement_and_a_steal_do() {
    let mut b = table();
    let id = identity(&mut b, "chaos_theory_wunderkind");
    cast(&mut b, "cerebral_static", &[]);
    assert!(b.game.suppressed(id));
    assert_eq!(
        view(&b, Runner)["runner"]["identity"]["suppressed"]["source"],
        "cerebral_static"
    );
    award(&mut b, "hostile_takeover", &[]);
    assert!(b.game.suppressed(id));
    let ice = live(&mut b, "ice_wall", "rd");
    let lag = cast(&mut b, "lag_time", &[]);
    assert!(!b.game.suppressed(id));
    assert_eq!(strength(&b, ice), 2);
    hand(&mut b, "hostile_takeover");
    breach(&mut b, Central::Hq, &[Access("steal")]);
    assert!(has(&b.game.corp.discard, lag));
    assert_eq!(strength(&b, ice), 1);
}

// lunarCorp:30
#[test]
fn enhanced_login_taxes_only_basic_runs_and_crisium_denies_paywall_but_not_the_steal() {
    let mut b = table();
    cast(&mut b, "enhanced_login_protocol", &[]);
    let rd = b.game.server("rd").unwrap();
    assert_eq!(run::fees::basic(&b.game, rd).clicks, 1);
    assert_eq!(run::fees::quote(&b.game, rd).clicks, 0);
    b.game.runner.clicks = 4;
    attack(&mut b, "archives", &[]);
    assert_eq!(
        run::fees::basic(&b.game, b.game.server("rd").unwrap()).clicks,
        0
    );
    action(&mut b, Corp);
    cast(&mut b, "paywall_implementation", &[]);
    live(&mut b, "crisium_grid", "rd");
    let before = b.game.corp.credits;
    let prize = top(&mut b, "hostile_takeover");
    attack(
        &mut b,
        "rd",
        &[Card(prize), Access("steal"), Access("leave")],
    );
    assert!(has(&b.game.runner.scored, prize));
    assert_eq!(b.game.corp.credits, before);
}

// lunarCorp:48
#[test]
fn targeted_marketing_pays_for_the_named_play_and_manhunt_fires_once() {
    let mut b = table();
    b.game.corp.credits = 5;
    cast(&mut b, "targeted_marketing", &[Print("sure_gamble")]);
    action(&mut b, Runner);
    cast(&mut b, "sure_gamble", &[]);
    assert_eq!(b.game.corp.credits, 15);
    action(&mut b, Corp);
    cast(&mut b, "manhunt", &[]);
    for server in ["archives", "hq"] {
        attack(&mut b, server, &[]);
        assert_eq!(b.game.runner.tags, 1);
    }
}

fn mutate(inner: bool) {
    let mut b = table();
    let site = if inner { "rd" } else { "hq" };
    let a = live(&mut b, "ice_wall", site);
    let c = live(&mut b, "ice_wall", site);
    let next = top(&mut b, "viktor_1_0");
    if inner {
        top(&mut b, "hedge_fund");
    }
    let chosen = if inner { a } else { c };
    launch(&mut b, "mutate");
    take(&mut b, chosen);
    if !inner {
        b.choose(|v| v["mode"] == "decline");
    }
    complete(&mut b, &[Mode("decline"), Branch(false), Answer(false)]);
    assert!(has(&b.game.corp.discard, chosen));
    assert!(piece(&b, next).rezzed);
    let expected = if inner { [next, c] } else { [a, next] };
    assert_eq!(
        b.game
            .server(site)
            .unwrap()
            .ice
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        expected
    );
}

// lunarCorp:62
#[test]
fn mutate_skips_nonice_and_replaces_the_innermost_ice_in_place() {
    mutate(true)
}

// lunarCorp:256
#[test]
fn mutate_declines_optional_trashing_while_replacing_the_outermost_ice() {
    mutate(false)
}

// lunarCorp:74
#[test]
fn turtlebacks_pays_for_each_new_server_but_near_earth_hub_draws_only_once() {
    let mut b = table();
    identity(&mut b, "near_earth_hub_broadcast_center");
    deck(&mut b, "hedge_fund", 4);
    let turtle = live(&mut b, "turtlebacks", "new");
    assert_eq!(b.game.corp.hand.len(), 1);
    let server = site(&b, turtle);
    install(&mut b, "ice_wall", &server);
    let before = b.game.corp.credits;
    for _ in 0..2 {
        install(&mut b, "ice_wall", "new");
    }
    assert_eq!(b.game.corp.credits, before + 2);
    assert_eq!(b.game.corp.hand.len(), 1);
}

// lunarCorp:88
#[test]
fn toybox_rezzes_for_free_and_foundry_fetches_only_the_first_matching_copy() {
    let mut b = table();
    identity(&mut b, "the_foundry_refining_the_process");
    let toy = live(&mut b, "elizas_toybox", "new");
    let ice = install(&mut b, "ice_wall", "rd");
    let copy = top(&mut b, "ice_wall");
    let another = top(&mut b, "ice_wall");
    b.game.corp.credits = 0;
    use_card(
        &mut b,
        toy,
        &[Card(ice), Card(copy), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.corp.hand, copy));
    install_hand(&mut b, copy, "hq");
    rez(&mut b, copy, 0);
    assert!(has(&b.game.corp.deck, another));
    assert_eq!(b.game.corp.credits, 0);
}

// lunarCorp:105
#[test]
fn midway_charges_per_activation_and_wisp_returns_the_used_breaker_to_the_bottom() {
    let mut b = fixture(Runner);
    live(&mut b, "midway_station_grid", "rd");
    let wisp = live(&mut b, "will_o_the_wisp", "rd");
    live(&mut b, "ice_wall", "rd");
    let breaker = put(&mut b, "corroder");
    deck(&mut b, "sure_gamble", 2);
    encounter(&mut b, "rd");
    let before = b.game.runner.credits;
    until(&mut b, &[Want::BreakWith(breaker)], |b| {
        b.game.runner.credits < before
    });
    assert_eq!(b.game.runner.credits, before - 2);
    complete(
        &mut b,
        &[
            Card(wisp),
            Card(breaker),
            Branch(true),
            Answer(true),
            Access("leave"),
        ],
    );
    assert_eq!(b.game.runner.deck.last().unwrap().uid, breaker);
    assert!(has(&b.game.corp.discard, wisp));
}

// lunarCorp:123
#[test]
fn port_anson_requires_a_program_for_exit_and_heinlein_empties_credits_on_a_lost_click() {
    for present in [false, true] {
        let mut b = fixture(Runner);
        live(&mut b, "port_anson_grid", "rd");
        live(&mut b, "heinlein_grid", "hq");
        let target = present.then(|| put(&mut b, "corroder"));
        if present {
            put(&mut b, "mimic");
        }
        start_run(&mut b, "rd");
        assert_eq!(
            b.game.run.as_ref().unwrap().can_afford_exit(&b.game),
            present
        );
        if let Some(target) = target {
            run::jack_out(&mut b.game).unwrap();
            settle(&mut b);
            complete(&mut b, &[Card(target)]);
            assert!(b.game.run.is_none());
            assert!(has(&b.game.runner.discard, target));
            start_run(&mut b, "hq");
            b.game.runner.clicks = 2;
            b.game.lose_clicks(Runner, 1).unwrap();
            settle(&mut b);
            complete(&mut b, &[Access("leave")]);
            assert_eq!(b.game.runner.credits, 0);
        }
    }
}

// lunarCorp:141
#[test]
fn shattered_remains_trashes_only_hardware_and_hostile_infrastructure_observes_the_entire_batch() {
    let mut b = table();
    let trap = install(&mut b, "shattered_remains", "new");
    edit(&mut b, trap).advancement = 1;
    let breaker = put(&mut b, "corroder");
    let chip = put(&mut b, "akamatsu_mem_chip");
    access(
        &mut b,
        trap,
        &[Access("leave"), Card(chip), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.runner.discard, chip));
    assert!(installed(&b, breaker));
    let host = live(&mut b, "hostile_infrastructure", "new");
    grip(&mut b, "sure_gamble", 5);
    b.game
        .trash_corp_group(Runner, vec![trap, host], true)
        .unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// lunarCorp:156
#[test]
fn sealed_vault_retrieves_partial_balances_and_shell_corporation_limits_both_abilities_together() {
    let mut b = table();
    let vault = live(&mut b, "sealed_vault", "new");
    b.game.corp.credits = 6;
    for (slot, amount, balance) in [(0, 4, 1), (1, 2, 3), (2, 2, 5)] {
        ability_slot(&mut b, vault, slot, &[Number(amount)]);
        assert_eq!(b.game.corp.credits, balance);
    }
    assert!(has(&b.game.corp.discard, vault));
    let shell = live(&mut b, "shell_corporation", "new");
    use_card(&mut b, shell, &[]);
    assert!(offered(&b, shell).is_none());
    b.game.serial += 2;
    ability_slot(&mut b, shell, 1, &[]);
    assert_eq!(b.game.corp.credits, 8);
}

// lunarCorp:177
#[test]
fn two_daily_business_shows_bottom_only_freshly_drawn_cards_in_the_chosen_order() {
    ruling!(
        [19],
        "Multiple Daily Business Shows bottom only cards in the first draw each turn"
    );
    let mut b = table();
    live(&mut b, "daily_business_show", "new");
    live(&mut b, "daily_business_show", "new");
    let original = hand(&mut b, "subliminal_messaging");
    let [e, d, c, second, a] = [
        "adonis_campaign",
        "ice_wall",
        "pad_campaign",
        "palisade",
        "hedge_fund",
    ]
    .map(|name| top(&mut b, name));
    draw(&mut b, 2, &[Card(original), Card(second), Card(d)]);
    let deck = &b.game.corp.deck;
    assert_eq!(
        deck[deck.len() - 2..]
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [second, d]
    );
    for uid in [a, c, original] {
        assert!(has(&b.game.corp.hand, uid));
    }
    draw(&mut b, 1, &[]);
    assert!(has(&b.game.corp.hand, e));
}

// lunarCorp:191
#[test]
fn boot_camp_discounts_the_rez_and_search_blue_sun_returns_at_printed_cost_and_reuse_recycles_it() {
    let mut b = table();
    b.game.corp.credits = 5;
    b.game.runner.credits = 5;
    let camp = live(&mut b, "executive_boot_camp", "new");
    let wall = install(&mut b, "ice_wall", "hq");
    start_triggers(&mut b, &[Card(wall), Branch(true), Answer(true)]);
    assert!(piece(&b, wall).rezzed);
    assert_eq!(b.game.corp.credits, 5);
    let target = top(&mut b, "reversed_accounts");
    use_card(&mut b, camp, &[Card(target)]);
    assert!(has(&b.game.corp.hand, target));
    identity(&mut b, "blue_sun_powering_the_future");
    start_triggers(&mut b, &[Card(wall), Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.hand, wall));
    assert_eq!(b.game.corp.credits, 5);
    install_hand(&mut b, target, "new");
    exact(
        &mut b,
        Action::Rez {
            uid: target,
            cost: 0,
        },
    );
    edit(&mut b, target).advancement = 2;
    use_card(&mut b, target, &[]);
    assert_eq!(b.game.runner.credits, 0);
    cast(
        &mut b,
        "reuse",
        &[Card(wall), Mode("decline"), Branch(false), Answer(false)],
    );
    assert!(b.game.corp.credits >= 7);
}

// lunarCorp:216
#[test]
fn snatch_and_grab_offers_a_tag_shoot_the_moon_rezzes_one_and_bad_times_forces_memory_loss() {
    let mut b = table();
    let link = put(&mut b, "armitage_codebusting");
    let friend = put(&mut b, "kati_jones");
    cast(
        &mut b,
        "snatch_and_grab",
        &[Card(friend), Branch(true), Answer(true)],
    );
    assert_eq!(b.game.runner.tags, 1);
    assert!(installed(&b, link));
    let wall = install(&mut b, "ice_wall", "rd");
    let v = install(&mut b, "viktor_1_0", "hq");
    cast(&mut b, "shoot_the_moon", &[Card(v)]);
    assert!(piece(&b, v).rezzed);
    assert!(!piece(&b, wall).rezzed);
    b.game.corp.credits = 5;
    let mimic = put(&mut b, "mimic");
    put(&mut b, "corroder");
    put(&mut b, "gordian_blade");
    cast(&mut b, "bad_times", &[Card(mimic)]);
    assert!(has(&b.game.runner.discard, mimic));
}

// lunarCorp:237
#[test]
fn it_department_counts_the_spent_counter_until_next_turn_then_self_destruct_trashes_the_entire_server()
 {
    let mut b = table();
    let tech = live(&mut b, "it_department", "new");
    let here = site(&b, tech);
    let wall = live(&mut b, "ice_wall", &here);
    let boom = live(&mut b, "self_destruct", &here);
    for _ in 0..2 {
        use_card(&mut b, tech, &[]);
    }
    ability_slot(&mut b, tech, 1, &[Card(wall)]);
    assert_eq!(strength(&b, wall), 3);
    b.game.begin_turn(Runner).unwrap();
    assert_eq!(strength(&b, wall), 1);
    grip(&mut b, "sure_gamble", 5);
    action(&mut b, Runner);
    b.run(&here);
    until(&mut b, &[], |b| offered(b, boom).is_some());
    take(&mut b, boom);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 2);
    for uid in [wall, tech, boom] {
        assert!(has(&b.game.corp.discard, uid));
    }
}

// lunarCorp:272
#[test]
fn each_it_department_boost_uses_the_remaining_balance_even_after_the_source_leaves() {
    ruling!(
        [1108],
        "IT Department tracks remaining counters across activations and keeps each base boost after leaving play"
    );
    let mut b = table();
    let dept = live(&mut b, "it_department", "new");
    let wall = live(&mut b, "ice_wall", "hq");
    edit(&mut b, dept).power = 5;
    let base = strength(&b, wall);
    for increase in [5, 8, 9] {
        ability_slot(&mut b, dept, 1, &[Card(wall)]);
        assert_eq!(strength(&b, wall), base + increase);
    }
    b.game.trash_by(Runner, dept).unwrap();
    assert_eq!(strength(&b, wall), base + 3);
    b.game.begin_turn(Runner).unwrap();
    assert_eq!(strength(&b, wall), base);
}

// lunarCorp:287
#[test]
fn transmission_dish_and_the_root_fund_distinct_costs_and_peak_efficiency_counts_only_rezzed_ice() {
    let mut b = table();
    live(&mut b, "primary_transmission_dish", "new");
    let root = live(&mut b, "the_root", "new");
    let before = b.game.corp.credits;
    assert_eq!(pay::corp::trace_funds(&b.game), before + 3);
    assert_eq!(b.game.advance_funds(root), before + 3);
    assert_eq!(b.game.reserved_install_funds(), before);
    live(&mut b, "ice_wall", "rd");
    live(&mut b, "ice_wall", "hq");
    install(&mut b, "ice_wall", "archives");
    let op = hand(&mut b, "peak_efficiency");
    let cost = price(&b, op);
    play_card(&mut b, op, &[]);
    assert_eq!(b.game.corp.credits, before - cost + 2);
}

// lunarCorp:303
#[test]
fn docklands_taxes_only_first_install_and_news_now_hour_restricts_runner_currents_while_active() {
    let mut b = table();
    let dock = live(&mut b, "docklands_crackdown", "new");
    let hour = live(&mut b, "the_news_now_hour", "new");
    let strike = hand(&mut b, "employee_strike");
    action(&mut b, Runner);
    assert!(!playable(&b, strike));
    b.game.trash_corp_cost(hour).unwrap();
    assert!(playable(&b, strike));
    action(&mut b, Corp);
    use_card(&mut b, dock, &[]);
    action(&mut b, Runner);
    let imp = hand(&mut b, "imp");
    assert_eq!(runner::cost(&b.game, piece(&b, imp)), price(&b, imp) + 1);
    play_card(&mut b, imp, &[]);
    let shop = hand(&mut b, "personal_workshop");
    assert_eq!(runner::cost(&b.game, piece(&b, shop)), price(&b, shop));
}

// lunarCorp:318
#[test]
fn industrial_genomics_bonus_expires_as_archives_is_revealed() {
    let mut b = table();
    identity(&mut b, "industrial_genomics_growing_solutions");
    let facedown = discard(&mut b, "hedge_fund");
    edit(&mut b, facedown).faceup = false;
    discard(&mut b, "hedge_fund");
    let pad = install(&mut b, "pad_campaign", "new");
    let before = b.game.trash_cost(piece(&b, pad)).unwrap();
    breach(&mut b, Central::Archives, &[Access("leave")]);
    assert_eq!(b.game.trash_cost(piece(&b, pad)), Some(before - 1));
}
