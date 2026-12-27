//! tests/engine/mumbadRunner.test.ts. Use the same small starter board as
//! the legacy-event rulings, including the hand-empty and deck order checks.
use super::*;

fn use_ability(b: &mut Board, uid: Uid, index: usize, choices: &[Want<'_>]) {
    complete(b, &[]);
    exact(b, Action::Ability { uid, index });
    complete(b, choices);
}

// Mumbad:25
#[test]
fn an_emp_limit_expires_before_a_failed_run_selects_the_newly_rezzed_ice() {
    let mut b = runner_board();
    let a = install(&mut b, "ice_wall", "rd");
    let other = install(&mut b, "ice_wall", "hq");
    put(&mut b, "emp_device");
    b.run("rd");
    until(&mut b, &[Use("emp_device"), Kind("rez")], |b| {
        piece(b, a).rezzed
    });
    assert_eq!(b.game.discounted_rez_cost(piece(&b, other), 0), None);
    complete(&mut b, &[]);
    cast(&mut b, "run_amok", &[Site("hq"), Kind("rez"), Card(other)]);
    assert!(!successful(&b, "hq"));
    assert!(has(&b.game.corp.discard, other));
    assert!(installed(&b, a));
}

// Mumbad:39
#[test]
fn high_stakes_job_only_approaches_unrezzed_ice_and_pays_on_success() {
    let mut b = runner_board();
    for s in ["rd", "hq"] {
        install(&mut b, "ice_wall", s);
    }
    let e = launch(&mut b, "high_stakes_job");
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["server"] == "archives" || a["mode"] == "archives")
    );
    complete(&mut b, &[Site("rd")]);
    assert!(successful(&b, "rd"));
    assert_eq!(b.game.runner.credits, 30 - cost(&b, e) + 12);
}

// Mumbad:48
#[test]
fn street_magic_ends_the_run_before_thorns_can_flatline_an_empty_grip() {
    let mut b = runner_board();
    put(&mut b, "street_magic");
    live(&mut b, "wall_of_thorns", "hq");
    complete(&mut b, &[]);
    b.run("hq");
    until(&mut b, &[], |b| {
        b.offers().iter().any(|a| a["orderSub"] == 1)
    });
    b.choose(|a| a["orderSub"] == 1);
    complete(&mut b, &[]);
    assert!(!b.game.is_finished());
    assert!(b.game.successful.is_empty());
}

// Mumbad:57
#[test]
fn moving_the_accessed_card_to_the_bottom_consumes_jesminders_only_prevention() {
    let mut b = runner_board();
    identity(&mut b, "jesminder_sareen_girl_behind_the_curtain");
    put(&mut b, "maya");
    let first = b.game.corp.deck[0].uid;
    put(&mut b, "r_d_interface");
    b.run("rd");
    until(&mut b, &[Answer(true), Branch(true)], |b| {
        b.game.corp.deck.last().unwrap().uid == first
    });
    assert!(b.game.run.is_some());
    assert_eq!(b.game.runner.tags, 0);
    b.game.tag(2).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.tags, 2);
}

// Mumbad:69
#[test]
fn an_added_subtype_expires_with_the_run_and_nero_can_jack_out_into_reflection() {
    let mut b = runner_board();
    let p = put(&mut b, "panchatantra");
    let ice = live(&mut b, "ice_wall", "rd");
    complete(&mut b, &[]);
    b.run("rd");
    let kind = runner::subtype_choice("bioroid");
    until(&mut b, &[Answer(true)], |b| {
        b.game.actions().contains(&kind)
    });
    exact(&mut b, kind);
    assert!(b.game.ice_has_type(piece(&b, ice), "bioroid"));
    complete(&mut b, &[]);
    assert!(!b.game.ice_has_type(piece(&b, ice), "bioroid"));
    b.game.trash(p).unwrap();
    settle(&mut b);
    identity(&mut b, "nero_severn_information_broker");
    put(&mut b, "reflection");
    live(&mut b, "shadow", "hq");
    let hq = hand(&mut b, "hedge_fund");
    attack(&mut b, "hq", &[Answer(true), Branch(true)]);
    assert!(!successful(&b, "hq"));
    assert!(revealed(&b, hq));
}

// Mumbad:88
#[test]
fn artist_colony_finds_the_university_and_two_clicks_discount_the_program() {
    let mut b = runner_board();
    let a = put(&mut b, "artist_colony");
    let fee = scored(&mut b, "hostile_takeover", Runner);
    let u = top(&mut b, "chatterjee_university");
    use_ability(&mut b, a, 0, &[Card(fee), Card(u)]);
    assert!(installed(&b, u));
    assert!(b.game.runner.scored.is_empty());
    for _ in 0..2 {
        use_ability(&mut b, u, 0, &[]);
    }
    let t = hand(&mut b, "corroder");
    let before = b.game.runner.credits;
    use_ability(&mut b, u, 1, &[Card(t)]);
    assert!(installed(&b, t));
    assert_eq!(b.game.runner.credits, before);
    assert_eq!(piece(&b, u).power, 1);
}

// Mumbad:105
#[test]
fn a_single_purge_reverses_both_the_server_tax_and_the_agenda_penalty() {
    let mut b = runner_board();
    let p = hand(&mut b, "diwan");
    play(&mut b, p);
    // The server is the private choice value, with no public mode.
    assert!(b.offers().iter().all(|a| a.get("mode").is_none()));
    exact(&mut b, Action::Runner(Pick::Assign(Some("rd".into()))));
    complete(&mut b, &[]);
    hand(&mut b, "ice_wall");
    for (s, fee) in [("rd", 1), ("hq", 0)] {
        let mut test = b.reopen();
        action(&mut test, Corp);
        let money = test.game.corp.credits;
        test.choose(|a| a["id"] == "ice_wall" && a["server"] == s);
        assert_eq!(test.game.corp.credits, money - fee);
    }
    let atlas = scored(&mut b, "project_atlas", Corp);
    let q = cast(&mut b, "political_graffiti", &[Card(atlas)]);
    assert_eq!(piece(&b, q).host, Some(atlas));
    assert_eq!(b.game.corp.points, 1);
    action(&mut b, Corp);
    b.kind("purge");
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.points, 2);
    assert!(has(&b.game.runner.discard, p));
}

// Mumbad:122
#[test]
fn the_corps_raid_order_is_milled_by_revealing_but_retaining_a_second_event() {
    let mut b = runner_board();
    let a = hand(&mut b, "hedge_fund");
    let other = hand(&mut b, "hostile_takeover");
    cast(&mut b, "cbi_raid", &[Card(a), Card(other)]);
    assert_eq!(hand_ids(&b.game.corp.deck[..2]), [a, other]);
    let retained = hand(&mut b, "fear_the_masses");
    cast(&mut b, "fear_the_masses", &[Card(retained)]);
    assert!(has(&b.game.runner.hand, retained));
    assert!(has(&b.game.corp.discard, other));
}

// Mumbad:133
#[test]
fn selecting_the_first_concealed_pile_steals_the_agenda_and_leaves_the_operation() {
    let mut b = runner_board();
    let a = hand(&mut b, "hostile_takeover");
    let other = hand(&mut b, "hedge_fund");
    cast(
        &mut b,
        "information_sifting",
        &[Card(a), Mode("decline"), Number(0)],
    );
    assert!(has(&b.game.runner.scored, a));
    assert_eq!(hand_ids(&b.game.corp.hand), [other]);
}

// Mumbad:141
#[test]
fn bazaar_installs_the_second_chip_and_the_first_frees_the_hosted_memory() {
    let mut b = runner_board();
    put(&mut b, "bazaar");
    let a = hand(&mut b, "netchip");
    let other = hand(&mut b, "netchip");
    play(&mut b, a);
    complete(&mut b, &[Card(other)]);
    assert!(installed(&b, other));
    let program = hand(&mut b, "corroder");
    play(&mut b, program);
    complete(&mut b, &[Card(a)]);
    assert_eq!(piece(&b, program).host, Some(a));
    assert_eq!(runner::memory(&b.game), 0);
}

// Mumbad:153
#[test]
fn scandal_supports_blackmail_without_tokens_and_equality_scores_on_the_steal() {
    let mut b = runner_board();
    cast(&mut b, "corporate_scandal", &[]);
    assert_eq!(b.game.bad_pub, 0);
    let event = hand(&mut b, "blackmail");
    assert!(playable(&b, event));
    cast(&mut b, "freedom_through_equality", &[]);
    hand(&mut b, "hostile_takeover");
    attack(&mut b, "hq", &[]);
    assert_eq!(b.game.runner.points, 2);
}

// Mumbad:162
#[test]
fn two_cameras_reorder_the_stack_and_one_trash_pays_tech_trader() {
    let mut b = runner_board();
    let a = put(&mut b, "spy_camera");
    put(&mut b, "spy_camera");
    put(&mut b, "tech_trader");
    let second = b.game.runner.deck[1].uid;
    use_ability(&mut b, a, 0, &[Card(second)]);
    assert_eq!(b.game.runner.deck[0].uid, second);
    let before = b.game.runner.credits;
    use_ability(&mut b, a, 1, &[]);
    assert_eq!(b.game.runner.credits, before + 1);
}

fn rez_ad(b: &mut Board) -> Uid {
    let ad = install(b, "pad_campaign", "new");
    b.game.rez(ad, 2).unwrap();
    settle(b);
    complete(b, &[Answer(true), Branch(true)]);
    ad
}

// Mumbad:174
#[test]
fn councilman_locks_one_ad_while_the_operative_trashes_the_other() {
    let mut b = runner_board();
    put(&mut b, "councilman");
    let ad = rez_ad(&mut b);
    assert!(!piece(&b, ad).rezzed);
    assert_eq!(b.game.discounted_rez_cost(piece(&b, ad), 0), None);
    let other = live(&mut b, "pad_campaign", "new");
    attack(&mut b, "hq", &[]);
    let op = put(&mut b, "political_operative");
    let fee = piece(&b, other).id.card().trash.unwrap();
    let before = b.game.runner.credits;
    use_ability(&mut b, op, 0, &[Card(other)]);
    assert_eq!(b.game.runner.credits, before - fee);
    assert!(has(&b.game.corp.discard, other));
}

// Mumbad:190
#[test]
fn the_party_only_counts_the_copy_trashed_before_reordering_the_stack() {
    ruling!(
        [123],
        "Making an Entrance trashes and arranges, then Exclusive Party counts only the heap"
    );
    let mut b = runner_board();
    let first = top(&mut b, "exclusive_party");
    let last = b.game.runner.deck[5].uid;
    cast(
        &mut b,
        "making_an_entrance",
        &[Card(first), Mode("decline"), Card(last)],
    );
    assert!(has(&b.game.runner.discard, first));
    assert_eq!(b.game.runner.deck[0].uid, last);
    let before = b.game.runner.credits;
    cast(&mut b, "exclusive_party", &[]);
    assert_eq!(b.game.runner.credits, before + 1);
    assert!(has(&b.game.runner.hand, last));
}

// Mumbad:204
#[test]
fn replacing_the_breach_with_patron_does_not_cancel_bhagats_mill() {
    let mut b = runner_board();
    put(&mut b, "bhagat");
    put(&mut b, "patron");
    let first = b.game.corp.deck[0].uid;
    start(&mut b);
    complete(&mut b, &[Site("hq")]);
    attack(&mut b, "hq", &[]);
    assert!(has(&b.game.corp.discard, first));
    assert_eq!(b.game.runner.hand.len(), 2);
}

// Mumbad:214
#[test]
fn slums_removes_the_asset_and_two_hq_runs_without_steals_buy_an_extra_rd_access() {
    let mut b = runner_board();
    put(&mut b, "salsette_slums");
    let t = top(&mut b, "pad_campaign");
    attack(&mut b, "rd", &[Want::AccessSource("salsette_slums")]);
    assert!(has(&b.game.corp.removed, t));
    assert!(!has(&b.game.corp.discard, t));
    let wheel = put(&mut b, "the_turning_wheel");
    for _ in 0..2 {
        attack(&mut b, "hq", &[]);
    }
    assert_eq!(piece(&b, wheel).power, 2);
    let prior = b.accesses.len();
    attack(&mut b, "rd", &[Use("the_turning_wheel"), Site("rd")]);
    assert_eq!(b.accesses.len() - prior, 2);
}

// Mumbad:230
#[test]
fn noble_path_discards_ashes_before_its_turn_start_run() {
    let mut b = runner_board();
    let ash = hand(&mut b, "out_of_the_ashes");
    cast(&mut b, "the_noble_path", &[]);
    assert!(has(&b.game.runner.discard, ash));
    start(&mut b);
    complete(&mut b, &[Answer(true), Branch(true), Card(ash)]);
    assert!(has(&b.game.runner.removed, ash));
    assert_eq!(b.game.successful.len(), 2);
}

// Mumbad:239
#[test]
fn each_player_pays_their_own_agenda_to_activate_or_cancel_chela() {
    for cancel in [false, true] {
        let mut b = runner_board();
        let paid = scored(&mut b, "hostile_takeover", Runner);
        let response = scored(&mut b, "hostile_takeover", Corp);
        let chela = put(&mut b, "liberated_chela");
        b.game.runner.clicks = 5;
        use_ability(
            &mut b,
            chela,
            0,
            &[
                Card(paid),
                if cancel {
                    Card(response)
                } else {
                    Mode("decline")
                },
            ],
        );
        assert_eq!(b.game.runner.points, if cancel { 0 } else { 2 });
        assert_eq!(b.game.corp.points, if cancel { 0 } else { 1 });
    }
}

// Mumbad:261
#[test]
fn the_third_runner_start_removes_the_black_file_and_releases_the_point_win() {
    let mut b = runner_board();
    let p = put(&mut b, "the_black_file");
    b.game.goal = 7;
    b.game.corp.points = 7;
    for turn in 1..=3 {
        b.game.serial += 2;
        start(&mut b);
        complete(&mut b, &[]);
        assert_eq!(b.game.is_finished(), turn == 3);
    }
    assert_eq!(
        (b.game.winner, b.game.reason.as_deref()),
        (Some(Corp), Some("points"))
    );
    assert!(has(&b.game.runner.removed, p));
}

// Mumbad:275
#[test]
fn the_price_consumes_its_connection_and_a_wrong_guess_bypasses_the_wall() {
    let mut b = runner_board();
    let trader = put(&mut b, "tech_trader");
    cast(&mut b, "the_price_of_freedom", &[Card(trader)]);
    assert!(has(&b.game.runner.discard, trader));
    assert_eq!(b.game.advancement_blocked, Some(b.game.serial + 1));
    let wall = live(&mut b, "ice_wall", "hq");
    launch(&mut b, "rigged_results");
    amount(&mut b, 0);
    amount(&mut b, 2);
    complete(&mut b, &[Card(wall)]);
    assert!(successful(&b, "hq"));
}

// Mumbad:286
#[test]
fn an_empty_grip_gains_a_click_the_temple_returns_it_and_the_hopper_fills_the_grip() {
    let mut b = runner_board();
    let hopper = put(&mut b, "sports_hopper");
    let temple = put(&mut b, "temple_of_the_liberated_mind");
    put(&mut b, "emptied_mind");
    start(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.clicks, 5);
    use_ability(&mut b, temple, 0, &[]);
    use_ability(&mut b, temple, 1, &[]);
    assert_eq!(b.game.runner.clicks, 5);
    use_ability(&mut b, hopper, 0, &[]);
    start(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.clicks, 5);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// Mumbad:302
#[test]
fn spark_can_make_councilmans_reaction_unaffordable_at_the_same_rez() {
    for reserve in [2, 3] {
        let mut b = runner_board();
        identity(&mut b, "spark_agency_worldswide_reach");
        let p = put(&mut b, "councilman");
        action(&mut b, Corp);
        b.game.runner.credits = reserve;
        let ad = rez_ad(&mut b);
        assert_eq!(piece(&b, ad).rezzed, reserve == 2);
        assert_eq!(installed(&b, p), reserve == 2);
        assert_eq!(has(&b.game.runner.discard, p), reserve == 3);
        assert_eq!(b.game.runner.credits, if reserve == 2 { 1 } else { 0 });
    }
}
