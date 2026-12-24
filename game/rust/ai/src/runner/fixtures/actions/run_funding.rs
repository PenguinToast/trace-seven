//! Public route prices and actual choices share the same dealt position.
//! Force even the rejected expeditions, then compare the settled result.
use super::*;
use trace7_rules::Side::Corp;

fn defended(site: &str, ice: Value, rig: Value, credits: i16) -> Pilot {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"]},"runner":{"credits":credits},"rig":rig,
        "servers":[{"id":site,"ice":ice}]
    }));
    if site == "rd" {
        let agenda = p.game.corp.hand.remove(0);
        p.game.corp.deck.insert(0, agenda);
    }
    p
}

fn guard(p: &mut Pilot, server: &str, budget: i64) -> (i64, f64, bool) {
    super::allocation::inspect(p, Corp, |s| s.run_defense(server, budget, None))
}

fn corp_pass_or_choose(p: &mut Pilot) {
    let menu = p.game.actions();
    if menu.contains(&Action::Continue) {
        p.pass();
    } else {
        p.apply(menu[0].clone());
    }
}

fn reach(p: &Pilot, site: &str) -> bool {
    let v = p.observe();
    Seat::new(&v, &p.memory, p.context()).run(site, 0) > 0
}

/// This quote tests the existence of a route. Its utility can be
/// negative when a complete pass consumes the Runner's entire bank.
fn passage(p: &Pilot, server: &str) -> Option<Approach> {
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let entry = routes::Entry {
        cash: s.credits,
        clicks: s.clicks - 1,
        event: None,
        setup: Default::default(),
        pending_install: false,
    };
    s.approach_cost(
        server,
        s.server(server).ice.iter(),
        s.credits + v.corp.bad_pub,
        s.hand.len() as i64,
        0,
        Some(entry),
    )
}

fn play(p: &mut Pilot, site: &str) -> bool {
    let before = p.game.runner.scored.len();
    p.apply(Action::Run(site.into()));
    settle(p);
    p.game.runner.scored.len() > before
}

// runFunding:11
#[test]
fn little_engine_requires_the_stops_before_paying_for_the_next_layer() {
    for enough in [true, false] {
        let mut p = defended(
            "hq",
            json!(["ice_wall", "reboot_little_engine"]),
            json!(["gordian_blade", "corroder"]),
            20,
        );
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let toll = s.route_price(&s.server("hq").ice[1]).unwrap();
        p.game.runner.credits = toll as i16 - i16::from(!enough);
        assert_eq!(reach(&p, "hq"), enough);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let outer = &s.server("hq").ice[1];
        let quote = passage(&p, "hq").and_then(|_| s.route_price(outer));
        assert_eq!(quote, enough.then_some(toll));
        assert_eq!(play(&mut p, "hq"), enough);
    }
}

#[test]
fn bypassing_little_engine_spends_run_money_and_skips_the_payout() {
    for cash in [2, 3] {
        let mut p = pilot(
            "spar-shaper",
            json!({
                "corp":{"hand":["offworld_office"]},
                "runner":{"credits":cash},
                "rig":["corroder","cyberfeeder"],
                "servers":[{"id":"hq","ice":[
                    {"id":"little_engine","rezzed":true,"hosted":["physarum_entangler"]}
                ]}]
            }),
        );
        p.own.clear();
        p.opponent = List::from([
            (id("little_engine").unwrap(), 1),
            (id("offworld_office").unwrap(), 3),
        ]);
        p.game
            .rig
            .iter_mut()
            .find(|p| p.id.name() == "cyberfeeder")
            .unwrap()
            .credits = 1;
        // The recurring credit can power Corroder but cannot pay Physarum.
        let after = passage(&p, "hq").map(|a| a.credits);
        assert_eq!(after, (cash == 3).then_some(0));
        assert_eq!(play(&mut p, "hq"), after.is_some());
        if let Some(credits) = after {
            assert_eq!(i64::from(p.game.runner.credits), credits);
        }
    }
}

// runFunding:30
#[test]
fn two_afshars_share_a_budget_but_only_hq_loses_cash_between_breaks() {
    for (site, bank, bad_pub, reachable) in [
        ("hq", 2, 0, false),
        ("hq", 3, 0, false),
        ("hq", 4, 0, true),
        ("hq", 0, 2, true),
        ("rd", 2, 0, true),
    ] {
        let mut p = defended(site, json!(["afshar", "afshar"]), json!(["buzzsaw"]), bank);
        p.game.bad_pub = bad_pub;
        p.opponent = List::from([
            (id("afshar").unwrap(), 2),
            (id("offworld_office").unwrap(), 3),
        ]);
        let (toll, tax, _) = guard(&mut p, site, 0);
        assert_eq!(toll, if site == "hq" && bad_pub == 0 { 4 } else { 2 });
        assert_eq!(tax <= f64::from(bank + i16::from(bad_pub)), reachable);
        for level in 0..=ARCHITECT {
            p.level = level;
            assert_eq!(
                reach(&p, site),
                reachable,
                "{site} bank={bank} pub={bad_pub} level={level}"
            );
        }
        assert_eq!(
            play(&mut p, site),
            reachable,
            "{site} bank={bank} pub={bad_pub}"
        );
        assert_eq!(p.game.runner.credits, 0);
    }
}

// runFunding:58
#[test]
fn losses_after_the_last_break_reduce_cash_for_access_only() {
    let mut p = defended(
        "hq",
        json!(["afshar",{"id":"afshar","rezzed":false}]),
        json!(["buzzsaw"]),
        5,
    );
    for (bank, toll, tax) in [(0, 1, 3.), (3, 4, 5.)] {
        let actual = guard(&mut p, "hq", bank);
        assert_eq!((actual.0, actual.1), (toll, tax));
    }
}

// runFunding:74
#[test]
fn deferred_fermenter_income_cannot_pay_for_a_run_this_turn() {
    for cash in [12, 13] {
        let mut p = defended(
            "hq",
            json!(["whitespace", "whitespace"]),
            json!(["fermenter"]),
            cash,
        );
        p.game.rig[0].virus = 2;
        p.game.bad_pub = 3;
        assert_eq!(reach(&p, "hq"), cash >= 13);
        assert_eq!(guard(&mut p, "hq", 0).2, cash < 13);
        assert_eq!(play(&mut p, "hq"), cash >= 13);
        assert_eq!(p.game.runner.credits, cash - 6);
    }
}

// runFunding:122
#[test]
fn a_returned_breaker_cannot_cover_the_inner_layer() {
    for (outer, tags, bank, can) in [
        ("f2p", 1, 5, false),
        ("f2p", 0, 1, false),
        ("f2p", 0, 3, true),
        ("f2p", 0, 5, true),
        ("lethe", 1, 5, false),
    ] {
        let mut rig = vec!["rising_tide"];
        if bank == 3 {
            rig.push("arruaceiras_crew");
        }
        let mut p = defended("hq", json!(["ping", outer]), json!(rig), bank);
        p.game.runner.identity.id = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        p.game.runner.tags = tags;
        p.opponent = List::from([
            (id("ping").unwrap(), 1),
            (id(outer).unwrap(), 1),
            (id("offworld_office").unwrap(), 1),
        ]);
        assert_eq!(reach(&p, "hq"), can, "{outer} tags={tags} bank={bank}");
        assert_eq!(play(&mut p, "hq"), can, "{outer} tags={tags} bank={bank}");
    }
}

// runFunding:188
#[test]
fn price_each_loss_after_its_paid_batch_and_before_another() {
    for (outer, tool, needed) in [
        ("virtual_service_agent", "cleaver", 2),
        ("virtual_service_agent", "marjanah", 6),
        ("gold_farmer", "cleaver", 4),
    ] {
        for cash in [needed - 1, needed] {
            let mut p = defended("hq", json!(["gold_farmer", outer]), json!([tool]), cash);
            assert_eq!(
                passage(&p, "hq").is_some(),
                cash == needed,
                "{outer} {tool} {cash}"
            );
            assert_eq!(
                guard(&mut p, "hq", 0).0,
                i64::from(needed),
                "{outer} {tool} {cash}"
            );
            assert_eq!(play(&mut p, "hq"), cash == needed, "{outer} {tool} {cash}");
        }
    }
}

// runFunding:144
#[test]
fn advanced_ice_restricts_printed_breaks_and_preserves_the_granted_row() {
    let mut p = defended(
        "hq",
        json!([{"id":"akhet","counters":{"advancement":3}}]),
        json!(["principia", "stick_and_poke"]),
        6,
    );
    p.apply(Action::Run("hq".into()));
    let mut quoted = false;
    for _ in 0..96 {
        if p.game.run.is_none() {
            break;
        }
        if p.game.side == Corp {
            corp_pass_or_choose(&mut p);
            continue;
        }
        let v = p.observe();
        if !quoted && v.phase == "encounter-ice" {
            let s = Seat::new(&v, &p.memory, p.context());
            let layer = &s.server("hq").ice[0];
            assert_eq!(s.route_price(layer), Some(6));
            assert_eq!(s.break_drain(layer), 0);
            quoted = true;
        }
        p.step();
    }
    assert!(quoted && p.game.run.is_none());
    assert_eq!(p.game.runner.scored[0].id, id("offworld_office").unwrap());
    assert_eq!(p.game.runner.credits, 0);
}

fn grid_position(print: &str, grid: bool, visible: bool, counters: i16) -> Pilot {
    access_position(json!({
        "rig":[{"id":"aumakua","counters":{"virus":10}}],
        "servers":[{
            "id":"hq",
            "ice":[{"id":print,"rezzed":visible,"counters":{"advancement":counters}}],
            "root":[{"id":"satellite_grid","rezzed":grid}]
        }]
    }))
}

#[test]
fn satellite_grid_changes_break_prices_without_disclosing_hidden_ice() {
    for (print, advanced) in [("hortum", None), ("akhet", Some(1))] {
        for active in [true, false] {
            let p = grid_position(print, active, true, 2);
            let view = p.observe();
            let seat = Seat::new(&view, &p.memory, p.context());
            let ice = &seat.server("hq").ice[0];
            assert_eq!(ice.counters.advancement, 2);
            assert_eq!(ice.ice_advancement(), 2 + i16::from(active));
            assert_eq!(
                seat.route_price(ice),
                if active { advanced } else { Some(2) },
                "{print} active={active}"
            );
        }
    }
    let mut p = grid_position("hortum", true, false, 2);
    let first = p.observe();
    let ice = &p.game.server("hq").unwrap().ice[0];
    let uid = ice.uid;
    p.game.piece_mut(uid).unwrap().id = id("akhet").unwrap();
    let second = p.observe();
    let slot = |v: &Observation| v.servers.iter().find(|s| s.id == "hq").unwrap().ice[0].clone();
    let hidden = slot(&first);
    assert_eq!(hidden, slot(&second));
    assert_eq!(hidden.id, None);
    assert_eq!(hidden.ice_advancement(), 3);
    // A projected print inherits only the visible layer and server facts.
    let seat = Seat::new(&first, &p.memory, p.context());
    let candidate = horizon::possible_layer(&hidden, id("hortum").unwrap(), "hq");
    assert_eq!(seat.route_price(&candidate), None);
}

#[test]
fn satellite_grid_activates_an_encounter_hit_but_cannot_pay_to_drain_credits() {
    for active in [true, false] {
        let p = grid_position("reboot_anglerfish", active, true, 0);
        let view = p.observe();
        let seat = Seat::new(&view, &p.memory, p.context());
        let ice = &seat.server("hq").ice[0];
        assert_eq!(passage::encounters::encounter_hit(ice), i64::from(active));
    }
    for n in [0, 1] {
        let p = grid_position("mestnichestvo", true, true, n);
        let view = p.observe();
        let seat = Seat::new(&view, &p.memory, p.context());
        let ice = &seat.server("hq").ice[0];
        let funds = seat.encounter_funds(ice, "hq", None);
        assert_eq!(funds.entry, 3 * i64::from(n));
    }
}

// runFunding:167
#[test]
fn draw_on_success_covers_the_access_after_the_approach_hit() {
    for draw in [false, true] {
        let mut p = access_position(json!({
            "runner":{"hand":vec!["sure_gamble";5]},
            "servers":[{"id":"remote1","ice":["semak_samun"],"root":[{"id":"urtica_cipher","counters":{"advancement":1}}]}],
            "rig": if draw { vec!["dreamnet"] } else {vec![]}
        }));
        p.opponent = List::from([
            (id("semak_samun").unwrap(), 1),
            (id("urtica_cipher").unwrap(), 1),
            (id("offworld_office").unwrap(), 3),
        ]);
        assert_eq!(reach(&p, "remote1"), draw);
        let trap = p.game.server("remote1").unwrap().root[0].uid;
        p.apply(Action::Run("remote1".into()));
        let mut accessed = false;
        for _ in 0..120 {
            accessed |= p.game.activity().events.iter().any(
                |e| matches!(e.fact,trace7_rules::Occurrence::Accessed{card,..} if card.uid==trap),
            );
            if p.game.run.is_none() {
                break;
            }
            if p.game.side == Corp {
                corp_pass_or_choose(&mut p);
            } else {
                p.step();
            }
        }
        assert!(p.game.run.is_none());
        assert_eq!(p.game.runner.hand.len(), if draw { 0 } else { 5 });
        assert_eq!(accessed, draw);
        assert_eq!(p.game.server("remote1").unwrap().root[0].uid, trap);
    }
}

// runFunding:211
#[test]
fn restricted_run_credit_pays_the_last_break_only_on_its_own_run() {
    let mut p = defended(
        "hq",
        json!(["maskirovka"]),
        json!(["curupira", "leech", "debbie_downtown_moreira"]),
        1,
    );
    p.opponent = List::from([
        (id("maskirovka").unwrap(), 3),
        (id("offworld_office").unwrap(), 3),
    ]);
    p.game.rig[1].virus = 3;
    p.game.rig[2].credits = 1;
    let uid = p.game.rig[2].uid;
    assert!(!play(&mut p, "hq"));
    assert_eq!(
        (
            p.game.rig[1].virus,
            p.game.rig[2].credits,
            p.game.runner.credits
        ),
        (3, 1, 1)
    );
    p.apply(Action::Ability { uid, index: 0 });
    p.choose(|a| a.pick_purpose == Some("run") && a.mode.as_deref() == Some("hq"));
    settle(&mut p);
    assert_eq!(p.game.runner.scored[0].id, id("offworld_office").unwrap());
    assert_eq!((p.game.rig[2].credits, p.game.runner.credits), (0, 0));
}

// runFunding:232
#[test]
fn an_advanced_drain_precedes_a_break_but_run_only_money_is_protected() {
    let mut p = access_position(json!({
        "runner":{"credits":5,"hand":["overclock"]},"rig":["unity"],
        "servers":[{"id":"remote1","ice":[{"id":"mestnichestvo","counters":{"advancement":1}}],"root":["offworld_office"]}]
    }));
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.opponent = List::from([
        (id("mestnichestvo").unwrap(), 3),
        (id("offworld_office").unwrap(), 3),
    ]);
    assert_eq!(guard(&mut p, "remote1", 0).0, 8);
    for (adv, cash, via, yes) in [
        (1, 5, None, false),
        (1, 8, None, true),
        (1, 1, Some("overclock"), true),
        (0, 5, None, true),
    ] {
        p.game.server_mut("remote1").unwrap().ice[0].advancement = adv;
        p.game.runner.credits = cash;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let source = via.map(|name| id(name).unwrap());
        let plan = source.and_then(routes::source_run);
        assert!(s.known_steal_cost(s.server("remote1")).is_some());
        assert_eq!(
            s.route(
                "remote1",
                source,
                i64::from(source.is_some()),
                1,
                plan,
                Launch::Now
            ) > 0,
            yes,
            "{adv} {cash} {via:?}"
        );
    }
}

// runFunding:256
#[test]
fn gain_the_global_steal_fee_before_attacking_blind_hq() {
    let mut p = access_position(json!({"clicks":2,
        "runner":{"credits":2,"hand":vec!["unity";5]},
        "corp":{"hand":["next_big_thing"]},
        "servers":[{"id":"remote1","ice":["maskirovka"],"root":[{"id":"magistrate_revontulet","rezzed":true}]},
            {"id":"rd","ice":["maskirovka"]}]
    }));
    p.game.runner.points = p.game.goal - 3;
    p.opponent = List::from([
        (id("next_big_thing").unwrap(), 3),
        (id("magistrate_revontulet").unwrap(), 3),
        (id("maskirovka").unwrap(), 3),
    ]);
    for (cash, clicks) in [(2, 2), (3, 1)] {
        p.game.runner.credits = cash;
        p.game.runner.clicks = clicks;
        let menu = p
            .game
            .actions()
            .into_iter()
            .filter(|a| matches!(a, Action::Credit | Action::Draw | Action::Run(_)))
            .collect::<Vec<_>>();
        let v = p.game.observe(Runner, &menu).unwrap();
        let d = decide(&v, &p.memory, p.context()).unwrap();
        assert_eq!(
            menu[d.index],
            if cash == 2 {
                Action::Credit
            } else {
                Action::Run("hq".into())
            }
        );
    }
    assert!(play(&mut p, "hq"));
    assert_eq!(p.game.winner, Some(Runner));
    assert_eq!(p.game.runner.scored[0].id, id("next_big_thing").unwrap());
}

#[test]
fn a_wide_run_can_sample_the_whole_hand_before_the_corp_installs() {
    for (size, destination) in [(2, "hq"), (6, "rd")] {
        let mut p = access_position(json!({
            "runner":{"hand":["jailbreak"],"credits":9},
            "corp":{"deck":vec!["offworld_office";3],"hand":vec!["hedge_fund";size]}
        }));
        p.own = List::from([(id("conduit").unwrap(), 1), (id("jailbreak").unwrap(), 1)]);
        p.opponent = List::from([
            (id("offworld_office").unwrap(), 3),
            (id("hedge_fund").unwrap(), 12),
        ]);
        p.choose(|a| a.kind == "play" && a.id == id("jailbreak").ok());
        let first = p.pick();
        assert_eq!(first.mode.as_deref(), Some(destination));
        std::mem::swap(&mut p.game.corp.hand[0], &mut p.game.corp.deck[0]);
        assert_eq!(p.pick().mode, first.mode);
    }
}

// runFunding:280
#[test]
fn paid_multiaccess_retains_the_steal_fee_including_run_accounts() {
    for extra in [0, 1] {
        let mut p = access_position(json!({
            "runner":{"credits":3},"corp":{"hand":vec!["next_big_thing";3]},
            "servers":[{"id":"remote1","root":[{"id":"magistrate_revontulet","rezzed":true}]}],
            "rig":["cupellation","cezve"]
        }));
        let tool = p.game.rig[0].uid;
        p.game.rig[1].credits = extra;
        let mut hosted = p.game.corp.deck.pop().unwrap();
        hosted.host = Some(tool);
        p.game.hosted.push(hosted);
        p.opponent = List::from([
            (id("next_big_thing").unwrap(), 3),
            (id("magistrate_revontulet").unwrap(), 3),
        ]);
        assert!(play(&mut p, "hq"));
        assert_eq!(
            p.game.runner.discard.iter().any(|f| f.uid == tool),
            extra == 1
        );
        assert_eq!(p.game.rig.iter().any(|f| f.uid == tool), extra == 0);
        assert_eq!(p.game.runner.scored.len(), 1);
    }
}

// runFunding:296
#[test]
fn spent_reductions_and_self_trash_do_not_cover_a_second_layer() {
    for (layers, copies, spent, strength, yes) in [
        (1, 1, false, None, true),
        (1, 1, true, None, false),
        (1, 1, true, Some(0), true),
        (2, 1, false, None, false),
        (2, 2, false, None, true),
    ] {
        let mut p = defended(
            "hq",
            json!(vec!["afshar"; layers]),
            json!(vec!["arruaceiras_crew"; copies]),
            30,
        );
        p.game.corp.hand[0].id = id("hedge_fund").unwrap();
        p.level = 1;
        let mut v = p.observe();
        if spent {
            v.rig[0].used[0] = true;
        }
        if let Some(n) = strength {
            v.servers.iter_mut().find(|s| s.id == "hq").unwrap().ice[0].strength = Some(n);
        }
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(
            s.run("hq", 0) > 0,
            yes,
            "layers={layers} copies={copies} spent={spent} strength={strength:?}"
        );
    }
}
