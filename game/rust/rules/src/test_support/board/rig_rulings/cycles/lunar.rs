use super::*;

#[test]
fn shard_installs_replace_central_breaches_without_spending_credits() {
    let mut g = setup();
    for (server, shard) in [
        ("rd", "eden_shard"),
        ("hq", "utopia_shard"),
        ("archives", "hades_shard"),
    ] {
        let p = add(&mut g, shard);
        approach(&mut g, server);
        drive(&mut g, done, |_, m| yes(m));
        assert!(has(&g.rig, p));
        assert_eq!(g.runner.credits, 30);
        assert!(!g.this_turn.breached.iter().any(|s| s == server));
        activate(&mut g, p);
        pass(&mut g);
        assert!(has(&g.runner.discard, p));
        match server {
            "rd" => assert_eq!(g.corp.hand.len(), 2),
            "hq" => assert!(g.corp.hand.is_empty()),
            _ => assert!(g.this_turn.breached.iter().any(|s| s == "archives")),
        }
    }
}

#[test]
fn cyber_threat_limits_ice_rez_to_the_pre_run_offer() {
    for accept in [false, true] {
        let mut g = setup();
        let wall = put(&mut g, "ice_wall", "hq");
        cast(&mut g, "cyber_threat");
        drive(&mut g, done, |g, m| {
            if g.run.is_some() {
                assert!(!m.iter().any(|a| matches!(a, Action::Rez { .. })));
                return None;
            }
            central(m, "hq").or_else(|| if accept { target(g, m, wall) } else { skip(m) })
        });
        assert_eq!(piece(&g, wall).rezzed, accept);
        assert_eq!(g.this_turn.successful.is_empty(), accept);
    }
}

#[test]
fn social_engineering_prevents_a_rez_preview_only_for_the_chosen_ice() {
    for watched in [false, true] {
        let mut g = setup();
        let wall = put(&mut g, "ice_wall", "hq");
        let other = put(&mut g, "ice_wall", "rd");
        cast(&mut g, "social_engineering");
        play(&mut g, |g, m| {
            target(g, m, if watched { wall } else { other })
        });
        approach(&mut g, "hq");
        let rez = Action::Rez { uid: wall, cost: 1 };
        drive(&mut g, |g| g.actions().contains(&rez), |_, _| None);
        let credits = g.runner.credits;
        assert_eq!(g.preview_approach(&rez).is_none(), watched);
        assert_eq!(g.runner.credits, credits);
        g.apply(rez).unwrap();
        assert_eq!(g.runner.credits, credits + i16::from(watched));
    }
}

#[test]
fn social_engineering_pays_on_rez_and_nasir_resets_only_for_newly_rezzed_ice() {
    let mut g = game("nasir_meidan_cyber_explorer");
    rig(&mut g, "collective_consciousness");
    let t = put(&mut g, "ice_wall", "rd");
    cast(&mut g, "social_engineering");
    play(&mut g, |g, m| target(g, m, t));
    let before = g.runner.credits;
    g.rez(t, 1).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 1);
    let wall = put(&mut g, "ice_wall", "hq");
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        target(g, m, wall).filter(|a| matches!(a, Action::Rez { .. }))
    });
    assert!(piece(&g, wall).rezzed);
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(g.runner.credits, 1);
    g.runner.credits = 7;
    approach(&mut g, "hq");
    pass(&mut g);
    assert_eq!(g.runner.credits, 7);
}

#[test]
fn fester_requires_full_payment_and_purge_trashes_lamprey_and_ixodidae() {
    let mut g = setup();
    let a = rig(&mut g, "lamprey");
    let b = rig(&mut g, "ixodidae");
    rig(&mut g, "fester");
    g.corp.credits = 2;
    approach(&mut g, "hq");
    pass(&mut g);
    assert_eq!(g.corp.credits, 1);
    assert_eq!(g.runner.credits, 31);
    g.purge().unwrap();
    settle(&mut g);
    assert_eq!(g.corp.credits, 1);
    for p in [a, b] {
        assert!(has(&g.runner.discard, p));
    }
    g.corp.credits = 4;
    g.purge().unwrap();
    settle(&mut g);
    assert_eq!(g.corp.credits, 2);
}

#[test]
fn incubator_transfers_to_cache_and_order_of_sol_pays_only_once_per_turn() {
    let mut g = setup();
    let cache = rig(&mut g, "cache");
    let source = rig(&mut g, "incubator");
    started(&mut g);
    settle(&mut g);
    activate(&mut g, source);
    play(&mut g, |g, m| target(g, m, cache));
    assert_eq!(piece(&g, cache).virus, 4);
    assert!(has(&g.runner.discard, source));
    activate(&mut g, cache);
    settle(&mut g);
    assert_eq!(g.runner.credits, 31);
    rig(&mut g, "order_of_sol");
    g.lose_credits(Runner, 31);
    settle(&mut g);
    assert_eq!(g.runner.credits, 1);
    g.lose_credits(Runner, 1);
    settle(&mut g);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn llds_can_pay_or_trash_to_save_hardware_but_cannot_replace_the_cost_of_trade_in() {
    let mut g = setup();
    let protector = rig(&mut g, "llds_energy_regulator");
    let hw = rig(&mut g, "box_e");
    assert_eq!(g.hand_limit(Runner), 7);
    assert_eq!(runner::max_memory(&g), 6);
    for payment in [0, 1] {
        runner::protect::Batch::selected(&g, Corp, vec![hw])
            .offer(&mut g)
            .unwrap();
        play(&mut g, |g, m| {
            target(g, m, hw).or_else(|| amount(g, m, payment))
        });
        assert!(has(&g.rig, hw));
        assert_eq!(g.runner.credits, 27);
    }
    assert!(has(&g.runner.discard, protector));
    rig(&mut g, "llds_energy_regulator");
    let astro = top(&mut g, "astrolabe");
    let trade = cast(&mut g, "trade_in");
    play(&mut g, |g, m| targets(g, m, &[hw, astro]));
    assert!(has(&g.runner.discard, hw));
    assert!(has(&g.runner.hand, astro));
    let cost = |uid| piece(&g, uid).id.card().cost.unwrap();
    assert_eq!(g.runner.credits, 27 - cost(trade) + cost(hw) / 2);
}

#[test]
fn supplier_defers_astrolabes_memory_and_leela_returns_unrezzed_ice_on_score() {
    let mut g = game("leela_patel_trained_pragmatist");
    let host = rig(&mut g, "the_supplier");
    let hw = add(&mut g, "astrolabe");
    activate(&mut g, host);
    play(&mut g, |g, m| target(g, m, hw));
    assert_eq!(runner::max_memory(&g), 4);
    started(&mut g);
    play(&mut g, |g, m| target(g, m, hw));
    assert!(has(&g.rig, hw));
    assert_eq!(runner::max_memory(&g), 5);
    assert_eq!(g.runner.credits, 30);
    let agenda = put(&mut g, "hostile_takeover", "new");
    let site = g.servers.last().unwrap().id.clone();
    let wall = put(&mut g, "ice_wall", &site);
    assert_eq!(g.runner.hand.len(), 1);
    score(&mut g, agenda);
    play(&mut g, |g, m| target(g, m, wall));
    assert!(has(&g.corp.hand, wall));
}

#[test]
fn leela_returns_a_single_unrezzed_card_only_for_the_choosing_seats_smart_policy() {
    for (identity, chooser) in [
        ("leela_patel_trained_pragmatist", Runner),
        ("reboot_leela_patel_trained_pragmatist", Corp),
    ] {
        for count in [1, 2] {
            let mut original = game(identity);
            original.active = Corp;
            original.side = Corp;
            original.phase = Phase::Action;
            original.corp.clicks = 3;
            let agenda = put(&mut original, "house_of_knives", "new");
            original.piece_mut(agenda).unwrap().advancement = 3;
            let wall = put(&mut original, "ice_wall", "hq");
            if count == 2 {
                put(&mut original, "ice_wall", "rd");
            }
            for smart in [false, true] {
                let mut g = original.clone();
                g.manual_windows = [smart; 2];
                g.manual_windows[chooser as usize] = !smart;
                g.begin_recording();
                g.apply(Action::Score(agenda)).unwrap();
                if !smart || count > 1 {
                    assert_eq!(g.side, chooser);
                    assert_eq!(g.legal_actions().len(), count);
                    g.apply(Action::Select(wall)).unwrap();
                }
                assert!(has(&g.corp.hand, wall));
                if chooser == Runner {
                    assert!(
                        !g.activity()
                            .events
                            .iter()
                            .any(|e| matches!(e.fact, crate::Occurrence::ForcedChoice { .. }))
                    );
                }
            }
        }
    }
}

#[test]
fn angel_arena_pays_one_then_bottoms_one_before_trashing_itself() {
    let mut g = setup();
    let p = add(&mut g, "angel_arena");
    install(&mut g, p);
    play(&mut g, |g, m| {
        amount(g, m, 1).or_else(|| prefer(m, Action::Bid(1)))
    });
    assert_eq!(piece(&g, p).power, 1);
    assert_eq!(g.runner.credits, 29);
    let t = g.runner.deck[0].uid;
    activate(&mut g, p);
    play(&mut g, |_, m| yes(m));
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.runner.deck.last().unwrap().uid, t);
}

#[test]
fn ekomind_tracks_inject_and_three_earthrise_payouts() {
    let mut g = setup();
    for _ in 0..2 {
        let card = g.create_copy(id("sure_gamble").unwrap()).unwrap();
        g.runner.deck.push(card);
    }
    rig(&mut g, "ekomind");
    assert_eq!(runner::max_memory(&g), 0);
    let [a, b, c, d] = stack(&mut g, ["cache", "sure_gamble", "origami", "sure_gamble"]);
    let inject = cast(&mut g, "inject");
    settle(&mut g);
    for p in [a, c] {
        assert!(has(&g.runner.discard, p));
    }
    for p in [b, d] {
        assert!(has(&g.runner.hand, p));
    }
    assert_eq!(
        g.runner.credits,
        32 - piece(&g, inject).id.card().cost.unwrap()
    );
    assert_eq!(runner::max_memory(&g), 2);
    let hotel = rig(&mut g, "earthrise_hotel");
    for _ in 0..3 {
        started(&mut g);
        settle(&mut g);
    }
    assert_eq!(runner::max_memory(&g), 8);
    assert!(has(&g.runner.discard, hotel));
}

#[test]
fn code_siphon_replaces_rd_and_the_tag_trashes_both_contacts() {
    let mut g = setup();
    put(&mut g, "ice_wall", "rd");
    let zona = rig(&mut g, "zona_sul_shipping");
    started(&mut g);
    settle(&mut g);
    activate(&mut g, zona);
    settle(&mut g);
    let rachel = rig(&mut g, "rachel_beckman");
    let p = top(&mut g, "d4v1d");
    let event = cast(&mut g, "code_siphon");
    drive(&mut g, done, |g, m| target(g, m, p).or_else(|| yes(m)));
    let cost = |uid| piece(&g, uid).id.card().cost.unwrap();
    assert_eq!(g.runner.credits, 31 - cost(event) - (cost(p) - 3).max(0));
    assert!(has(&g.rig, p));
    assert!(!g.this_turn.breached.iter().any(|s| s == "rd"));
    assert_eq!(g.runner.tags, 1);
    for uid in [rachel, zona] {
        assert!(has(&g.runner.discard, uid));
    }
}

#[test]
fn autoscripter_grants_one_click_then_trashes_on_failure_and_two_origami_stack() {
    let mut g = setup();
    let script = rig(&mut g, "autoscripter");
    let host = rig(&mut g, "leprechaun");
    for _ in 0..2 {
        let p = add(&mut g, "origami");
        g.runner.clicks += 1;
        install(&mut g, p);
        play(&mut g, |g, m| target(g, m, host));
    }
    assert_eq!(g.rig.iter().filter(|p| p.host == Some(host)).count(), 2);
    assert_eq!(g.hand_limit(Runner), 9);
    assert_eq!(g.runner.clicks, 5);
    rez(&mut g, "ice_wall", "hq");
    approach(&mut g, "hq");
    pass(&mut g);
    assert!(has(&g.runner.discard, script));
}

#[test]
fn quetzal_and_scrubbed_apply_only_once_while_david_checks_live_strength() {
    ruling!(quetzal_free_spirit);
    let mut g = game("quetzal_free_spirit");
    let me = g.runner.identity.uid;
    let david = rig(&mut g, "d4v1d");
    let wall = rez(&mut g, "hadrians_wall", "hq");
    let normal = run::strength(&g, wall).unwrap();
    cast(&mut g, "scrubbed");
    settle(&mut g);
    let mut used = false;
    for strength in [normal - 2, normal] {
        approach(&mut g, "hq");
        drive(&mut g, done, |g, m| {
            if !at(g, Window::EncounterIce) {
                return None;
            }
            assert_eq!(run::strength(g, wall), Some(strength));
            if let Some(a) = target(g, m, me) {
                assert!(!used);
                used = true;
                return Some(a);
            }
            target(g, m, david)
        });
    }
    assert!(used);
    assert_eq!(g.runner.identity.used, Some(g.serial));
    assert_eq!(piece(&g, david).power, if normal - 2 >= 5 { 0 } else { 1 });
}

#[test]
fn replacing_maintenance_restores_ice_installs_and_restricts_each_recurring_credit() {
    let mut g = setup();
    cast(&mut g, "unscheduled_maintenance");
    settle(&mut g);
    put(&mut g, "ice_wall", "hq");
    let second = add(&mut g, "ice_wall");
    let options = |g: &Game| {
        let mut out = vec![];
        g.install_options(piece(g, second), &mut out);
        out
    };
    assert!(options(&g).is_empty());
    cast(&mut g, "net_celebrity");
    settle(&mut g);
    assert!(!options(&g).is_empty());
    rig(&mut g, "ghost_runner");
    rig(&mut g, "cybsoft_macrodrive");
    let p = add(&mut g, "origami");
    assert_eq!(pay::install(&g, piece(&g, p).id), g.runner.credits + 1);
    let mut during = 0;
    approach(&mut g, "hq");
    drive(&mut g, done, |g, _| {
        during = during.max(pay::trash(g));
        None
    });
    assert_eq!(during, g.runner.credits + 4);
}

#[test]
fn bribery_taxes_only_the_current_run_and_au_revoir_pays_for_jacking_out() {
    let mut g = setup();
    rig(&mut g, "au_revoir");
    let t = put(&mut g, "ice_wall", "hq");
    let fee = |g: &Game| g.discounted_rez_cost(piece(g, t), 0).unwrap() - 1;
    let mut raised = 0;
    cast(&mut g, "bribery");
    drive(&mut g, done, |g, m| {
        if g.run.is_none() {
            return central(m, "hq")
                .or_else(|| amount(g, m, 3))
                .or_else(|| prefer(m, Action::Bid(3)));
        }
        raised = raised.max(fee(g));
        prefer(m, Encounter(Choice::JackOut))
    });
    assert_eq!(raised, 3);
    assert_eq!(g.runner.credits, 28);
    assert_eq!(fee(&g), 0);
}

#[test]
fn three_steps_ahead_and_power_tap_pay_independently_before_duggars_draws_ten() {
    let mut g = setup();
    g.runner.tags = 3;
    cast(&mut g, "paper_tripping");
    settle(&mut g);
    assert_eq!(g.runner.tags, 0);
    rig(&mut g, "power_tap");
    g.this_turn.acted = false;
    cast(&mut g, "three_steps_ahead");
    settle(&mut g);
    let before = g.runner.credits;
    runner::notify(&mut g, Event::BeforeTrace).unwrap();
    settle(&mut g);
    for _ in 0..2 {
        approach(&mut g, "hq");
        pass(&mut g);
    }
    runner::turn_end(&mut g).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 5);
    while g.runner.deck.len() < 10 {
        let card = g.create_copy(id("sure_gamble").unwrap()).unwrap();
        g.runner.deck.push(card);
    }
    g.runner.clicks = 4;
    let d = rig(&mut g, "duggars");
    activate(&mut g, d);
    settle(&mut g);
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.runner.hand.len(), 10);
}
