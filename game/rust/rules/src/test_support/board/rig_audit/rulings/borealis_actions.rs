//! Optional installation, additional accesses and priority.
use super::*;

// Borealis:227
#[test]
fn the_first_mark_success_ignores_prior_runs_and_the_mark_outlives_its_source() {
    ruling!(
        [630, 631, 632, 652, 653, 654],
        "Marks persist through uninstall and ignore successes before identification"
    );
    let mut b = fixture(Runner);
    put(&mut b, "virtuoso");
    let p = put(&mut b, "backstitching");
    assert!(b.game.runner_state.mark.is_none());
    b.run("rd");
    complete(&mut b, &[]);
    assert!(!b.game.runner_state.mark_success);
    for offset in 0..64 {
        let mut branch = b.reopen();
        for _ in 0..offset {
            branch.game.random(3);
        }
        launch(&mut branch, "carpe_diem");
        if branch.game.runner_state.mark.as_deref() != Some("rd") {
            continue;
        }
        b = branch;
        break;
    }
    complete(&mut b, &[Answer(true), Site("hq")]);
    assert_eq!(b.game.successful.servers(), ["rd", "rd"]);
    assert!(b.game.runner_state.mark_success);
    assert_eq!(b.game.breached.iter().filter(|s| *s == "hq").count(), 1);
    b.game.trash(p).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner_state.mark.as_deref(), Some("rd"));
}

// Borealis:277
#[test]
fn the_attacked_central_allows_cezve_to_pay_the_off_server_trash_cost() {
    ruling!(
        [637],
        "Cezve pays a remote trash cost during Pinhole on a central"
    );
    let mut b = fixture(Runner);
    let card = live(&mut b, "nico_campaign", "new");
    let bank = put(&mut b, "cezve");
    cast(&mut b, "pinhole_threading", &[Card(card), Access("trash")]);
    assert!(has(&b.game.corp.discard, card));
    assert_eq!(piece(&b, bank).credits, 0);
}

// Borealis:285
#[test]
fn a_rez_tag_passes_priority_to_the_corp_before_the_removal_resource() {
    ruling!(
        [656, 889],
        "No Free Lunch cannot interrupt Ping or take priority before B-1001"
    );
    let mut b = fixture(Runner);
    let lunch = put(&mut b, "no_free_lunch");
    let stop = live(&mut b, "b_1001", "new");
    let ice = install(&mut b, "ping", "hq");
    complete(&mut b, &[]);
    b.run("hq");
    until(&mut b, &[Kind("rez")], |b| b.game.runner.tags > 0);
    assert!(piece(&b, ice).rezzed);
    assert_eq!(b.game.side, Corp);
    super::super::ability(&mut b, stop);
    complete(&mut b, &[]);
    assert!(b.game.successful.is_empty());
    assert!(installed(&b, lunch));
}

// Borealis:303
#[test]
fn deep_dive_only_offers_a_single_extra_access_even_with_spare_clicks() {
    ruling!(
        [658],
        "Deep Dive offers one extra access even with clicks left"
    );
    let mut b = fixture(Runner);
    b.game.successful = ["hq".into(), "rd".into(), "archives".into()].into();
    b.game.runner.clicks = 4;
    deck(&mut b, "offworld_office", 8);
    cast(
        &mut b,
        "deep_dive",
        &[Print("offworld_office"), Access("steal")],
    );
    assert_eq!(b.game.runner.scored.len(), 2);
    assert_eq!(b.game.corp.deck.len(), 6);
    assert_eq!(b.game.runner.clicks, 2);
}

// Borealis:312
#[test]
fn charge_and_income_follow_two_passes_even_after_the_unrezzed_ice_leaves_play() {
    ruling!(
        [659, 660, 661, 662],
        "Into the Depths counts repeated passes including unrezzed and later removed ice"
    );
    let mut b = fixture(Runner);
    let program = put(&mut b, "hyperbaric");
    edit(&mut b, program).power = 2;
    let grid = live(&mut b, "letheia_nisei", "hq");
    let ice = install(&mut b, "palisade", "hq");
    let event = launch(&mut b, "into_the_depths");
    for _ in 0..56 {
        if done(&b) {
            break;
        }
        if b.game.run.as_ref().is_some_and(|r| r.passed >= 2) && installed(&b, ice) {
            b.game.trash(ice).unwrap();
            settle(&mut b);
            continue;
        }
        let corp = b.game.side == Corp;
        let bid = i16::from(corp);
        let charge = Action::Runner(Pick::Mode(runner::Mode::Charge));
        if b.game.actions().contains(&charge) {
            exact(&mut b, charge);
            continue;
        }
        step(
            &mut b,
            &[
                Site("hq"),
                Card(grid),
                Mode("charge"),
                Want::Select(program),
                Mode("credits"),
                Number(bid),
                Branch(corp),
            ],
        );
    }
    assert!(has(&b.game.corp.discard, ice));
    assert_eq!(piece(&b, program).power, 3);
    assert_eq!(
        b.game.runner.credits,
        24 - piece(&b, event).id.card().cost.unwrap()
    );
}

// Borealis:334
#[test]
fn charging_requires_an_existing_power_counter_and_the_room_remains_usable_before_discard() {
    ruling!(
        [663, 664, 665, 668, 669, 771],
        "Charge after install requires an existing counter and permits multiple counters"
    );
    let mut b = fixture(Runner);
    b.game.runner.clicks = 5;
    let power = hand(&mut b, "hyperbaric");
    cast(&mut b, "rigging_up", &[Card(power), Answer(true)]);
    assert_eq!(piece(&b, power).power, 2);
    let breaker = hand(&mut b, "cleaver");
    cast(&mut b, "rigging_up", &[Card(breaker), Answer(true)]);
    assert_eq!(piece(&b, breaker).power, 0);
    let room = put(&mut b, "stoneship_chart_room");
    exact(
        &mut b,
        Action::Ability {
            uid: room,
            index: 1,
        },
    );
    complete(&mut b, &[Card(power)]);
    assert_eq!(piece(&b, power).power, 3);
    put(&mut b, "daeg_first_net_cat");
    runner::notify(&mut b.game, Event::Stolen).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(power), Answer(true)]);
    assert_eq!(piece(&b, power).power, 4);
    let second = put(&mut b, "stoneship_chart_room");
    grip(&mut b, "sure_gamble", 5);
    deck(&mut b, "cleaver", 2);
    b.game.runner.clicks = 0;
    b.game.after_action().unwrap();
    settle(&mut b);
    exact(
        &mut b,
        Action::Ability {
            uid: second,
            index: 0,
        },
    );
    assert_eq!(b.game.runner.hand.len(), 7);
}

// Borealis:365
#[test]
fn mitosis_allows_zero_installs_and_rechecks_teia_before_the_second_card() {
    ruling!(
        [690, 691, 692, 947],
        "Mitosis permits zero installs and respects A Teia between instructions"
    );
    for teia in [true, false] {
        let mut b = fixture(Corp);
        if teia {
            identity(&mut b, "a_teia_ip_recovery");
        }
        b.game.corp.clicks = 6;
        let event = hand(&mut b, "mitosis");
        assert!(playable(&b, event));
        let cards = [0; 3].map(|_| hand(&mut b, "nico_campaign"));
        play(&mut b, event);
        complete(&mut b, &[Answer(false)]);
        assert!(cards.iter().all(|uid| has(&b.game.corp.hand, *uid)));
        cast(
            &mut b,
            "mitosis",
            &[Print("nico_campaign"), Site("new"), Answer(true)],
        );
        let installed = cards
            .into_iter()
            .filter(|uid| installed(&b, *uid))
            .collect::<Vec<_>>();
        assert_eq!(installed.len(), 2);
        assert_ne!(site(&b, installed[0]), site(&b, installed[1]));
        let advanced = installed
            .iter()
            .copied()
            .filter(|uid| piece(&b, *uid).advancement == 2)
            .collect::<Vec<_>>();
        assert_eq!(advanced.len(), if teia { 1 } else { 2 });
        let card = advanced[0];
        assert!(b.game.rez(card, 0).is_err());
        assert!(!piece(&b, card).rezzed);
        b.game.begin_turn(Runner).unwrap();
        b.game.rez(card, 0).unwrap();
        assert!(piece(&b, card).rezzed);
    }
}
