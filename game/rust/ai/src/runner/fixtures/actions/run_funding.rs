//! Public route prices and actual choices share the same dealt position.
//! Force even the rejected expeditions, then compare the settled result.
use super::*;
use trace7_rules::Side::Corp;

#[test]
fn a_wage_can_collect_the_final_installment_before_playing_a_transaction() {
    for stored in [3, 6] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":4,"hand":["sure_gamble","inti","inti","inti"]},
            "rig":[{"id":"telework_contract","counters":{"credit":stored}}]
        }));
        p.opponent.insert(id("hedge_fund").unwrap(), 3);
        assert_eq!(p.step().id, id("telework_contract").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 7);
        assert_eq!(p.step().id, id("sure_gamble").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 11);
    }
}

#[test]
fn run_income_can_replace_a_wage_only_with_a_known_funded_breach() {
    for hidden in [false, true] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":4,"hand":["sure_gamble","sure_gamble","sure_gamble"]},
            "corp":{"discard":[{"id":"hedge_fund","faceup":!hidden}]},
            "rig":[{"id":"red_team","counters":{"credit":3}},
                   {"id":"pennyshaver","counters":{"credit":1}}],
            "servers":[{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["palisade"]}]
        }));
        p.opponent.insert(id("hedge_fund").unwrap(), 3);
        let view = p.observe();
        let seat = Seat::new(&view, &p.memory, p.context());
        assert_eq!(seat.earning_run().is_some(), !hidden);
        if !hidden {
            assert_eq!(p.step().id, id("red_team").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 7);
            assert_eq!(p.step().id, id("sure_gamble").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 11);
        }
    }
}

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
        s.credits + v.corp.bad_pub + s.runner_accounts(s.server(server)).ordinary,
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

#[test]
fn a_fresh_rez_sets_the_encounter_strength_only_for_that_turn() {
    let mut p = defended(
        "hq",
        json!([{"id":"gatekeeper","rezzed":false}]),
        json!(["gordian_blade"]),
        2,
    );
    let print = id("gatekeeper").unwrap();
    p.game.corp.credits = 3;
    let check = |s: &Seat<'_>| {
        let site = s.server("hq");
        s.guard_strength(&site.ice[0], site)
    };
    // The Corp can price its own rez. The Runner needs a remembered
    // print or an explicit hypothesis, even when the Corp can pay.
    assert_eq!(super::allocation::inspect(&mut p, Corp, check), Some(6));
    assert_eq!(super::allocation::inspect(&mut p, Runner, check), None);
    p.game.server_mut("hq").unwrap().ice[0].runner_seen = true;
    for practice in [false, true] {
        p.practice = practice;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let site = s.server("hq");
        let slot = &site.ice[0];
        assert_eq!(slot.seen_id, Some(print));
        assert_eq!(check(&s), Some(6));
        let layer = s.rez_layer(slot, print, site);
        assert_eq!(s.guard_strength(&layer, site), Some(6));
        assert!(s.row_price(&layer).unwrap() > s.credits);
        let mut blank = slot.clone();
        blank.suppressed = true;
        assert_eq!(s.rez_layer(&blank, print, site).strength, Some(0));
        assert!(passage(&p, "hq").is_none());
        p.game.corp.credits = 2;
        assert!(passage(&p, "hq").is_some());
        p.game.corp.credits = 3;
    }
    p.apply(Action::Run("hq".into()));
    for _ in 0..8 {
        if p.game.side == Corp && p.observe().offers.iter().any(|a| a.kind == "rez") {
            p.choose(|a| a.kind == "rez");
            break;
        }
        p.pass();
    }
    assert_eq!(p.game.corp.credits, 0);
    assert_eq!(super::allocation::inspect(&mut p, Runner, check), Some(6));
    p.game.serial += 1;
    assert_eq!(super::allocation::inspect(&mut p, Runner, check), Some(0));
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
        let toll = s.row_price(&s.server("hq").ice[1]).unwrap();
        p.game.runner.credits = toll as i16 - i16::from(!enough);
        assert_eq!(reach(&p, "hq"), enough);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let outer = &s.server("hq").ice[1];
        let quote = passage(&p, "hq").and_then(|_| s.row_price(outer));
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

#[test]
fn sell_a_virus_to_fund_a_winning_theft_before_the_next_growth() {
    let mut p = pilot(
        "spar-shaper",
        json!({"clicks":2,"runner":{"credits":0,"hand":["sure_gamble"]},
             "rig":[{"id":"fermenter","counters":{"virus":2}}],
             "servers":[{"id":"remote1","root":["napd_contract"]}]}),
    );
    p.game.runner.points = p.game.goal - 2;
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    p.own = List::from([
        (id("sure_gamble").unwrap(), 9),
        (id("fermenter").unwrap(), 1),
    ]);
    p.opponent = List::from([
        (id("napd_contract").unwrap(), 1),
        (id("hedge_fund").unwrap(), 8),
    ]);
    let sale = p.step();
    assert_eq!(
        (sale.kind.key(), sale.id),
        ("ability", id("fermenter").ok())
    );
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 4);
    assert!(p.game.rig.is_empty());
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert_eq!(p.game.runner.credits, 0);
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
            assert_eq!(s.row_price(layer), Some(6));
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
                seat.row_price(ice),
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
    assert_eq!(seat.row_price(&candidate), None);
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

#[test]
fn the_first_archives_success_earns_a_draw_and_conditional_credit_once() {
    for (identity, income) in [
        ("nova_initiumia_catalyst_impetus", 1),
        ("esa_afontov_eco_insurrectionist", 0),
    ] {
        let mut p = access_position(json!({
            "runner":{"identity":identity, "hand":["sure_gamble"],"deck":["surfer","corroder"]},
            "rig":["dreamnet"]
        }));
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.first_success_bonus(), (1, income));
        let first = s.run("archives", 0);
        p.apply(Action::Run("archives".into()));
        settle(&mut p);
        let after = p.observe();
        let next = Seat::new(&after, &p.memory, p.context());
        assert_eq!(after.runner.credits, v.runner.credits + income);
        assert_eq!(after.runner.hand_size, v.runner.hand_size + 1);
        assert_eq!(next.first_success_bonus(), (0, 0));
        assert!(first > next.run("archives", 0));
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
    p.choose(|a| a.pick_purpose == Some(PickPurpose::Run) && a.mode.as_deref() == Some("hq"));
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

#[test]
fn buy_stealth_accesses_to_either_pile_but_stop_when_every_card_is_covered() {
    for (site, size, paid) in [("hq", 2, 1), ("rd", 2, 2), ("hq", 1, 0), ("rd", 1, 0)] {
        let mut p = access_position(json!({
            "runner": {"credits":0},
            "corp":{"hand":["offworld_office","hedge_fund"]},
            "rig":["mu_safecracker", {"id":"penumbral_toolkit","counters":{"credit":4}}]
        }));
        if site == "rd" {
            p.game.corp.deck.truncate(size);
            p.game.corp.deck[size - 1].id = id("offworld_office").unwrap();
            p.game.corp.hand.clear();
        } else {
            p.game.corp.hand.truncate(size);
        }
        let battery = p.game.rig[1].uid;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let price = s.paid_access_bonus(s.server(site), 1, None, 0, 0);
        assert_eq!(price.map_or(0, |b| b.cost), i64::from(paid));
        // The forecast bank already contains the installed balance.
        let (_, left, _) = s.price_breach(s.server(site), Access::None, None, 4, 0, 0);
        assert_eq!(left, 4 - i64::from(paid));
        assert!(
            s.paid_access_bonus(s.server(site), 1, None, 30, 4)
                .is_none()
        );
        assert!(play(&mut p, site), "{site} size {size}");
        assert_eq!(
            p.game.piece(battery).unwrap().credits,
            4 - paid,
            "{site} size {size}"
        );
    }
}

#[test]
fn both_seats_see_resolved_grants_and_spend_first_breach_allowances_once() {
    let mut p = access_position(json!({
        "corp":{"hand":vec!["hedge_fund";6],"deck":vec!["ice_wall";5]},
        "rig":["climactic_showdown","docklands_pass"]
    }));
    // Black Hat and a resolved Climactic Showdown.
    p.game.turn_effects.central_extra_access = 2;
    p.game
        .runner_state
        .turn_effects
        .next_main_access
        .push((p.game.rig[0].uid, p.game.serial, 2));
    for (hq, rd) in [(6, 5), (3, 3)] {
        for side in [Corp, Runner] {
            super::allocation::inspect(&mut p, side, |seat| {
                assert_eq!(seat.central_quota(false, false).width(0), hq);
                assert_eq!(seat.central_quota(true, false).width(0), rd);
            });
        }
        if hq == 6 {
            super::allocation::attack(&mut p, "hq");
        }
    }
}

#[test]
fn paid_depth_triggers_the_multiaccess_bonus_once_with_or_without_an_event() {
    let p = access_position(json!({
        "corp":{"deck":vec!["hedge_fund";5]},
        "rig":["pretty_mary_da_silva","mu_safecracker",
             {"id":"penumbral_toolkit","counters":{"credit":4}}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let event = id("jailbreak").unwrap();
    let instruction = definition(event).unwrap().play_runs().next().unwrap().run;
    for (access, via, expected) in [
        (Access::None, None, 3),
        (instruction.extra_access, Some(event), 4),
    ] {
        let (quota, _, _) = seat.price_breach(seat.server("rd"), access, via, 5, 0, 0);
        assert_eq!(seat.access_width(true, quota, via), expected);
    }
}

#[test]
fn an_active_grid_blocks_a_success_purchase_but_not_a_loaded_breach_bonus() {
    let mut p = access_position(json!({
        "corp":{"hand":vec!["offworld_office";3]},
        "servers":[{"id":"hq","root":[{"id":"crisium_grid","rezzed":true}]}],
        "rig":["mu_safecracker",{"id":"penumbral_toolkit","counters":{"credit":4}},"cupellation"]
    }));
    let quote = |p: &Pilot| {
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        s.paid_access_bonus(s.server("hq"), 1, None, 4, 0)
    };
    assert!(quote(&p).is_none());
    let mut card = p.game.corp.deck.pop().unwrap();
    card.host = Some(p.game.rig[2].uid);
    p.game.hosted.push(card);
    assert_eq!(quote(&p).unwrap().extra, 2);
}

#[test]
fn install_ice_removal_to_reach_an_advanced_winning_remote() {
    let mut p = access_position(json!({
        "clicks":2,
        "runner":{"credits":10,"hand":["arruaceiras_crew","tread_lightly","tread_lightly","surfer","surfer"]},
        "servers":[{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":2}}],
                    "ice":[{"id":"afshar","rezzed":true}]}]
    }));
    p.game.turn = 12;
    p.game.corp.points = 4;
    p.game.runner.points = 4;
    p.opponent = List::from([
        (id("hedge_fund").unwrap(), 8),
        (id("afshar").unwrap(), 1),
        (id("project_atlas").unwrap(), 1),
    ]);
    assert_eq!(p.step().id, id("arruaceiras_crew").ok());
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 6);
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

#[test]
fn repeated_hq_denial_spends_the_remaining_bank_once_per_success() {
    let mut p = access_position(json!({
        "runner":{"credits":5},
        "corp":{"credits":3,"hand":["hedge_fund"]},
        "rig":["lamprey","lamprey"]
    }));
    for loss in [2, 1, 0] {
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.success_drain("hq", v.corp.credits), loss);
        assert_eq!(s.success_drain("rd", v.corp.credits), 0);
        p.apply(Action::Run("hq".into()));
        settle(&mut p);
        assert_eq!(p.observe().corp.credits, v.corp.credits - loss);
    }
}

#[test]
fn both_seats_price_a_pair_of_payable_stops_before_the_winning_run() {
    let mut p = defended(
        "rd",
        json!(["pop_up_window", "pop_up_window"]),
        json!([]),
        1,
    );
    p.game.runner.clicks = 1;
    p.game.runner.points = p.game.goal - 2;
    p.opponent = List::from([
        (id("pop_up_window").unwrap(), 2),
        (id("offworld_office").unwrap(), 1),
        (id("hedge_fund").unwrap(), 8),
    ]);
    assert_eq!(guard(&mut p, "rd", 0).0, 2);
    assert!(passage(&p, "rd").is_none());
    p.game.bad_pub = 1;
    assert_eq!(passage(&p, "rd").unwrap().credits, 0);
    p.memory = p.memory.observed(&p.observe());
    p.memory
        .knowledge
        .remember_public(&["offworld_office"], &[]);
    assert_eq!(p.step().server.as_deref(), Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn paying_a_row_avoids_break_losses_but_cannot_cover_other_stops() {
    let mut p = defended("hq", json!(["gold_farmer"]), json!([]), 6);
    assert_eq!(guard(&mut p, "hq", 0).0, 6);
    assert_eq!(passage(&p, "hq").unwrap().credits, 0);
    let p = defended("hq", json!(["wotan"]), json!([]), 6);
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    assert_eq!(crate::tolls::row_tolls(&s.server("hq").ice[0].subs), None);
}

#[test]
fn buy_off_damage_on_both_layers_with_an_empty_grip_to_win() {
    let mut p = defended("rd", json!(["pup", "pup"]), json!([]), 4);
    p.game.runner.hand.clear();
    p.game.runner.clicks = 1;
    p.game.runner.points = p.game.goal - 2;
    p.opponent = List::from([
        (id("pup").unwrap(), 2),
        (id("offworld_office").unwrap(), 1),
        (id("hedge_fund").unwrap(), 8),
    ]);
    assert_eq!(guard(&mut p, "rd", 0).0, 4);
    assert_eq!(passage(&p, "rd").unwrap().credits, 0);
    p.memory = p.memory.observed(&p.observe());
    p.memory
        .knowledge
        .remember_public(&["offworld_office"], &[]);
    assert_eq!(p.step().server.as_deref(), Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn withdraw_power_in_the_encounter_only_when_it_can_pay_the_break() {
    for charges in [&[1][..], &[2][..], &[1, 1][..]] {
        let paid = charges.iter().sum::<i64>() >= 2;
        let mut rig = vec![json!("corroder")];
        rig.extend(
            charges
                .iter()
                .map(|n| json!({"id":"coalescence","counters":{"power":n}})),
        );
        let mut p = super::historical_damage::listed_position(
            json!({
                "runner":{"credits":0},
                "corp":{"hand":["offworld_office"]},
                "rig":rig,
                "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true,"counters":{"advancement":3}}]}]
            }),
            &[("ice_wall", 1), ("offworld_office", 1), ("hedge_fund", 8)],
        );
        p.apply(Action::Run("hq".into()));
        for _ in 0..20 {
            if p.game.side != Corp && p.observe().phase == "encounter-ice" {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        assert_eq!(v.phase, "encounter-ice");
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.row_price(s.ice().unwrap()), Some(3));
        assert_eq!(s.fund_encounter().is_some(), paid);
        if paid {
            assert_eq!(p.step().id, id("coalescence").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.points, 2);
        }
    }
}

#[test]
fn free_withdrawals_can_fund_the_whole_last_click_attack() {
    for (cash, clicks) in [(3, 1), (2, 2)] {
        let mut p = super::historical_damage::listed_position(
            json!({
               "clicks":clicks+1,
               "runner":{"credits":cash-1,"hand":vec!["surfer";4], "scored":["project_atlas","project_atlas"]},
               "rig":["corroder",{"id":"coalescence","counters":{"power":2}}],
               "servers":[{"id":"remote1","ice":[{"id":"hadrians_wall","rezzed":true}],
                           "root":[{"id":"offworld_office","counters":{"advancement":3}}]}]
            }),
            &[
                ("hadrians_wall", 1),
                ("offworld_office", 1),
                ("project_atlas", 2),
                ("hedge_fund", 8),
            ],
        );
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        // Establish the normal between-click paid window.
        p.choose(|a| a.kind == "credit");
        p.game.combine().unwrap();
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &p.memory, p.context());
        let mut attacks = crate::runner::preparation::Proposals::default();
        seat.contest_line(None, &crate::Menu::default(), Some(&mut attacks));
        assert!(
            attacks
                .0
                .iter()
                .any(|line| v.offers[line.first].id == id("coalescence").ok()
                    && line.value >= crate::plans::Value::new(0.).win(true))
        );
        // Two withdrawals cost no clicks. Corroder needs five credits
        // for strength and two more to break both stops.
        for _ in 0..clicks + 1 {
            let a = p.step();
            assert!(
                a.kind == "credit" || a.id == id("coalescence").ok(),
                "{a:?}"
            );
            if p.game.can_combine() {
                p.game.combine().unwrap();
            }
            settle(&mut p);
        }
        assert_eq!((p.game.runner.credits, p.game.runner.clicks), (7, 1));
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}
