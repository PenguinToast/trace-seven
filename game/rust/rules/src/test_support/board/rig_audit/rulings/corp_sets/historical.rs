use super::*;

fn runner() -> Board {
    let mut b = fixture(Runner);
    b.game.serial = 7;
    b.game.runner.credits = 30;
    b.game.runner.clicks = 4;
    deck(&mut b, "hedge_fund", 10);
    identity(&mut b, "iain_stirling_retired_spook");
    b
}

// historicalRulings:27
#[test]
fn populist_rally_requires_a_seedy_card_and_the_next_turn_cannot_have_negative_clicks() {
    ruling!(
        [152],
        "Populist Rally needs a Seedy card and cannot reduce next turn below zero clicks"
    );
    let mut b = runner();
    let first = hand(&mut b, "populist_rally");
    assert!(!playable(&b, first));
    put(&mut b, "scrubber");
    b.game.next_clicks = -2;
    assert!(playable(&b, first));
    play_card(&mut b, first, &[]);
    assert_eq!(b.game.next_clicks, -3);
    let second = hand(&mut b, "populist_rally");
    assert!(playable(&b, second));
    play_card(&mut b, second, &[]);
    b.game.begin_turn(Corp).unwrap();
    b.present();
    assert_eq!(b.game.corp.clicks, 0);
}

// historicalRulings:42
#[test]
fn minds_eye_gets_exer_access_without_breaching_the_root_or_making_a_successful_run() {
    ruling!(
        [334],
        "Mind’s Eye gains eXer accesses without a run and never accesses the root"
    );
    let mut b = runner();
    let eye = put(&mut b, "minds_eye");
    put(&mut b, "exer");
    let root = install(&mut b, "crisium_grid", "rd");
    edit(&mut b, eye).power = 3;
    deck(&mut b, "project_atlas", 2);
    use_card(&mut b, eye, &[Access("steal")]);
    assert_eq!(b.accesses.len(), 2);
    assert!(installed(&b, root));
    assert_eq!(b.game.runner.points, 4);
    assert!(b.game.successful.servers().is_empty());
}

// historicalRulings:56
#[test]
fn installing_exer_after_stealing_does_not_reopen_the_current_access_count() {
    ruling!(
        [488],
        "Installing eXer via Pantograph after stealing cannot increase the current breach"
    );
    let mut b = runner();
    let exer = hand(&mut b, "exer");
    put(&mut b, "pantograph");
    deck(&mut b, "project_atlas", 2);
    attack(&mut b, "rd", &[Card(exer), Access("steal"), Branch(true)]);
    assert!(installed(&b, exer));
    assert_eq!(b.game.runner.points, 2);
}

// historicalRulings:65
#[test]
fn mache_only_charges_for_trash_during_the_access() {
    ruling!(
        [335],
        "Mâché charges for trash at access but ignores a later trash of an accessed card"
    );
    let mut b = runner();
    let p = put(&mut b, "mache");
    let old = top(&mut b, "pad_campaign");
    attack(&mut b, "rd", &[Access("leave")]);
    b.game.trash_corp_group(Runner, vec![old], true).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true)]);
    assert_eq!(piece(&b, p).power, 0);
    let fresh = top(&mut b, "pad_campaign");
    attack(&mut b, "rd", &[Access("trash"), Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.discard, fresh));
    assert_eq!(piece(&b, p).power, 4);
}

// historicalRulings:76
#[test]
fn psych_mike_counts_the_same_deck_card_twice_but_excludes_the_root() {
    ruling!(
        [337],
        "Psych Mike counts the same card accessed twice through Shiro but excludes the root"
    );
    let mut b = runner();
    put(&mut b, "psych_mike");
    install(&mut b, "crisium_grid", "rd");
    live(&mut b, "shiro", "rd");
    b.game.corp.credits = 0;
    attack(&mut b, "rd", &[Branch(true), Access("leave")]);
    assert_eq!(b.accesses.len(), 3);
    assert_eq!(b.game.runner.credits, 32);
}

// historicalRulings:88
#[test]
fn steve_can_install_a_recovered_shard_only_on_the_following_run() {
    ruling!(
        [563, 584],
        "Steve cannot install a recovered Utopia Shard for the HQ success that returned it"
    );
    let mut b = runner();
    identity(&mut b, "steve_cambridge_master_grifter");
    let shard = discard(&mut b, "utopia_shard");
    let event = discard(&mut b, "sure_gamble");
    hand(&mut b, "project_atlas");
    attack(
        &mut b,
        "hq",
        &[
            Card(event),
            Card(shard),
            Access("steal"),
            Branch(true),
            Answer(true),
        ],
    );
    assert_eq!(b.game.runner.points, 2);
    assert!(has(&b.game.runner.hand, shard));
    attack(&mut b, "hq", &[Branch(true), Answer(true), Card(shard)]);
    assert!(installed(&b, shard));
}

// historicalRulings:100
#[test]
fn nested_terminal_operation_ends_both_outer_orders_before_the_second_play() {
    ruling!(
        [64],
        "Stock Buy-Back in Subcontract or Accelerated Diagnostics stops the parent operation"
    );
    for (name, in_deck) in [("subcontract", false), ("accelerated_diagnostics", true)] {
        let mut b = table();
        b.game.runner.tags = 1;
        scored(&mut b, "project_atlas", Runner);
        let place = if in_deck { top } else { hand };
        let extra = place(&mut b, "hedge_fund");
        let buy = place(&mut b, "stock_buy_back");
        let outer = hand(&mut b, name);
        let credits = b.game.corp.credits - price(&b, outer) - price(&b, buy) + 3;
        play_card(&mut b, outer, &[Card(buy), Card(extra)]);
        assert!(has(
            if in_deck {
                &b.game.corp.deck
            } else {
                &b.game.corp.hand
            },
            extra
        ));
        for uid in [outer, buy] {
            assert!(has(&b.game.corp.discard, uid));
        }
        assert_eq!(b.game.corp.clicks, 0);
        assert_eq!(b.game.corp.credits, credits);
    }
}

// historicalRulings:118
#[test]
fn simultaneous_goal_crossings_are_a_draw_for_both_seats_and_invalid_winner_overrides_are_rejected()
{
    ruling!(
        [199],
        "Exchanging a scored Merger and stolen Global Food Initiative draws the game at seven points each"
    );
    let mut b = table();
    b.game.goal = 7;
    for side in [Corp, Runner] {
        for _ in 0..2 {
            scored(&mut b, "project_atlas", side);
        }
    }
    let merger = scored(&mut b, "merger", Corp);
    let food = scored(&mut b, "global_food_initiative", Runner);
    assert_eq!((b.game.corp.points, b.game.runner.points), (6, 6));
    b.game.runner.tags = 1;
    cast(
        &mut b,
        "exchange_of_information",
        &[Card(merger), Card(food)],
    );
    assert_eq!(b.game.result(), Some(crate::GameResult::Draw));
    let mut saved = b.reopen();
    let formats = saved.game.formats.clone();
    for seat in [Corp, Runner] {
        let board = view(&saved, seat);
        assert_eq!(board["winner"], "draw");
        assert_eq!(board["winCondition"], "simultaneousPoints");
        assert_eq!(board["phase"], "finished");
        for player in ["corp", "runner"] {
            assert_eq!(board[player]["points"], 7);
        }
        assert!(board.get("agendaWin").is_none());
        assert!(saved.game.actions().is_empty());
        saved.game.win(seat.other(), "concession");
        assert_eq!(saved.game.result(), Some(crate::GameResult::Draw));
        let mut invalid = saved.reopen();
        invalid.game.winner = Some(seat);
        assert!(
            invalid
                .game
                .bind_recording("test", formats.each_ref().map(String::as_str))
                .is_err()
        );
    }
}

// historicalRulings:149
#[test]
fn eden_and_hades_replace_their_own_central_breaches_and_trash_for_later_access() {
    let mut b = runner();
    let eden = hand(&mut b, "eden_shard");
    let hades = hand(&mut b, "hades_shard");
    let rd = top(&mut b, "project_atlas");
    let archives = discard(&mut b, "project_atlas");
    b.game.runner.credits = 0;
    attack(&mut b, "rd", &[Branch(true), Answer(true), Card(eden)]);
    assert!(installed(&b, eden));
    assert!(has(&b.game.runner.hand, hades));
    assert!(has(&b.game.corp.deck, rd));
    use_card(&mut b, eden, &[]);
    assert!(has(&b.game.runner.discard, eden));
    assert!(has(&b.game.corp.hand, rd));
    assert_eq!(b.game.corp.hand.len(), 2);
    attack(
        &mut b,
        "archives",
        &[Branch(true), Answer(true), Card(hades)],
    );
    assert!(installed(&b, hades));
    assert!(has(&b.game.corp.discard, archives));
    use_card(&mut b, hades, &[Access("steal")]);
    assert!(has(&b.game.runner.discard, hades));
    assert!(has(&b.game.runner.scored, archives));
    assert_eq!(b.game.successful.servers().len(), 2);
}

// historicalRulings:170
#[test]
fn neutralize_requires_bones_only_on_the_first_payable_access() {
    let mut b = runner();
    put(&mut b, "neutralize_all_threats");
    let bones = put(&mut b, "miss_bones");
    b.game.runner.credits = 0;
    for (i, (trash, left)) in [(true, 8), (false, 8), (true, 4), (true, 0)]
        .into_iter()
        .enumerate()
    {
        let asset = install(&mut b, "pad_campaign", "new");
        let server = site(&b, asset);
        action(&mut b, Runner);
        b.run(&server);
        if i == 0 {
            until(&mut b, &[], |b| {
                b.offers().iter().any(|a| a["access"] == "trash")
            });
            assert!(b.offers().iter().all(|a| a["access"] == "trash"));
        }
        complete(&mut b, &[Access(if trash { "trash" } else { "leave" })]);
        assert_eq!(has(&b.game.corp.discard, asset), trash);
        assert_eq!(installed(&b, asset), !trash);
        assert_eq!(piece(&b, bones).credits, left);
    }
    assert!(has(&b.game.runner.discard, bones));
    assert_eq!(b.game.runner.credits, 0);
}

// historicalRulings:191
#[test]
fn neutralize_adds_one_hq_access_without_spending_unavailable_bones_credits() {
    let mut b = runner();
    put(&mut b, "neutralize_all_threats");
    let bones = put(&mut b, "miss_bones");
    b.game.runner.credits = 0;
    grip(&mut b, "pad_campaign", 3);
    attack(&mut b, "hq", &[Access("leave")]);
    assert_eq!(b.accesses.len(), 2);
    assert_eq!(b.game.runner_state.trashable_access, Some(b.game.serial));
    assert_eq!(b.game.corp.hand.len(), 3);
    assert_eq!(piece(&b, bones).credits, 12);
}

// historicalRulings:203
#[test]
fn gnat_pays_only_at_the_runner_start_with_at_most_two_in_grip() {
    let mut b = runner();
    identity(&mut b, "nathaniel_gnat_hall_one_of_a_kind");
    grip(&mut b, "sure_gamble", 2);
    for (seat, n) in [(Runner, 2), (Corp, 2), (Runner, 3)] {
        if n == 3 {
            hand(&mut b, "sure_gamble");
        }
        action(&mut b, seat);
        if seat == Runner {
            crate::runner::start(&mut b.game).unwrap();
            settle(&mut b);
            complete(&mut b, &[]);
        } else {
            start_triggers(&mut b, &[]);
        }
        assert_eq!(b.game.runner.credits, 31);
    }
}

// historicalRulings:220
#[test]
fn hot_pursuit_and_kyuban_pay_only_for_success_and_passing_the_host() {
    for stopped in [true, false] {
        let mut b = runner();
        let wall = install(&mut b, "ice_wall", "hq");
        let k = put(&mut b, "kyuban");
        assert_eq!(piece(&b, k).host, Some(wall));
        install(&mut b, "enigma", "hq");
        if stopped {
            rez(&mut b, wall, 0);
        }
        let event = hand(&mut b, "hot_pursuit");
        let target = hand(&mut b, "project_atlas");
        let credits = 30 - price(&b, event) + if stopped { 0 } else { 11 };
        play_card(&mut b, event, &[Access("steal")]);
        assert_eq!(b.game.runner.credits, credits);
        assert_eq!(b.game.runner.tags, if stopped { 0 } else { 1 });
        assert_eq!(has(&b.game.runner.scored, target), !stopped);
    }
}

// historicalRulings:234
#[test]
fn akshara_gives_each_active_player_one_additional_click() {
    for (seat, clicks) in [(Corp, 4), (Runner, 5)] {
        let mut b = fixture(seat);
        put(&mut b, "akshara_sareen");
        top(&mut b, "hedge_fund");
        b.game.begin_turn(seat).unwrap();
        b.present();
        assert_eq!(b.game.player(seat).clicks, clicks);
    }
}
