// Exercise the policy through live Runner menus. Positions only fix the
// public situation and deal. Every subsequent choice uses seat observations.
use super::*;

fn board(config: serde_json::Value) -> Game {
    opening(serde_json::from_value(config).unwrap())
}

fn listed<'a>(list: &'a List) -> Context<'a> {
    Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(list),
        ..Default::default()
    }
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
fn the_last_two_clicks_clear_both_tags_before_drawing() {
    let mut g = board(serde_json::json!({
        "id":"last-chance","side":"runner","clicks":2,
        "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"nbn_reality_plus","credits":5,"deck":["offworld_office"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4,"tags":2,
            "hand":["vrcation"],"deck":["cleaver","corroder","leech","mayfly"]},
        "rig":["unity"]
    }));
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
                    kind: "play",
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
