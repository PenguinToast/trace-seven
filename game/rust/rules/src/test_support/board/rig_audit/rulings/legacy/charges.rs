use super::*;

// Legacy:485
#[test]
fn only_ashes_already_in_the_heap_trigger_and_neither_spends_the_first_action() {
    ruling!(
        [117, 127],
        "Only Ashes already in the heap trigger. Neither run spends the first action"
    );
    let mut b = runner_board();
    let a = discard(&mut b, "out_of_the_ashes");
    let other = discard(&mut b, "out_of_the_ashes");
    let late = hand(&mut b, "out_of_the_ashes");
    let current = hand(&mut b, "peace_in_our_time");
    start(&mut b);
    until(&mut b, &[Answer(true), Branch(true), Card(a)], |b| {
        b.game.run.is_some()
    });
    b.game.trash_by(Runner, late).unwrap();
    settle(&mut b);
    complete(&mut b, &[Answer(true), Branch(true), Card(other)]);
    assert_eq!(b.game.successful.servers().len(), 2);
    assert!(has(&b.game.runner.removed, a) && has(&b.game.runner.removed, other));
    assert!(has(&b.game.runner.discard, late));
    assert!(playable(&b, current));
}

// Legacy:516
#[test]
fn fear_the_masses_reveals_a_retained_copy_only_after_success() {
    ruling!(
        [1079],
        "Fear the Masses reveals copies only after success and mills one plus the number shown"
    );
    let mut b = runner_board();
    let event = hand(&mut b, "fear_the_masses");
    let other = hand(&mut b, "fear_the_masses");
    play(&mut b, event);
    until(&mut b, &[Card(other), Answer(true)], |b| {
        if !done(b) && offered(b, other).is_some() {
            assert!(b.game.run.as_ref().is_some_and(|r| r.successful))
        }
        done(b)
    });
    assert_eq!(b.game.corp.discard.len(), 2);
    assert!(has(&b.game.runner.hand, other));
}

// Legacy:529
#[test]
fn find_the_truth_inspection_can_precede_cambridges_choice_of_heap_cards() {
    ruling!(
        [586],
        "The Runner can inspect R&D before choosing cards for Steve Cambridge"
    );
    let mut b = runner_board();
    let steve = identity(&mut b, "steve_cambridge_master_grifter");
    let directive = put(&mut b, "find_the_truth");
    let event = discard(&mut b, "sure_gamble");
    let program = discard(&mut b, "corroder");
    b.run("hq");
    until(&mut b, &[], |b| {
        offered(b, steve).is_some() && offered(b, directive).is_some()
    });
    take(&mut b, directive);
    complete(
        &mut b,
        &[Card(event), Card(program), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.runner.hand, program));
}

// Legacy:548
#[test]
fn run_amok_remembers_an_ice_rezzed_and_derezzed_on_the_same_run() {
    ruling!(
        [140],
        "Run Amok can trash ice rezzed then derezzed on that run"
    );
    let mut b = runner_board();
    let wall = install(&mut b, "ice_wall", "hq");
    launch(&mut b, "run_amok");
    until(&mut b, &[Site("hq")], |b| b.game.run.is_some());
    b.game.rez(wall, 0).unwrap();
    b.game.derez(wall).unwrap();
    settle(&mut b);
    until(&mut b, &[Card(wall), Branch(true)], |b| {
        if b.game.run.as_ref().is_some_and(|r| !r.successful) {
            assert!(installed(b, wall));
        }
        done(b)
    });
    assert!(has(&b.game.corp.discard, wall));
}

// Legacy:566
#[test]
fn street_magic_collects_the_complete_order_before_the_first_fired_instruction() {
    ruling!(
        [141],
        "Street Magic sets the whole order before any subroutine resolves"
    );
    let mut b = runner_board();
    put(&mut b, "street_magic");
    live(&mut b, "ichi_1_0", "hq");
    hand(&mut b, "sure_gamble");
    complete(&mut b, &[]);
    b.run("hq");
    let mut prompts = 0;
    for _ in 0..48 {
        if done(&b) {
            break;
        }
        let offers = b.offers();
        if offers.iter().any(|a| a["orderSub"].is_number()) {
            prompts += 1;
            assert!(b.game.run.as_ref().unwrap().subs.iter().all(|r| !r.fired));
            assert_eq!(offers.len(), 4 - prompts);
            b.choose_index(0, None);
        } else {
            step(&mut b, &[]);
        }
    }
    assert!(done(&b));
    assert_eq!(prompts, 2);
}

// Legacy:584
#[test]
fn high_stakes_job_pays_after_the_last_access() {
    ruling!(
        [142],
        "High-Stakes Job waits until the successful run ends to pay"
    );
    let mut b = runner_board();
    install(&mut b, "ice_wall", "rd");
    let event = launch(&mut b, "high_stakes_job");
    let price = cost(&b, event);
    until(&mut b, &[Site("rd")], |b| {
        b.game.run.as_ref().is_some_and(|r| r.access.is_some())
    });
    assert_eq!(b.game.runner.credits, 30 - price);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, 42 - price);
}

// Legacy:600
#[test]
fn artist_colony_skips_events_and_chatterjee_works_with_or_without_power() {
    ruling!(
        [146, 147],
        "Artist Colony excludes events and Chatterjee installs even without counters"
    );
    let mut b = runner_board();
    let colony = put(&mut b, "artist_colony");
    let agenda = scored(&mut b, "hostile_takeover", Runner);
    let event = top(&mut b, "sure_gamble");
    let school = top(&mut b, "chatterjee_university");
    ability(&mut b, colony);
    until(&mut b, &[Card(agenda), Card(school), Branch(true)], |b| {
        assert!(offered(b, event).is_none());
        done(b)
    });
    assert!(installed(&b, school));
    for n in [0, 1] {
        if n > 0 {
            ability(&mut b, school);
            complete(&mut b, &[]);
        }
        let target = hand(&mut b, "corroder");
        let before = b.game.runner.credits;
        let grant = b
            .game
            .actions()
            .into_iter()
            .rfind(|a| matches!(a, Action::Ability { uid, .. } if *uid == school))
            .unwrap();
        exact(&mut b, grant);
        complete(&mut b, &[Card(target)]);
        assert!(installed(&b, target));
        assert_eq!(before - b.game.runner.credits, 2 - n);
        assert_eq!(piece(&b, school).power, 0);
    }
}

// Legacy:621
#[test]
fn virtual_bad_publicity_can_enable_blackmail_but_not_pay_a_removal() {
    ruling!(
        [151],
        "Exposé cannot remove virtual bad publicity to protect resources from The All-Seeing I"
    );
    let mut b = runner_board();
    let current = cast(&mut b, "corporate_scandal", &[]);
    b.game.bad_pub = 2;
    let asset = live(&mut b, "expose", "new");
    edit(&mut b, asset).advancement = 2;
    complete(&mut b, &[]);
    action(&mut b, Corp);
    b.game.corp.clicks = 3;
    ability(&mut b, asset);
    complete(&mut b, &[Number(2)]);
    assert_eq!(b.game.bad_pub, 0);
    action(&mut b, Runner);
    let event = hand(&mut b, "blackmail");
    assert!(playable(&b, event));
    b.game.runner.tags = 1;
    let trash = put(&mut b, "scrubber");
    action(&mut b, Corp);
    cast(&mut b, "the_all_seeing_i", &[Answer(true), Branch(true)]);
    assert!(has(&b.game.runner.discard, trash));
    b.game.trash_by(Corp, current).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    action(&mut b, Runner);
    assert!(!playable(&b, event));
}

// Legacy:640
#[test]
fn political_graffiti_replaces_archives_with_or_without_a_scored_agenda() {
    ruling!(
        [162],
        "Graffiti reduces the modified value by one and always replaces the Archives breach"
    );
    for (print, total) in [
        (Some("project_beale"), 2),
        (Some("astroscript_pilot_program"), 1),
        (None, 0),
    ] {
        let mut b = runner_board();
        let agenda = print.map(|print| scored(&mut b, print, Corp));
        if let Some(uid) = agenda {
            edit(&mut b, uid).agenda = 1;
            b.game.corp.points = total + 1;
        }
        let other = archived(&mut b, "project_atlas");
        let graffiti = cast(&mut b, "political_graffiti", &[]);
        assert_eq!(b.game.corp.points, total);
        assert!(has(&b.game.corp.discard, other));
        if agenda.is_some() {
            assert_eq!(piece(&b, graffiti).host, agenda)
        } else {
            assert!(has(&b.game.runner.discard, graffiti))
        }
    }
}

// Legacy:661
#[test]
fn political_operative_pays_the_modified_trash_price_without_scrubber() {
    ruling!(
        [163],
        "Political Operative uses a modified trash cost but cannot spend Scrubber credits"
    );
    let mut b = runner_board();
    let scrubber = put(&mut b, "scrubber");
    b.game.successful = ["hq".into()].into();
    hand(&mut b, "sure_gamble");
    put(&mut b, "skulljack");
    let operative = put(&mut b, "political_operative");
    let target = live(&mut b, "pad_campaign", "new");
    b.game.runner.credits = 3;
    until(&mut b, &[], |b| offered(b, operative).is_some());
    take(&mut b, operative);
    complete(&mut b, &[Card(target)]);
    assert!(has(&b.game.corp.discard, target));
    assert_eq!((b.game.runner.credits, piece(&b, scrubber).credits), (0, 2));
}

// Legacy:677
#[test]
fn a_scored_current_survives_the_next_current_entering_play() {
    ruling!(
        [167],
        "Freedom Through Equality stays in the score area when another current enters play"
    );
    let mut b = runner_board();
    let current = cast(&mut b, "freedom_through_equality", &[]);
    hand(&mut b, "hostile_takeover");
    breach(&mut b, Central::Hq, &[Access("steal")]);
    cast(&mut b, "corporate_scandal", &[]);
    assert!(has(&b.game.runner.scored, current));
    assert_eq!(b.game.runner.points, 2);
}

// Legacy:687
#[test]
fn councilman_pays_the_discounted_rez_cost_in_active_player_order() {
    ruling!(
        [168],
        "Councilman pays the modified cost and trashes as a cost, with active player priority"
    );
    for side in [Corp, Runner] {
        let mut b = runner_board();
        let grid = live(&mut b, "breaker_bay_grid", "new");
        let contact = put(&mut b, "councilman");
        let guard = put(&mut b, "fall_guy");
        let remote = site(&b, grid);
        action(&mut b, side);
        let asset = install(&mut b, "lakshmi_smartfabrics", &remote);
        let quote = b.game.discounted_rez_cost(piece(&b, asset), 0).unwrap();
        b.game.rez(asset, quote).unwrap();
        settle(&mut b);
        complete(&mut b, &[Answer(true), Branch(true)]);
        assert_eq!(piece(&b, asset).power, i16::from(side == Corp));
        assert!(has(&b.game.runner.discard, contact) && installed(&b, guard));
        assert!(!piece(&b, asset).rezzed);
        assert_eq!(b.game.runner.credits, 30);
    }
}

// Legacy:705
#[test]
fn two_slums_can_replace_two_trashes_after_a_paid_trash_but_not_a_third() {
    ruling!(
        [172],
        "Each Slums can remove a later access without triggering Hostile Infrastructure"
    );
    let mut b = runner_board();
    put(&mut b, "salsette_slums");
    put(&mut b, "salsette_slums");
    live(&mut b, "hostile_infrastructure", "new");
    hand(&mut b, "sure_gamble");
    top(&mut b, "pad_campaign");
    breach(&mut b, Central::Rd, &[Access("trash")]);
    assert!(b.game.runner.hand.is_empty());
    for _ in 0..2 {
        let asset = top(&mut b, "pad_campaign");
        breach(&mut b, Central::Rd, &[Want::AccessSource("salsette_slums")]);
        assert!(has(&b.game.corp.removed, asset));
    }
    top(&mut b, "pad_campaign");
    run::breach_server(&mut b.game, Central::Rd, false).unwrap();
    settle(&mut b);
    until(&mut b, &[], |b| {
        assert!(choose_preferred(b, &[Want::AccessSource("salsette_slums")]).is_none());
        done(b)
    });
    assert!(b.game.winner.is_none());
}

// Legacy:725
#[test]
fn patron_can_replace_the_first_breach_even_with_an_empty_stack() {
    ruling!(
        [174],
        "Patron still replaces the breach if the stack is empty"
    );
    let mut b = runner_board();
    put(&mut b, "patron");
    start(&mut b);
    complete(&mut b, &[Site("hq"), Mode("hq"), Answer(true)]);
    b.game.runner.deck.clear();
    hand(&mut b, "project_atlas");
    attack(&mut b, "hq", &[Branch(true), Answer(true), Access("steal")]);
    assert_eq!((b.game.runner.points, b.game.runner.hand.len()), (0, 0));
    attack(&mut b, "hq", &[Access("steal")]);
    assert_eq!(b.game.runner.points, 2);
}

// Legacy:738
#[test]
fn replicator_keeps_bazaar_supplied_until_three_copies_are_installed() {
    ruling!(
        [176],
        "Replicator supplies both copies for Bazaar after the original install"
    );
    let mut b = runner_board();
    put(&mut b, "bazaar");
    let rep = put(&mut b, "replicator");
    let first = hand(&mut b, "akamatsu_mem_chip");
    let second = top(&mut b, "akamatsu_mem_chip");
    let third = top(&mut b, "akamatsu_mem_chip");
    let action = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==first))
        .unwrap();
    exact(&mut b, action);
    complete(
        &mut b,
        &[
            Card(rep),
            Card(second),
            Card(third),
            Answer(true),
            Branch(true),
        ],
    );
    assert!(
        [first, second, third]
            .into_iter()
            .all(|uid| installed(&b, uid))
    );
    assert_eq!(b.game.runner.credits, 30 - 3 * cost(&b, first));
}

#[test]
fn a_nested_install_rejects_the_same_bound_instruction_twice() {
    use crate::{effects::Task, runner::Pending};
    let mut b = runner_board();
    put(&mut b, "bazaar");
    put(&mut b, "replicator");
    let first = hand(&mut b, "akamatsu_mem_chip");
    top(&mut b, "akamatsu_mem_chip");
    top(&mut b, "akamatsu_mem_chip");
    let install = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==first))
        .unwrap();
    exact(&mut b, install);
    until(&mut b, &[], |b| {
        matches!(b.game.runner_pending, Some(Pending::Order { .. }))
    });
    let mut tampered = b.reopen();
    let Some(Pending::Order { remaining }) = &tampered.game.runner_pending else {
        unreachable!()
    };
    let duplicate = remaining[0];
    tampered
        .game
        .queue
        .push(Task::RunnerTriggers(vec![duplicate]));
    let formats = b.game.formats.each_ref().map(String::as_str);
    assert_eq!(
        tampered.game.bind(&b.seed, formats),
        Err("Invalid trigger identity")
    );
    // A nested install starts a fresh group for the same sources.
    let Some(Pending::Order { remaining }) = &mut b.game.runner_pending else {
        unreachable!()
    };
    let mut nested = remaining.clone();
    for trigger in &mut nested {
        trigger.binding = Default::default();
    }
    b.game
        .bind_instructions(&mut nested, |t| t.source, |t| &mut t.binding)
        .unwrap();
    b.game.queue.push(Task::RunnerTriggers(nested));
    b.reopen();
}
