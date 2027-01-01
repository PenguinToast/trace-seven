use super::*;
use trace7_cards::behavior::Damage::{Core, Meat, Net};

#[test]
fn maxx_mills_two_then_draws_and_only_noncore_damage_triggers_ive_had_worse() {
    for kind in [Meat, Net, Core] {
        let mut g = game("maxx_maximum_punk_rock");
        let uid = g.runner.identity.uid;
        for i in [1, 2] {
            g.runner.deck[i].id = id("ive_had_worse").unwrap();
        }
        let (missed, drawn) = (g.runner.deck[1].uid, g.runner.deck[2].uid);
        started(&mut g);
        settle(&mut g);
        assert!(has(&g.runner.hand, drawn));
        assert!(has(&g.runner.discard, missed));
        g.damage_from(uid, 1, kind).unwrap();
        settle(&mut g);
        assert_eq!(g.runner.hand.len(), if kind == Core { 0 } else { 3 });
    }
}

#[test]
fn valencia_enables_journalism_protesters_shrink_hq_and_vigil_draws() {
    let mut g = opening("valencia_estevez_the_angel_of_cayambe");
    let news = add(&mut g, "investigative_journalism");
    let mut before = g.clone();
    back_to_runner(&mut before);
    assert!(
        !before
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==news))
    );
    g.apply(Action::Keep).unwrap();
    assert_eq!(g.bad_pub, 1);
    back_to_runner(&mut g);
    g.runner.clicks = 4;
    g.runner.credits = 30;
    g.runner.hand.retain(|p| p.uid == news);
    runner::install_free(&mut g, news).unwrap();
    settle(&mut g);
    activate(&mut g, news);
    settle(&mut g);
    assert!(has(&g.runner.discard, news));
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.bad_pub, 2);
    g.runner.clicks = 1;
    cast(&mut g, "itinerant_protesters");
    settle(&mut g);
    assert_eq!(g.hand_limit(Corp), 3);
    rig(&mut g, "vigil");
    g.corp.hand.truncate(3);
    assert_eq!(g.corp.hand.len(), 3);
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn showing_off_reverses_access_order_kim_trashes_only_one_and_human_first_pays() {
    let mut g = game("edward_kim_humanitys_hammer");
    rig(&mut g, "r_d_interface");
    rig(&mut g, "human_first");
    let mut bottom = g.corp.deck.iter().rev();
    let last = bottom.next().unwrap().uid;
    let second = bottom.next().unwrap().uid;
    cast(&mut g, "showing_off");
    pass(&mut g);
    assert!(has(&g.corp.discard, last));
    assert!(has(&g.corp.deck, second));
    let before = g.runner.credits;
    add(&mut g, "hostile_takeover");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| yes(m));
    assert_eq!(g.runner.credits, before + 1);
}

#[test]
fn day_job_costs_four_clicks_and_wanton_destruction_spends_three_instead_of_breaching() {
    let mut g = setup();
    for _ in 0..4 {
        add(&mut g, "hedge_fund");
    }
    let job = add(&mut g, "day_job");
    assert_eq!(g.play_clicks(piece(&g, job).id), 4);
    g.runner.clicks = 5;
    cast(&mut g, "wanton_destruction");
    drive(&mut g, done, |g, m| amount(g, m, 3));
    assert_eq!(g.corp.hand.len(), 1);
    assert_eq!(g.runner.clicks, 1);
    assert!(!g.this_turn.breached.iter().any(|s| s == "hq"));
}

#[test]
fn each_cutlery_trashes_matching_ice_and_fuels_one_gravedigger_mill() {
    for (event, ice) in [
        ("knifed", "ice_wall"),
        ("forked", "rototurret"),
        ("spooned", "enigma"),
    ] {
        let mut g = setup();
        let eater = rig(&mut g, "eater");
        let dig = rig(&mut g, "gravedigger");
        let wall = rez(&mut g, ice, "hq");
        cast(&mut g, event);
        drive(&mut g, done, |_, m| {
            central(m, "hq").or_else(|| fully(m, eater))
        });
        assert!(has(&g.corp.discard, wall));
        assert_eq!(piece(&g, dig).virus, 1);
        let top = g.corp.deck[0].uid;
        activate(&mut g, dig);
        settle(&mut g);
        assert!(has(&g.corp.discard, top));
        assert_eq!(piece(&g, dig).virus, 0);
    }
}

#[test]
fn progenitor_saves_one_shared_virus_for_cache_and_data_folding_uses_available_memory() {
    let mut g = setup();
    let parent = rig(&mut g, "progenitor");
    let hive = add(&mut g, "hivemind");
    install_on(&mut g, hive, parent);
    assert_eq!(piece(&g, hive).host, Some(parent));
    rig(&mut g, "memstrips");
    let cache = rig(&mut g, "cache");
    let darwin = rig(&mut g, "darwin");
    let nursery = rig(&mut g, "virus_breeding_ground");
    rig(&mut g, "data_folding");
    let before = g.runner.credits;
    started(&mut g);
    play(&mut g, |_, m| skip(m));
    assert_eq!(g.runner.credits, before + 1);
    let used = [cache, darwin, parent]
        .iter()
        .map(|uid| piece(&g, *uid).id.card().memory.unwrap())
        .sum::<i16>();
    assert_eq!(runner::unused_memory(&g), 7 - used);
    activate(&mut g, nursery);
    play(&mut g, |g, m| target(g, m, hive));
    assert_eq!(run::strength(&g, darwin), Some(2));
    activate(&mut g, cache);
    play(&mut g, |g, m| target(g, m, hive));
    assert_eq!(piece(&g, hive).virus, 1);
    assert_eq!(piece(&g, cache).virus, 3);
    g.purge().unwrap();
    settle(&mut g);
    assert_eq!(piece(&g, hive).virus, 1);
    assert_eq!(piece(&g, cache).virus, 0);
    activate(&mut g, cache);
    settle(&mut g);
    assert_eq!(run::strength(&g, darwin), Some(0));
    assert_eq!(g.runner.credits, before + 3);
}

#[test]
fn archives_interface_removes_one_copy_before_uninstall_returns_the_hardware() {
    let mut g = setup();
    let hw = rig(&mut g, "archives_interface");
    let targets = [discard(&mut g, "hedge_fund"), discard(&mut g, "hedge_fund")];
    approach(&mut g, "archives");
    drive(&mut g, done, |_, m| yes(m));
    assert_eq!(
        targets
            .into_iter()
            .filter(|p| has(&g.corp.removed, *p))
            .count(),
        1
    );
    cast(&mut g, "uninstall");
    play(&mut g, |g, m| target(g, m, hw));
    assert!(has(&g.runner.hand, hw));
}

#[test]
fn qianju_protection_survives_trash_and_stim_dealer_cycles_before_amped_up() {
    let mut g = setup();
    let hw = rig(&mut g, "qianju_pt");
    let bot = rig(&mut g, "chop_bot_3000");
    started(&mut g);
    play(&mut g, |g, m| target(g, m, hw).or_else(|| yes(m)));
    assert!(has(&g.runner.discard, hw));
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.hand.len(), 1);
    g.serial += 1;
    g.tag(1).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.tags, 0);
    g.tag(1).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.tags, 1);
    g.trash(bot).unwrap();
    settle(&mut g);
    let stim = rig(&mut g, "stim_dealer");
    rig(&mut g, "sacrificial_clone");
    for _ in 0..3 {
        started(&mut g);
        play(&mut g, |_, m| skip(m));
    }
    assert_eq!(g.runner.clicks, 5);
    assert_eq!(piece(&g, stim).power, 0);
    add(&mut g, "sure_gamble");
    g.runner.clicks += 1;
    cast(&mut g, "amped_up");
    play(&mut g, |_, m| skip(m));
    assert_eq!(g.runner.core, 2);
    assert_eq!(g.runner.clicks, 8);
}
