use super::*;
use crate::runner::fixtures::opening;
use trace7_rules::{Action, Game, Side::Runner, id, puzzle::Position};
mod decisions;

fn guarded(tutor: bool, hidden: &str) -> (Game, List) {
    let mut grip = vec!["femme_fatale"; 2];
    if tutor {
        grip.push("special_order");
    }
    let stack = ["corroder", "gordian_blade", "magnum_opus", "sure_gamble"];
    let position: Position = serde_json::from_value(serde_json::json!({
        "id":"rig-horizon","side":"runner","clicks":1,
        "target":{"kind":"steal","card":"project_beale"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":7,
            "hand":["project_beale"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":if tutor {7} else {4},
            "hand":grip,"deck":stack},
        "servers":[{"id":"rd","ice":[{"id":hidden,"rezzed":false}]},
                   {"id":"hq","ice":[{"id":"enigma","rezzed":false}]}]
    }))
    .unwrap();
    let mut own = List::new();
    for name in grip.into_iter().chain(stack) {
        *own.entry(id(name).unwrap()).or_default() += 1;
    }
    let game = opening(position);
    for (site, expected) in [("rd", hidden), ("hq", "enigma")] {
        let ice = &game.server(site).unwrap().ice;
        assert_eq!(ice.len(), 1);
        assert_eq!(ice[0].id.name(), expected);
        assert!(!ice[0].rezzed);
    }
    (game, own)
}

fn mix(walls: u16, gates: u16) -> List {
    List::from([
        (id("ice_wall").unwrap(), walls),
        (id("enigma").unwrap(), gates),
        (id("project_beale").unwrap(), 3),
    ])
}

fn next(g: &Game, memory: &mut Memory) -> Action {
    let menu = g.actions();
    if g.side == Runner {
        let v = g.observe(Runner, &menu).unwrap();
        let decision = decide(
            &v,
            memory,
            Context {
                level: ARCHITECT,
                practice: true,
                ..Default::default()
            },
        )
        .unwrap();
        *memory = decision.memory;
        menu[decision.index].clone()
    } else {
        Action::Continue
    }
}

#[test]
fn keep_the_clicks_for_an_empty_toll_remote_but_spend_them_to_reach_a_prize() {
    for prize in [false, true] {
        let mut root = vec![serde_json::json!({"id":"manegarm_skunkworks","rezzed":true})];
        if prize {
            root.push(serde_json::json!({"id":"project_ingatan","rezzed":false}));
        }
        let mut g = opening(
            serde_json::from_value(serde_json::json!({
                "id":"approach-toll","side":"runner","clicks":3,
                "target":{"kind":"steal","card":"project_ingatan"},
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                    "deck":["hedge_fund"],"hand":["hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":0,
                    "hand":["carmen","carmen","carmen"],"deck":["sure_gamble"]},
                "servers":[{"id":"remote1","root":root}]
            }))
            .unwrap(),
        );
        let installed = &g.server("remote1").unwrap().root;
        assert_eq!(installed[0].id.name(), "manegarm_skunkworks");
        assert!(installed[0].rezzed);
        if prize {
            assert_eq!(installed[1].id.name(), "project_ingatan");
        }
        let mut memory = Memory::default();
        g.apply(Action::Run("remote1".into())).unwrap();
        assert_eq!(g.runner.clicks, 2);
        for _ in 0..32 {
            if g.winner.is_some() || g.run.is_none() {
                break;
            }
            let action = next(&g, &mut memory);
            g.apply(action).unwrap();
        }
        assert_eq!(g.runner.clicks, if prize { 0 } else { 2 });
        assert_eq!(
            g.runner
                .scored
                .iter()
                .any(|p| p.id.name() == "project_ingatan"),
            prize
        );
    }
}

#[test]
fn take_a_central_payout_on_open_archives_when_the_other_routes_are_blocked() {
    let mut g = opening(
        serde_json::from_value(serde_json::json!({
            "id":"central-income","side":"runner","clicks":4,
            "target":{"kind":"steal","card":"project_atlas"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "deck":["hedge_fund"],"hand":["project_atlas"]},
            "runner":{"identity":"zahya_sadeghi_versatile_smuggler","credits":0,
                "hand":["carmen","carmen","carmen"],"deck":["sure_gamble"]},
            "rig":[{"id":"red_team","counters":{"credit":9}}],
            "servers":[{"id":"rd","ice":["palisade"]},{"id":"hq","ice":["palisade"]}]
        }))
        .unwrap(),
    );
    let mut memory = Memory::default();
    assert_eq!(g.rig[0].id.name(), "red_team");
    for central in ["hq", "rd"] {
        let guard = &g.server(central).unwrap().ice[0];
        assert_eq!(guard.id.name(), "palisade");
        assert!(guard.rezzed);
    }
    let team = g.rig[0].uid;
    for step in 0..24 {
        let action = next(&g, &mut memory);
        if step == 0 {
            assert!(matches!(action,Action::Ability { uid,.. } if uid==team));
        }
        g.apply(action).unwrap();
        if let Some(run) = &g.run {
            assert_eq!(run.server, "archives");
        }
        if g.runner.credits > 0 {
            break;
        }
    }
    assert_eq!(g.runner.credits, 3);
    assert_eq!(g.piece(team).unwrap().credits, 6);
}

fn open<'a>(own: &'a List, opponent: &'a List) -> Context<'a> {
    Context {
        level: ARCHITECT,
        practice: true,
        own: Some(own),
        opponent: Some(opponent),
        ..Default::default()
    }
}

fn plan(g: &Game, ctx: Context<'_>) -> Option<Plan> {
    let v = g.observe(Runner, &g.actions()).unwrap();
    Seat::new(&v, &Memory::default(), ctx).prepare_breakers(&crate::Menu::default())
}

#[test]
fn an_active_stack_search_already_covers_the_breaker_a_draw_would_find() {
    let (g, mut own) = guarded(false, "ice_wall");
    let search = id("self_modifying_code").unwrap();
    own.insert(search, 1);
    let guards = mix(1, 3);
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    v.rig.push(Seen {
        uid: "search".into(),
        id: Some(search),
        ..Default::default()
    });
    let prepare = |v: &Observation| {
        Seat::new(v, &Memory::default(), open(&own, &guards))
            .prepare_breakers(&crate::Menu::default())
    };
    assert_eq!(prepare(&v), None);
    v.rig.last_mut().unwrap().suppressed = true;
    let dig = prepare(&v).unwrap();
    assert_eq!(v.offers[dig.action].kind, "draw");
    assert_eq!(dig.tools[0], Some(id("gordian_blade").unwrap()));
}

#[test]
fn a_last_click_search_binds_the_tool_for_the_registered_mix() {
    for hidden in ["ice_wall", "enigma"] {
        let (mut g, own) = guarded(true, hidden);
        let walls = mix(3, 1);
        let wall = plan(&g, open(&own, &walls)).unwrap();
        assert_eq!(wall.turn, 1);
        assert_eq!(wall.tools[0].unwrap().name(), "corroder");
        g.runner.deck.reverse();
        assert_eq!(plan(&g, open(&own, &walls)), Some(wall));

        let gates = mix(1, 3);
        let ctx = open(&own, &gates);
        let gate = plan(&g, ctx).unwrap();
        assert_eq!(gate.tools[0].unwrap().name(), "gordian_blade");
        let mut memory = Memory::default();
        for step in 0..2 {
            let menu = g.actions();
            let v = g.observe(Runner, &menu).unwrap();
            let decision = decide(&v, &memory, ctx).unwrap();
            let choice = &v.offers[decision.index];
            if step == 0 {
                assert_eq!(decision.index, gate.action);
                assert_eq!(choice.id.unwrap().name(), "special_order");
            } else {
                assert_eq!(choice.id, gate.tools[0]);
            }
            g.apply(menu[decision.index].clone()).unwrap();
            memory = decision.memory;
        }
        assert!(g.runner.hand.iter().any(|c| Some(c.id) == gate.tools[0]));
        assert!(!g.runner.hand.iter().any(|c| c.id.name() == "corroder"));
    }
}

#[test]
fn a_dig_budgets_the_install_and_break_across_two_turn_boundaries() {
    let (mut g, own) = guarded(false, "ice_wall");
    let guards = mix(1, 3);
    let ctx = open(&own, &guards);
    let p = plan(&g, ctx).unwrap();
    let v = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(
        v.offers[decide(&v, &Memory::default(), ctx).unwrap().index].kind,
        "draw"
    );
    assert!(
        Seat::new(&v, &Memory::default(), ctx)
            .winning_dig()
            .is_none()
    );
    assert_eq!(p.turn, 2);
    assert_eq!(p.tools[0].unwrap().name(), "gordian_blade");
    assert!(p.bank >= 6);
    g.runner.deck.reverse();
    assert_eq!(plan(&g, ctx), Some(p));
    assert!(plan(&g, open(&own, &mix(0, 0))).is_none());
}

fn fort(pair: bool, campaign: bool) -> Game {
    let mut rig = vec![];
    if !pair {
        rig.push(serde_json::json!("corroder"));
    }
    if campaign {
        rig.push(serde_json::json!({"id":"daily_casts","counters":{"credit":2}}));
    }
    let deck = if pair {
        vec!["corroder", "gordian_blade", "surfer", "surfer"]
    } else {
        vec!["surfer"; 4]
    };
    let outer = if pair { "enigma" } else { "wall_of_static" };
    let mut servers = vec![serde_json::json!({"id":"remote1","ice":["wall_of_static",outer]})];
    if !pair {
        servers.push(serde_json::json!({"id":"rd","ice":["enigma"]}));
    }
    opening(
        serde_json::from_value(serde_json::json!({
           "id":"fort","side":"runner","clicks":1,
           "target":{"kind":"steal","card":"project_atlas"},
           "corp":{"identity":"weyland_consortium_building_a_better_world","credits":5,
                "deck":["hedge_fund"],"hand":["hedge_fund"]},
           "runner":{"identity":"the_catalyst_convention_breaker","credits":if pair {9}else{7},
               "hand":["surfer","surfer","surfer","surfer"],"deck":deck},
           "rig":rig,"servers":servers
        }))
        .unwrap(),
    )
}

#[test]
fn preparing_a_fort_reserves_the_steal_and_both_breaks_but_counts_stored_income() {
    for (bill, campaign) in [(true, false), (false, false), (true, true)] {
        let g = fort(false, campaign);
        let agenda = if bill {
            "napd_contract"
        } else {
            "project_atlas"
        };
        let list = List::from([
            (id("wall_of_static").unwrap(), 2),
            (id("enigma").unwrap(), 1),
            (id(agenda).unwrap(), 3),
        ]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let p = plan(&g, ctx);
        if bill && !campaign {
            let p = p.unwrap();
            let v = g.observe(Runner, &g.actions()).unwrap();
            assert_eq!(
                v.offers[decide(&v, &Memory::default(), ctx).unwrap().index].kind,
                "credit"
            );
            assert_eq!(p.bank, 8);
            assert_eq!(p.turn, 1);
        } else {
            assert!(p.is_none());
        }
    }
}

#[test]
fn opening_a_barrier_and_gate_requires_funding_both_tools_and_drawing_the_pair() {
    let mut g = fort(true, false);
    let own = List::from([
        (id("corroder").unwrap(), 1),
        (id("gordian_blade").unwrap(), 1),
        (id("surfer").unwrap(), 6),
    ]);
    let list = List::from([
        (id("wall_of_static").unwrap(), 1),
        (id("enigma").unwrap(), 1),
        (id("project_atlas").unwrap(), 3),
    ]);
    let ctx = open(&own, &list);
    let p = plan(&g, ctx).unwrap();
    let v = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(
        v.offers[decide(&v, &Memory::default(), ctx).unwrap().index].kind,
        "draw"
    );
    assert_eq!(p.turn, 2);
    assert!(p.tools.contains(&Some(id("corroder").unwrap())));
    assert!(p.tools.contains(&Some(id("gordian_blade").unwrap())));
    assert_eq!(p.reach, Some(1.));
    g.runner.deck.reverse();
    assert_eq!(plan(&g, ctx), Some(p));
}

#[test]
fn capped_breaker_search_prefers_the_grip_refill_over_a_basic_draw() {
    let event = id("vrcation").unwrap();
    let stack = id("corroder").unwrap();
    let own = List::from([(event, 1), (stack, 3), (id("sure_gamble").unwrap(), 1)]);
    let corp = mix(2, 0);
    let mut v = crate::tests::position(Runner, "action");
    v.runner.credits = 2;
    v.runner.clicks = 4;
    v.runner.limit = 5;
    v.runner.deck = 4;
    v.runner.max_memory = 4;
    v.corp.credits = 7;
    v.servers = ["rd", "hq"]
        .map(|site| Server {
            id: site.into(),
            ice: vec![Seen::default()],
            ..Default::default()
        })
        .into();
    v.hand.push(Seen {
        uid: "draw-event".into(),
        id: Some(event),
        ..Default::default()
    });
    v.offers = vec![
        Offer {
            kind: OfferKind::Draw,
            click_cost: 1,
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Play,
            card: Some("draw-event".into()),
            id: Some(event),
            click_cost: 1,
            credit_cost: 1,
            ..Default::default()
        },
    ];
    let plan = |v: &Observation| {
        Seat::new(v, &Memory::default(), open(&own, &corp))
            .prepare_breakers(&crate::Menu::default())
            .unwrap()
    };
    for _ in 0..2 {
        let selected = plan(&v);
        assert_eq!(selected.score, 750);
        assert_eq!(v.offers[selected.action].id, Some(event));
        v.offers.reverse();
    }
    v.offers.truncate(1);
    assert_eq!(plan(&v).score, 750);
}

#[test]
fn registered_and_extra_directives_move_independently_through_the_heap_and_grip() {
    use trace7_rules::{Deck, Phase};
    for name in ["adam_compulsive_hacker", "reboot_adam_compulsive_hacker"] {
        let print = |name| id(name).unwrap();
        let deck = |who, card| Deck {
            identity: print(who),
            format: "unlimited".into(),
            copies: vec![print(card); 8],
        };
        let mut runner = deck(name, "sure_gamble");
        let extra = print("always_be_running");
        runner.copies.push(extra);
        let mut g = Game::new(
            "rig-extras",
            [
                deck("the_syndicate_profit_over_principle", "hedge_fund"),
                runner,
            ],
        )
        .unwrap();
        for _ in 0..10 {
            if g.rig.len() == 3 {
                break;
            }
            let menu = g.actions();
            let choice = if menu.contains(&Action::Keep) {
                Action::Keep
            } else {
                Action::Name(print("find_the_truth"))
            };
            assert!(menu.contains(&choice), "{name} {menu:?}");
            g.apply(choice).unwrap();
        }
        assert_eq!(g.rig.len(), 3);
        let uid = g.rig.iter().find(|q| q.id == extra).unwrap().uid;
        g.runner.deck.append(&mut g.runner.hand);
        let registered = g.runner.deck.iter().position(|p| p.id == extra).unwrap();
        g.runner.deck.swap(registered, 0);
        g.turn = 1;
        g.serial = 2;
        g.side = Runner;
        g.active = Runner;
        g.phase = Phase::Action;
        let own = List::from([(extra, 1), (print("sure_gamble"), 8)]);
        let other = List::from([(print("ice_wall"), 3)]);
        let mut memory = Memory::default();
        let mut count = |g: &Game| {
            let v = g.observe(Runner, &[]).unwrap();
            memory = memory.observed(&v);
            assert_eq!(own[&extra], 1);
            Seat::new(&v, &memory, open(&own, &other))
                .remaining_stack()
                .unwrap()[&extra]
        };
        assert_eq!(count(&g), 1);
        g.turn += 1;
        g.trash(uid).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == uid));
        assert_eq!(count(&g), 1);
        g.draw(Runner, 1).unwrap();
        assert_eq!(g.runner.hand[0].id, extra);
        assert_ne!(g.runner.hand[0].uid, uid);
        assert_eq!(count(&g), 0);
    }
}

#[test]
fn avoid_last_click_discard_for_a_sparse_breaker_out() {
    let (g, mut own) = guarded(false, "ice_wall");
    let guards = mix(3, 0);
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    v.runner.limit = v.hand.len() as i64;
    v.runner.deck += 30;
    *own.entry(id("sure_gamble").unwrap()).or_default() += 30;
    let memory = Memory::default();
    let seat = Seat::new(&v, &memory, open(&own, &guards));
    let plan = seat.prepare_breakers(&crate::Menu::default());
    assert!(plan.is_none_or(|p| v.offers[p.action].kind != "draw"));
}

#[test]
fn credit_only_adds_coverage_if_the_install_and_crossing_still_need_cash() {
    let (g, own) = guarded(false, "ice_wall");
    let guards = mix(3, 0);
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    let memory = Memory::default();
    for bad_pub in [0, 1] {
        v.corp.bad_pub = bad_pub;
        let seat = Seat::new(&v, &memory, open(&own, &guards));
        let mut tools = seat.tools();
        seat.coverage(&mut tools, &seat.available_guards());
        let tool = tools.iter().find(|t| t.id.name() == "corroder").unwrap();
        // Installation costs two. Bad publicity can pay for the one
        // subroutine on the approach, but cannot fund the installation.
        let needed = 3 - bad_pub;
        assert!(tool.coverage(0, InstallWindow::Current, needed, Some(needed - 1)) > 0.);
        assert_eq!(
            tool.coverage(0, InstallWindow::Current, needed + 1, Some(needed)),
            0.
        );
    }
}

#[test]
fn a_deferred_breaker_can_wait_for_sahasrara_but_a_paid_install_cannot() {
    let (g, own) = guarded(false, "ice_wall");
    let guards = mix(3, 0);
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    v.rig.push(Seen {
        id: Some(id("sahasrara").unwrap()),
        ..Default::default()
    });
    let memory = Memory::default();
    let seat = Seat::new(&v, &memory, open(&own, &guards));
    let mut tools = seat.tools();
    seat.coverage(&mut tools, &seat.available_guards());
    let tool = tools.iter().find(|t| t.id.name() == "corroder").unwrap();
    let value = |choice, bank| {
        let step = Step {
            choice,
            income: 0,
            clicks: 1,
            forced_discard: false,
        };
        tool.coverage(1, step.install_window(true), bank, None)
    };
    // One credit crosses Ice Wall. Buying now also needs two for Corroder.
    assert_eq!(value(Preparation::Draw(1), 0), 0.);
    assert!(value(Preparation::Draw(1), 1) > 0.);
    assert_eq!(value(Preparation::Install(0), 2), 0.);
    assert!(value(Preparation::Install(0), 3) > 0.);
}

#[test]
fn an_answer_powered_by_free_memory_only_covers_ice_if_it_enters_loaded() {
    let (g, own) = guarded(false, "ice_wall");
    let guards = mix(3, 0);
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    let memory = Memory::default();
    let breaker = id("overmind").unwrap();
    for free in [1, 4] {
        v.rig.clear();
        if free == 1 {
            for (uid, name) in [("opus", "magnum_opus"), ("virus", "datasucker")] {
                v.rig.push(Seen {
                    uid: uid.into(),
                    id: Some(id(name).unwrap()),
                    ..Default::default()
                });
            }
        }
        let seat = Seat::new(&v, &memory, open(&own, &guards));
        let mut tools = seat.tools_with(List::from([(breaker, 1)]));
        seat.coverage(&mut tools, &seat.available_guards());
        let tool = tools.iter().find(|t| t.id == breaker).unwrap();
        assert_eq!(
            tool.coverage(0, InstallWindow::Current, 8, None) > 0.,
            free == 4
        );
    }
}
