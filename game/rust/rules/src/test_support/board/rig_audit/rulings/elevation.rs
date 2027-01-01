//! Resolution boundaries for movement, installation and declaration costs.
use super::*;

fn corp_trigger(b: &mut Board, uid: Uid, event: Event) {
    b.game.trigger(uid, event).unwrap();
    settle(b);
}

// Elevation:21
#[test]
fn moving_a_grid_then_installing_from_rd_allows_three_on_a_campaign_but_business_cannot_target_it()
{
    ruling!(the_holo_man);
    let mut b = fixture(Corp);
    let holo = live(&mut b, "the_holo_man", "hq");
    let campaign = live(&mut b, "nico_campaign", "new");
    let remote = site(&b, campaign);
    let ice = live(&mut b, "colossus", &remote);
    corp_trigger(&mut b, holo, Event::TurnStarted);
    assert!(choose_preferred(&b, &[Site("new")]).is_none());
    complete(&mut b, &[Site(&remote), Branch(true)]);
    assert_eq!(site(&b, holo), remote);
    b.game.this_turn.installed_hq = false;
    let from_deck = top(&mut b, "palisade");
    b.game.install_corp(from_deck, "hq".into(), 0).unwrap();
    settle(&mut b);
    assert!(!b.game.this_turn.installed_hq);
    ability(&mut b, holo);
    complete(&mut b, &[Card(campaign)]);
    assert_eq!(piece(&b, campaign).advancement, 3);
    b.game.runner.points = 3;
    edit(&mut b, ice).virus = 2;
    launch(&mut b, "business_as_usual");
    until(&mut b, &[Card(ice), Branch(true)], |b| {
        assert!(!b.game.actions().contains(&Action::Select(campaign)));
        done(b)
    });
    assert_eq!((piece(&b, ice).advancement, piece(&b, ice).virus), (1, 0));
}

// Elevation:46
#[test]
fn only_a_move_between_roots_advances_a_protecting_ice() {
    ruling!(isaac_liberdade);
    let mut b = fixture(Corp);
    let first = live(&mut b, "palisade", "hq");
    let second = live(&mut b, "palisade", "rd");
    let grid = live(&mut b, "isaac_liberdade", "hq");
    assert_eq!(piece(&b, first).advancement, 0);
    let moved = b.game.server_mut("hq").unwrap().root.pop().unwrap();
    b.game.server_mut("rd").unwrap().root.push(moved);
    corp_trigger(&mut b, grid, Event::UpgradeMoved);
    complete(&mut b, &[Card(second), Branch(true)]);
    assert_eq!(piece(&b, second).advancement, 1);
}

// Elevation:58
#[test]
fn threat_can_deny_two_clicks_with_active_policing() {
    ruling!(active_policing);
    let mut b = fixture(Corp);
    b.game.last_runner.trashed_corp = true;
    b.game.runner.points = 3;
    launch(&mut b, "active_policing");
    b.game.apply(Action::Answer(true)).unwrap();
    assert_eq!((b.game.next_clicks, b.game.corp.credits), (-2, 18));
}

// Elevation:66
#[test]
fn uniqueness_removes_the_old_ice_before_a_rez_can_request_a_derez() {
    ruling!(brasilia_government_grid);
    let mut b = fixture(Runner);
    let old = live(&mut b, "cloud_eater", "rd");
    live(&mut b, "brasilia_government_grid", "hq");
    let new = install(&mut b, "cloud_eater", "hq");
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    let before = strength(&b, new);
    b.game.rez(new, 0).unwrap();
    settle(&mut b);
    assert!(!b.game.actions().contains(&Action::Select(old)));
    assert!(has(&b.game.corp.discard, old));
    assert_eq!(strength(&b, new), before);
}

// Elevation:80
#[test]
fn bring_them_home_randomizes_the_return_order_without_asking_the_corp() {
    ruling!(bring_them_home);
    let mut orders = std::collections::BTreeSet::new();
    for offset in 0..16 {
        let mut b = fixture(Corp);
        b.game.last_runner.trashed_corp = true;
        hand(&mut b, "cleaver");
        hand(&mut b, "unity");
        for _ in 0..offset {
            b.game.random(2);
        }
        launch(&mut b, "bring_them_home");
        until(&mut b, &[], |b| {
            assert!(
                !b.game
                    .actions()
                    .iter()
                    .any(|a| matches!(a, Action::Select(_)))
            );
            done(b)
        });
        assert_eq!(b.game.runner.deck.len(), 2);
        orders.insert(b.game.runner.deck[0].id);
        if orders.len() == 2 {
            break;
        }
    }
    assert_eq!(orders.len(), 2);
}

#[test]
fn an_empty_grip_after_the_random_return_draws_once_including_the_paid_threat() {
    for (count, threat, draws, credits) in [
        (1, None, true, 20),
        (2, None, true, 20),
        (3, None, false, 20),
        (3, Some(false), false, 20),
        (3, Some(true), true, 18),
    ] {
        let mut b = fixture(Corp);
        b.game.last_runner.trashed_corp = true;
        grip(&mut b, "cleaver", count + 1); // One is lost to installation damage.
        let cell = rig(&mut b, "respirocytes");
        deck(&mut b, "sure_gamble", 3);
        assert_eq!(b.game.runner.hand.len(), count);
        assert_eq!(piece(&b, cell).power, 0);
        if threat.is_some() {
            b.game.runner.points = 3;
        }
        launch(&mut b, "bring_them_home");
        if let Some(pay) = threat {
            assert!(b.game.actions().contains(&Action::Answer(!pay)));
            step(&mut b, &[Answer(pay)]);
        }
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.hand.len(), 1);
        assert_eq!(b.game.runner.deck.len(), count + 2);
        assert_eq!(piece(&b, cell).power, i16::from(draws));
        assert_eq!(b.game.corp.credits, credits);
    }
}

// Elevation:96
#[test]
fn printed_zero_point_agendas_are_valid_without_tags_but_nonagendas_are_not() {
    ruling!(ip_enforcement_printed_points);
    let mut b = fixture(Corp);
    let mut nonagenda = copy(&mut b, "nightmare_archive");
    nonagenda.score_value = Some(-1);
    let archive = nonagenda.uid;
    b.game.add_to_score_area(nonagenda, Runner, false).unwrap();
    let zero = scored(&mut b, "domestic_sleepers", Runner);
    launch(&mut b, "ip_enforcement");
    until(&mut b, &[Card(zero), Number(0), Site("new")], |b| {
        assert!(!b.game.actions().contains(&Action::Select(archive)));
        done(b)
    });
    assert!(installed(&b, zero));
    assert!(has(&b.game.runner.scored, archive));
    assert_eq!(b.game.corp.credits, 20);
}

// Elevation:111
#[test]
fn corp_selects_two_of_the_three_matching_grip_cards() {
    ruling!(touch_ups);
    let mut b = fixture(Corp);
    install(&mut b, "offworld_office", "new");
    let a = hand(&mut b, "sure_gamble");
    let c = hand(&mut b, "moshing");
    let other = hand(&mut b, "overclock");
    launch(&mut b, "touch_ups");
    until(
        &mut b,
        &[
            Want::Select(a),
            Want::Select(c),
            Print("sure_gamble"),
            Print("moshing"),
        ],
        |b| {
            if b.game
                .actions()
                .iter()
                .any(|a| matches!(a, Action::Select(_)))
            {
                assert_eq!(b.game.side, Corp);
            }
            done(b)
        },
    );
    assert!(has(&b.game.runner.deck, a) && has(&b.game.runner.deck, c));
    assert!(has(&b.game.runner.hand, other));
}

// Elevation:125
#[test]
fn baz_installs_fransofia_after_rez_in_time_to_bypass_the_ice() {
    ruling!(fransofia_ward);
    let mut b = fixture(Runner);
    identity(&mut b, "barry_baz_wong_tri_maf_veteran");
    let ward = hand(&mut b, "fransofia_ward");
    install(&mut b, "palisade", "hq");
    complete(&mut b, &[]);
    b.run("hq");
    complete(&mut b, &[Kind("rez"), Card(ward), Branch(true)]);
    assert!(has(&b.game.runner.discard, ward));
    assert!(successful(&b, "hq"));
}

// Elevation:134
#[test]
fn illumination_rechecks_installed_credits_and_the_grip_between_installs() {
    ruling!(illumination);
    let mut b = fixture(Runner);
    let market = hand(&mut b, "open_market");
    let talut = hand(&mut b, "cybertrooper_talut");
    cast(&mut b, "illumination", &[Card(market), Card(talut)]);
    assert_eq!(piece(&b, market).credits, 5);
    assert!(installed(&b, talut));
    let lily = hand(&mut b, "lilypad");
    let wall = hand(&mut b, "cleaver");
    let gate = top(&mut b, "unity");
    cast(
        &mut b,
        "illumination",
        &[Card(lily), Card(wall), Card(gate), Branch(true)],
    );
    assert!([lily, wall, gate].iter().all(|&uid| installed(&b, uid)));
}

// Elevation:147
#[test]
fn ritual_counts_the_clicks_remaining_after_the_click_to_play() {
    ruling!(ritual);
    for n in [4, 1] {
        let mut b = fixture(Runner);
        deck(&mut b, "cleaver", 5);
        b.game.runner.clicks = n;
        cast(&mut b, "ritual", &[]);
        assert_eq!(b.game.runner.hand.len(), usize::from(n - 1));
    }
}

// Elevation:157
#[test]
fn tranquility_can_supply_the_next_card_while_top_down_is_still_installing() {
    ruling!(top_down_solutions);
    let mut b = fixture(Corp);
    let grid = live(&mut b, "tranquility_home_grid", "new");
    let remote = site(&b, grid);
    b.game.this_turn.installed_roots.clear();
    let ice = top(&mut b, "palisade");
    top(&mut b, "hedge_fund");
    let asset = top(&mut b, "nico_campaign");
    cast(
        &mut b,
        "top_down_solutions",
        &[
            Card(asset),
            Mode("draw"),
            Card(ice),
            Site(&remote),
            Branch(true),
        ],
    );
    assert!(installed(&b, ice));
    assert_eq!(site(&b, ice), remote);
}
