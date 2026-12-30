// Exercise the policy through live Runner menus. Positions only fix the
// public situation and deal. Every subsequent choice uses seat observations.
use super::*;

use crate::runner::fixtures::{board, listed};

// tests/ai/planning.test.ts — pay a gate in credits when losing
// two clicks would forfeit the winning steal.
#[test]
fn reserve_the_last_click_for_a_known_steal_through_the_toll_prompt() {
    let mut g = board(serde_json::json!({
        "id":"reserved-click","side":"runner","clicks":3,
        "target":{"kind":"steal","card":"melies_city_luxury_line"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "scored":["offworld_office","offworld_office"]},
        "servers":[{"id":"remote1","root":[{"id":"manegarm_skunkworks","rezzed":true},
            "melies_city_luxury_line"]}]
    }));
    g.server_mut("remote1").unwrap().root[1].runner_seen = true;
    let list = List::from([
        (id("manegarm_skunkworks").unwrap(), 1),
        (id("melies_city_luxury_line").unwrap(), 1),
        (id("hedge_fund").unwrap(), 8),
    ]);
    let mut memory = Memory::default();
    for step in 0..32 {
        if g.winner.is_some() {
            break;
        }
        let menu = g.actions();
        let action = if g.side == Runner {
            let v = g.observe(Runner, &menu).unwrap();
            let d = decide(&v, &memory, listed(&list)).unwrap();
            memory = d.memory;
            menu[d.index].clone()
        } else {
            Action::Continue
        };
        if step == 0 {
            assert_eq!(action, Action::Run("remote1".into()));
        }
        g.apply(action).unwrap();
    }
    assert_eq!(g.runner.credits, 0);
    assert!(
        g.runner
            .scored
            .iter()
            .any(|p| p.id.name() == "melies_city_luxury_line")
    );
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn tutor_brings_the_expected_breaker_to_grip_unless_rezzed_ice_changes_the_need() {
    for (walls, gates, exposed, target) in [
        (3, 1, false, "cleaver"),
        (1, 3, false, "unity"),
        (1, 3, true, "cleaver"),
    ] {
        let mut g = board(serde_json::json!({
            "id":"tutor-mix","side":"runner","clicks":4,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "deck":["offworld_office"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                "deck":["cleaver","unity"],"hand":["mutual_favor"]},
            "servers":[{"id":"rd","ice":if exposed {vec!["palisade"]} else {vec![]}}]
        }));
        let list = List::from([
            (id("palisade").unwrap(), walls),
            (id("whitespace").unwrap(), gates),
        ]);
        if exposed {
            let layer = &g.server("rd").unwrap().ice[0];
            assert_eq!(layer.id.name(), "palisade");
            assert!(layer.rezzed);
        }
        let uid = g.runner.hand[0].uid;
        let event = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play{uid:u,..} if *u==uid))
            .unwrap();
        g.apply(event).unwrap();
        for _ in 0..6 {
            if !g.runner.hand.is_empty() {
                break;
            }
            let menu = g.actions();
            let action = if g.side == Runner {
                let v = g.observe(Runner, &menu).unwrap();
                let d = decide(&v, &Memory::default(), listed(&list)).unwrap();
                menu[d.index].clone()
            } else {
                Action::Continue
            };
            g.apply(action).unwrap();
        }
        assert_eq!(g.runner.hand.len(), 1);
        assert_eq!(g.runner.hand[0].id.name(), target);
    }
}

#[test]
fn belief_about_hidden_ice_tracks_rez_money_and_faceup_archives_only() {
    let mut g = board(serde_json::json!({
        "id":"unseen","side":"runner","clicks":4,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":3,
            "deck":["offworld_office"],"discard":[{"id":"karuna","faceup":false}]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["sure_gamble","sure_gamble","sure_gamble","sure_gamble"]},
        "rig":["cleaver"], "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":false}]}]
    }));
    assert_eq!(g.rig[0].id.name(), "cleaver");
    assert_eq!(g.server("rd").unwrap().ice[0].id.name(), "palisade");
    let score = |g: &Game, wall, count, name| {
        let v = g.observe(Runner, &g.actions()).unwrap();
        let list = List::from([(id("palisade").unwrap(), wall), (id(name).unwrap(), count)]);
        let mut memory = Memory::default();
        memory.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &memory, listed(&list));
        let guard = &seat.server("rd").ice[0];
        assert!(guard.id.is_none() && guard.seen_id.is_none());
        seat.run("rd", 0)
    };
    let covered = score(&g, 2, 0, "whitespace");
    let mix = score(&g, 1, 1, "whitespace");
    assert!(mix < covered);
    assert!(score(&g, 1, 3, "whitespace") < mix);
    assert_eq!(score(&g, 1, 1, "karuna"), covered);
    g.corp.credits = 4;
    assert!(score(&g, 1, 1, "karuna") < covered);
    g.corp.discard[0].faceup = true;
    assert_eq!(score(&g, 1, 1, "karuna"), covered);
}

#[test]
fn price_the_last_card_against_possible_damage_not_a_known_pool_of_stops() {
    for hit in ["karuna", "kakugo", "anemone"] {
        let mut g = board(serde_json::json!({
            "id":"short-approach","side":"runner","clicks":2,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,
                "hand":["hedge_fund"],"deck":["offworld_office"],
                "discard":[{"id":hit,"faceup":false}]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":12,
                "hand":["sure_gamble","sure_gamble"]},
            "rig":["cleaver"],
            "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":false}]}]
        }));
        let list = List::from([(id("palisade").unwrap(), 1), (id(hit).unwrap(), 1)]);
        let price = |g: &Game, grip| {
            let v = g.observe(Runner, &g.actions()).unwrap();
            let mut memory = Memory::default();
            memory.knowledge.observe(&v, ARCHITECT, true);
            let s = Seat::new(&v, &memory, listed(&list));
            s.approach_cost("rd", s.server("rd").ice.iter(), 12, grip, 0, None)
                .unwrap()
                .risk
        };
        assert!(price(&g, 1) > price(&g, 2), "{hit}");
        if hit == "anemone" {
            // The hidden assignment is unchanged. Losing the means to
            // pay for damage removes the pre-encounter flatline branch
            // but the uncertain ordinary encounter still has a cost.
            let live = price(&g, 1);
            let hand = std::mem::take(&mut g.corp.hand);
            let without = price(&g, 1);
            assert!(
                live > without && without > price(&g, 2),
                "{live} vs {without}"
            );
            g.corp.hand = hand;
        }
        g.corp.discard[0].faceup = true;
        assert_eq!(price(&g, 1), price(&g, 2), "{hit}");
    }
}

#[test]
fn the_last_two_clicks_clear_both_tags_before_drawing() {
    let mut g = board(serde_json::json!({
        "id":"last-chance","side":"runner","clicks":2,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"nbn_reality_plus","credits":5,"deck":["offworld_office"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4,"tags":2,
            "hand":["vrcation"],"deck":["cleaver","corroder","leech","mayfly"]},
        "rig":["unity"]
    }));
    assert_eq!(g.rig[0].id.name(), "unity");
    let mut memory = Memory::default();
    for remaining in [1, 0] {
        // Pass the paid windows between actions, retaining the bot's memory.
        for _ in 0..4 {
            if g.actions().contains(&Action::RemoveTag) {
                break;
            }
            let pass = next(&g, &mut memory);
            assert_eq!(pass, Action::Continue);
            g.apply(pass).unwrap();
        }
        let action = next(&g, &mut memory);
        assert_eq!(action, Action::RemoveTag);
        g.apply(action).unwrap();
        assert_eq!(g.runner.tags, remaining);
    }
}

#[test]
fn encounter_tags_can_end_the_run_even_if_every_row_can_be_broken() {
    // tests/ai/tagIce.test.ts — a charged response on another server
    // can use the mandatory tag before the Runner gets to breach.
    let g = board(serde_json::json!({
        "id":"tag-stop","side":"runner","clicks":4,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["offworld_office","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":12,
            "hand":["sure_gamble","sure_gamble","sure_gamble"]},
        "rig":["buzzsaw"],
        "servers":[{"id":"rd","ice":["funhouse"]},
                   {"id":"remote1","root":[{"id":"b_1001","rezzed":true}]}]
    }));
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    let quote = |v: &Observation, level| {
        let memory = Memory::default();
        let seat = Seat::new(
            v,
            &memory,
            Context {
                level,
                practice: true,
                ..Default::default()
            },
        );
        let event = id("finality").unwrap();
        let Some(plan) = definition(event).unwrap().play_runs().standalone() else {
            panic!("expected a run event")
        };
        let fee = i64::from(event.card().cost.unwrap_or_default());
        (
            seat.run("rd", 0),
            seat.route("rd", Some(event), fee, 1, Some(plan), Launch::Now),
        )
    };
    for level in 0..=ARCHITECT {
        assert_eq!(quote(&v, level), (0, 0));
    }
    v.servers.retain(|s| s.id != "remote1");
    assert!(quote(&v, ARCHITECT).0 > 0);
}

#[test]
fn hard_does_not_run_hq_when_data_raven_supplies_the_tag_for_b_1001() {
    let list = List::from([
        (id("offworld_office").unwrap(), 1),
        (id("hedge_fund").unwrap(), 1),
        (id("data_raven").unwrap(), 1),
        (id("lethe").unwrap(), 1),
        (id("red_herrings").unwrap(), 1),
        (id("b_1001").unwrap(), 1),
    ]);
    for bank in [4, 0] {
        let mut g = board(serde_json::json!({
            "id":"raven-stop","side":"runner","clicks":3,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":bank,
                "hand":["offworld_office"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":3},
            "servers":[{"id":"hq","ice":[{"id":"data_raven","rezzed":true},
                        {"id":"lethe","rezzed":true}],"root":[{"id":"red_herrings","rezzed":true}]},
                       {"id":"remote1","root":[{"id":"b_1001","rezzed":true}]}]
        }));
        g.objective = None;
        let menu = g.actions();
        let v = g.observe(Runner, &menu).unwrap();
        let memory = Memory::default();
        // Neither a previous tag nor money for the trace is necessary.
        assert_eq!(v.runner.tags, 0);
        assert_eq!(Seat::new(&v, &memory, listed(&list)).run("hq", 0), 0);
        let choice = decide(&v, &memory, listed(&list)).unwrap();
        assert_ne!(menu[choice.index], Action::Run("hq".into()));
    }
}

#[test]
fn bypassing_data_raven_preserves_the_breach_against_a_remote_tag_stop() {
    let g = board(serde_json::json!({
        "id":"raven-bypass","side":"runner","clicks":4,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,
            "hand":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,
            "hand":["inside_job","sure_gamble","sure_gamble"]},
        "servers":[{"id":"hq","ice":[{"id":"data_raven","rezzed":true}]},
                   {"id":"remote1","root":[{"id":"b_1001","rezzed":true}]}]
    }));
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    let memory = Memory::default();
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        ..Default::default()
    };
    let seat = Seat::new(&v, &memory, ctx);
    let bypass = v
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.id == id("inside_job").ok())
        .unwrap();
    assert_eq!(seat.run("hq", 0), 0);
    assert!(seat.offered_route(bypass, "hq") > 0);
    let mut layered = v.clone();
    let hq = layered.servers.iter_mut().find(|s| s.id == "hq").unwrap();
    let mut outer = hq.ice[0].clone();
    outer.uid = "second-raven".into();
    hq.ice.push(outer);
    assert_eq!(
        Seat::new(&layered, &memory, ctx).offered_route(bypass, "hq"),
        0
    );
    v.servers.retain(|s| s.id != "remote1");
    assert!(Seat::new(&v, &memory, ctx).run("hq", 0) > 0);
}

#[test]
fn preventable_encounter_tags_use_one_budget_across_the_run() {
    let g = board(serde_json::json!({
        "id":"tag-cover","side":"runner","clicks":4,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":0,
            "hand":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"jesminder_sareen_girl_behind_the_curtain","credits":3},
        "rig":["new_angeles_city_hall","dorm_computer"],
        "servers":[{"id":"hq","ice":[{"id":"data_raven","rezzed":true}]},
                   {"id":"remote1","root":[{"id":"b_1001","rezzed":true}]}]
    }));
    let v = g.observe(Runner, &g.actions()).unwrap();
    let memory = Memory::default();
    let seat = Seat::new(&v, &memory, Context::default());
    let mut tags = routes::EncounterTags::default();
    let ice = &seat.server("hq").ice[0];
    let mut bank = 3;
    let mut held = crate::accounts::AbilityFunds::default();
    held.load(id("dyson_fractal_generator").unwrap(), 6);
    let mut cross = |tags: &mut routes::EncounterTags, via| {
        tags.enter(&seat, "hq", ice, via)?.pay(&mut bank, &mut held)
    };
    assert_eq!(cross(&mut tags, None), Some(0));
    assert_eq!(cross(&mut tags, None), Some(2));
    assert_eq!(cross(&mut tags, None), None);
    tags.next_run();
    assert_eq!(cross(&mut tags, None), Some(0));
    assert_eq!(cross(&mut tags, id("dorm_computer").ok()), Some(0));
    assert_eq!(held.total(), 6);
}

#[test]
fn two_conditional_stops_take_six_from_the_pool_despite_bad_publicity() {
    for cash in [12, 13] {
        let mut g = board(serde_json::json!({
            "id":"money-left","side":"runner","clicks":4,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "deck":["hedge_fund"],"hand":["offworld_office"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":cash,
                "hand":["sure_gamble","sure_gamble","sure_gamble"]},
            "servers":[{"id":"hq","ice":["whitespace","whitespace"]}]
        }));
        g.bad_pub = 3;
        let v = g.observe(Runner, &g.actions()).unwrap();
        let memory = Memory::default();
        let seat = Seat::new(
            &v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                ..Default::default()
            },
        );
        assert_eq!(seat.run("hq", 0) > 0, cash >= 13);
        g.apply(Action::Run("hq".into())).unwrap();
        let mut memory = Memory::default();
        for _ in 0..48 {
            if g.run.is_none() || g.winner.is_some() {
                break;
            }
            let action = next(&g, &mut memory);
            g.apply(action).unwrap();
        }
        assert_eq!(
            g.runner
                .scored
                .iter()
                .any(|p| p.id.name() == "offworld_office"),
            cash >= 13
        );
        assert_eq!(g.runner.credits, cash - 6);
    }
}

#[test]
fn top_access_gains_urgency_before_the_draw_but_bottom_access_does_not() {
    let mut g = board(serde_json::json!({
        "id":"last-draw","side":"runner","clicks":4,
        "target":{"kind":"steal","card":"project_vitruvius"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "hand":["project_vitruvius"],"deck":["ice_wall","hedge_fund","project_vitruvius"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["corroder","corroder","corroder","corroder"]}
    }));
    let list = List::from([
        (id("project_vitruvius").unwrap(), 2),
        (id("hedge_fund").unwrap(), 9),
        (id("ice_wall").unwrap(), 1),
    ]);
    let memory = Memory::default();
    let mut difference = |clicks, bottom| {
        g.runner.clicks = clicks;
        let v = g.observe(Runner, &g.actions()).unwrap();
        let seat = Seat::new(&v, &memory, listed(&list));
        let rd = if bottom {
            seat.offered_route(
                &Offer {
                    kind: OfferKind::Play,
                    id: Some(id("showing_off").unwrap()),
                    click_cost: 1,
                    ..Default::default()
                },
                "rd",
            )
        } else {
            seat.run("rd", 0)
        };
        rd - seat.run("hq", 0)
    };
    assert!(difference(1, false) > difference(4, false));
    assert_eq!(difference(1, true), difference(4, true));
}

#[test]
fn a_tag_only_gate_still_allows_a_profitable_multiaccess_without_credits() {
    let mut g = board(serde_json::json!({
        "id":"tag-without-money","side":"runner","clicks":3,
        "target":{"kind":"steal","card":"send_a_message"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["hedge_fund","hedge_fund","hedge_fund","send_a_message"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":0,"tags":2,
            "hand":["mayfly","unity","overclock","verbal_plasticity"]},
        "rig":[{"id":"conduit","counters":{"virus":3}}],
        "servers":[{"id":"rd","ice":["funhouse"]}]
    }));
    let select = |g: &Game| {
        let menu = g.actions();
        let v = g.observe(Runner, &menu).unwrap();
        let ctx = Context {
            level: 1,
            practice: true,
            ..Default::default()
        };
        let d = decide(&v, &Memory::default(), ctx).unwrap();
        menu[d.index].clone()
    };
    assert!(matches!(select(&g), Action::Ability { uid, .. } if uid == g.rig[0].uid));
    // Without extra accesses it is better to earn a credit first.
    g.rig[0].virus = 0;
    assert_eq!(select(&g), Action::Credit);
}

#[test]
fn the_second_conduit_run_reaches_past_the_card_already_seen() {
    let mut g = board(serde_json::json!({
        "id":"deeper","side":"runner","clicks":4,
        "target":{"kind":"steal","card":"send_a_message"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["hedge_fund","send_a_message"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["rising_tide","rising_tide","rising_tide"]},
        "rig":["conduit"]
    }));
    assert_eq!(g.rig[0].id.name(), "conduit");
    let source = g.rig[0].uid;
    let mut memory = Memory::default();
    let mut launches = 0;
    for _ in 0..64 {
        if !g.runner.scored.is_empty() || g.winner.is_some() {
            break;
        }
        let action = next(&g, &mut memory);
        if g.actions().contains(&Action::Run("rd".into())) {
            assert!(matches!(action, Action::Ability{uid,..} if uid==source));
            launches += 1;
        }
        g.apply(action).unwrap();
    }
    assert_eq!(launches, 2);
    assert!(
        g.runner
            .scored
            .iter()
            .any(|p| p.id.name() == "send_a_message")
    );
}
