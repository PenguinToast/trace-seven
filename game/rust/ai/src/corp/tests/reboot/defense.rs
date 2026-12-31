//! Available credit and timing windows under the Reboot card pool.
use super::*;
use trace7_rules::cards::behavior::Damage;

fn corp<T>(t: &Office, read: impl FnOnce(&Seat<'_>) -> T) -> T {
    let v = t.observe();
    assert_eq!(v.side, Corp);
    read(&Seat::new(&v, &t.memory, t.context()))
}

fn run(t: &mut Office, site: &str) {
    t.game.side = Runner;
    t.game.active = Runner;
    t.apply(Action::Run(site.to_owned()));
}

#[test]
fn a_fresh_stop_counts_its_own_rez_before_covering_a_server() {
    let mut t = setup();
    let wall = t.add("next_silver");
    let dormant = t.add("tyrant");
    let rows = |t: &Office, uid| {
        corp(t, |s| {
            let p = s
                .hand
                .iter()
                .find(|p| t.handle(uid).as_ref() == Some(&p.uid))
                .unwrap();
            let site = s.server("rd");
            let projected = s.forecast_stop_rows(p, site);
            let ice = projected.as_ref().unwrap_or(p);
            assert_eq!(
                s.coverage_after(site, 20, Some(p)).stop,
                !ice.subs.is_empty()
            );
            ice.subs.len()
        })
    };
    assert_eq!(rows(&t, wall), 1);
    assert_eq!(rows(&t, dormant), 0);
    t.live("next_bronze", "hq");
    assert_eq!(rows(&t, wall), 2);
}

#[test]
fn a_random_trash_only_guarantees_extra_clicks_against_an_empty_grip() {
    for empty in [true, false] {
        let mut t = setup();
        t.game.corp.clicks = 1;
        t.game.corp.credits = 2;
        t.add("reboot_o_shortage");
        if !empty {
            t.add("sure_gamble");
        }
        let a = t.step();
        if empty {
            assert_eq!(a.id, id("reboot_o_shortage").ok());
            assert_eq!(t.game.corp.clicks, 2);
        } else {
            assert_eq!(a.kind, "credit");
        }
    }
}

#[test]
fn spend_the_last_five_credits_to_protect_an_agenda_but_not_a_harmless_hq_visit() {
    for (in_hq, defend) in [("project_vitruvius", true), ("hedge_fund", false)] {
        let mut t = setup();
        t.game.corp.credits = 5;
        t.add(in_hq);
        t.put("reboot_little_engine", "hq");
        run(&mut t, "hq");
        for _ in 0..10 {
            if t.game.side == Corp && t.observe().offers.iter().any(|a| a.kind == "rez") {
                break;
            }
            t.apply(Action::Continue);
        }
        assert!(t.observe().offers.iter().any(|a| a.kind == "rez"));
        assert_eq!(t.step().kind == "rez", defend);
    }
}

// rebootDefense:22
#[test]
fn hold_a_two_point_agenda_until_its_cost_drops_next_turn() {
    let mut t = setup();
    t.identity("reboot_gandiva_therapeutics_tailored_security");
    t.add("biotic_labor");
    let target = t.add("project_vitruvius");
    let single = t.add("hostile_takeover");
    corp(&t, |s| {
        let can_finish = |uid| {
            s.hand
                .iter()
                .find(|p| Some(&p.uid) == t.handle(uid).as_ref())
                .is_some_and(|p| s.finish(p, None, None).is_some())
        };
        assert!(can_finish(single));
        assert!(!can_finish(target));
    });
    t.choose(|a| {
        a.kind == "play"
            && a.id == id("project_vitruvius").ok()
            && a.server.as_deref() == Some("new")
    });
    t.settle();
    t.next_turn();
    corp(&t, |s| {
        let site = s.server(&t.site(target));
        assert_eq!(site.root[0].advancement, Some(2));
        assert!(s.finish(&site.root[0], Some(site), None).is_some());
    });
}

// rebootDefense:38
#[test]
fn keep_two_cards_for_the_flip_then_recheck_flatline_protection() {
    let mut t = setup();
    t.identity("reboot_echo_memvaults_reality_reimagined");
    t.game.active = Runner;
    t.game.side = Runner;
    t.add("corroder");
    t.game.runner.clicks = 1;
    let v = t.observe();
    let next = crate::decide(&v, &Memory::default(), t.context()).unwrap();
    assert_eq!(v.offers[next.index].kind, "draw");
    t.add("sure_gamble");
    t.game.runner.clicks = 0;
    t.apply(Action::EndTurn);
    t.settle();
    assert_eq!(t.game.corp.identity.face, 1);
    t.game.runner.tags = 1;
    t.add("scorched_earth");
    assert!(!corp(&t, |s| s.lethal_on_current_tags()));
    assert_ne!(t.pick().id, id("scorched_earth").ok());
    t.add("employee_strike");
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.clicks = 1;
    t.choose(|a| a.kind == "play" && a.id == id("employee_strike").ok());
    t.settle();
    t.game.side = Corp;
    t.game.active = Corp;
    assert!(corp(&t, |s| s.lethal_on_current_tags()));
}

// rebootDefense:56
#[test]
fn prefer_discounted_hosting_and_quote_only_cash_reaching_the_pool() {
    let mut t = setup();
    t.identity("reboot_iris_capital_trading_tomorrow");
    t.game.corp.clicks = 1;
    let host = t.live("reboot_consolidation", "hq");
    let campaign = t.add("reboot_engagement_metrics");
    let choice = t.pick();
    assert_eq!(choice.card, t.handle(campaign));
    assert_eq!(
        choice.server,
        Some(format!("host/{}", t.handle(host).unwrap()))
    );
    t.step();
    for _ in 0..30 {
        if t.game.side == Corp
            && t.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Rez{uid,..}if *uid==campaign))
        {
            break;
        }
        t.pass();
    }
    t.choose(|a| a.kind == "rez" && a.id == id("reboot_engagement_metrics").ok());
    t.settle();
    let cdo = t.live("reboot_cdo_portfolio", "new");
    t.live("reboot_nootropics_campaign", "new");
    assert_eq!(corp(&t, |s| s.start_income()), 2);
    t.game.piece_mut(cdo).unwrap().credits = 1;
    t.add("hedge_fund");
    assert_eq!(corp(&t, |s| s.start_income()), 4);
    t.add("sure_gamble");
    assert_eq!(corp(&t, |s| s.start_income()), 3);
}

// rebootDefense:76
#[test]
fn return_the_agenda_to_rd_before_an_attacked_server_is_accessed() {
    let mut t = setup();
    let shield = t.live("reboot_the_sisters", "new");
    let site = t.site(shield);
    let goal = t.put("project_vitruvius", &site);
    run(&mut t, &site);
    t.settle();
    assert_eq!(t.game.corp.deck[0].uid, goal);
}

#[test]
fn keep_the_agenda_if_the_runner_cannot_steal_or_strip_the_defense_and_return() {
    for (agenda, clicks, cash, bad_pub, tool, empty, withdraw) in [
        ("reboot_fetal_ai", 1, 1, 0, None, false, false),
        ("reboot_fetal_ai", 1, 2, 0, None, false, true),
        ("reboot_fetal_ai", 1, 1, 1, None, false, true),
        (
            "reboot_fetal_ai",
            1,
            1,
            0,
            Some("fencer_fueno"),
            false,
            true,
        ),
        ("reboot_fetal_ai", 1, 0, 0, Some("film_critic"), false, true),
        ("reboot_fetal_ai", 1, 0, 0, Some("imp"), false, true),
        ("reboot_fetal_ai", 2, 0, 0, None, false, false),
        ("bellona", 2, 4, 0, None, false, true),
        ("bellona", 1, 4, 0, None, false, false),
        ("reboot_fetal_ai", 1, 0, 0, None, true, true),
        ("project_vitruvius", 1, 0, 0, None, false, true),
        ("melies_city_luxury_line", 1, 10, 0, None, false, false),
    ] {
        let mut t = setup();
        let shield = t.live("reboot_the_sisters", "new");
        let site = t.site(shield);
        let goal = t.put(agenda, &site);
        for _ in 0..3 {
            t.add("sure_gamble");
        }
        t.game.runner.clicks = clicks;
        t.game.runner.credits = cash;
        t.game.bad_pub = bad_pub;
        if empty {
            t.game.corp.deck.clear();
        }
        if let Some(tool) = tool {
            let uid = t.rig(tool);
            let p = t.game.piece_mut(uid).unwrap();
            if tool == "fencer_fueno" {
                p.credits = 1;
            } else if tool == "imp" {
                p.virus = 1;
            }
        }
        run(&mut t, &site);
        t.settle();
        assert_eq!(
            t.game.corp.deck.first().is_some_and(|p| p.uid == goal),
            withdraw,
            "{agenda} {clicks} {cash} {bad_pub} {tool:?} {empty}"
        );
        if !withdraw {
            assert_eq!(t.site(goal), site);
        }
    }
}

#[test]
fn declining_to_withdraw_preserves_progress_and_a_funded_return_run_reopens_the_choice() {
    let mut t = Office::new();
    let shield = t.live("reboot_the_sisters", "new");
    let site = t.site(shield);
    let goal = t.put("napd_contract", &site);
    t.game.piece_mut(goal).unwrap().advancement = 1;
    t.game.runner.clicks = 3;
    t.game.runner.credits = 3;
    run(&mut t, &site);
    t.settle();
    assert_eq!(t.site(goal), site);
    assert_eq!(t.piece(goal).advancement, 1);

    t.choose(|a| a.kind == "credit");
    t.settle();
    run(&mut t, &site);
    t.settle();
    assert_eq!(t.game.corp.deck[0].uid, goal);
}

// rebootDefense:143
#[test]
fn replace_only_spare_assets_and_save_the_last_mandatory_draw() {
    for low in [false, true] {
        let mut t = setup();
        t.live("reboot_recycling_plant", "new");
        let target = t.add("project_vitruvius");
        let spare = t.add("reboot_recycling_plant");
        let money = t.game.corp.credits;
        if low {
            t.game.corp.deck.truncate(1)
        }
        t.game.reopen_response(Runner).unwrap();
        t.game.phase = Phase::Start;
        t.settle();
        assert!(t.in_hq(target));
        assert_eq!(t.game.corp.discard.iter().any(|c| c.uid == spare), !low);
        assert_eq!(t.game.corp.credits, money + i16::from(!low));
        if low {
            // Live turns include the compulsory draw after resolving the optional trigger.
            assert!(t.game.corp.deck.is_empty());
            assert!(t.game.winner.is_none());
        }
    }
}

// rebootDefense:160
#[test]
fn sacrifice_an_empty_remote_wall_before_an_rd_guard() {
    let mut t = setup();
    t.game.corp.clicks = 1;
    let asset = t.live("reboot_security_subcontract", "new");
    let wall = t.live("ice_wall", "rd");
    let spare = t.live("ice_wall", "new");
    t.game.corp.credits = 0;
    assert_eq!(t.pick().card, t.handle(asset));
    t.act();
    assert_eq!(t.game.corp.credits, 6);
    assert!(t.game.corp.discard.iter().any(|c| c.uid == spare));
    assert_eq!(t.site(wall), "rd");
}

// rebootDefense:230
#[test]
fn both_layers_draw_on_one_recurring_rez_pool() {
    let mut t = setup();
    t.live("reboot_akitaro_watanabe", "rd");
    let source = t.live("reboot_dedicated_server", "new");
    t.put("eli_1_0", "rd");
    t.put("eli_1_0", "rd");
    for credits in [2, 1] {
        t.game.piece_mut(source).unwrap().credits = credits;
        corp(&t, |s| {
            let site = s.server("rd");
            assert_eq!(site.ice[0].rez_cost, Some(1));
            assert_eq!(s.guard(site, 10).paid, 2 - i64::from(credits));
        })
    }
}

// rebootDefense:259
#[test]
fn a_bioroid_shield_goes_with_its_target_and_stays_unrezzed_after_removal() {
    let mut t = setup();
    let support = t.add("reboot_tyrs_hand");
    t.put("eli_1_0", "rd");
    t.put("ice_wall", "hq");
    corp(&t, |s| {
        let price = |site: &str| {
            s.development_rank(
                s.view
                    .offers
                    .iter()
                    .find(|a| {
                        a.kind == "play"
                            && a.card == t.handle(support)
                            && a.server.as_deref() == Some(site)
                    })
                    .unwrap(),
            )
        };
        assert!(price("rd") > 0);
        assert!(price("hq") < 0);
    });
    t.choose(|a| a.kind == "play" && a.server.as_deref() == Some("rd"));
    t.settle();
    t.game.server_mut("rd").unwrap().ice.clear();
    run(&mut t, "rd");
    for _ in 0..30 {
        if t.game.side == Corp
            && t.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Rez{uid,..}if *uid==support))
        {
            break;
        }
        t.pass();
    }
    corp(&t, |s| {
        assert!(
            s.rez(
                s.view
                    .offers
                    .iter()
                    .find(|a| a.kind == "rez" && a.card == t.handle(support))
                    .unwrap()
            ) < 0
        )
    });
}

// rebootDefense:296
#[test]
fn convert_single_net_to_core_but_leave_a_lethal_hit_intact() {
    for damage in [1, 2] {
        let mut t = setup();
        t.add("sure_gamble");
        t.live("ice_wall", "rd");
        t.live("reboot_tori_hanzo", "rd");
        run(&mut t, "rd");
        t.game.damage(damage, Damage::Net).unwrap();
        t.settle();
        if damage == 1 {
            assert_eq!(t.game.runner.core, 1);
        } else {
            assert_eq!(t.game.winner, Some(Corp));
            assert_eq!(t.game.reason.as_deref(), Some("flatline"));
        }
    }
}

#[test]
fn a_thin_deck_needs_an_answer_and_no_agendas_to_spend_the_draw_reserve() {
    for (first, other, can_draw) in [
        ("wall_of_static", "hedge_fund", true),
        ("wall_of_static", "project_vitruvius", false),
        ("adonis_campaign", "hedge_fund", false),
    ] {
        let mut t = setup();
        t.game.corp.deck.clear();
        t.top(first);
        t.top(other);
        t.own = super::super::office::pool(&[(first, 1), (other, 1)]);
        corp(&t, |s| {
            assert!(!s.safe_optional_draw(1, 0));
            assert_eq!(s.safe_draw_for_protection(), can_draw, "{other}");
        });
    }
}

#[test]
fn use_a_spare_click_for_new_protection_after_consecutive_withdrawals() {
    for (discounted, reserves) in [(false, 4), (true, 4), (true, 2), (true, 1), (true, 0)] {
        let mut t = setup();
        if discounted {
            t.identity("reboot_gandiva_therapeutics_tailored_security");
        }
        t.game.runner.credits = 2;
        t.game.corp.points = t.game.goal - 1;
        t.game.corp.credits = 6;
        t.game.corp.deck.truncate(reserves);
        let shield = t.live("reboot_the_sisters", "new");
        let site = t.site(shield);
        t.live("reboot_mastiff", &site);
        t.top("wall_of_static");
        let agenda = t.add("project_vitruvius");
        t.own = super::super::office::pool(&[
            ("project_vitruvius", 1),
            ("reboot_the_sisters", 1),
            ("reboot_mastiff", 1),
            ("wall_of_static", 1),
            ("hedge_fund", reserves as u16),
        ]);
        for _ in 0..2 {
            assert_eq!(t.act().server.as_ref(), Some(&site));
            t.game.runner.credits = 5;
            t.game.runner.clicks = 1;
            run(&mut t, &site);
            t.settle();
            assert_eq!(t.game.runner.credits, 2);
            assert_eq!(t.game.corp.deck[0].uid, agenda);
            t.memory = serde_json::from_slice(&serde_json::to_vec(&t.memory).unwrap()).unwrap();
            t.game.side = Corp;
            t.game.active = Corp;
            t.next_turn();
            t.game.draw(Corp, 1).unwrap();
            t.settle();
        }
        // Preserve the threat if the draw would consume the installation click.
        t.game.corp.clicks = 1;
        assert_eq!(t.pick().card, t.handle(agenda));
        if !discounted {
            t.game.corp.clicks = 4;
            assert_eq!(t.pick().card, t.handle(agenda));
        }
        t.game.corp.clicks = 3;
        if reserves == 0 {
            // Keep the mandatory draw that buys the scoring turn.
            assert_eq!(t.pick().card, t.handle(agenda));
            continue;
        }
        assert_eq!(t.act().kind, "draw", "{discounted} {reserves}");
        let moves = [t.act().id, t.pick().id];
        assert!(
            moves.contains(&id("project_vitruvius").ok()),
            "{discounted} {moves:?}"
        );
        assert!(
            moves.contains(&id("wall_of_static").ok()),
            "{discounted} {moves:?}"
        );
    }
}
