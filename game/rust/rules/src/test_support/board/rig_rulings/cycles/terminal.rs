use super::super::super::ice_rows::restore;
use super::*;

#[test]
fn ayla_keeps_the_same_four_cards_across_restore_and_mulligan_then_takes_one() {
    ruling!(
        [205],
        "Ayla sets aside cards privately before the opening hand and keeps them through a mulligan"
    );
    let g = fresh("ayla_bios_rahim_simulant_specialist");
    assert!(g.runner.hand.is_empty());
    let hosted = |g: &Game| {
        g.hosted
            .iter()
            .filter(|p| p.host == Some(g.runner.identity.uid))
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    };
    let pool = hosted(&g);
    assert_eq!(pool.len(), 6);
    for mut g in [restore(&g), g] {
        for p in [pool[1], pool[3]] {
            g.apply(target(&g, &g.actions(), p).unwrap()).unwrap();
        }
        let aside = [pool[0], pool[2], pool[4], pool[5]];
        assert_eq!(hosted(&g), aside);
        assert_eq!(g.runner.hand.len(), 5);
        g.apply(Action::Keep).unwrap();
        g.apply(Action::Mulligan).unwrap();
        assert_eq!(hosted(&g), aside);
        assert_eq!(g.runner.hand.len(), 5);
        back_to_runner(&mut g);
        g.runner.clicks = 4;
        let me = g.runner.identity.uid;
        activate(&mut g, me);
        play(&mut g, |g, m| target(g, m, aside[0]));
        assert!(has(&g.runner.hand, aside[0]));
        assert_eq!(hosted(&g), aside[1..]);
    }
}

#[test]
fn steve_exiles_one_copy_and_returns_the_other_after_polyhistor_draws() {
    let mut g = game("steve_cambridge_master_grifter");
    rig(&mut g, "polyhistor");
    let a = discard(&mut g, "sure_gamble");
    let b = discard(&mut g, "corroder");
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        targets(g, m, &[a, b]).or_else(|| yes(m))
    });
    assert!(has(&g.runner.removed, a));
    assert!(has(&g.runner.hand, b));
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(g.corp.hand.len(), 1);
}

#[test]
fn careful_planning_locks_one_asset_hack_derezzes_and_syn_attack_forces_draw_or_discard() {
    let mut g = setup();
    g.runner.clicks = 10;
    let asset = put(&mut g, "pad_campaign", "new");
    cast(&mut g, "careful_planning");
    play(&mut g, |g, m| target(g, m, asset));
    assert!(g.discounted_rez_cost(piece(&g, asset), 0).is_none());
    let wall = rez(&mut g, "ice_wall", "rd");
    cast(&mut g, "brute_force_hack");
    play(&mut g, |g, m| {
        target(g, m, wall)
            .or_else(|| prefer(m, Action::Bid(1)))
            .or_else(|| amount(g, m, 1))
    });
    assert!(!piece(&g, wall).rezzed);
    let pair = [add(&mut g, "hedge_fund"), add(&mut g, "hedge_fund")];
    cast(&mut g, "syn_attack");
    play(&mut g, |g, m| targets(g, m, &pair).or_else(|| skip(m)));
    assert!(g.corp.hand.is_empty());
    cast(&mut g, "syn_attack");
    settle(&mut g);
    assert_eq!(g.corp.hand.len(), 4);
}

#[test]
fn spear_phishing_and_charlatan_both_get_past_ice_but_only_charlatan_pays() {
    let mut g = setup();
    rez(&mut g, "ice_wall", "hq");
    cast(&mut g, "spear_phishing");
    drive(&mut g, done, |_, m| central(m, "hq"));
    let c = rig(&mut g, "charlatan");
    let before = g.runner.credits;
    activate(&mut g, c);
    drive(&mut g, done, |_, m| central(m, "hq").or_else(|| yes(m)));
    assert_eq!(
        g.successful
            .servers()
            .iter()
            .filter(|s| s.as_str() == "hq")
            .count(),
        2
    );
    assert_eq!(g.runner.credits, before - 1);
}

fn maxwell() -> (Game, Uid, Uid) {
    let mut g = setup();
    let m = rig(&mut g, "maxwell_james");
    put(&mut g, "pad_campaign", "new");
    let site = g.servers.last().unwrap().id.clone();
    let t = rez(&mut g, "ice_wall", &site);
    (g, m, t)
}

#[test]
fn maxwell_derezzes_remote_ice_after_a_successful_hq_run() {
    let (mut g, m, t) = maxwell();
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.phase == Phase::Response && g.run.is_none(),
        |_, _| None,
    );
    activate(&mut g, m);
    play(&mut g, |g, m| target(g, m, t));
    assert!(!piece(&g, t).rezzed);
}

#[test]
fn dhegdheer_discounts_and_hosts_without_using_memory_for_deep_data_mining() {
    ruling!(
        [208],
        "Dhegdheer saves credits and MU, Egret adds all classes, and unused MU adds R&D accesses"
    );
    let mut g = setup();
    let t = rez(&mut g, "ice_wall", "hq");
    let egret = add(&mut g, "egret");
    install_on(&mut g, egret, t);
    for subtype in ["sentry", "code gate"] {
        assert!(g.ice_has_type(piece(&g, t), subtype));
    }
    let h = rig(&mut g, "dhegdheer");
    let b = add(&mut g, "corroder");
    let used = runner::memory(&g);
    install(&mut g, b);
    play(&mut g, |g, m| target(g, m, h));
    assert_eq!(piece(&g, b).host, Some(h));
    assert_eq!(runner::memory(&g), used);
    assert_eq!(g.runner.credits, 29);
    rig(&mut g, "llds_memory_diamond");
    assert_eq!(g.hand_limit(Runner), 6);
    g.corp.deck[1].id = id("project_atlas").unwrap();
    cast(&mut g, "deep_data_mining");
    drive(&mut g, done, |_, m| yes(m));
    assert_eq!(g.runner.points, 2);
}

#[test]
fn levy_advanced_research_lab_keeps_corroder_and_orders_three_remaining_cards() {
    let mut g = setup();
    let lab = rig(&mut g, "levy_advanced_research_lab");
    let [a, b, c, q] = stack(
        &mut g,
        ["process_automation", "ubax", "corroder", "sure_gamble"],
    );
    activate(&mut g, lab);
    play(&mut g, |g, m| targets(g, m, &[c, b, q, a]));
    assert!(has(&g.runner.hand, c));
    let end = g.runner.deck.len();
    assert_eq!(
        g.runner.deck[end - 3..]
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [b, q, a]
    );
}

#[test]
fn officer_frank_requires_meat_damage_and_dean_lister_tracks_grip_changes() {
    let mut g = setup();
    let f = rig(&mut g, "officer_frank");
    let d = rig(&mut g, "dean_lister");
    let b = rig(&mut g, "corroder");
    ready(&mut g);
    assert!(ability(&g, f).is_none());
    add(&mut g, "hedge_fund");
    add(&mut g, "hedge_fund");
    add(&mut g, "sure_gamble");
    g.damage_from(g.corp.identity.uid, 1, trace7_cards::behavior::Damage::Meat)
        .unwrap();
    settle(&mut g);
    activate(&mut g, f);
    settle(&mut g);
    assert!(g.corp.hand.is_empty());
    approach(&mut g, "hq");
    activate(&mut g, d);
    play(&mut g, |g, m| target(g, m, b));
    g.draw(Runner, 3).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, b), Some(5));
}

fn shadow_net(g: &mut Game, print: &str) -> (Uid, Uid, Uid) {
    let s = rig(g, "the_shadow_net");
    let atlas = stolen(g, "project_atlas");
    let event = discard(g, print);
    (s, atlas, event)
}

#[test]
fn shadow_net_forfeits_an_agenda_to_play_sure_gamble_without_funds() {
    let mut g = setup();
    let (s, atlas, e) = shadow_net(&mut g, "sure_gamble");
    g.runner.credits = 0;
    activate(&mut g, s);
    play(&mut g, |g, m| targets(g, m, &[atlas, e]));
    assert_eq!(g.runner.credits, 9);
    assert_eq!(g.runner.points, 0);
}

// The additional trash payment is waived. The replay still resolves its
// follow-up, even when there was never an installed card to pay with.
fn replay_without_trash(g: &mut Game, print: &str, target_uid: Uid) {
    let (net, atlas, event) = shadow_net(g, print);
    activate(g, net);
    drive(
        g,
        |g| target(g, &g.actions(), event).is_some(),
        |g, menu| target(g, menu, atlas),
    );
    assert_eq!(g.runner.points, 0);
    *g = restore(g);
    let replay = target(g, &g.actions(), event).unwrap();
    g.apply(replay.clone()).unwrap();
    let mut resumed = restore(g);
    assert!(resumed.apply(replay).is_err());
    assert!(has(&resumed.runner.resolving, event));
    let select = target(&resumed, &resumed.actions(), target_uid).unwrap();
    resumed.apply(select).unwrap();
    settle(&mut resumed);
    assert!(has(&resumed.runner.discard, event));
    assert_eq!(resumed.runner.points, 0);
    assert_eq!(resumed.runner.credits, 0);
    *g = resumed;
}

#[test]
fn waived_trade_in_can_search_without_trashing_hardware_or_gaining_credits() {
    let mut g = setup();
    g.runner.credits = 0;
    let hardware = top(&mut g, "akamatsu_mem_chip");
    replay_without_trash(&mut g, "trade_in", hardware);
    assert!(has(&g.runner.hand, hardware));
}

#[test]
fn waived_scavenge_still_pays_the_programs_full_install_price() {
    let mut g = setup();
    let program = discard(&mut g, "corroder");
    let other = add(&mut g, "cleaver");
    g.runner.credits = piece(&g, program).id.card().cost.unwrap();
    replay_without_trash(&mut g, "scavenge", program);
    assert!(has(&g.rig, program));
    assert!(has(&g.runner.hand, other));
}

#[test]
fn ubax_and_laguna_add_a_card_each_before_process_automation_draws() {
    let mut g = setup();
    rig(&mut g, "ubax");
    rig(&mut g, "laguna_velasco_district");
    let e = add(&mut g, "process_automation");
    let before = g.runner.hand.len();
    started(&mut g);
    settle(&mut g);
    ready(&mut g);
    g.apply(Action::Draw).unwrap();
    settle(&mut g);
    use_event(&mut g, e);
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), before + 3);
}

#[test]
fn clicking_to_draw_closes_maxwells_post_run_window() {
    let (mut g, m, _) = maxwell();
    ready(&mut g);
    g.apply(Action::Run("hq".into())).unwrap();
    drive(
        &mut g,
        |g| g.phase == Phase::Response && g.run.is_none(),
        |_, _| None,
    );
    assert!(ability(&g, m).is_some());
    let mut split = restore(&g);
    pass(&mut split);
    assert!(ability(&split, m).is_none());
    assert!(g.can_combine());
    g.combine().unwrap();
    assert!(ability(&g, m).is_some());
    g.apply(Action::Draw).unwrap();
    settle(&mut g);
    ready(&mut g);
    assert!(ability(&g, m).is_none());
}

#[test]
fn shadow_net_waives_a_variable_credit_cost_by_fixing_x_at_zero() {
    let mut g = setup();
    let (s, atlas, e) = shadow_net(&mut g, "brute_force_hack");
    let wall = rez(&mut g, "ice_wall", "rd");
    g.runner.clicks = 1;
    activate(&mut g, s);
    play(&mut g, |g, m| {
        targets(g, m, &[atlas, e]).or_else(|| amount(g, m, 1))
    });
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.runner.credits, 30);
    assert!(piece(&g, wall).rezzed);
}
