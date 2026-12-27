use super::*;

#[test]
fn outage_taxes_one_extra_draw_and_interdiction_lasts_only_on_the_runner_turn() {
    let mut g = setup();
    let asset = put(&mut g, "pad_campaign", "new");
    let before = g.corp.credits;
    cast(&mut g, "system_outage");
    settle(&mut g);
    for _ in 0..2 {
        g.draw(Corp, 2).unwrap();
        settle(&mut g);
    }
    assert_eq!(g.corp.credits, before - 1);
    cast(&mut g, "interdiction");
    settle(&mut g);
    assert!(g.discounted_rez_cost(piece(&g, asset), 0).is_none());
    g.active = Corp;
    assert!(g.discounted_rez_cost(piece(&g, asset), 0).is_some());
}

#[test]
fn null_weakens_then_sifr_sets_strength_to_zero_for_the_encounter() {
    let mut g = game("null_whistleblower");
    let wall = rez(&mut g, "wall_of_thorns", "rd");
    let before = run::strength(&g, wall).unwrap();
    let card = add(&mut g, "sure_gamble");
    let me = g.runner.identity.uid;
    let sifr = rig(&mut g, "sifr");
    approach(&mut g, "rd");
    let mut weakened = false;
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce),
        |g, m| {
            weakened |= run::strength(g, wall) == Some(before - 2);
            targets(g, m, &[me, card, sifr]).or_else(|| yes(m))
        },
    );
    assert!(weakened);
    assert_eq!(run::strength(&g, wall), Some(0));
    grip(&mut g, 4);
    pass(&mut g);
    assert_eq!(run::strength(&g, wall), Some(before));
    assert_eq!(g.hand_limit(Runner), 4);
}

#[test]
fn gpi_net_tap_trashes_to_jack_out_before_a_success() {
    let mut g = setup();
    let tap = rig(&mut g, "gpi_net_tap");
    put(&mut g, "ice_wall", "rd");
    approach(&mut g, "rd");
    drive(&mut g, done, |_, m| yes(m));
    assert!(has(&g.runner.discard, tap));
    assert!(g.successful.is_empty());
}

#[test]
fn hernando_charges_extra_when_the_corp_has_ten_credits() {
    let mut g = setup();
    rig(&mut g, "hernando_cortez");
    let t = put(&mut g, "ice_wall", "rd");
    g.corp.credits = 10;
    let price = g.discounted_rez_cost(piece(&g, t), 0).unwrap();
    g.rez(t, price).unwrap();
    settle(&mut g);
    assert_eq!(g.corp.credits, 8);
}

#[test]
fn smoke_funds_stealth_mercur_gains_and_mirror_refills_the_spent_identity() {
    let mut g = game("ele_smoke_scovak_cynosure_of_the_net");
    rig(&mut g, "mirror");
    let net = rig(&mut g, "net_mercur");
    let b = rig(&mut g, "corroder");
    let me = g.runner.identity.uid;
    g.runner.identity.credits = 1;
    approach(&mut g, "rd");
    pay::stealth_pay(&mut g, b, 1).unwrap();
    play(&mut g, |_, m| skip(m));
    assert_eq!(piece(&g, net).credits, 1);
    assert_eq!(g.runner.identity.credits, 0);
    drive(&mut g, done, |g, m| target(g, m, me));
    assert_eq!(g.runner.identity.credits, 1);
}

#[test]
fn another_day_another_paycheck_counts_both_score_areas_and_aaron_removes_a_tag() {
    let mut g = setup();
    scored(&mut g, "project_atlas");
    let a = rig(&mut g, "aaron_marron");
    cast(&mut g, "another_day_another_paycheck");
    settle(&mut g);
    let before = g.runner.credits;
    add(&mut g, "hostile_takeover");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| prefer(m, Action::Bid(0)));
    assert_eq!(g.runner.credits, before + 3);
    assert_eq!(piece(&g, a).power, 2);
    g.runner.tags = 1;
    activate(&mut g, a);
    settle(&mut g);
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn deuces_wild_runs_then_resumes_the_draw_mode() {
    let mut g = setup();
    let ice = put(&mut g, "ice_wall", "rd");
    cast(&mut g, "deuces_wild");
    drive(&mut g, done, |g, m| {
        ["run", "draw"]
            .iter()
            .find_map(|key| {
                m.iter()
                    .find(|a| view::action(g, a)["mode"] == *key)
                    .cloned()
            })
            .or_else(|| central(m, "hq"))
            .or_else(|| target(g, m, ice).filter(|a| !matches!(a, Action::Rez { .. })))
    });
    assert_eq!(g.successful.len(), 1);
    assert_eq!(g.runner.hand.len(), 2);
}

#[test]
fn injection_attack_with_khan_and_the_gauntlet_steals_both_hq_agendas() {
    let mut g = game("khan_savvy_skiptracer");
    rez(&mut g, "ice_wall", "hq");
    let b = rig(&mut g, "corroder");
    rig(&mut g, "the_gauntlet");
    let t = add(&mut g, "mimic");
    for _ in 0..2 {
        add(&mut g, "hostile_takeover");
    }
    cast(&mut g, "injection_attack");
    drive(&mut g, done, |g, m| {
        fully(m, b).or_else(|| central(m, "hq")).or_else(|| {
            targets(g, m, &[t, b]).filter(|a| matches!(a, Action::Select(_) | Action::Runner(_)))
        })
    });
    assert!(has(&g.rig, t));
    assert_eq!(g.runner.scored.len(), 2);
}

#[test]
fn credit_crash_trashes_the_accessed_operation_if_the_corp_declines() {
    let mut g = setup();
    let t = add(&mut g, "hedge_fund");
    cast(&mut g, "credit_crash");
    drive(&mut g, done, |_, m| central(m, "hq").or_else(|| skip(m)));
    assert!(has(&g.corp.discard, t));
}

#[test]
fn data_breach_pays_temujin_twice_but_obelus_draws_only_once() {
    let mut g = setup();
    rig(&mut g, "obelus");
    let t = add(&mut g, "temujin_contract");
    runner::install_free(&mut g, t).unwrap();
    play(&mut g, |_, m| central(m, "rd"));
    cast(&mut g, "data_breach");
    drive(&mut g, done, |_, m| yes(m));
    assert_eq!(g.successful.len(), 2);
    assert_eq!(piece(&g, t).credits, 12);
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn algo_trading_order_affects_interest_without_changing_the_two_deposits() {
    ruling!(
        [81],
        "Algo Trading checks its balance when interest resolves, before or after a deposit"
    );
    for (first, interest) in [("fundDeposit", 2), ("fundInterest", 0)] {
        let mut g = setup();
        let t = rig(&mut g, "algo_trading");
        started(&mut g);
        play(&mut g, |g, m| amount(g, m, 3));
        assert_eq!(piece(&g, t).credits, 3);
        started(&mut g);
        play(&mut g, |g, m| {
            m.iter()
                .find(|a| view::action(g, a)["trigger"] == first)
                .cloned()
                .or_else(|| amount(g, m, 3))
        });
        assert_eq!(piece(&g, t).credits, 6 + interest);
        assert_eq!(g.runner.credits, 24);
        activate(&mut g, t);
        settle(&mut g);
        assert_eq!(g.runner.credits, 30 + interest);
        assert!(has(&g.runner.discard, t));
    }
}

#[test]
fn beth_gives_a_fifth_click_when_the_corp_has_fifteen() {
    let mut g = setup();
    rig(&mut g, "beth_kilrain_chang");
    g.corp.credits = 15;
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.clicks, 5);
}

#[test]
fn omar_redirects_only_at_success_and_top_hat_keeps_the_position_menu_blind() {
    ruling!(
        [90, 104, 977],
        "Omar reaches Archives but redirects the success to R&D, where Top Hat selects position three"
    );
    let mut g = game("omar_keung_conspiracy_theorist");
    rig(&mut g, "top_hat");
    g.corp.deck[2].id = id("hostile_takeover").unwrap();
    let a = g.corp.deck[2].uid;
    rez(&mut g, "manegarm_skunkworks", "rd");
    let me = g.runner.identity.uid;
    activate(&mut g, me);
    let mut redirected = false;
    let mut blind = false;
    drive(&mut g, done, |g, m| {
        assert!(!m.iter().any(|a| view::action(g, a)["clickCost"] == 2));
        if let Some(choose) = m
            .iter()
            .find(|a| {
                let row = view::action(g, a);
                row["server"] == "rd" || row["mode"] == "rd"
            })
            .cloned()
        {
            assert_eq!(g.run.as_ref().unwrap().server, "archives");
            redirected = true;
            return Some(choose);
        }
        if let Some(choose) = m
            .iter()
            .find(|a| matches!(a, Action::Runner(runner::Choice::Amount(3))))
        {
            for item in m {
                let v = view::action(g, item);
                assert!(v["card"].is_null());
                assert!(!v.to_string().contains("hostile_takeover"));
            }
            blind = true;
            return Some(choose.clone());
        }
        yes(m)
    });
    assert!(blind && redirected);
    assert_eq!(g.successful.servers(), ["rd"]);
    assert!(has(&g.runner.scored, a));
}

#[test]
fn en_passant_trashes_only_ice_from_the_most_recent_run() {
    let mut g = setup();
    let a = put(&mut g, "ice_wall", "rd");
    let b = put(&mut g, "ice_wall", "hq");
    for site in ["rd", "hq"] {
        approach(&mut g, site);
        pass(&mut g);
    }
    let installed_handle = g.uid(b);
    let mut smart = g.clone();
    smart.manual_windows[Runner as usize] = false;
    smart.begin_recording();
    cast(&mut smart, "en_passant");
    assert!(has(&smart.corp.discard, b));
    assert!(smart.installed().any(|p| p.uid == a));
    assert!(
        !smart
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::ForcedChoice { .. }))
    );
    g.begin_recording();
    let source = cast(&mut g, "en_passant");
    settle(&mut g);
    assert!(has(&g.corp.discard, b));
    assert!(g.installed().any(|p| p.uid == a));
    assert_ne!(g.uid(b), installed_handle);
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact,
        crate::Occurrence::Trash { card, faceup: false, by: Some(Runner), .. }
            if card.uid == b && e.origin.cause.source().is_some_and(|s| s.uid == source)
    )));
    for viewer in [Runner, Corp] {
        let board = view::view(&g, viewer, &[]);
        let copy = board["corp"]["discard"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["uid"] == g.uid(b))
            .unwrap();
        assert_eq!(copy["id"].as_str(), (viewer == Corp).then_some("ice_wall"));
    }
}

#[test]
fn frantic_coding_removes_ten_from_stack_and_blockade_runner_draws_twice() {
    let mut g = setup();
    for _ in 0..5 {
        let p = g.create_copy(id("sure_gamble").unwrap()).unwrap();
        g.runner.deck.push(p);
    }
    let b = top(&mut g, "corroder");
    let n = g.runner.deck.len();
    cast(&mut g, "frantic_coding");
    play(&mut g, |g, m| target(g, m, b));
    assert!(has(&g.rig, b));
    assert_eq!(g.runner.deck.len(), n - 10);
    let r = rig(&mut g, "blockade_runner");
    activate(&mut g, r);
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 2);
}

#[test]
fn citadel_wins_the_trace_lam_prevents_three_tags_and_misdirection_removes_two() {
    let mut g = game("sunny_lebeau_security_specialist");
    let safe = rig(&mut g, "citadel_sanctuary");
    g.runner.tags = 1;
    runner::turn_end(&mut g).unwrap();
    play(&mut g, |_, m| prefer(m, Action::Bid(0)));
    assert_eq!(g.runner.tags, 0);
    let condition = cast(&mut g, "on_the_lam");
    play(&mut g, |g, m| target(g, m, safe));
    g.tag(5).unwrap();
    g.resolve_forced().unwrap();
    play(&mut g, |g, m| amount(g, m, 3).or_else(|| yes(m)));
    assert_eq!(g.runner.tags, 2);
    assert!(has(&g.runner.discard, condition));
    let misdirection = rig(&mut g, "misdirection");
    activate(&mut g, misdirection);
    play(&mut g, |g, m| amount(g, m, 2));
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn cold_read_trashes_the_program_used_and_reaver_and_first_responders_draw() {
    let mut g = setup();
    let b = rig(&mut g, "corroder");
    rig(&mut g, "reaver");
    rig(&mut g, "sacrificial_construct");
    let a = rig(&mut g, "first_responders");
    let w = rez(&mut g, "ice_wall", "hq");
    cast(&mut g, "cold_read");
    drive(&mut g, done, |_, m| {
        fully(m, b).or_else(|| central(m, "hq")).or_else(|| skip(m))
    });
    assert!(has(&g.runner.discard, b));
    assert_eq!(g.runner.hand.len(), 1);
    g.damage_from(w, 1, trace7_cards::behavior::Damage::Net)
        .unwrap();
    settle(&mut g);
    activate(&mut g, a);
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn tracker_skips_the_wall_and_equivocation_forces_the_top_card_into_hq() {
    let mut g = setup();
    let tracker = rig(&mut g, "tracker");
    started(&mut g);
    play(&mut g, |_, m| central(m, "rd"));
    rig(&mut g, "equivocation");
    rez(&mut g, "ice_wall", "rd");
    let t = g.corp.deck[0].uid;
    activate(&mut g, tracker);
    drive(&mut g, done, |_, m| yes(m));
    assert_eq!(g.successful.servers(), ["rd"]);
    assert!(has(&g.corp.hand, t));
}

#[test]
fn peace_blocks_further_runs_and_encore_grants_a_turn_then_tapwrm_falls_to_purge() {
    let mut g = setup();
    cast(&mut g, "peace_in_our_time");
    settle(&mut g);
    assert!(g.runner_state.runs_blocked);
    let mut g = setup();
    for s in ["rd", "hq", "archives"] {
        approach(&mut g, s);
        pass(&mut g);
    }
    let e = cast(&mut g, "encore");
    settle(&mut g);
    assert!(has(&g.runner.removed, e));
    assert_eq!(g.runner_state.extra_turns, 1);
    let t = rig(&mut g, "tapwrm");
    g.corp.credits = 14;
    let before = g.runner.credits;
    started(&mut g);
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 2);
    g.purge().unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, t));
}

#[test]
fn rumor_mill_blanks_jackson_before_government_investigations_limits_psi() {
    let mut g = setup();
    let jackson = rez(&mut g, "jackson_howard", "new");
    cast(&mut g, "rumor_mill");
    settle(&mut g);
    assert!(g.suppressed(jackson));
    cast(&mut g, "government_investigations");
    settle(&mut g);
    cast(&mut g, "rigged_results");
    assert!(g.runner_pending.is_some() || g.phase != Phase::Action);
    assert_eq!(g.actions().len(), 2);
}
