use super::*;

// Legacy:203
#[test]
fn system_seizure_retains_one_eligible_boost_without_shortening_the_install_bonus() {
    ruling!(
        [46],
        "System Seizure retains pumps for one run and preserves longer LLDS boosts"
    );
    let mut b = runner_board();
    let killer = put(&mut b, "corroder");
    cast(&mut b, "system_seizure", &[]);
    put(&mut b, "llds_processor");
    let decoder = hand(&mut b, "gordian_blade");
    live(&mut b, "ice_wall", "rd");
    complete(&mut b, &[]);
    for first in [true, false] {
        b.run("rd");
        until(&mut b, &[], |b| {
            b.game
                .run
                .as_ref()
                .is_some_and(|r| r.phase == run::Window::EncounterIce)
        });
        if first {
            install_in_run(&mut b, decoder);
            until(&mut b, &[Answer(true), Branch(true)], |b| {
                b.game.phase == Phase::Run
            });
        }
        run::boost(&mut b.game, killer, 1);
        if first {
            run::boost(&mut b.game, decoder, 2);
        }
        until(&mut b, &[Want::BreakWith(killer)], |b| {
            b.game.run.as_ref().is_some_and(|r| r.ice.is_none())
        });
        assert_eq!(strength(&b, killer), 2);
        if first {
            assert_eq!(strength(&b, decoder), 5);
        }
        complete(&mut b, &[]);
        assert_eq!(strength(&b, decoder), 3);
    }
    b.game.begin_turn(Corp).unwrap();
    assert_eq!(strength(&b, decoder), 2);
    run::boost(&mut b.game, decoder, 1);
    assert_eq!(strength(&b, decoder), 2);
}

// Legacy:228
#[test]
fn hernando_taxes_printed_subroutines_only() {
    ruling!(
        [57],
        "Hernando charges for printed subroutines, excluding dynamic and encounter subroutines"
    );
    let mut b = runner_board();
    put(&mut b, "hernando_cortez");
    live(&mut b, "pad_campaign", "new");
    for print in [
        "next_silver",
        "ashigaru",
        "tour_guide",
        "komainu",
        "ice_wall",
    ] {
        hand(&mut b, "hedge_fund");
        hand(&mut b, "sure_gamble");
        let ice = install(&mut b, print, "rd");
        b.game.corp.credits = 30;
        let price = b.game.discounted_rez_cost(piece(&b, ice), 0).unwrap();
        b.game.rez(ice, price).unwrap();
        assert_eq!(
            b.game.corp.credits,
            30 - cost(&b, ice) - i16::from(print == "ice_wall"),
            "{print}"
        );
    }
}

// Legacy:242
#[test]
fn deuces_wild_can_draw_then_run_without_an_expose_target_but_is_not_a_forced_run() {
    ruling!(
        [59],
        "Deuces Wild chooses distinct modes sequentially and runs without a valid expose target"
    );
    let mut restricted = runner_board();
    put(&mut restricted, "always_be_running");
    let card = hand(&mut restricted, "deuces_wild");
    start(&mut restricted);
    complete(&mut restricted, &[]);
    assert!(!playable(&restricted, card));
    let mut b = runner_board();
    launch(&mut b, "deuces_wild");
    step(&mut b, &[Mode("draw")]);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(choose_preferred(&b, &[Mode("draw")]).is_none());
    complete(&mut b, &[Mode("run"), Site("hq")]);
    assert!(successful(&b, "hq"));
}

// Legacy:259
#[test]
fn credit_crash_reveals_then_permits_normal_trash_after_corp_protection() {
    ruling!(
        [72],
        "Credit Crash reveals a non-agenda from R&D to the Corp, then offers normal trash if protected"
    );
    let mut b = runner_board();
    let asset = top(&mut b, "pad_campaign");
    let event = launch(&mut b, "credit_crash");
    let mut shown = false;
    until(
        &mut b,
        &[Site("rd"), Branch(true), Answer(true), Access("trash")],
        |b| {
            shown |= revealed(b, asset);
            done(b)
        },
    );
    assert!(shown);
    assert_eq!(b.game.corp.credits, 30 - cost(&b, asset));
    assert_eq!(
        b.game.runner.credits,
        30 - cost(&b, event) - piece(&b, asset).id.card().trash.unwrap()
    );
    assert!(has(&b.game.corp.discard, asset));
}

// Legacy:272
#[test]
fn rumor_mill_suppresses_pre_rez_and_rd_abilities_without_evicting_hosted_assets() {
    ruling!(
        [73],
        "Rumor Mill suppresses unique abilities in R&D and before rez without evicting hosted assets"
    );
    let mut b = runner_board();
    action(&mut b, Corp);
    b.game.corp.clicks = 3;
    let plaza = live(&mut b, "worlds_plaza", "new");
    let pad = hand(&mut b, "pad_campaign");
    ability(&mut b, plaza);
    complete(&mut b, &[Card(pad)]);
    assert_eq!(piece(&b, pad).host, Some(plaza));
    let salem = install(&mut b, "ibrahim_salem", "new");
    complete(&mut b, &[]);
    action(&mut b, Runner);
    cast(&mut b, "rumor_mill", &[]);
    let quote = b.game.discounted_rez_cost(piece(&b, salem), 0).unwrap();
    b.game.rez(salem, quote).unwrap();
    assert!(piece(&b, salem).rezzed);
    assert_eq!(piece(&b, pad).host, Some(plaza));
    let director = top(&mut b, "director_haas");
    attack(&mut b, "rd", &[Access("trash")]);
    assert!(has(&b.game.corp.discard, director));
    assert_eq!(b.game.runner.points, 0);
}

// Legacy:291
#[test]
fn a_contract_signed_on_a_deleted_remote_cannot_pay_out_on_a_new_remote() {
    ruling!(
        [77],
        "A new remote cannot cash out a contract on a deleted remote"
    );
    let mut b = runner_board();
    let pad = install(&mut b, "pad_campaign", "new");
    let remote = site(&b, pad);
    let contract = hand(&mut b, "temujin_contract");
    begin_install(&mut b, contract);
    assign(&mut b, Some(&remote));
    attack(&mut b, &remote, &[Access("trash")]);
    assert_eq!(piece(&b, contract).credits, 16);
    let other = install(&mut b, "pad_campaign", "new");
    let next = site(&b, other);
    assert_ne!(remote, next);
    attack(&mut b, &next, &[]);
    assert_eq!(piece(&b, contract).credits, 16);
    assert!(installed(&b, contract));
}

// Legacy:304
#[test]
fn temple_clicks_are_usable_only_after_start_priority_and_never_during_discard() {
    ruling!(
        [54],
        "Temple clicks are available for actions after the start window, never during discard"
    );
    for early in [true, false] {
        let mut b = runner_board();
        let temple = put(&mut b, "temple_of_the_liberated_mind");
        edit(&mut b, temple).power = 1;
        b.game.runner.clicks = 0;
        if early {
            b.game.begin_turn(Runner).unwrap()
        } else {
            b.game.runner_state.extra_turns = 1;
            b.game.apply(Action::EndTurn).unwrap();
        }
        until(&mut b, &[Card(temple)], |b| {
            if done(b) {
                return true;
            }
            assert!(!b.game.actions().iter().any(|a| matches!(a, Action::Run(_))));
            false
        });
        assert_eq!(piece(&b, temple).power, 0);
        assert_eq!(b.game.active, Runner);
        assert_eq!(b.game.runner.clicks, if early { 5 } else { 4 });
    }
}
