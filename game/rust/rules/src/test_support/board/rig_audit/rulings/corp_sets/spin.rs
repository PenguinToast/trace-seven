use super::*;

// spinCorp:9
#[test]
fn strongbox_trash_keeps_a_serializable_one_click_toll_on_the_next_rd_steal() {
    for extra in [0, 1] {
        let mut b = fixture(Runner);
        let guard = live(&mut b, "strongbox", "rd");
        let prize = top(&mut b, "hostile_takeover");
        b.game.runner.clicks = 1 + extra;
        action(&mut b, Runner);
        b.run("rd");
        until(&mut b, &[Card(guard), Access("trash")], |b| {
            has(&b.game.corp.discard, guard)
                && b.game
                    .run
                    .as_ref()
                    .is_some_and(|r| r.breach.access == Some(prize))
        });
        if extra == 0 {
            let restored = b.reopen();
            let missing = &view(&restored, Runner)["pickHintMessage"];
            assert_eq!(missing["key"], "Additional cost · {0}");
            assert!(missing.to_string().contains("click"));
            complete(&mut b, &[Access("leave")]);
            assert!(has(&b.game.corp.deck, prize));
        } else {
            complete(&mut b, &[Access("steal")]);
            assert_eq!(b.game.runner.points, 1);
            assert_eq!(b.game.runner.clicks, 0);
        }
    }
}

// spinCorp:29
#[test]
fn diagnostics_pays_operation_prices_without_spending_extra_clicks_and_trashes_nonoperations() {
    let mut b = table();
    let agenda = install(&mut b, "hostile_takeover", "new");
    let ice = top(&mut b, "ice_wall");
    let shipment = top(&mut b, "shipment_from_sansan");
    let economy = top(&mut b, "restructure");
    b.game.corp.credits = 11;
    b.game.corp.clicks = 1;
    cast(
        &mut b,
        "accelerated_diagnostics",
        &[Card(economy), Card(shipment), Number(2), Card(agenda)],
    );
    assert_eq!(b.game.corp.credits, 15);
    assert_eq!(b.game.corp.clicks, 0);
    assert_eq!(piece(&b, agenda).advancement, 2);
    assert!(has(&b.game.corp.discard, ice));
}

// spinCorp:44
#[test]
fn jackson_draws_two_then_removes_itself_to_shuffle_in_shock_which_still_damages_on_access() {
    let mut b = table();
    let jack = live(&mut b, "jackson_howard", "new");
    let shock = discard(&mut b, "shock");
    deck(&mut b, "ice_wall", 2);
    grip(&mut b, "sure_gamble", 4);
    b.game.corp.clicks = 1;
    use_card(&mut b, jack, &[]);
    assert_eq!(b.game.corp.hand.len(), 2);
    use_card(&mut b, jack, &[Card(shock)]);
    assert!(has(&b.game.corp.deck, shock));
    assert!(has(&b.game.corp.removed, jack));
    breach(&mut b, Central::Rd, &[Access("leave")]);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// spinCorp:60
#[test]
fn sakai_replacement_inherits_advancement_and_remains_unrezzed() {
    let mut b = table();
    let sakai = install(&mut b, "toshiyuki_sakai", "new");
    let target = hand(&mut b, "project_junebug");
    edit(&mut b, sakai).advancement = 2;
    let here = site(&b, sakai);
    access(&mut b, sakai, &[Card(target), Answer(false), Branch(false)]);
    assert!(has(&b.game.corp.hand, sakai));
    assert_eq!(site(&b, target), here);
    assert_eq!(piece(&b, target).advancement, 2);
    assert!(!piece(&b, target).rezzed);
}

// spinCorp:73
#[test]
fn panic_draws_in_hq_caprice_prevents_success_once_then_hq_success_trashes_off_the_grid() {
    let mut b = fixture(Runner);
    let lock = live(&mut b, "off_the_grid", "new");
    let remote = site(&b, lock);
    install(&mut b, "ice_wall", &remote);
    assert!(run::fees::prohibition(&b.game, b.game.server(&remote).unwrap()).is_some());
    live(&mut b, "caprice_nisei", "hq");
    let panic = live(&mut b, "panic_button", "hq");
    install(&mut b, "ice_wall", "hq");
    top(&mut b, "ice_wall");
    action(&mut b, Runner);
    b.run("hq");
    until(&mut b, &[], |b| offered(b, panic).is_some());
    take(&mut b, panic);
    assert_eq!(b.game.corp.hand.len(), 1);
    until(&mut b, &[], |b| b.game.actions().contains(&Action::Bid(1)));
    exact(&mut b, Action::Bid(1));
    complete(&mut b, &[]);
    assert!(b.game.run.is_none() && !successful(&b, "hq"));
    assert!(installed(&b, lock));
    attack(&mut b, "hq", &[Access("leave")]);
    assert!(has(&b.game.corp.discard, lock));
    assert!(run::fees::prohibition(&b.game, b.game.server(&remote).unwrap()).is_none());
}

// spinCorp:95
#[test]
fn grndl_starts_with_bad_publicity_then_broadcast_square_prevents_one_batch_and_restoring_face_clears_another()
 {
    let mut b = super::super::super::super::roots::table();
    let id = identity(&mut b, "grndl_power_unleashed");
    super::super::super::super::roots::start(&mut b);
    assert_eq!(b.game.corp.credits, 10);
    assert_eq!(b.game.bad_pub, 1);
    live(&mut b, "broadcast_square", "new");
    for bid in [0, 3] {
        b.game
            .effects(Corp, id, &[crate::Effect::BadPublicity(2)])
            .unwrap();
        settle(&mut b);
        until(&mut b, &[Branch(true), Answer(true)], |b| {
            b.game.actions().contains(&Action::Bid(0))
        });
        exact(&mut b, Action::Bid(0));
        exact(&mut b, Action::Bid(bid));
        complete(&mut b, &[]);
        assert_eq!(b.game.bad_pub, if bid == 0 { 1 } else { 3 });
    }
    let mills = live(&mut b, "elizabeth_mills", "new");
    assert_eq!(b.game.bad_pub, 2);
    cast(&mut b, "restoring_face", &[Card(mills), Number(2)]);
    assert!(has(&b.game.corp.discard, mills));
    assert_eq!(b.game.bad_pub, 0);
}

// spinCorp:113
#[test]
fn hellion_requires_a_recent_resource_and_punitive_uses_the_printed_points_stolen() {
    let mut b = table();
    let resource = put(&mut b, "daily_casts");
    let test = hand(&mut b, "hellion_alpha_test");
    assert!(!playable(&b, test));
    b.game.runner_state.installed_resource = Some(b.game.serial - 1);
    play_card(&mut b, test, &[Card(resource)]);
    assert_eq!(b.game.runner.deck[0].uid, resource);
    b.game.last_runner.stolen_points = 2;
    b.game.corp.credits = 4;
    grip(&mut b, "sure_gamble", 5);
    cast(&mut b, "punitive_counterstrike", &[]);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// spinCorp:128
#[test]
fn power_shutdown_mills_three_and_never_offers_the_four_cost_program() {
    let mut b = table();
    let killer = put(&mut b, "mimic");
    let decoder = put(&mut b, "gordian_blade");
    let shutdown = hand(&mut b, "power_shutdown");
    assert!(!playable(&b, shutdown));
    b.game.last_runner.attempted = true;
    deck(&mut b, "ice_wall", 5);
    play_card(&mut b, shutdown, &[Number(3), Card(decoder), Card(killer)]);
    assert_eq!(b.game.corp.deck.len(), 2);
    assert!(has(&b.game.runner.discard, killer));
    assert!(installed(&b, decoder));
}

// spinCorp:142
#[test]
fn sundew_pays_only_for_the_first_actual_spend_and_refunds_on_its_own_server_only() {
    for own in [false, true] {
        let mut b = fixture(Runner);
        let source = live(&mut b, "sundew", "new");
        let here = site(&b, source);
        action(&mut b, Runner);
        let before = b.game.corp.credits;
        b.game.lose_clicks(Runner, 1).unwrap();
        assert_eq!(b.game.corp.credits, before);
        if own {
            attack(&mut b, &here, &[Access("leave")]);
        } else {
            exact(&mut b, Action::Credit);
        }
        exact(&mut b, Action::Credit);
        assert_eq!(b.game.corp.credits, before + if own { 0 } else { 2 });
    }
}

// spinCorp:161
#[test]
fn city_surveillance_tags_an_empty_pool_but_only_corp_starts_spend_rex_counters() {
    let mut b = table();
    let campaign = live(&mut b, "rex_campaign", "new");
    live(&mut b, "city_surveillance", "new");
    b.game.runner.credits = 0;
    end(&mut b);
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(piece(&b, campaign).power, 3);
    action(&mut b, Corp);
    let before = b.game.corp.credits;
    for _ in 0..3 {
        start_triggers(&mut b, &[Branch(true)]);
    }
    assert!(has(&b.game.corp.discard, campaign));
    assert_eq!(b.game.corp.credits, before + 5);
}

// spinCorp:177
#[test]
fn subliminal_refunds_only_the_first_play_but_returns_each_copy_after_a_turn_with_no_run() {
    let mut b = table();
    b.game.corp.clicks = 2;
    let a = cast(&mut b, "subliminal_messaging", &[]);
    let c = cast(&mut b, "subliminal_messaging", &[]);
    assert_eq!(b.game.corp.clicks, 1);
    b.game.last_runner.attempted = true;
    start_triggers(&mut b, &[Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.discard, a));
    b.game.last_runner.attempted = false;
    start_triggers(&mut b, &[Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.hand, a) && has(&b.game.corp.hand, c));
}

// spinCorp:194
#[test]
fn mills_trades_a_location_for_publicity_and_witness_can_remove_less_than_the_maximum() {
    let mut b = table();
    b.game.bad_pub = 2;
    let mills = live(&mut b, "elizabeth_mills", "new");
    let location = put(&mut b, "wyldside");
    let safe = put(&mut b, "daily_casts");
    use_card(&mut b, mills, &[Card(location)]);
    assert!(has(&b.game.runner.discard, location));
    assert!(installed(&b, safe));
    assert_eq!(b.game.bad_pub, 2);
    cast(&mut b, "witness_tampering", &[Number(1)]);
    assert_eq!(b.game.bad_pub, 1);
}

// spinCorp:209
#[test]
fn celebrity_gift_reveals_five_and_invasion_disallows_programs() {
    let mut b = table();
    let gear = hand(&mut b, "mimic");
    let first = hand(&mut b, "sure_gamble");
    let second = hand(&mut b, "daily_casts");
    b.game.corp.credits = 5;
    let picks = [0; 5].map(|_| Card(hand(&mut b, "hedge_fund")));
    cast(&mut b, "celebrity_gift", &picks);
    assert_eq!(b.game.corp.credits, 12);
    cast(
        &mut b,
        "invasion_of_privacy",
        &[Card(gear), Card(first), Card(second)],
    );
    assert!(has(&b.game.runner.hand, gear));
    assert!(has(&b.game.runner.discard, first));
    assert!(has(&b.game.runner.discard, second));
}

// spinCorp:223
#[test]
fn reclamation_takes_only_a_matching_title_and_isabel_returns_an_installed_ice() {
    let mut b = table();
    let a = discard(&mut b, "ice_wall");
    let c = discard(&mut b, "ice_wall");
    let other = discard(&mut b, "hedge_fund");
    cast(
        &mut b,
        "reclamation_order",
        &[Card(a), Card(c), Print("ice_wall"), Card(other)],
    );
    assert!(has(&b.game.corp.hand, a) && has(&b.game.corp.hand, c));
    assert!(has(&b.game.corp.discard, other));
    let isabel = live(&mut b, "isabel_mcguire", "new");
    install_hand(&mut b, a, "hq");
    use_card(&mut b, isabel, &[Card(a)]);
    assert!(has(&b.game.corp.hand, a));
}

// spinCorp:239
#[test]
fn interns_installs_the_refinery_while_broke_then_clearance_and_shuffle_refill_hq() {
    let mut b = table();
    b.game.corp.credits = 0;
    let refinery = discard(&mut b, "grndl_refinery");
    cast(&mut b, "interns", &[Card(refinery), Site("new")]);
    assert!(installed(&b, refinery));
    rez(&mut b, refinery, 0);
    edit(&mut b, refinery).advancement = 2;
    use_card(&mut b, refinery, &[]);
    assert_eq!(b.game.corp.credits, 8);
    deck(&mut b, "ice_wall", 9);
    let count = b.game.corp.hand.len();
    cast(&mut b, "blue_level_clearance", &[]);
    assert_eq!(b.game.corp.hand.len(), count + 2);
    cast(&mut b, "corporate_shuffle", &[]);
    assert_eq!(b.game.corp.hand.len(), 5);
}

// spinCorp:258
#[test]
fn broadcast_square_prevents_takeover_publicity_then_diagnostics_resolves_shipment_for_one_click() {
    let mut b = table();
    let hostile = agenda(&mut b, "hostile_takeover", "new");
    live(&mut b, "broadcast_square", "new");
    let diagnostics = hand(&mut b, "accelerated_diagnostics");
    let ice = install(&mut b, "ice_wall", "hq");
    b.present();
    exact(&mut b, Action::Score(hostile));
    for _ in 0..2 {
        exact(&mut b, Action::Bid(0));
    }
    complete(&mut b, &[]);
    assert_eq!(b.game.bad_pub, 0);
    let shipment = top(&mut b, "shipment_from_sansan");
    let before = b.game.corp.clicks;
    play_card(&mut b, diagnostics, &[Card(shipment), Number(2), Card(ice)]);
    assert_eq!(piece(&b, ice).advancement, 2);
    assert_eq!(b.game.corp.clicks, before - 1);
}

// spinCorp:285
#[test]
fn sakai_offers_an_independent_decision_to_access_the_replacement() {
    ruling!(toshiyuki_sakai);
    for include in [false, true] {
        let mut b = fixture(Runner);
        let sakai = install(&mut b, "toshiyuki_sakai", "new");
        let target = hand(&mut b, "hostile_takeover");
        let here = site(&b, sakai);
        attack(
            &mut b,
            &here,
            &[
                Card(target),
                Access("steal"),
                Branch(include),
                Answer(include),
            ],
        );
        assert!(has(&b.game.corp.hand, sakai));
        assert_eq!(has(&b.game.runner.scored, target), include);
        assert_eq!(installed(&b, target), !include);
    }
}

// spinCorp:298
#[test]
fn cyberdex_trial_clears_imp_and_sweeps_pays_the_actual_grip_size() {
    let mut b = table();
    let imp = put(&mut b, "imp");
    cast(&mut b, "cyberdex_trial", &[]);
    assert_eq!(piece(&b, imp).virus, 0);
    let op = hand(&mut b, "sweeps_week");
    grip(&mut b, "sure_gamble", 3);
    let before = b.game.corp.credits;
    let cost = price(&b, op);
    play_card(&mut b, op, &[]);
    assert_eq!(b.game.corp.credits, before + 3 - cost);
}
