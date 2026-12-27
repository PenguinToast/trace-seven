use super::super::kitara::effect;
use super::*;

fn turn() -> Board {
    let mut b = fixture(Runner);
    b.game.runner.clicks = 6;
    b.game.runner.credits = 35;
    deck(&mut b, "hedge_fund", 9);
    deck(&mut b, "sure_gamble", 9);
    b
}

fn end_runner(b: &mut Board, picks: &[Want<'_>]) {
    runner::turn_end(&mut b.game).unwrap();
    settle(b);
    complete(b, picks);
}

// historicalReverie:20
#[test]
fn divide_and_conquer_restores_both_access_steps_without_root_traces() {
    let mut b = turn();
    hand(&mut b, "offworld_office");
    top(&mut b, "offworld_office");
    install(&mut b, "intake", "rd");
    install(&mut b, "forced_connection", "hq");
    action(&mut b, Runner);
    exact(&mut b, Action::Credit);
    cast(&mut b, "divide_and_conquer", &[Access("steal")]);
    assert_eq!(b.game.runner.scored.len(), 2);
    assert!(!b.game.traced);
}

// historicalReverie:42
#[test]
fn patchwork_discounts_a_play_then_an_install_only_after_the_turn_changes() {
    ruling!(
        [330],
        "Patchwork enables an otherwise unaffordable event, once per turn, by trashing from grip"
    );
    let mut b = turn();
    put(&mut b, "patchwork");
    let play = hand(&mut b, "sure_gamble");
    let cost = hand(&mut b, "corroder");
    hand(&mut b, "diesel");
    b.game.runner.credits = 3;
    assert!(playable(&b, play));
    play_card(&mut b, play, &[Card(cost), Branch(true)]);
    assert!(has(&b.game.runner.discard, cost));
    assert_eq!(b.game.runner.credits, 9);
    b.game.runner.credits = 3;
    let blade = hand(&mut b, "gordian_blade");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==blade))
    );
    b.game.serial += 1;
    play_card(&mut b, blade, &[Branch(true)]);
    assert!(installed(&b, blade));
    assert_eq!(b.game.runner.credits, 1);
}

// historicalReverie:62
#[test]
fn district_counts_one_grip_batch_and_returns_a_matching_faction_card() {
    let mut b = turn();
    identity(&mut b, "noise_hacker_extraordinaire");
    let district = put(&mut b, "district_99");
    let breaker = hand(&mut b, "corroder");
    grip(&mut b, "sure_gamble", 3);
    cast(&mut b, "guinea_pig", &[Branch(true), Answer(true)]);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(piece(&b, district).power, 1);
    edit(&mut b, district).power = 3;
    use_card(&mut b, district, &[Card(breaker)]);
    assert!(has(&b.game.runner.hand, breaker));
}

// historicalReverie:78
#[test]
fn router_taxes_remote_creation_then_paragon_router_and_bankroll_payouts_resolve_separately() {
    let mut b = turn();
    let router = put(&mut b, "hijacked_router");
    let bankroll = put(&mut b, "bankroll");
    let paragon = put(&mut b, "paragon");
    b.game.corp.credits = 8;
    install(&mut b, "pad_campaign", "new");
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, 7);
    let first = b.game.runner.deck[0].uid;
    let credits = b.game.runner.credits;
    fire(
        &mut b,
        paragon,
        Event::FirstSuccessfulRun,
        &[Branch(true), Answer(true)],
    );
    assert_eq!(b.game.runner.deck.last().unwrap().uid, first);
    fire(&mut b, router, Event::SuccessfulArchives, &[Branch(true)]);
    assert_eq!(b.game.corp.credits, 4);
    fire(&mut b, bankroll, Event::SuccessfulRun, &[Branch(true)]);
    use_card(&mut b, bankroll, &[]);
    assert!(has(&b.game.runner.discard, bankroll));
    assert_eq!(b.game.runner.credits, credits + 2);
}

// historicalReverie:99
#[test]
fn liza_draws_then_takes_a_tag_and_gallery_discounts_only_the_first_escape() {
    let mut b = turn();
    let liza = identity(&mut b, "liza_talking_thunder_prominent_legislator");
    put(&mut b, "thunder_art_gallery");
    fire(&mut b, liza, Event::FirstCentralSuccess, &[]);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert_eq!(b.game.runner.tags, 1);
    let breaker = hand(&mut b, "corroder");
    let credits = b.game.runner.credits;
    b.game.remove_tags_by(Runner, 1).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(breaker), Branch(true)]);
    assert!(installed(&b, breaker));
    assert_eq!(b.game.runner.credits, credits - 1);
    b.game.runner_state.tag_shield = Some((b.game.serial, 1));
    let other = hand(&mut b, "corroder");
    b.game.tag(1).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(other), Branch(true)]);
    assert_eq!(b.game.runner.tags, 0);
    assert!(has(&b.game.runner.hand, other));
}

// historicalReverie:117
#[test]
fn algernon_trades_credits_for_a_click_and_expires_without_a_run() {
    let mut b = turn();
    let a = put(&mut b, "algernon");
    let credits = b.game.runner.credits;
    let clicks = b.game.runner.clicks;
    fire(&mut b, a, Event::TurnStarted, &[Branch(true)]);
    assert_eq!(b.game.runner.credits, credits - 2);
    assert_eq!(b.game.runner.clicks, clicks + 1);
    let hand_before = b.game.runner.hand.len();
    // The reference resolves the instruction on a copy added to the grip.
    let office = hand(&mut b, "office_supplies");
    fire(&mut b, office, Event::Played, &[Branch(false)]);
    assert_eq!(b.game.runner.hand.len(), hand_before + 5);
    end_runner(&mut b, &[]);
    assert!(has(&b.game.runner.discard, a));
}

// historicalReverie:134
#[test]
fn dj_fenris_loses_the_guests_memory_and_removes_the_guest_when_trashed() {
    let mut b = turn();
    identity(&mut b, "noise_hacker_extraordinaire");
    let dj = hand(&mut b, "dj_fenris");
    let before = runner::max_memory(&b.game);
    begin_install(&mut b, dj);
    let id = crate::id("chaos_theory_wunderkind").unwrap();
    exact(&mut b, Action::Name(id));
    complete(&mut b, &[]);
    let guest = b.game.hosted.iter().find(|p| p.host == Some(dj)).unwrap();
    assert_eq!(guest.id, id);
    let uid = guest.uid;
    assert_eq!(runner::max_memory(&b.game), before + 1);
    b.game.trash_by(Runner, dj).unwrap();
    settle(&mut b);
    assert!(!has(&b.game.hosted, uid));
    assert!(!has(&b.game.runner.discard, uid));
    assert_eq!(runner::max_memory(&b.game), before);
}

// historicalReverie:149
#[test]
fn reboot_reinstalls_facedown_and_labor_rights_empties_the_heap_without_keeping_either_event() {
    let mut b = turn();
    let trash = discard(&mut b, "corroder");
    let reboot = cast(&mut b, "reboot", &[Card(trash)]);
    assert!(installed(&b, trash));
    assert!(!piece(&b, trash).faceup);
    assert!(has(&b.game.runner.removed, reboot));
    let labor = cast(&mut b, "labor_rights", &[]);
    assert!(b.game.runner.discard.is_empty());
    assert!(has(&b.game.runner.removed, labor));
}

// historicalReverie:165
#[test]
fn crowdfunding_draws_on_the_final_installment_then_returns_after_three_successes() {
    let mut b = turn();
    let p = put(&mut b, "crowdfunding");
    let credits = b.game.runner.credits;
    let n = b.game.runner.hand.len();
    for _ in 0..3 {
        fire(&mut b, p, Event::TurnStarted, &[]);
    }
    assert_eq!(b.game.runner.credits, credits + 3);
    assert_eq!(b.game.runner.hand.len(), n + 1);
    assert!(has(&b.game.runner.discard, p));
    for s in ["rd", "hq", "hq"] {
        b.game.successful.push(s.into());
    }
    end_runner(&mut b, &[Card(p), Branch(true), Answer(true)]);
    assert!(installed(&b, p));
}

// historicalReverie:181
#[test]
fn watch_the_world_burn_removes_the_selected_card_and_future_copies() {
    let mut b = turn();
    let q = live(&mut b, "pad_campaign", "new");
    live(&mut b, "pad_campaign", "new");
    let server = site(&b, q);
    cast(&mut b, "watch_the_world_burn", &[Site(&server), Card(q)]);
    assert!(has(&b.game.corp.removed, q));
    let again = top(&mut b, "pad_campaign");
    breach(&mut b, Central::Rd, &[]);
    assert!(has(&b.game.corp.removed, again));
}

// historicalReverie:197
#[test]
fn akiko_adds_a_deck_access_for_tied_bids_and_insight_resumes_the_corps_reordering() {
    let mut b = turn();
    identity(&mut b, "akiko_nisei_head_case");
    attack(&mut b, "rd", &[Number(0)]);
    assert_eq!(b.accesses.len(), 2);
    exact(&mut b, Action::Credit);
    let t = launch(&mut b, "insight");
    assert_eq!(b.game.side, Corp);
    b.choose_index(0, None);
    let mut restored = b.reopen();
    complete(&mut restored, &[]);
    assert!(has(&restored.game.runner.discard, t));
}

// historicalReverie:215
#[test]
fn guinea_pig_cannot_pay_until_the_restored_district_reward_is_decided() {
    let mut b = turn();
    put(&mut b, "district_99");
    hand(&mut b, "corroder");
    exact(&mut b, Action::Credit);
    launch(&mut b, "guinea_pig");
    let before = b.game.runner.credits;
    assert_eq!(b.game.side, Runner);
    assert_eq!(b.game.actions().len(), 2);
    let mut resumed = b.reopen();
    resumed.choose_index(0, None);
    assert_eq!(resumed.game.runner.credits, before + 10);
}

// historicalReverie:231
#[test]
fn sportsmetal_draws_on_a_theft_and_fast_break_installs_both_cards_in_one_new_remote() {
    let mut b = table();
    let id = identity(&mut b, "sportsmetal_go_big_or_go_home");
    deck(&mut b, "hedge_fund", 4);
    fire(&mut b, id, Event::Stolen, &[Branch(false)]);
    assert_eq!(b.game.corp.hand.len(), 2);
    for _ in 0..2 {
        scored(&mut b, "offworld_office", Runner);
    }
    let q = hand(&mut b, "pad_campaign");
    let ice = hand(&mut b, "eli_1_0");
    live(&mut b, "melange_mining_corp", "new");
    effect(
        &mut b,
        "fast_break",
        &[Card(q), Card(ice), Site("new"), Number(1)],
    );
    assert!(installed(&b, q));
    assert_eq!(site(&b, ice), site(&b, q));
}

// historicalReverie:248
#[test]
fn divert_power_derezzes_for_a_discount_while_drudge_and_attitude_return_agendas_from_distinct_piles()
 {
    let mut b = table();
    let ice = live(&mut b, "eli_1_0", "hq");
    let target = install(&mut b, "enigma", "rd");
    let credits = b.game.corp.credits;
    effect(
        &mut b,
        "divert_power",
        &[Card(target), Card(ice), Branch(false)],
    );
    assert_eq!(b.game.corp.credits, credits);
    assert!(piece(&b, target).rezzed && !piece(&b, ice).rezzed);
    let drudge = live(&mut b, "drudge_work", "new");
    let a = hand(&mut b, "offworld_office");
    use_card(&mut b, drudge, &[Card(a)]);
    assert_eq!(piece(&b, drudge).power, 2);
    assert!(has(&b.game.corp.deck, a));
    let other = discard(&mut b, "offworld_office");
    deck(&mut b, "hedge_fund", 3);
    effect(&mut b, "attitude_adjustment", &[Card(other), Branch(false)]);
    assert!(has(&b.game.corp.deck, other));
}

// historicalReverie:268
#[test]
fn saraswati_locks_the_advanced_install_isobel_takes_its_advancement_and_liberty_scores() {
    ruling!(
        [346, 357],
        "Saraswati adds an advancement but locks scoring and rez. Isobel removes the token and Liberty uses exact points"
    );
    let mut b = table();
    let s = identity(&mut b, "saraswati_mnemonics_endless_exploration");
    let p = live(&mut b, "api_s_keeper_isobel", "new");
    let a = hand(&mut b, "offworld_office");
    use_card(&mut b, s, &[Card(a), Site("new")]);
    assert_eq!(piece(&b, a).advancement, 1);
    assert!(!b.game.may_score_installed(piece(&b, a)));
    let credits = b.game.corp.credits;
    fire(&mut b, p, Event::TurnStarted, &[Card(a), Branch(true)]);
    assert_eq!(b.game.corp.credits, credits + 3);
    assert_eq!(piece(&b, a).advancement, 0);
    let lib = live(&mut b, "lady_liberty", "new");
    let t = hand(&mut b, "offworld_office");
    b.game.corp.clicks = 3;
    edit(&mut b, lib).power = 2;
    use_card(&mut b, lib, &[Card(t)]);
    assert!(has(&b.game.corp.scored, t));
}

// historicalReverie:289
#[test]
fn neurostasis_returns_only_the_chosen_program_and_hangeki_is_removed_after_resumed_access() {
    let mut b = turn();
    let x = put(&mut b, "corroder");
    let keep = put(&mut b, "datasucker");
    let trap = install(&mut b, "neurostasis", "new");
    edit(&mut b, trap).advancement = 1;
    access(&mut b, trap, &[Card(x), Branch(true), Access("leave")]);
    assert!(has(&b.game.runner.deck, x));
    assert!(installed(&b, keep));
    let q = live(&mut b, "pad_campaign", "new");
    b.game.trashed_corp_last_turn = true;
    action(&mut b, Corp);
    exact(&mut b, Action::Credit);
    let op = launch(&mut b, "hangeki");
    take(&mut b, q);
    exact(&mut b, Action::Answer(true));
    let mut resumed = b.reopen();
    resumed.choose_index(0, None);
    assert!(has(&resumed.game.corp.removed, op));
}

// historicalReverie:311
#[test]
fn daruma_exchanges_a_root_with_hq_and_stops_the_run() {
    let mut b = turn();
    let p = live(&mut b, "daruma", "new");
    let server = site(&b, p);
    let q = install(&mut b, "pad_campaign", &server);
    let a = hand(&mut b, "offworld_office");
    attack(
        &mut b,
        &server,
        &[Card(q), Card(a), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.corp.hand, q));
    assert_eq!(site(&b, a), server);
    assert!(!successful(&b, &server));
}

// historicalReverie:326
#[test]
fn siu_and_eavesdrop_trace_independently_and_acme_only_adds_a_tag_during_the_encounter() {
    let mut b = table();
    identity(&mut b, "acme_consulting_the_truth_you_need");
    let ice = live(&mut b, "eli_1_0", "rd");
    let siu = live(&mut b, "siu", "new");
    fire(&mut b, siu, Event::TurnStarted, &[Branch(true), Number(0)]);
    assert_eq!(b.game.runner.tags, 1);
    let op = cast(&mut b, "eavesdrop", &[Card(ice)]);
    assert_eq!(piece(&b, op).host, Some(ice));
    action(&mut b, Runner);
    b.run("rd");
    until(&mut b, &[Number(0)], |b| b.game.runner.tags == 2);
    assert_eq!(b.game.effective_tags(), 3);
    complete(&mut b, &[]);
    assert_eq!(b.game.effective_tags(), 2);
}

// historicalReverie:346
#[test]
fn the_outfit_pays_for_under_the_bus_and_embolus_spends_its_charge_to_end_the_run() {
    let mut b = turn();
    identity(&mut b, "the_outfit_family_owned_and_operated");
    let q = put(&mut b, "lewi_guilherme");
    action(&mut b, Corp);
    let credits = b.game.corp.credits;
    effect(&mut b, "under_the_bus", &[Card(q)]);
    assert!(has(&b.game.runner.discard, q));
    assert_eq!(b.game.corp.credits, credits + 3);
    let p = live(&mut b, "embolus", "rd");
    fire(&mut b, p, Event::TurnStarted, &[Branch(true)]);
    assert_eq!(piece(&b, p).power, 1);
    attack(&mut b, "rd", &[Use("embolus"), Branch(true)]);
    assert!(b.game.run.is_none() && !successful(&b, "rd"));
    assert_eq!(piece(&b, p).power, 0);
}

// historicalReverie:365
#[test]
fn building_blocks_rezzes_the_free_install_and_arella_advances_it_instead() {
    for name in ["building_blocks", "arella_salvatore"] {
        let mut b = table();
        b.game.corp.credits = 40;
        let ice = hand(&mut b, "eli_1_0");
        let picks = [Card(ice), Site("rd"), Branch(true), Answer(true)];
        if name == "building_blocks" {
            exact(&mut b, Action::Credit);
            cast(&mut b, name, &picks);
            assert!(piece(&b, ice).rezzed);
        } else {
            let t = live(&mut b, name, "new");
            let server = site(&b, t);
            let a = install(&mut b, "offworld_office", &server);
            edit(&mut b, a).advancement = 5;
            action(&mut b, Corp);
            exact(&mut b, Action::Credit);
            score(&mut b, a, &picks);
            assert_eq!(piece(&b, ice).advancement, 1);
        }
        assert!(installed(&b, ice));
    }
}

// historicalReverie:396
#[test]
fn hired_help_requires_an_agenda_before_the_run_and_giordano_charges_for_only_the_survivor() {
    let mut b = turn();
    live(&mut b, "hired_help", "rd");
    live(&mut b, "giordano_memorial_field", "rd");
    assert!(run::fees::prohibition(&b.game, b.game.server("rd").unwrap()).is_some());
    for _ in 0..2 {
        scored(&mut b, "offworld_office", Runner);
    }
    exact(&mut b, Action::Credit);
    b.run("rd");
    assert!(b.game.run.is_none());
    b = b.reopen();
    b.choose_index(0, None);
    assert_eq!(b.game.runner.scored.len(), 1);
    let before = b.game.runner.credits;
    complete(&mut b, &[Branch(true), Access("leave")]);
    assert_eq!(b.game.runner.credits, before - 2);
}

// historicalReverie:415
#[test]
fn patchwork_can_trash_steelskin_to_make_moshing_affordable_after_the_interrupt() {
    ruling!(
        [1106],
        "Patchwork may trash Steelskin Scarring before Moshing requires three other cards"
    );
    let mut b = turn();
    put(&mut b, "patchwork");
    hand(&mut b, "diesel");
    let m = hand(&mut b, "moshing");
    assert!(!playable(&b, m));
    let t = hand(&mut b, "steelskin_scarring");
    assert!(playable(&b, m));
    exact(&mut b, Action::Credit);
    let balance = b.game.runner.credits;
    play_card(&mut b, m, &[Card(t), Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.credits, balance + 3);
    assert_eq!(b.game.runner.hand.len(), 3);
    assert!(has(&b.game.runner.discard, m));
}

// historicalReverie:438
#[test]
fn too_big_to_fail_checks_the_pool_and_game_changer_grants_a_click_per_stolen_agenda() {
    let mut b = table();
    let op = hand(&mut b, "too_big_to_fail");
    b.game.corp.credits = 10;
    assert!(!playable(&b, op));
    b.game.corp.credits = 9;
    play_card(&mut b, op, &[]);
    assert_eq!(b.game.corp.credits, 16);
    assert_eq!(b.game.bad_pub, 1);
    for id in ["hostile_takeover", "priority_requisition"] {
        scored(&mut b, id, Runner);
    }
    let before = b.game.corp.clicks;
    effect(&mut b, "game_changer", &[]);
    assert_eq!(b.game.corp.clicks, before + 2);
    assert!(
        b.game
            .corp
            .removed
            .iter()
            .any(|p| p.id.name() == "game_changer")
    );
}
