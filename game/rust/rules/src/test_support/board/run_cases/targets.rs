//! The action, the address picker and the eventual toll are separate
//! decisions. Cost changes between them must survive a suspended choice.
use super::*;
use crate::runner::{Choice as Pick, Pending};
use serde_json::json;

fn cold(g: &mut Game, site: &str, n: i16) -> Uid {
    let uid = rez(g, "cold_site_server", site);
    g.piece_mut(uid).unwrap().power = n;
    uid
}

fn actions(g: &Game, card: Uid) -> impl Iterator<Item = Action> {
    g.actions()
        .into_iter()
        .filter(move |a| matches!(a,Action::Ability{uid,..}|Action::Play{uid,..} if *uid==card))
}

fn action(g: &Game, card: Uid) -> Action {
    actions(g, card)
        .next()
        .unwrap_or_else(|| panic!("missing {:?} in {:?}", piece(g, card).id, g.actions()))
}

fn launch(g: &mut Game, card: Uid) {
    let a = action(g, card);
    g.apply(a).unwrap();
}

fn choice(g: &Game, card: Uid) -> Value {
    view::action(g, &action(g, card))
}

fn mentions(value: &Value, token: &str) -> usize {
    match value {
        Value::String(s) => usize::from(s.contains(token)),
        Value::Object(m) => m.values().map(|v| mentions(v, token)).sum(),
        Value::Array(a) => a.iter().map(|v| mentions(v, token)).sum(),
        _ => 0,
    }
}
fn named(v: &Value, id_name: &str) -> usize {
    mentions(v, &id(id_name).unwrap().card().title)
}

fn settle(g: &mut Game) {
    drive(
        g,
        |g| g.run.is_none() && matches!(g.phase, Phase::Response | Phase::Action),
        |_, _| None,
    );
}

// runTargets:7
#[test]
fn only_fresh_centrals_are_quoted_and_the_initiating_copy_pays() {
    let mut g = table();
    let red = put(&mut g, "red_team", "");
    put(&mut g, "palisade", "new");
    g.this_turn.ran.push("hq".into());
    click_window(&mut g);
    let before = g.runner.credits;
    let quoted = choice(&g, red);
    assert_eq!(quoted["runTargets"], json!(["rd", "archives"]));
    launch(&mut g, red);
    let mut g = restore(&g);
    assert!(matches!(g.runner_pending,Some(Pending::Route{source,..}) if source==red));
    let destinations: Vec<_> = g
        .actions()
        .iter()
        .map(|a| view::action(&g, a)["mode"].clone())
        .collect();
    assert_eq!(json!(destinations), quoted["runTargets"]);
    g.apply(Action::Runner(Pick::Run("archives".into())))
        .unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 3);
    assert_eq!(piece(&g, red).credits, 9);
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    assert_eq!(choice(&g, red)["runTargets"], json!(["rd"]));
}

// runTargets:26
#[test]
fn a_refunded_click_funds_the_only_remote_without_trashing_the_source() {
    let mut g = table();
    let hannah = put(&mut g, "hannah_wheels_pilintra", "");
    cold(&mut g, "new", 1);
    click_window(&mut g);
    g.runner.clicks = 1;
    let choices: Vec<_> = actions(&g, hannah).map(|a| view::action(&g, &a)).collect();
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0]["runTargets"], json!(["remote1"]));
    assert!(choices[1].get("runTargets").is_none());
    g.manual_windows[Runner as usize] = false;
    launch(&mut g, hannah);
    let mut g = restore(&g);
    assert!(matches!(g.runner_pending,Some(Pending::RunToll{source,..}) if source==hannah));
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Action::Runner(Pick::Run(_))))
    );
    g.apply(Action::Runner(Pick::Confirm(true))).unwrap();
    settle(&mut g);
    assert!(g.rig.iter().any(|p| p.uid == hannah));
    assert_eq!(g.runner.clicks, 0);
    assert_eq!(g.this_turn.ran.servers(), ["remote1"]);
}

// runTargets:47
#[test]
fn a_blocked_sole_server_reports_the_rule_and_finishes_the_event() {
    let mut g = table();
    g.active = Corp;
    rez(&mut g, "front_company", "new");
    put(&mut g, "palisade", "remote1");
    g.active = Runner;
    let event = add(&mut g, "bravado");
    click_window(&mut g);
    let quoted = choice(&g, event);
    assert_eq!(quoted["runTargets"], json!([]));
    launch(&mut g, event);
    let mut g = restore(&g);
    let v = board(&g, Runner);
    for reason in [
        &quoted["playWarningMessage"],
        &v["prohibitedRuns"]["remote1"],
    ] {
        assert_eq!(named(reason, "front_company"), 1, "{reason}");
        assert_eq!(
            mentions(
                reason,
                "first run each turn cannot be made against a remote"
            ),
            1
        );
    }
    let menu = g.actions();
    assert_eq!(menu.len(), 1);
    assert_eq!(
        view::action(&g, &menu[0])["labelMessage"]["key"],
        "Continue without running"
    );
    g.apply(menu[0].clone()).unwrap();
    settle(&mut g);
    assert!(g.this_turn.ran.is_empty() && g.runner.discard.iter().any(|p| p.uid == event));
}

fn earth(g: &mut Game, face: u8) {
    g.corp.identity.id = id("earth_station_sea_headquarters").unwrap();
    g.corp.identity.face = face;
}

// runTargets:73
#[test]
fn the_action_groups_visible_tolls_by_print_and_the_warning_names_only_short_currencies() {
    let mut g = table();
    earth(&mut g, 0);
    cold(&mut g, "hq", 1);
    cold(&mut g, "hq", 1);
    let hidden = put(&mut g, "reduced_service", "hq");
    g.piece_mut(hidden).unwrap().power = 2;
    let event = add(&mut g, "chastushka");
    click_window(&mut g);
    let basic = view::action(&g, &Action::Run("hq".into()));
    let cost = &basic["costExplanation"];
    assert_eq!(named(cost, "cold_site_server"), 1);
    assert_eq!(named(cost, "earth_station_sea_headquarters"), 1);
    assert_eq!(cost["args"]["separator"], "\n");
    for line in [&cost["args"]["0"], &cost["args"]["1"]] {
        let site = named(line, "cold_site_server") == 1;
        assert_eq!(line["args"]["separator"], " +");
        let debit = &line["args"]["1"];
        assert_eq!(
            submessage(debit, "{0}₡").unwrap()["args"]["0"],
            if site { 2 } else { 1 }
        );
        if site {
            assert_eq!(submessage(debit, "{0}[click]").unwrap()["args"]["0"], 2);
        } else {
            assert!(submessage(debit, "{0}[click]").is_none());
        }
    }
    assert_eq!(
        (basic["clickCost"].as_u64(), basic["creditCost"].as_u64()),
        (Some(3), Some(3))
    );
    g.runner.clicks = 2;
    for bank in [6, 4] {
        g.runner.credits = bank;
        let a = action(&g, event);
        let q = g.run_offer(&a).unwrap();
        assert_eq!(q.short.len(), 1);
        assert_eq!(q.short[0].missing.clicks, 1);
        assert_eq!(q.short[0].missing.credits, 6 - bank);
        let warning = &view::action(&g, &a)["playWarningMessage"];
        assert_eq!(named(warning, "cold_site_server"), 1);
        assert_eq!(
            named(warning, "earth_station_sea_headquarters"),
            usize::from(bank == 4)
        );
        assert_eq!(named(warning, "reduced_service"), 0);
        assert_eq!(mentions(warning, &g.handle(piece(&g, hidden))), 0);
        assert_eq!(mentions(warning, "[click]"), 2);
        let gap = &submessage(warning, "You’ll be {0} short to run {1}.").unwrap()["args"]["0"];
        assert_eq!(submessage(gap, "{0}[click]").unwrap()["args"]["0"], 1);
        if bank == 4 {
            assert_eq!(gap["key"], "{first} + {second}");
            assert_eq!(submessage(gap, "{0}₡").unwrap()["args"]["0"], 2);
        } else {
            assert!(submessage(gap, "{0}₡").is_none());
        }
    }
}

// runTargets:105
#[test]
fn only_a_click_is_short_but_the_refusal_retains_each_active_face() {
    let mut g = table();
    earth(&mut g, 1);
    let identity = g.corp.identity.uid;
    let fee = cold(&mut g, "new", 1);
    let event = add(&mut g, "overclock");
    click_window(&mut g);
    g.runner.clicks = 1;
    g.runner.credits = 8;
    assert_eq!(
        choice(&g, event)["runTargets"],
        json!(["hq", "rd", "archives"])
    );
    launch(&mut g, event);
    let choose = Action::Runner(Pick::Run("remote1".into()));
    let warning = &view::action(&g, &choose)["playWarningMessage"];
    assert_eq!(named(warning, "cold_site_server"), 1);
    assert_eq!(named(warning, "earth_station_sea_headquarters"), 0);
    g.apply(choose).unwrap();
    let mut g = restore(&g);
    let prompt = &board(&g, Runner)["promptMessage"];
    assert_eq!(named(prompt, "cold_site_server"), 1);
    assert_eq!(
        mentions(prompt, &g.corp.identity.id.card().faces[0].title),
        1,
        "{prompt}"
    );
    assert_eq!(g.actions().len(), 1);
    g.begin_recording();
    g.apply(g.actions()[0].clone()).unwrap();
    assert!(g.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::RunRefused{unaffordable:true,sources,..} if sources.iter().any(|(s,f)|s.uid==identity&&*f==1)&&sources.iter().any(|(s,_)|s.uid==fee))));
}

// runTargets:162
#[test]
fn an_unaffordable_sole_target_requires_a_refusal_without_erasing_the_click() {
    let mut g = table();
    cold(&mut g, "new", 2);
    put(&mut g, "palisade", "remote1");
    let event = add(&mut g, "bravado");
    click_window(&mut g);
    g.runner.clicks = 2;
    let quoted = choice(&g, event);
    assert_eq!(quoted["runTargets"], json!([]));
    assert!(quoted["secondary"] == true && !quoted["playWarningMessage"].is_null());
    g.manual_windows[Runner as usize] = false;
    launch(&mut g, event);
    let mut g = restore(&g);
    assert!(
        matches!(g.runner_pending,Some(Pending::RunToll{source,ref server,..}) if source==event&&server=="remote1")
    );
    let prompt = &board(&g, Runner)["promptMessage"];
    assert_eq!(mentions(prompt, "can’t pay"), 1);
    for (key, arg) in [("{n} credits", "n"), ("{0} clicks", "0")] {
        assert_eq!(mentions(prompt, key), 1);
        assert_eq!(submessage(prompt, key).unwrap()["args"][arg], 2);
    }
    assert_eq!(submessage(prompt, "Server {n}").unwrap()["args"]["n"], "1");
    assert_eq!(g.actions().len(), 1);
    g.apply(g.actions()[0].clone()).unwrap();
    assert!(g.this_turn.ran.is_empty());
    assert_eq!(g.runner.clicks, 1);
}

/// The return trip and its price require distinct decisions, even if
/// there is a single valid destination. Only pick mandatory options
/// at unrelated prompts.
fn trips(g: &mut Game, event: Uid) -> (Vec<Value>, usize) {
    launch(g, event);
    let mut offered = vec![];
    let mut accepted = 0;
    drive(
        g,
        |g| g.run.is_none() && matches!(g.phase, Phase::Response | Phase::Action),
        |g, menu| {
            assert!(view::action(g, &menu[0])["trigger"].is_null(), "{menu:?}");
            if let Some(prompt) = &g.prompt
                && matches!(prompt.effect, crate::Effect::FollowUpRun)
            {
                assert_eq!(prompt.source, event);
                assert_eq!(g.run.as_ref().unwrap().phase, Window::RunEnd);
                let yes = Action::Answer(true);
                offered.push(view::action(&restore(g), &yes)["labelMessage"].clone());
                return Some(yes);
            }
            if let Some(Pending::RunToll { source, .. }) = g.runner_pending {
                assert_eq!(source, event);
                let yes = Action::Runner(Pick::Confirm(true));
                assert!(restore(g).actions().contains(&yes));
                accepted += 1;
                return Some(yes);
            }
            menu.iter()
                .find(|a| matches!(a, Action::Runner(Pick::Run(_))))
                .cloned()
        },
    );
    (offered, accepted)
}

// runTargets:228
#[test]
fn last_click_quotes_only_the_free_second_site() {
    for name in ["aircheck", "trick_shot"] {
        for free in [false, true] {
            let mut g = table();
            cold(&mut g, "new", 1);
            if free {
                put(&mut g, "nico_campaign", "new");
            }
            let event = add(&mut g, name);
            click_window(&mut g);
            g.runner.clicks = 1;
            let (offers, tolls) = trips(&mut g, event);
            assert_eq!(tolls, 0);
            assert_eq!(offers.len(), usize::from(free), "{name}");
            assert_eq!(g.this_turn.ran.len(), 1 + usize::from(free));
            assert!(!g.this_turn.ran.servers().iter().any(|s| s == "remote1"));
            if free {
                assert_eq!(offers[0]["key"], "Run {0}");
                assert_eq!(
                    offers[0]["args"]["0"],
                    json!({"key":"Server {n}","args":{"n":"2"}})
                );
                assert_eq!(g.this_turn.ran.servers()[1], "remote2");
            }
        }
    }
}

// runTargets:252
#[test]
fn between_runs_money_can_fund_the_next_toll_but_run_only_money_cannot() {
    for mode in ["aircheck", "trick_shot", "bounty"] {
        let mut g = table();
        cold(&mut g, "new", 1);
        if mode == "bounty" {
            put(&mut g, "info_bounty", "");
            g.runner_state.this_turn.mark = Some("rd".into());
        }
        let event = add(&mut g, if mode == "bounty" { "trick_shot" } else { mode });
        click_window(&mut g);
        g.runner.clicks = 2;
        g.runner.credits = 1;
        g.manual_windows[Runner as usize] = false;
        let (offers, tolls) = trips(&mut g, event);
        let funded = mode != "trick_shot";
        assert_eq!(
            (offers.len(), tolls),
            (usize::from(funded), usize::from(funded)),
            "{mode}"
        );
        assert_eq!(g.this_turn.ran.len(), 1 + usize::from(funded));
        assert_eq!(g.runner.clicks, u8::from(!funded));
        assert_eq!(g.runner.credits, i16::from(mode == "bounty"));
    }
}

fn submessage<'a>(message: &'a Value, key: &str) -> Option<&'a Value> {
    if message["key"] == key {
        return Some(message);
    }
    message["args"]
        .as_object()?
        .values()
        .find_map(|m| submessage(m, key))
}

fn short(warning: &Value, currency: &str) {
    let claim = submessage(warning, "You’ll be {0} short to run {1}.")
        .unwrap_or_else(|| panic!("missing shortfall in {warning}"));
    assert_eq!(claim["args"]["0"], json!({"key":currency,"args":{"0":1}}));
}

// runTargets:279
#[test]
fn the_ability_cost_is_mandatory_even_when_the_run_it_grants_will_fail() {
    for (name, server, clicks) in [
        ("stargate", "rd", 1),
        ("conduit", "rd", 1),
        ("baker", "archives", 1),
        ("beatriz_friere_gonzalez", "hq", 2),
    ] {
        let mut g = table();
        let ability = put(&mut g, name, "");
        cold(&mut g, server, 1);
        click_window(&mut g);
        g.runner.clicks = clicks - 1;
        assert!(actions(&g, ability).next().is_none(), "{name}");
        g.runner.credits = 1;
        g.runner.clicks = clicks;
        let offered = choice(&g, ability);
        assert_eq!(offered["runTargets"], json!([]), "{name}");
        assert_eq!(offered["secondary"], true);
        let warning = &offered["playWarningMessage"];
        short(warning, "{0}[click]");
        let limited = matches!(name, "baker" | "stargate");
        assert_eq!(mentions(warning, "again this turn"), usize::from(limited));
        assert_eq!(mentions(warning, "spend {0}"), 1);
        let paid = submessage(warning, "You’ll still spend {0}.").unwrap();
        assert_eq!(
            paid["args"]["0"],
            json!({"key":"{0}[click]","args":{"0":clicks}})
        );
        g.runner.clicks += 1;
        let affordable = choice(&g, ability);
        assert_eq!(affordable["runTargets"], json!([server]));
        assert!(affordable.get("playWarningMessage").is_none());
        g.runner.credits = 0;
        let refused = choice(&g, ability);
        assert_eq!(refused["runTargets"], json!([]));
        short(&refused["playWarningMessage"], "{0}₡");
        for field in ["labelMessage", "terms"] {
            assert_eq!(refused[field], affordable[field]);
        }
        launch(&mut g, ability);
        let mut g = restore(&g);
        let message = &board(&g, Runner)["promptMessage"];
        assert_eq!(mentions(message, "can’t pay"), 1, "{message}");
        for (token, arg) in [("{n} credit", "n"), ("{0} click", "0")] {
            assert_eq!(mentions(message, token), 1, "{message}");
            assert_eq!(submessage(message, token).unwrap()["args"][arg], 1);
        }
        assert_eq!(g.actions(), [Action::Runner(Pick::Pass)]);
        g.apply(Action::Runner(Pick::Pass)).unwrap();
        assert_eq!(g.runner.clicks, 1);
        assert!(g.this_turn.ran.is_empty());
        if limited {
            drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
            assert!(actions(&g, ability).next().is_none());
        }
    }
}

// runTargets:380
#[test]
fn risky_launches_disclose_irreversible_costs_without_offering_quick_targets() {
    for (name, site) in [
        ("eru_ayase_pessoa", "archives"),
        ("finality", "rd"),
        ("light_the_fire", "new"),
    ] {
        let mut g = table();
        let card = if name == "finality" {
            add(&mut g, name)
        } else {
            put(&mut g, name, "")
        };
        add(&mut g, "sure_gamble");
        cold(&mut g, site, 1);
        click_window(&mut g);
        g.runner.clicks = 2;
        let affordable = choice(&g, card);
        assert!(
            affordable.get("runTargets").is_none()
                && affordable.get("playWarningMessage").is_none(),
            "{affordable}"
        );
        g.runner.clicks = 1;
        let offered = choice(&g, card);
        assert_eq!(offered["runTargets"], json!([]), "{name}");
        assert_eq!(offered["secondary"], true);
        let warning = &offered["playWarningMessage"];
        short(warning, "{0}[click]");
        let takes_tag = name == "eru_ayase_pessoa";
        assert_eq!(
            mentions(
                warning,
                if takes_tag {
                    "Take {0} tag"
                } else {
                    "{0} core damage"
                }
            ),
            1
        );
        assert_eq!(
            mentions(warning, "Trash this card"),
            usize::from(name == "light_the_fire")
        );
        assert_eq!(mentions(warning, "again this turn"), usize::from(takes_tag));
        assert_eq!(offered["labelMessage"], affordable["labelMessage"]);
        assert_eq!(g.runner.tags + u16::from(g.runner.core), 0);
        let zone = if name == "finality" {
            &g.runner.hand
        } else {
            &g.rig
        };
        assert!(zone.iter().any(|p| p.uid == card));
        launch(&mut g, card);
        let mut g = restore(&g);
        settle(&mut g);
        assert_eq!(g.runner.clicks, 0);
        assert!(g.this_turn.ran.is_empty());
        if takes_tag {
            assert_eq!(g.runner.tags, 1);
            g.runner.clicks = 1;
            drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
            assert!(actions(&g, card).next().is_none());
        } else {
            assert_eq!(g.runner.core, 1);
            assert!(g.runner.discard.iter().any(|p| p.uid == card));
        }
    }
}

#[test]
fn smart_defers_the_unfunded_trip_without_removing_manual_order_or_consent() {
    let mut g = table();
    cold(&mut g, "new", 1);
    let payout = put(&mut g, "info_bounty", "");
    g.runner_state.this_turn.mark = Some("rd".into());
    let event = add(&mut g, "trick_shot");
    click_window(&mut g);
    g.runner.clicks = 2;
    g.runner.credits = 1;
    launch(&mut g, event);
    drive(
        &mut g,
        |g| at(g, Window::RunEnd) && g.actions().len() > 1,
        |_, _| None,
    );
    let mut manual = restore(&g);
    let choices = manual.actions();
    let explicit = Action::Encounter(Choice::Order(payout));
    assert!(choices.contains(&explicit));
    assert!(choices.contains(&Action::Encounter(Choice::Order(event))));
    assert_eq!(manual.automatic_run_choice(&choices), None);
    let mut smart = restore(&g);
    smart.manual_windows[Runner as usize] = false;
    assert_eq!(smart.actions(), choices);
    let auto = smart.automatic_run_choice(&choices).unwrap();
    assert_eq!(choices[auto], explicit);
    manual.apply(explicit).unwrap();
    smart.resolve_forced().unwrap();
    assert_eq!(smart.actions(), manual.actions());
    assert!(smart.actions().contains(&Action::Answer(false)));
    assert!(smart.actions().contains(&Action::Answer(true)));
    for game in [&mut smart, &mut manual] {
        assert_eq!(game.runner.credits, 2);
        game.apply(Action::Answer(false)).unwrap();
        assert_eq!(game.this_turn.ran.len(), 1);
        assert_eq!(game.runner.credits, 2);
        assert_eq!(game.runner.clicks, 1);
    }
}
