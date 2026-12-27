use super::*;

// mumbadCorp:22
#[test]
fn heritage_returns_an_existing_hq_card_to_top_and_real_tv_trashes_the_inspected_stack_card() {
    let mut b = table();
    let original = hand(&mut b, "hedge_fund");
    deck(&mut b, "ice_wall", 5);
    cast(&mut b, "heritage_committee", &[Card(original)]);
    assert_eq!(b.game.corp.deck[0].uid, original);
    let tv = live(&mut b, "kala_ghoda_real_tv", "new");
    let stack = top(&mut b, "sure_gamble");
    start_triggers(&mut b, &[Branch(true), Answer(true)]);
    use_card(&mut b, tv, &[]);
    assert!(has(&b.game.runner.discard, stack));
}

// mumbadCorp:34
#[test]
fn mumbad_swaps_after_pass_and_navi_only_locks_paid_nonbreaker_abilities() {
    let mut b = fixture(Runner);
    let first = live(&mut b, "ice_wall", "rd");
    let second = live(&mut b, "ice_wall", "rd");
    let grid = live(&mut b, "mumbad_city_grid", "rd");
    let sucker = put(&mut b, "datasucker");
    let mimic = put(&mut b, "mimic");
    start_run(&mut b, "rd");
    b.game
        .trigger_on(grid, Event::PassedIceHere, Some(second))
        .unwrap();
    settle(&mut b);
    until(&mut b, &[Card(first)], |b| {
        b.game.server("rd").unwrap().ice[0].uid == second
    });
    live(&mut b, "navi_mumbai_city_grid", "rd");
    assert!(b.game.paid_source_disabled(piece(&b, sucker)));
    assert!(!b.game.suppressed(sucker));
    assert!(!b.game.paid_source_disabled(piece(&b, mimic)));
}

// mumbadCorp:49
#[test]
fn ceremony_excludes_facedown_targets_then_construction_transfers_and_factory_locks_a_score() {
    let mut b = table();
    let company = live(&mut b, "mumbad_construction_co", "new");
    let factory = live(&mut b, "pad_factory", "new");
    let hidden = agenda(&mut b, "hostile_takeover", "new");
    let wall = live(&mut b, "ice_wall", "hq");
    start_triggers(&mut b, &[]);
    launch(&mut b, "dedication_ceremony");
    assert!(offered(&b, hidden).is_none());
    take(&mut b, company);
    complete(&mut b, &[]);
    assert_eq!(piece(&b, company).advancement, 4);
    use_card(&mut b, company, &[Card(wall)]);
    assert_eq!(piece(&b, wall).advancement, 1);
    use_card(&mut b, factory, &[Card(hidden)]);
    assert!(!b.game.may_score_installed(piece(&b, hidden)));
    b.game.begin_turn(Corp).unwrap();
    assert!(b.game.may_score_installed(piece(&b, hidden)));
}

// mumbadCorp:70
#[test]
fn assembly_lines_install_temple_funds_a_rez_and_museum_returns_the_trashed_asset() {
    let mut b = table();
    let line = live(&mut b, "advanced_assembly_lines", "new");
    let temple = hand(&mut b, "mumba_temple");
    use_card(&mut b, line, &[Card(temple), Site("new")]);
    rez(&mut b, temple, 0);
    b.game.corp.credits = 0;
    let wall = install(&mut b, "ice_wall", "rd");
    b.game.begin_rez(wall, 1).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(piece(&b, wall).rezzed);
    live(&mut b, "museum_of_history", "new");
    start_triggers(&mut b, &[Card(line), Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.deck, line));
}

#[test]
fn lakshmi_charges_each_reveal_but_protects_each_title_once_per_turn() {
    let mut b = table();
    let lak = live(&mut b, "lakshmi_smartfabrics", "new");
    live(&mut b, "ice_wall", "rd");
    let free = hand(&mut b, "domestic_sleepers");
    let paid = hand(&mut b, "hostile_takeover");
    let power = piece(&b, lak).power;
    for card in [free, paid, free, paid] {
        use_card(&mut b, lak, &[Card(card)]);
    }
    assert_eq!(piece(&b, lak).power, power - 2);
    let sleepers = piece(&b, free).id;
    let takeover = piece(&b, paid).id;
    let turn = b.game.serial;
    assert_eq!(
        b.game.protected_titles,
        [(sleepers, turn), (takeover, turn)]
    );

    // Earlier saves recorded every reveal, including interleaved duplicates.
    b.game.protected_titles.push((sleepers, turn));
    let mut b = b.reopen();
    let denied = |g: &crate::Game| {
        g.observe(g.side, &g.actions())
            .unwrap()
            .runner
            .steal_limits
            .denied
    };
    assert_eq!(denied(&b.game), [sleepers, takeover]);
    b.game.serial += 1;
    assert!(denied(&b.game).is_empty());
    use_card(&mut b, lak, &[Card(free)]);
    assert_eq!(denied(&b.game), [sleepers]);
}

// mumbadCorp:85
#[test]
fn lakshmi_protects_the_other_copy_of_the_agenda_after_the_asset_is_recalled() {
    ruling!(
        [153],
        "Lakshmi protects all copies even after Product Recall removes it"
    );
    let mut b = table();
    let lak = live(&mut b, "lakshmi_smartfabrics", "new");
    assert_eq!(piece(&b, lak).power, 1);
    live(&mut b, "ice_wall", "rd");
    live(&mut b, "mumba_temple", "new");
    let a = hand(&mut b, "hostile_takeover");
    let other = hand(&mut b, "hostile_takeover");
    use_card(&mut b, lak, &[Card(a)]);
    let before = b.game.corp.credits;
    let credit = piece(&b, lak).id.card().trash.unwrap();
    cast(&mut b, "product_recall", &[Card(lak)]);
    assert_eq!(b.game.corp.credits, before + credit);
    // Keep only the non-revealed copy in HQ to guarantee the physical access.
    let index = b.game.corp.hand.iter().position(|p| p.uid == a).unwrap();
    let known = b.game.corp.hand.remove(index);
    b.game.corp.deck.push(known);
    breach(&mut b, Central::Hq, &[Access("steal")]);
    assert!(has(&b.game.corp.hand, other));
}

// mumbadCorp:101
#[test]
fn agroplex_pays_palana_only_once_and_disposable_hq_bottoms_the_chosen_card() {
    let mut b = table();
    identity(&mut b, "palana_foods_sustainable_growth");
    live(&mut b, "palana_agroplex", "new");
    let target = top(&mut b, "ice_wall");
    deck(&mut b, "sure_gamble", 3);
    let before = b.game.corp.credits;
    start_triggers(&mut b, &[]);
    b.game.draw(Runner, 1).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, before + 1);
    top(&mut b, "disposable_hq");
    breach(&mut b, Central::Rd, &[Card(target), Access("leave")]);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, target);
}

// mumbadCorp:117
#[test]
fn protected_bank_does_not_pay_while_unprotected_assets_damage_recur_and_bottom() {
    let mut b = table();
    let bank = live(&mut b, "commercial_bankers_group", "new");
    let server = site(&b, bank);
    install(&mut b, "ice_wall", &server);
    live(&mut b, "bio_ethics_association", "new");
    live(&mut b, "clone_suffrage_movement", "new");
    live(&mut b, "sensie_actors_union", "new");
    let op = discard(&mut b, "hedge_fund");
    let other = hand(&mut b, "ice_wall");
    deck(&mut b, "palisade", 5);
    grip(&mut b, "sure_gamble", 4);
    let before = b.game.corp.credits;
    start_triggers(&mut b, &[Card(other), Card(op), Branch(true), Answer(true)]);
    assert_eq!(b.game.corp.credits, before);
    assert_eq!(b.game.runner.hand.len(), 3);
    assert!(has(&b.game.corp.hand, op));
    assert!(has(&b.game.corp.deck, other));
}

// mumbadCorp:135
#[test]
fn political_dealings_installs_the_second_draw_then_clones_rewards_the_score() {
    let mut b = table();
    cast(&mut b, "clones_are_not_people", &[]);
    live(&mut b, "political_dealings", "new");
    let agenda = top(&mut b, "hostile_takeover");
    top(&mut b, "hedge_fund");
    draw(
        &mut b,
        2,
        &[Card(agenda), Site("new"), Branch(true), Answer(true)],
    );
    assert!(installed(&b, agenda));
    edit(&mut b, agenda).advancement = 2;
    score(&mut b, agenda, &[]);
    assert_eq!(b.game.corp.scored.len(), 2);
}

// mumbadCorp:149
#[test]
fn city_hall_finds_consulting_visit_and_its_nested_operation_finishes_before_control_returns() {
    let mut b = table();
    let hall = live(&mut b, "mumbad_city_hall", "new");
    b.game.corp.clicks = 4;
    b.game.corp.credits = 10;
    let visit = top(&mut b, "consulting_visit");
    let lat = top(&mut b, "lateral_growth");
    let wall = hand(&mut b, "ice_wall");
    use_card(
        &mut b,
        hall,
        &[
            Card(visit),
            Card(lat),
            Card(wall),
            Site("new"),
            Branch(true),
            Answer(true),
        ],
    );
    assert!(has(&b.game.corp.discard, lat));
    assert!(installed(&b, wall));
    assert_eq!(b.game.corp.clicks, 2);
}

// mumbadCorp:163
#[test]
fn surat_discounts_a_remote_rez_and_the_exchange_itself_counts_as_out_of_faction() {
    let mut b = table();
    identity(&mut b, "palana_foods_sustainable_growth");
    live(&mut b, "surat_city_grid", "rd");
    let target = install(&mut b, "ice_wall", "hq");
    let local = install(&mut b, "ice_wall", "rd");
    let before = b.game.corp.credits;
    b.game.rez(local, 0).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(target)]);
    assert!(piece(&b, target).rezzed);
    assert_eq!(b.game.corp.credits, before);
    live(&mut b, "indian_union_stock_exchange", "new");
    assert_eq!(b.game.corp.credits, before + 1);
}

// mumbadCorp:177
#[test]
fn jeeves_refunds_once_after_three_matching_clicks() {
    use super::super::super::super::roots::{start, with_corp_card};
    let mut b = with_corp_card("jeeves_model_bioroids");
    start(&mut b);
    live(&mut b, "jeeves_model_bioroids", "new");
    b.game.corp.clicks = 3;
    action(&mut b, Corp);
    for _ in 0..3 {
        exact(&mut b, Action::Credit);
    }
    assert_eq!(b.game.corp.clicks, 1);
    exact(&mut b, Action::Credit);
    assert_eq!(b.game.corp.clicks, 0);
}

// mumbadCorp:187
#[test]
fn raman_swaps_only_the_matching_new_draw_facedown_and_aryabhata_taxes_a_successful_trace() {
    ruling!(
        [139],
        "Raman swaps the newly drawn operation, and a successful trace transfers a credit"
    );
    let mut b = table();
    b.game.corp.clicks = 3;
    live(&mut b, "raman_rai", "new");
    let h = top(&mut b, "hedge_fund");
    let ice = discard(&mut b, "ice_wall");
    let op = discard(&mut b, "product_recall");
    draw(
        &mut b,
        1,
        &[Card(ice), Card(op), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.corp.hand, op));
    assert!(has(&b.game.corp.discard, h));
    assert!(!piece(&b, h).faceup);
    assert_eq!(b.game.corp.clicks, 2);
    let source = live(&mut b, "aryabhata_tech", "new");
    let before = b.game.runner.credits;
    fire(&mut b, source, Event::SuccessfulTrace, &[]);
    assert_eq!(b.game.runner.credits, before - 1);
}

// mumbadCorp:205
#[test]
fn product_line_searches_two_copies_and_both_salem_effects_remove_the_named_events() {
    let mut b = table();
    let a = top(&mut b, "ice_wall");
    let c = top(&mut b, "ice_wall");
    cast(
        &mut b,
        "localized_product_line",
        &[Card(a), Card(c), Number(2), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.corp.hand, a) && has(&b.game.corp.hand, c));
    let firm = live(&mut b, "executive_search_firm", "new");
    let salem = top(&mut b, "ibrahim_salem");
    use_card(&mut b, firm, &[Card(salem)]);
    assert!(has(&b.game.corp.hand, salem));
    install_hand(&mut b, salem, "new");
    for _ in 0..2 {
        scored(&mut b, "hostile_takeover", Corp);
    }
    let price = price(&b, salem);
    b.game.begin_rez(salem, price).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true), Answer(true)]);
    let target = hand(&mut b, "sure_gamble");
    hand(&mut b, "sure_gamble");
    b.game.corp_start_triggers().unwrap();
    settle(&mut b);
    let declaration =
        Action::CorpChoice(crate::corp_extra::orders::Choice::Type(crate::Kind::Event));
    until(&mut b, &[Branch(true), Answer(true)], |b| {
        b.game.actions().contains(&declaration)
    });
    exact(&mut b, declaration);
    complete(&mut b, &[Card(target)]);
    assert!(has(&b.game.runner.discard, target));
    cast(&mut b, "salems_hospitality", &[Print("sure_gamble")]);
    assert!(b.game.runner.hand.is_empty());
}

// mumbadCorp:229
#[test]
fn virtual_tour_forces_an_affordable_trash_and_full_recstudio_has_no_third_destination() {
    let mut b = table();
    let tour = install(&mut b, "mumbad_virtual_tour", "new");
    b.game.runner.credits = 0;
    access(&mut b, tour, &[]);
    assert!(installed(&b, tour));
    b.game.runner.credits = 5;
    access(&mut b, tour, &[Access("leave")]);
    assert!(has(&b.game.corp.discard, tour));
    let studio = live(&mut b, "full_immersion_recstudio", "new");
    let host = format!("host/{}", b.game.uid(studio));
    let agenda = install(&mut b, "hostile_takeover", &host);
    install(&mut b, "mumba_temple", &host);
    let extra = hand(&mut b, "mumba_temple");
    assert!(
        !b.game
            .install_destinations(piece(&b, extra))
            .any(|(s, _)| s == host)
    );
    let card = piece(&b, studio);
    assert_eq!(
        b.game.trash_cost(card),
        Some(card.id.card().trash.unwrap() + 6)
    );
    assert_eq!(piece(&b, agenda).host, Some(studio));
}

// mumbadCorp:247
#[test]
fn harishchandra_shows_no_grip_titles_until_tagged_when_judge_can_rez_and_add_a_tag() {
    let mut b = table();
    identity(&mut b, "harishchandra_ent_where_youre_the_star");
    let judge = install(&mut b, "zealous_judge", "new");
    grip(&mut b, "sure_gamble", 4);
    assert!(b.game.rez_restriction(piece(&b, judge).id).is_some());
    assert!(
        view(&b, Corp)["runner"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("id").is_none())
    );
    b.game.runner.tags = 1;
    rez(&mut b, judge, 0);
    use_card(&mut b, judge, &[]);
    assert_eq!(b.game.runner.tags, 2);
    assert!(
        view(&b, Corp)["runner"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("id").is_some())
    );
}

// mumbadCorp:261
#[test]
fn exchange_swaps_selected_agendas_then_voter_intimidation_trashes_the_selected_resource() {
    let mut b = table();
    b.game.runner.tags = 1;
    b.game.corp.credits = 12;
    let own = scored(&mut b, "hostile_takeover", Corp);
    let theirs = scored(&mut b, "project_atlas", Runner);
    for side in [Corp, Runner] {
        scored(&mut b, "hostile_takeover", side);
    }
    cast(
        &mut b,
        "exchange_of_information",
        &[Card(own), Card(theirs)],
    );
    assert!(has(&b.game.corp.scored, theirs));
    let kati = put(&mut b, "kati_jones");
    put(&mut b, "daily_casts");
    launch(&mut b, "voter_intimidation");
    until(&mut b, &[Card(kati)], |b| {
        b.game.actions().contains(&Action::Bid(1))
    });
    exact(&mut b, Action::Bid(1));
    complete(&mut b, &[Card(kati)]);
    assert!(has(&b.game.runner.discard, kati));
}

// mumbadCorp:278
#[test]
fn subcontract_resolves_each_operation_before_election_day_replaces_hq() {
    let mut b = table();
    hand(&mut b, "ice_wall");
    let op = hand(&mut b, "subcontract");
    let hedge = hand(&mut b, "hedge_fund");
    let lat = hand(&mut b, "lateral_growth");
    b.game.runner.tags = 1;
    b.game.corp.credits = 12;
    deck(&mut b, "ice_wall", 6);
    play_card(
        &mut b,
        op,
        &[
            Card(lat),
            Card(hedge),
            Mode("decline"),
            Branch(false),
            Answer(false),
        ],
    );
    cast(&mut b, "election_day", &[]);
    assert_eq!(b.game.corp.hand.len(), 5);
    assert!(has(&b.game.corp.discard, hedge));
}

// mumbadCorp:303
#[test]
fn empty_or_declined_museum_keeps_the_entire_rd_order() {
    let mut b = table();
    live(&mut b, "museum_of_history", "new");
    deck(&mut b, "ice_wall", 6);
    let order = |b: &Board| b.game.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    let before = order(&b);
    start_triggers(&mut b, &[]);
    assert_eq!(order(&b), before);
    let target = discard(&mut b, "hostile_takeover");
    start_triggers(&mut b, &[]);
    assert_eq!(order(&b), before);
    assert!(has(&b.game.corp.discard, target));
}

// mumbadCorp:321
#[test]
fn jeeves_ignores_clicks_spent_before_the_rez() {
    ruling!(
        [34],
        "Jeeves cannot count clicks spent before it was rezzed"
    );
    let mut b = table();
    let asset = install(&mut b, "jeeves_model_bioroids", "new");
    b.game.corp.clicks = 3;
    action(&mut b, Corp);
    exact(&mut b, Action::Credit);
    let amount = price(&b, asset);
    exact(
        &mut b,
        Action::Rez {
            uid: asset,
            cost: amount,
        },
    );
    for _ in 0..2 {
        exact(&mut b, Action::Credit);
    }
    assert_eq!(b.game.corp.clicks, 0);
}

// mumbadCorp:332
#[test]
fn imp_must_trash_virtual_tour_at_zero_credits() {
    ruling!(
        [135],
        "Imp must trash an installed Virtual Tour even when the Runner cannot afford its printed trash cost"
    );
    let mut b = table();
    let tour = install(&mut b, "mumbad_virtual_tour", "new");
    let imp = put(&mut b, "imp");
    b.game.runner.credits = 0;
    access(&mut b, tour, &[Access("leave")]);
    assert!(has(&b.game.corp.discard, tour));
    assert_eq!(piece(&b, imp).virus, 1);
}
