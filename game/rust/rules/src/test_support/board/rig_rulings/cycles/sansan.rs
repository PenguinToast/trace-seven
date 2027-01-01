use super::*;

#[test]
fn clot_blocks_a_traffic_jam_agenda_until_purge() {
    let mut g = setup();
    let clot = rig(&mut g, "clot");
    scored(&mut g, "hostile_takeover");
    cast(&mut g, "traffic_jam");
    settle(&mut g);
    let a = put(&mut g, "hostile_takeover", "new");
    g.piece_mut(a).unwrap().advancement = 3;
    assert_eq!(g.requirement(piece(&g, a)), 3);
    assert!(!g.may_score_installed(piece(&g, a)));
    g.purge().unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, clot));
    assert!(g.may_score_installed(piece(&g, a)));
}

#[test]
fn paige_and_hayley_chain_connections_through_the_apartment_and_drug_dealer() {
    let mut g = setup();
    let apartment = rig(&mut g, "off_campus_apartment");
    g.runner_state.installed_resource = None;
    g.runner.identity.id = id("hayley_kaplan_universal_scholar").unwrap();
    let p = add(&mut g, "paige_piper");
    let copy = top(&mut g, "paige_piper");
    let dealer = add(&mut g, "drug_dealer");
    cast(&mut g, "career_fair");
    play(&mut g, |g, m| {
        targets(g, m, &[p, apartment, dealer])
            .or_else(|| amount(g, m, 1))
            .or_else(|| yes(m))
    });
    assert!(has(&g.runner.discard, copy));
    for card in [dealer, p] {
        assert_eq!(piece(&g, card).host, Some(apartment));
    }
    assert_eq!(g.runner.hand.len(), 2);
    let before = g.runner.credits;
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.credits, before - 1);
    g.active = Corp;
    g.side = Corp;
    runner::notify(&mut g, Event::OpponentTurnStarted).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 3);
}

#[test]
fn gene_conditioning_repeats_only_the_second_click_loss_draw_and_damage_trigger() {
    let mut g = setup();
    for p in [
        "gene_conditioning_shoppe",
        "symmetrical_visage",
        "synthetic_blood",
        "beach_party",
        "adjusted_chronotype",
        "enhanced_vision",
    ] {
        rig(&mut g, p);
    }
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.clicks, 4);
    for _ in 0..2 {
        g.lose_clicks(Runner, 1).unwrap();
        settle(&mut g);
    }
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.hand_limit(Runner), 10);
    for _ in 0..3 {
        ready(&mut g);
        g.apply(Action::Draw).unwrap();
        settle(&mut g);
    }
    assert_eq!(g.runner.credits, 32);
    assert_eq!(g.runner.clicks, 0);
    for _ in 0..3 {
        g.damage(1, trace7_cards::behavior::Damage::Net).unwrap();
        settle(&mut g);
    }
    assert_eq!(g.runner.hand.len(), 2);
    add(&mut g, "hedge_fund");
    approach(&mut g, "archives");
    pass(&mut g);
}

#[test]
fn chrome_parlor_prevents_install_damage_and_net_ready_eyes_pump_expires() {
    let mut g = setup();
    for p in ["chrome_parlor", "brain_cage", "skulljack", "net_ready_eyes"] {
        rig(&mut g, p);
    }
    let sword = rig(&mut g, "corroder");
    let base = run::strength(&g, sword).unwrap();
    assert_eq!(g.hand_limit(Runner), 8);
    let pad = put(&mut g, "pad_campaign", "new");
    assert_eq!(
        g.trash_cost(piece(&g, pad)),
        Some(piece(&g, pad).id.card().trash.unwrap() - 1)
    );
    let mut peak = 0;
    approach(&mut g, "rd");
    drive(&mut g, done, |g, m| {
        peak = peak.max(run::strength(g, sword).unwrap());
        target(g, m, sword)
    });
    assert_eq!(peak, base + 1);
    assert_eq!(run::strength(&g, sword), Some(base));
}

#[test]
fn titanium_ribs_selects_both_cards_before_ive_had_worse_draws() {
    let mut g = setup();
    let a = add(&mut g, "ive_had_worse");
    let b = add(&mut g, "sure_gamble");
    let c = add(&mut g, "sure_gamble");
    let ribs = add(&mut g, "titanium_ribs");
    runner::install_free(&mut g, ribs).unwrap();
    play(&mut g, |g, m| targets(g, m, &[a, b]));
    assert!(has(&g.runner.discard, a) && has(&g.runner.discard, b));
    assert!(has(&g.runner.hand, c));
    assert_eq!(g.runner.hand.len(), 4);
}

#[test]
fn hacktivist_needs_a_card_to_rez_and_ddos_blocks_the_outermost_ice() {
    let mut g = setup();
    cast(&mut g, "hacktivist_meeting");
    settle(&mut g);
    let pad = put(&mut g, "pad_campaign", "new");
    let mut options = vec![];
    g.rez_options(&mut options, None);
    assert!(
        !options
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==pad))
    );
    assert!(!piece(&g, pad).rezzed);
    let cost = add(&mut g, "hedge_fund");
    g.begin_rez(pad, 2).unwrap();
    settle(&mut g);
    assert!(piece(&g, pad).rezzed);
    assert!(has(&g.corp.discard, cost));
    let ddos = rig(&mut g, "ddos");
    activate(&mut g, ddos);
    settle(&mut g);
    let t = put(&mut g, "ice_wall", "hq");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| {
        assert!(!m.iter().any(|a| matches!(a,Action::Rez{uid,..} if *uid==t)));
        None
    });
}

#[test]
fn comet_plays_game_day_then_the_library_returns_and_reinstalls_for_free() {
    let mut g = setup();
    let tutor = rig(&mut g, "tyson_observatory");
    let comet = top(&mut g, "comet");
    activate(&mut g, tutor);
    play(&mut g, |g, m| target(g, m, comet));
    runner::install_free(&mut g, comet).unwrap();
    settle(&mut g);
    let day = add(&mut g, "game_day");
    cast(&mut g, "sure_gamble");
    play(&mut g, |g, m| target(g, m, day).or_else(|| yes(m)));
    assert!(has(&g.runner.discard, day));
    assert_eq!(g.runner.hand.len(), 5);
    g.runner.clicks = 3;
    let lib = rig(&mut g, "london_library");
    let sword = add(&mut g, "corroder");
    let before = g.runner.credits;
    activate(&mut g, lib);
    play(&mut g, |g, m| target(g, m, sword));
    assert_eq!(piece(&g, sword).host, Some(lib));
    assert_eq!(g.runner.credits, before);
    ready(&mut g);
    g.apply(Action::Ability { uid: lib, index: 1 }).unwrap();
    play(&mut g, |g, m| target(g, m, sword));
    assert!(has(&g.runner.hand, sword));
    activate(&mut g, lib);
    play(&mut g, |g, m| target(g, m, sword));
    runner::notify(&mut g, Event::DiscardEnded).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, sword));
}

#[test]
fn fisk_draws_once_when_analog_dreamers_replace_the_breach() {
    let mut g = game("laramy_fisk_savvy_investor");
    cast(&mut g, "fisk_investment_seminar");
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 3);
    assert_eq!(g.corp.hand.len(), 3);
    let d = rig(&mut g, "analog_dreamers");
    let t = put(&mut g, "pad_campaign", "new");
    activate(&mut g, d);
    drive(&mut g, done, |g, m| {
        target(g, m, t)
            .filter(|a| !matches!(a, Action::Rez { .. }))
            .or_else(|| yes(m))
    });
    assert!(has(&g.corp.deck, t));
    assert_eq!(g.corp.hand.len(), 4);
    assert!(!g.this_turn.breached.iter().any(|s| s == "rd"));
}

#[test]
fn street_peddler_hides_then_installs_one_card_and_geist_draws() {
    let mut g = game("armand_geist_walker_tech_lord");
    let t = top(&mut g, "akamatsu_mem_chip");
    let p = rig(&mut g, "street_peddler");
    let rest = g
        .hosted
        .iter()
        .filter(|c| c.host == Some(p) && c.uid != t)
        .map(|c| c.uid)
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 2);
    assert!(!piece(&g, t).faceup);
    activate(&mut g, p);
    play(&mut g, |g, m| target(g, m, t));
    assert!(rest.iter().all(|uid| has(&g.runner.discard, *uid)));
    assert!(has(&g.rig, t));
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.credits, 30);
}

#[test]
fn drive_by_trashes_a_pad_then_immolation_trashes_the_matching_installed_copy() {
    let mut g = setup();
    let pad = put(&mut g, "pad_campaign", "new");
    cast(&mut g, "drive_by");
    play(&mut g, |g, m| target(g, m, pad));
    assert!(has(&g.corp.discard, pad));
    let wall = rez(&mut g, "ice_wall", "hq");
    let copy = discard(&mut g, "ice_wall");
    cast(&mut g, "immolation_script");
    drive(&mut g, done, |g, m| target(g, m, wall));
    assert!(has(&g.corp.discard, wall) && has(&g.corp.discard, copy));
}

#[test]
fn dorm_prevents_the_run_tag_then_forger_prevents_and_removes_one_tag() {
    let mut g = setup();
    let dorm = rig(&mut g, "dorm_computer");
    rez(&mut g, "vasilisa", "hq");
    activate(&mut g, dorm);
    drive(&mut g, done, |_, m| {
        central(m, "hq").or_else(|| prefer(m, Encounter(Choice::TakeTags(1))))
    });
    assert_eq!(g.runner.tags, 0);
    assert_eq!(piece(&g, dorm).power, 3);
    let f = rig(&mut g, "forger");
    g.tag(2).unwrap();
    play(&mut g, |_, m| yes(m));
    assert!(has(&g.runner.discard, f));
    assert_eq!(g.runner.tags, 1);
    let other = rig(&mut g, "forger");
    activate(&mut g, other);
    settle(&mut g);
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn muertos_rezzes_on_trash_or_return_and_draws_only_for_its_ability() {
    let mut g = setup();
    let wall = rez(&mut g, "ice_wall", "hq");
    let p = rig(&mut g, "muertos_gang_member");
    assert!(!piece(&g, wall).rezzed);
    activate(&mut g, p);
    play(&mut g, |g, m| target(g, m, wall));
    assert!(piece(&g, wall).rezzed);
    assert_eq!(g.runner.hand.len(), 1);
    let q = rig(&mut g, "muertos_gang_member");
    g.return_to_hand(q).unwrap();
    play(&mut g, |g, m| target(g, m, wall));
    assert!(piece(&g, wall).rezzed);
}

#[test]
fn critic_scores_without_stealing_then_turntable_preserves_the_swapped_counter_total() {
    let mut g = setup();
    let p = rig(&mut g, "film_critic");
    let a = add(&mut g, "hostile_takeover");
    let payout = cast(&mut g, "power_to_the_people");
    settle(&mut g);
    let before = g.runner.credits;
    approach(&mut g, "hq");
    // Collect the credits before hosting ends this access.
    drive(&mut g, done, |_, m| {
        prefer(m, Action::Runner(runner::Choice::Order(payout))).or_else(|| yes(m))
    });
    assert_eq!(piece(&g, a).host, Some(p));
    assert!(!g.this_turn.stole);
    assert_eq!(g.runner.credits, before + 7);
    activate(&mut g, p);
    settle(&mut g);
    assert!(has(&g.runner.scored, a));
    let t = rig(&mut g, "turntable");
    let b = add(&mut g, "hostile_takeover");
    let q = scored(&mut g, "project_atlas");
    g.piece_mut(q).unwrap().agenda = 2;
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        target(g, m, q)
            .filter(|a| !matches!(a, Action::Ability { .. }))
            .or_else(|| target(g, m, t))
            .or_else(|| skip(m))
    });
    assert!(has(&g.runner.scored, q));
    assert!(has(&g.corp.scored, b));
    assert_eq!(piece(&g, q).agenda, 2);
}

#[test]
fn spoilers_mills_and_gang_sign_breaches_while_fan_site_scores_zero() {
    let mut g = setup();
    let f = rig(&mut g, "fan_site");
    rig(&mut g, "spoilers");
    rig(&mut g, "gang_sign");
    add(&mut g, "hedge_fund");
    let top = g.corp.deck[0].uid;
    let a = put(&mut g, "hostile_takeover", "new");
    score(&mut g, a);
    pass(&mut g);
    assert!(has(&g.corp.discard, top));
    assert_eq!(g.runner.points, 0);
    assert!(has(&g.runner.scored, f));
    assert!(g.this_turn.breached.iter().any(|s| s == "hq"));
}

#[test]
fn bookmark_shelters_a_card_and_trope_recycles_the_card_rolodex_milled() {
    let mut g = setup();
    let b = rig(&mut g, "bookmark");
    let card = add(&mut g, "sure_gamble");
    activate(&mut g, b);
    play(&mut g, |g, m| target(g, m, card));
    assert_eq!(piece(&g, card).host, Some(b));
    ready(&mut g);
    g.apply(Action::Ability { uid: b, index: 1 }).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.hand, card));
    let fifth = g.runner.deck[4].uid;
    let rol = add(&mut g, "rolodex");
    runner::install_free(&mut g, rol).unwrap();
    play(&mut g, |_, m| m.last().cloned());
    assert_eq!(g.runner.deck[0].uid, fifth);
    g.trash(rol).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, fifth));
    let trope = rig(&mut g, "trope");
    started(&mut g);
    settle(&mut g);
    activate(&mut g, trope);
    play(&mut g, |g, m| target(g, m, fifth));
    assert!(has(&g.runner.deck, fifth));
    assert!(has(&g.runner.removed, trope));
}

#[test]
fn hyperdriver_converts_to_three_clicks_and_davinci_installs_a_chip_for_free() {
    let mut g = setup();
    let h = rig(&mut g, "hyperdriver");
    started(&mut g);
    play(&mut g, |_, m| yes(m));
    assert!(has(&g.runner.removed, h));
    assert_eq!(g.runner.clicks, 7);
    let dav = rig(&mut g, "davinci");
    approach(&mut g, "hq");
    pass(&mut g);
    let t = add(&mut g, "akamatsu_mem_chip");
    activate(&mut g, dav);
    play(&mut g, |g, m| target(g, m, t));
    assert!(has(&g.rig, t));
    assert_eq!(g.runner.credits, 30);
}

#[test]
fn paparazzi_counts_as_tagged_and_the_pavilion_increases_the_trash_price() {
    let mut g = setup();
    let p = rig(&mut g, "paparazzi");
    rig(&mut g, "wireless_net_pavilion");
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    assert!(g.is_tagged());
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.trash_resource_price(), 4);
    let before = g.corp.credits;
    ready(&mut g);
    g.apply(Action::trash(p)).unwrap();
    settle(&mut g);
    assert_eq!(g.corp.credits, before - 4);
    assert!(!g.is_tagged());
}

#[test]
fn surfer_swaps_positions_with_the_inner_ice_for_two_credits() {
    let mut g = setup();
    let surfer = rig(&mut g, "surfer");
    let inner = put(&mut g, "enigma", "hq");
    let wall = rez(&mut g, "ice_wall", "hq");
    let mut used = false;
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        if !used && let Some(a) = target(g, m, surfer) {
            used = true;
            return Some(a);
        }
        target(g, m, inner).filter(|a| !matches!(a, Action::Rez { .. }))
    });
    assert!(used);
    assert_eq!(g.server("hq").unwrap().ice[0].uid, wall);
    assert_eq!(g.runner.credits, 28);
}
