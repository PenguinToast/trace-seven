use super::*;
mod activated;

use super::super::fixed_game;
use trace7_live::manual::{Action, Phase, Side};

fn boosted() -> Game {
    fixed_game("seat hints", "boosted").trusted_game().clone()
}

fn runner() -> Game {
    let mut game = boosted();
    game.active = Side::Runner;
    game.side = Side::Runner;
    game.phase = Phase::Action;
    game.runner.clicks = 4;
    game.runner.credits = 1;
    game
}

fn install(game: &mut Game, print: &str, balance: i16) -> String {
    let mut p = game.runner.deck.pop().unwrap();
    p.id = id(print).unwrap();
    p.faceup = true;
    p.credits = balance;
    let slot = game.handle(&p);
    game.rig.push(p);
    slot
}

fn in_hand(game: &mut Game, index: usize, name: &str) -> String {
    let print = id(name).unwrap();
    let owner = print.card().side;
    game.player_mut(owner).hand[index].id = print;
    game.handle(&game.player(owner).hand[index])
}

#[test]
fn combined_window_uses_the_seats_own_responses_and_shows_affordability() {
    let mut game = runner();
    let uid = install(&mut game, "cleaver", 0);
    let mut view = json!({
        "turn":game.turn, "side":"runner","active":"runner","decision":"runner",
        "phase":"action","window":"response","runner":{"credits":1},
        "rig":[{"uid":uid,"id":"cleaver"}]
    });
    let hints = explain(&view, &game).unwrap();
    assert!(
        rows(&hints[&uid])
            .iter()
            .any(|hint| hint["kind"] == "pump" && hint["reason"] == short(credits(2), credits(1)))
    );
    game.active = Side::Corp;
    game.runner.credits = 2;
    view["runner"]["credits"] = 2.into();
    view["active"] = "corp".into();
    view["decision"] = "corp".into();
    view["responses"] = json!([{"kind":"ability","dynamic":"pump","card":uid}]);
    let hints = explain(&view, &game).unwrap();
    assert!(!rows(&hints[&uid]).iter().any(|hint| hint["kind"] == "pump"));
    assert!(
        rows(&hints[&uid])
            .iter()
            .any(|hint| hint["kind"] == "break")
    );
}

#[test]
fn disabled_pump_quotes_the_live_attachment_even_before_a_run() {
    let mut game = runner();
    let breaker = install(&mut game, "cleaver", 0);
    let uid = game.rig.last().unwrap().uid;
    let hardware = install(&mut game, "gebrselassie", 0);
    let mut view = json!({
        "turn":game.turn,"side":"runner","active":"runner","decision":"runner",
        "phase":"action","window":"response","runner":{"credits":1},
        "rig":[{"uid":breaker,"id":"cleaver"},{"uid":hardware,"id":"gebrselassie"}]
    });
    for (host, expected) in [
        (None, "expires immediately"),
        (Some(uid), "until the end of this turn"),
    ] {
        game.rig.last_mut().unwrap().host = host;
        view["rig"][1]["host"] = json!(host.map(|_| &breaker));
        let hints = explain(&view, &game).unwrap();
        let pump = rows(&hints[&breaker])
            .iter()
            .find(|hint| hint["kind"] == "pump")
            .unwrap();
        assert_eq!(pump["terms"]["detail"], msg(expected));
        assert_eq!(pump["reason"], short(credits(2), credits(1)));
    }
}

#[test]
fn a_pending_discount_cannot_change_other_hand_prices() {
    let mut game = runner();
    let program = in_hand(&mut game, 0, "cleaver");
    game.runner_state.offer_install_discount(3);
    let view = json!({
        "turn":game.turn, "side":"runner","active":"runner","decision":"runner",
        "phase":"choice","runner":{"hand":[{"uid":program,"id":"cleaver"}]}
    });
    let printed = id("cleaver").unwrap().card().cost.unwrap();
    assert_eq!(
        explain(&view, &game).unwrap()[&program][0]["terms"]["cost"]["args"]["1"],
        credits(printed as u64)
    );
}

#[test]
fn a_hand_shortage_uses_only_accounts_eligible_for_this_event() {
    let mut game = runner();
    let slot = in_hand(&mut game, 0, "sure_gamble");
    install(&mut game, "prepaid_voicepad", 1);
    install(&mut game, "public_terminal", 1);
    game.runner.credits = 3;
    let view = view::view(&game, Side::Runner, &game.actions());
    let hints = explain(&view, &game).unwrap();
    assert_eq!(hints[&slot][0]["reason"], short(credits(5), credits(4)));
    game.runner.credits += 1;
    let view = view::view(&game, Side::Runner, &game.actions());
    assert!(
        rows(&view["actions"])
            .iter()
            .any(|a| a["card"] == slot && a["creditCost"] == 5)
    );
    assert!(explain(&view, &game).is_none_or(|hints| hints[&slot].is_null()));
}

#[test]
fn success_expires_for_carmen_but_not_last_turn_operations() {
    let mut game = boosted();
    game.active = Side::Runner;
    game.turn = 4;
    game.runner.credits = 1;
    game.corp.credits = 1;
    let program = in_hand(&mut game, 0, "carmen");
    let op = in_hand(&mut game, 0, "public_trail");
    let mut view = json!({
        "turn":4, "side":"runner","active":"runner","decision":"runner","phase":"action",
        "corp":{"credits":1,"clicks":3,
            "hand":[{"uid":op,"id":"public_trail"}]},
        "runner":{"clicks":2,"credits":1,
            "hand":[{"uid":program,"id":"carmen"}]}
    });
    for (successful, price) in [(false, 5), (true, 3)] {
        game.this_turn.successful.clear();
        if successful {
            game.this_turn.successful.push("hq".into());
        }
        let row = &explain(&view, &game).unwrap()[&program][0];
        assert_eq!(row["reason"], short(credits(price), credits(1)));
        assert_eq!(row["terms"]["cost"]["args"]["1"], credits(price));
    }
    game.active = Side::Corp;
    game.last_runner.successful.ensure_total(1);
    game.this_turn.successful.clear();
    game.turn = 5;
    view["turn"] = 5.into();
    view["active"] = "corp".into();
    view["decision"] = "corp".into();
    assert_eq!(
        explain(&view, &game).unwrap()[&program][0]["terms"]["cost"]["args"]["1"],
        credits(5)
    );
    view["side"] = "corp".into();
    assert_eq!(
        explain(&view, &game).unwrap()[&op][0]["reason"],
        short(credits(4), credits(1))
    );
    game.last_runner.successful.clear();
    for name in ["public_trail", "complete_image"] {
        let op = in_hand(&mut game, 0, name);
        view["corp"]["hand"][0]["uid"] = json!(op);
        view["corp"]["hand"][0]["id"] = name.into();
        assert_eq!(
            explain(&view, &game).unwrap()[&op][0]["reason"],
            msg("Play only if the Runner made a successful run during their last turn.")
        );
    }
    view["turn"] = 6.into();
    assert!(explain(&view, &game).is_none());
}

#[test]
fn first_program_discount_stacks_with_run_success_and_expires_on_install() {
    let mut game = boosted();
    game.turn = 2;
    game.serial = 2;
    game.active = Side::Runner;
    game.this_turn.successful.push("rd".into());
    game.runner.credits = 10;
    game.runner.clicks = 3;
    for (piece, print) in game
        .runner
        .hand
        .iter_mut()
        .zip(["dzmz_optimizer", "mayfly", "carmen"])
    {
        piece.id = id(print).unwrap();
    }
    let program = game.handle(&game.runner.hand[2]);
    let view = json!({
        "turn":2,"side":"runner","active":"runner","decision":"runner","phase":"response",
        "rig":[{"uid":"rig_0","id":"dzmz_optimizer"}],
        "corp":{},
        "runner":{"hand":[{"uid":program,"id":"carmen"}]}
    });
    for (card, price) in [("dzmz_optimizer", 2), ("mayfly", 3)] {
        game.phase = Phase::Action;
        game.side = Side::Runner;
        let action=game.actions().into_iter()
                .find(|a|matches!(a,Action::Install{uid,..} if game.piece(*uid).unwrap().id.name()==card))
                .unwrap();
        game.apply(action).unwrap();
        let hints = explain(&view, &game).unwrap();
        assert_eq!(
            hints[&program][0]["terms"]["cost"]["args"]["1"],
            credits(price)
        );
    }
}

#[test]
fn slots_are_seat_scoped_and_legal_copies_stay_enabled() {
    let mut game = runner();
    let one = in_hand(&mut game, 0, "sure_gamble");
    let two = in_hand(&mut game, 1, "sure_gamble");
    let variable = in_hand(&mut game, 2, "carmen");
    let mut view = json!({
        "turn":game.turn,"side":"runner","active":"runner","decision":"runner","phase":"action",
        "corp":{"hand":[{"uid":"other","id":"hedge_fund"}]},
        "runner":{"clicks":1,"credits":1,"hand":[
            {"uid":one,"id":"sure_gamble"},{"uid":two,"id":"sure_gamble"},
            {"uid":"unknown"},{"uid":variable,"id":"carmen"},
            {"uid":"expired","id":"sure_gamble"}
        ]},
        "actions":[{"kind":"select","card":two,"key":"signed"}]
    });
    let hints = explain(&view, &game).unwrap();
    assert_eq!(hints.as_object().unwrap().len(), 2);
    assert_eq!(hints[&one][0]["reason"], short(credits(5), credits(1)));
    assert_eq!(hints[&one][0]["terms"]["cost"]["args"]["0"], clicks(1));
    assert!(hints[&one][0].get("key").is_none());
    // Exact prices require no identity information in the public projection.
    assert_eq!(hints[&variable][0]["reason"], short(credits(5), credits(1)));
    view["phase"] = "response".into();
    assert_eq!(
        explain(&view, &game).unwrap()[&one][0]["reason"],
        msg("Only as an action on your turn.")
    );
    view["side"] = "omni".into();
    assert!(explain(&view, &game).is_none());
}

#[test]
fn a_hosted_copy_before_a_root_does_not_steal_its_rez_hint() {
    let mut g = boosted();
    g.phase = Phase::Action;
    let mut host = g.corp.deck.pop().unwrap();
    host.id = id("worlds_plaza").unwrap();
    host.rezzed = true;
    let mut child = g.corp.deck.pop().unwrap();
    child.id = id("pad_campaign").unwrap();
    child.host = Some(host.uid);
    let mut grid = g.corp.deck.pop().unwrap();
    grid.id = id("expo_grid").unwrap();
    let target = g.handle(&grid);
    let mut remote = g.servers[0].clone();
    remote.id = "remote1".into();
    remote.root = vec![host, child, grid];
    g.servers.push(remote);
    let seat = view::view(&g, Side::Corp, &g.actions());
    let hints = explain(&seat, &g).unwrap();
    assert_eq!(hints[&target][0]["reason"], msg("Requires a rez window."));
    let peer = view::view(&g, Side::Runner, &[]);
    assert!(explain(&peer, &g).is_none_or(|h| h.get(&target).is_none()));
}

#[test]
fn score_uses_effective_requirement_and_rez_respects_the_window() {
    // A private rez quote is available only for an actual copy. Place
    // the root and its defender before varying the viewer's priority.
    let table = trace7_live::manual::ManualMatch::from_puzzle(&json!({
        "id":"rez-terms","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":1,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
        "servers":[{"id":"remote1","root":["offworld_office",{"id":"nico_campaign","rezzed":false}],
        "ice":[{"id":"palisade","rezzed":false}]}]
    }))
    .unwrap();
    let game = table.trusted_game();
    let remote = game.server("remote1").unwrap();
    let agenda = game.handle(&remote.root[0]);
    let asset = game.handle(&remote.root[1]);
    let ice = game.handle(&remote.ice[0]);
    let mut view = json!({
        "turn":game.turn,"side":"corp","active":"corp","decision":"runner","phase":"response",
        "corp":{"credits":1},"runner":{},
        "servers":[{"id":"remote1","root":[
            {"uid":agenda,"id":"offworld_office","advancement":5,"counters":{"advancement":4}},
            {"uid":asset,"id":"nico_campaign","facedown":true}
        ], "ice":[{"uid":ice,"id":"palisade","facedown":true}]}]
    });
    let hints = explain(&view, game).unwrap();
    assert_eq!(hints[&agenda][0]["reason"]["args"]["0"]["args"]["n"], 5);
    assert_eq!(hints[&asset][0]["reason"]["args"]["1"], 1);
    assert_eq!(
        hints[&ice][0]["reason"],
        msg("Only when the Runner approaches this ice.")
    );
    view["phase"] = "action".into();
    view["decision"] = "corp".into();
    view["actions"] = json!([{"kind":"advance","card":agenda}]);
    let hints = explain(&view, game).unwrap();
    assert_eq!(hints[&asset][0]["reason"], msg("Requires a rez window."));
    assert_eq!(hints[&agenda].as_array().unwrap().len(), 1);
    assert_eq!(
        hints[&agenda][0]["reason"],
        msg("Requires a scoring window.")
    );
}

#[test]
fn bellona_steal_shortfall_is_private_and_uses_the_masked_rd_handle() {
    let mut game = runner();
    game.corp.deck[0].id = id("bellona").unwrap();
    game.runner.credits = 3;
    game.bad_pub = 1;
    game.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..20 {
        if game.phase_name() == "access" {
            break;
        }
        game.apply(Action::Continue).unwrap();
    }
    let seat = view::view(&game, Side::Runner, &game.actions());
    let slot = seat["focus"]["uid"].as_str().unwrap();
    let hints = explain(&seat, &game).unwrap();
    let blocked = &hints[slot][0];
    assert_eq!(blocked["access"], "steal");
    assert_eq!(blocked["terms"]["cost"], credits(5));
    assert_eq!(blocked["reason"], seat["pickHintMessage"]);
    assert_eq!(blocked["reason"]["args"]["1"], 4);
    assert!(blocked.get("key").is_none());
    let corp = view::view(&game, Side::Corp, &[]);
    assert!(explain(&corp, &game).is_none_or(|h| h.get(slot).is_none()));
}

#[test]
fn runner_payment_and_strength_use_only_disclosed_run_values() {
    let mut game = runner();
    game.runner.credits = 0;
    let breaker = install(&mut game, "cleaver", 0);
    game.bad_pub = 1;
    game.apply(Action::Run("rd".into())).unwrap();
    let mut view = json!({
        "turn":game.turn,"side":"runner","active":"runner","decision":"runner","phase":"access",
        "corp":{},"runner":{"credits":0},
        "focus":{"uid":"focus","id":"nico_campaign"},
        "accessing":{"from":"rd","id":"nico_campaign"},
        "run":{"server":"rd","position":1,"credits":1}
    });
    // A stale focus cannot disclose a price from R&D.
    assert!(explain(&view, &game).is_none());
    let top = game.corp.deck.first_mut().unwrap();
    top.id = id("nico_campaign").unwrap();
    let active = top.uid;
    for _ in 0..16 {
        if game.run.as_ref().and_then(|r| r.breach.access) == Some(active) {
            break;
        }
        game.apply(Action::Continue).unwrap();
    }
    assert_eq!(
        game.run.as_ref().and_then(|r| r.breach.access),
        Some(active)
    );
    let hints = explain(&view, &game).unwrap();
    assert_eq!(hints["focus"][0]["access"], "trash");
    assert_eq!(hints["focus"][0]["reason"]["args"]["1"], 1);
    let access = view.clone();
    view["accessing"]["from"] = "archives".into();
    assert!(explain(&view, &game).is_none());
    view["phase"] = "encounter-ice".into();
    view["run"]["ice"] = "rd_ice_0".into();
    view["rig"] = json!([{"uid":breaker,"id":"cleaver","strength":3}]);
    view["servers"] = json!([{"id":"rd","ice":[{
        "uid":"rd_ice_0","rezzed":true,"id":"bran_1_0","strength":6,"subs":[{"broken":false,"fired":false}]
    }]}]);
    assert_eq!(
        explain(&view, &game).unwrap()[&breaker][0]["reason"],
        amount("Requires strength {0}.", 6)
    );
    view["rig"][0]["strength"] = 6.into();
    assert_eq!(explain(&view, &game).unwrap()[&breaker][0]["kind"], "pump");
    // One restricted trash credit covers the access, never the pump.
    install(&mut game, "azimat", 1);
    assert_eq!(
        explain(&view, &game).unwrap()[&breaker][0]["reason"],
        short(credits(2), credits(1))
    );
    install(&mut game, "mantle", 1);
    assert!(explain(&view, &game).is_none());
    assert!(explain(&access, &game).is_none());
}

#[test]
fn access_encounter_uses_only_the_seats_public_temporary_ice() {
    let mut game = runner();
    let breaker = install(&mut game, "cleaver", 0);
    game.corp.deck[0].id = id("chrysalis").unwrap();
    let original = game.handle(&game.corp.deck[0]);
    game.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..24 {
        if game.phase_name() == "encounter-ice" {
            break;
        }
        game.apply(Action::Continue).unwrap();
    }
    let runner = view::view(&game, Side::Runner, &game.actions());
    assert_eq!(runner["run"]["temporaryIce"]["id"], "chrysalis");
    assert_ne!(runner["run"]["ice"], original);
    let hints = explain(&runner, &game).unwrap();
    assert!(
        rows(&hints[&breaker])
            .iter()
            .any(|h| h["reason"] == msg("Wrong ice subtype.")),
        "{:?}",
        hints[&breaker]
    );
    for side in [Side::Runner, Side::Corp] {
        let recorded = view::recorded(&game, side);
        let ice = super::super::board::encountered_ice(&recorded).unwrap();
        assert_eq!(ice["uid"], runner["run"]["ice"]);
        assert!(
            !explain(&recorded, &game)
                .unwrap_or_default()
                .to_string()
                .contains(&original)
        );
    }
}

#[test]
fn a_forced_encounter_follows_the_visible_copy_even_when_hosted_off_server() {
    let mut game = runner();
    let breaker = install(&mut game, "cleaver", 0);
    let mut v = json!({
        "turn":game.turn,"side":"runner","decision":"runner","active":"runner","phase":"encounter-ice",
        "runner":{"credits":1},"rig":[{"uid":breaker,"id":"cleaver","strength":3}],
        "run":{"server":"hq","position":1,"ice":"actual","phase":"encounter-ice"},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","uid":"parent","rezzed":true,"strength":8}]},
            {"id":"rd","ice":[{"id":"bran_1_0","uid":"actual","rezzed":true,"strength":6,
                "subs":[{"broken":false,"fired":false}]}]}]
    });
    let reason = |view: &Value| explain(view, &game).unwrap()[&breaker][0]["reason"].clone();
    assert_eq!(reason(&v), amount("Requires strength {0}.", 6));
    let ice = v["servers"][1]["ice"].take();
    v["servers"][1]["root"] = json!([{"uid":"asset","hosted":ice}]);
    assert_eq!(reason(&v), amount("Requires strength {0}.", 6));
    v["servers"][1]["root"][0]["hosted"][0]["id"] = Value::Null;
    assert_eq!(reason(&v), msg("Only while encountering ice."));
    v["run"]["ice"] = "gone".into();
    assert_eq!(reason(&v), msg("Only while encountering ice."));
}

#[test]
fn activated_modes_and_hosted_breaks_have_independent_requirements() {
    let mut game = runner();
    let crew = install(&mut game, "arruaceiras_crew", 0);
    let tool = install(&mut game, "botulus", 0);
    let boat = install(&mut game, "endurance", 0);
    game.rig.last_mut().unwrap().power = 1;
    game.apply(Action::Run("hq".into())).unwrap();
    let mut v = json!({
        "turn":game.turn,"side":"runner","decision":"runner","active":"runner","phase":"encounter-ice","window":"encounter-ice",
        "corp":{},
        "runner":{"credits":1},
        "run":{"server":"hq","position":1,"ice":"wall","phase":"encounter-ice","credits":0},
        "servers":[{"id":"hq","ice":[{"id":"palisade","uid":"wall","rezzed":true,"strength":2,
            "subs":[{"broken":false,"fired":false}],"hosted":[{"uid":tool,"id":"botulus"}]}]}],
        "rig":[{"uid":crew,"id":"arruaceiras_crew"},{"uid":boat,"id":"endurance","counters":{"power":1}}],
        "actions":[{"card":crew,"kind":"ability","abilityMode":"weaken"}]
    });
    let hints = explain(&v, &game).unwrap();
    assert_eq!(hints[&crew].as_array().unwrap().len(), 1);
    assert_eq!(hints[&crew][0]["abilityMode"], "trash");
    assert_eq!(
        hints[&crew][0]["reason"],
        amount("Requires ice with strength {0} or less.", 0)
    );
    for (slot, cost) in [(&tool, 1), (&boat, 2)] {
        let blocked = &hints[slot][0];
        assert_eq!(blocked["encounterBreak"], "wall");
        assert_eq!(blocked["reason"]["args"]["0"]["args"]["n"], cost);
    }
    let mut other = v.clone();
    other["run"]["ice"] = "other".into();
    other["run"]["temporaryIce"] = json!({"id":"palisade","uid":"other","rezzed":true,
        "strength":2,"subs":[{"broken":false,"fired":false}]});
    let hints = explain(&other, &game).unwrap();
    assert_eq!(
        hints[&tool][0]["reason"],
        msg("Only on the ice hosting this card.")
    );
    assert!(hints[&tool][0].get("encounterBreak").is_none());
    assert_eq!(hints[&boat][0]["encounterBreak"], "other");
    v["servers"][0]["ice"][0]["strength"] = 0.into();
    assert_eq!(
        explain(&v, &game).unwrap()[&crew][0]["reason"],
        short(credits(2), credits(1))
    );
    game.run.as_mut().unwrap().credits = 1;
    v["run"]["credits"] = 1.into();
    assert!(explain(&v, &game).unwrap().get(&crew).is_none());
}

#[test]
fn double_play_cost_and_fixed_strength_are_not_single_click_or_pump_offers() {
    let mut game = runner();
    let event = in_hand(&mut game, 0, "lucky_find");
    let view = json!({
        "turn":game.turn,"side":"runner","decision":"runner","active":"runner","phase":"action",
        "runner":{"credits":8,"clicks":1,
            "hand":[{"id":"lucky_find","uid":event}]},
        "corp":{},
        "rig":[{"uid":"fixed","id":"morning_star"}],
    });
    let hints = explain(&view, &game).unwrap();
    assert_eq!(hints[&event][0]["reason"], short(clicks(2), clicks(1)));
    assert_eq!(hints[&event][0]["terms"]["cost"]["args"]["0"], clicks(2));
    assert_eq!(hints["fixed"].as_array().unwrap().len(), 1);
    assert_eq!(
        hints["fixed"][0]["terms"]["effect"],
        msg("Break any number")
    );
}

#[test]
fn paid_program_uses_its_ability_balance_outside_an_encounter() {
    let mut game = runner();
    let program = install(&mut game, "self_modifying_code", 0);
    install(&mut game, "azimat", 2);
    game.phase = Phase::Response;
    let mut view = trace7_live::manual::view::view(&game, Side::Runner, &game.actions());
    assert_eq!(
        explain(&view, &game).unwrap()[&program][0]["reason"],
        short(credits(2), credits(1))
    );
    // Do not infer funding for a handle that no longer matches the source.
    view["rig"][0]["uid"] = "outdated".into();
    assert!(explain(&view, &game).is_none_or(|h| h.get("outdated").is_none()));
    install(&mut game, "mantle", 1);
    let view = trace7_live::manual::view::view(&game, Side::Runner, &game.actions());
    assert!(
        rows(&view["actions"])
            .iter()
            .any(|a| a["kind"] == "ability" && a["card"] == program)
    );
    assert!(explain(&view, &game).is_none_or(|h| h.get(&program).is_none()));
}

#[test]
fn corp_hints_and_legal_menu_share_the_printed_tag_threshold() {
    let mut g = boosted();
    g.phase = Phase::Action;
    g.corp.clicks = 3;
    g.corp.credits = 10;
    g.corp.hand[0].id = id("shipment_from_vladisibirsk").unwrap();
    let slot = g.handle(&g.corp.hand[0]);
    for tags in [1, 2] {
        g.runner.tags = tags;
        let menu = g.actions();
        let view = trace7_live::manual::view::view(&g, Side::Corp, &menu);
        let row = explain(&view, &g).unwrap_or_default();
        let legal = menu
            .iter()
            .any(|a| matches!(a, Action::Play{ uid, .. } if *uid == g.corp.hand[0].uid));
        assert_eq!(legal, tags == 2);
        if legal {
            assert!(row.get(&slot).is_none());
        } else {
            assert_eq!(
                row[&slot][0]["reason"],
                msg("Play only if the Runner has at least 2 tags.")
            );
        }
    }
}

#[test]
fn active_run_and_rig_rez_taxes_are_identical_in_quotes_and_offers() {
    let mut g = runner();
    g.runner.credits = 10;
    install(&mut g, "xanadu", 0);
    let mut ice = g.corp.deck.pop().unwrap();
    ice.id = id("palisade").unwrap();
    let expected = ice.id.card().cost.unwrap() + 4;
    let slot = g.handle(&ice);
    g.servers
        .iter_mut()
        .find(|s| s.id == "rd")
        .unwrap()
        .ice
        .push(ice);
    g.runner.hand[0].id = id("tread_lightly").unwrap();
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play{uid,..} if *uid == g.runner.hand[0].uid))
        .unwrap();
    g.apply(play).unwrap();
    let choices = g.actions();
    let target = choices
        .into_iter()
        .find(|a| trace7_live::manual::view::action(&g, a)["mode"] == "rd")
        .unwrap();
    g.apply(target).unwrap();
    for _ in 0..6 {
        if g.phase_name() == "approach-ice" && g.side == Side::Corp {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.corp.credits = expected - 1;
    let menu = g.actions();
    assert!(!menu.iter().any(|a| matches!(a, Action::Rez { .. })));
    let view = trace7_live::manual::view::view(&g, Side::Corp, &menu);
    let quote = &explain(&view, &g).unwrap()[&slot][0]["reason"];
    let shortfall =
        json!({"key":"Rezzing costs {0}₡. You’re {1}₡ short.","args":{"0":expected,"1":1}});
    fn contains(msg: &Value, part: &Value) -> bool {
        msg == part
            || msg["args"]
                .as_object()
                .is_some_and(|args| args.values().any(|child| contains(child, part)))
    }
    assert!(contains(quote, &shortfall), "{quote}");
    for name in ["Tread Lightly", "Xanadu"] {
        assert!(
            contains(quote, &json!({"key":"@card","args":{"0":name}})),
            "{quote}"
        );
    }
    g.corp.credits = expected;
    let menu = g.actions();
    assert!(
        menu.iter()
            .any(|a| matches!(a,Action::Rez{cost,..} if *cost==expected))
    );
    let view = trace7_live::manual::view::view(&g, Side::Corp, &menu);
    assert!(explain(&view, &g).is_none_or(|h| h.get(&slot).is_none()));
}

#[test]
fn tagged_runner_sees_only_the_blocked_mode_and_the_corp_gets_no_hint() {
    let mut g = runner();
    let slot = install(&mut g, "friend_of_a_friend", 0);
    g.runner.tags = 1;
    let menu = g.actions();
    let owner = view::view(&g, Side::Runner, &menu);
    let hints = explain(&owner, &g).unwrap();
    let modes = rows(&hints[&slot]);
    assert_eq!(modes.len(), 1);
    assert_eq!(modes[0]["abilityMode"], "take-tag");
    assert_eq!(modes[0]["reason"], msg("The Runner must be untagged."));
    let other = view::view(&g, Side::Corp, &[]);
    assert!(explain(&other, &g).is_none_or(|h| h.get(&slot).is_none()));
    g.runner.tags = 0;
    let owner = view::view(&g, Side::Runner, &g.actions());
    assert!(explain(&owner, &g).is_none_or(|h| h.get(&slot).is_none()));
}

#[test]
fn drago_checks_counters_before_turn_and_quotes_the_same_payment_when_disabled() {
    let mut g = boosted();
    g.phase = Phase::Response;
    g.active = Side::Runner;
    g.side = Side::Corp;
    let mut asset = g.corp.deck.pop().unwrap();
    asset.id = id("drago_ivanov").unwrap();
    asset.rezzed = true;
    asset.advancement = 1;
    let slot = g.handle(&asset);
    let mut remote = g.servers[0].clone();
    remote.id = "remote1".into();
    remote.root.push(asset);
    g.servers.push(remote);
    let disabled = |g: &Game| {
        let owner = view::view(g, Side::Corp, &g.actions());
        rows(&explain(&owner, g).unwrap()[&slot])
            .iter()
            .find(|a| a["terms"]["cue"] == "tag")
            .unwrap()
            .clone()
    };
    let blocked = disabled(&g);
    assert_eq!(blocked["reason"]["key"], "Requires {0} on this card.");
    let cost = &blocked["terms"]["cost"];
    assert_eq!(cost["key"], "Spend {0}");
    assert_eq!(cost["args"]["0"], blocked["reason"]["args"]["0"]);
    g.servers.last_mut().unwrap().root[0].advancement = 2;
    assert_eq!(disabled(&g)["reason"], msg("Only during your turn."));
    let other = view::view(&g, Side::Runner, &[]);
    assert!(explain(&other, &g).is_none_or(|h| h.get(&slot).is_none()));
    g.active = Side::Corp;
    let owner = view::view(&g, Side::Corp, &g.actions());
    let offer = rows(&owner["actions"])
        .iter()
        .find(|a| a["card"] == slot && a["kind"] == "ability")
        .unwrap();
    assert_eq!(blocked["terms"], offer["terms"]);
}

#[test]
fn one_click_can_require_additional_credits_or_several_power_counters() {
    let mut g = boosted();
    g.phase = Phase::Action;
    g.corp.clicks = 1;
    g.corp.credits = 3;
    let mut upgrade = g.corp.deck.pop().unwrap();
    upgrade.id = id("the_holo_man").unwrap();
    upgrade.rezzed = true;
    let grid = g.handle(&upgrade);
    let mut asset = g.corp.deck.pop().unwrap();
    asset.id = id("working_prototype").unwrap();
    asset.rezzed = true;
    asset.power = 1;
    let prototype = g.handle(&asset);
    let mut remote = g.servers[0].clone();
    remote.id = "remote1".into();
    remote.root.extend([upgrade, asset]);
    g.servers.push(remote);
    let owner = view::view(&g, Side::Corp, &g.actions());
    let hints = explain(&owner, &g).unwrap();
    assert_eq!(hints[&grid][0]["reason"], short(credits(4), credits(3)));
    assert_eq!(rows(&hints[&prototype]).len(), 1);
    let blocked = &hints[&prototype][0];
    assert_eq!(blocked["abilityMode"], "return-resource");
    assert_eq!(blocked["reason"]["args"]["0"]["args"]["n"], 5);
    g.corp.credits = 4;
    let owner = view::view(&g, Side::Corp, &g.actions());
    let offer = rows(&owner["actions"])
        .iter()
        .find(|a| a["card"] == grid && a["kind"] == "ability")
        .unwrap();
    assert_eq!(hints[&grid][0]["terms"], offer["terms"]);
    g.corp.clicks = 0;
    let owner = view::view(&g, Side::Corp, &g.actions());
    assert_eq!(
        explain(&owner, &g).unwrap()[&grid][0]["reason"],
        short(clicks(1), clicks(0))
    );
}

/// tests/engine/selectiveBreak.test.ts:178 – The disabled pump still quotes both fees.
#[test]
fn a_declined_combined_break_retains_the_fully_taxed_price() {
    use super::super::selective::{offered, position};
    use trace7_live::manual::{RunChoice, Side::Runner};
    let mut game = position("viktor_2_0", json!(["black_orchestra"]), 17, false, true);
    for _ in 0..2 {
        let index = offered(&game, |v| v["creditCost"] == 6);
        game.apply(Runner, game.revision(), index).unwrap();
    }
    let index = game
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::Encounter(RunChoice::Done))
        .unwrap();
    game.apply(Runner, game.revision(), index).unwrap();
    let board = game.acting_view(Runner).unwrap();
    let slot = board["rig"][0]["uid"].as_str().unwrap();
    let hints = explain(&board, game.trusted_game()).unwrap();
    assert_eq!(game.trusted_game().runner.credits, 5);
    assert_eq!(
        hints[slot][0]["terms"]["cost"],
        json!({"key":"{0}₡","args":{"0":6}}),
        "{hints}"
    );
}

/// tests/engine/selectiveBreak.test.ts:417 – The printed-row limit cites the encountered ice before and after restore.
#[test]
fn a_spent_printed_limit_names_the_restricting_ice() {
    use super::super::selective::{encounter, offered, restore, rows as select};
    let mut game = encounter("afshar", json!(["unity", "stick_and_poke"]), 10);
    let index = offered(&game, |v| v["breakQuote"].is_object());
    select(&mut game, index, &[0, 2]);
    for position in [&game, &restore(&game)] {
        let board = position.acting_view(Side::Runner).unwrap();
        let slot = board["rig"][0]["uid"].as_str().unwrap();
        let hints = explain(&board, position.trusted_game()).unwrap();
        let hint = rows(&hints[slot])
            .iter()
            .find(|v| v["kind"] == "break")
            .unwrap();
        assert_eq!(
            hint["reason"]["args"]["0"],
            view::printed_title(id("afshar").unwrap())
        );
    }
}

// tests/server/blockedAccess.test.ts. A steal shortfall is an explanation
// for this Runner, never a transferable offer or part of a shared recording.
#[test]
fn central_steal_shortfalls_survive_resume_without_disclosing_the_hidden_copy() {
    use crate::native::matches::{board, perspective, playback};
    use trace7_live::manual::Binding;
    for server in ["rd", "hq"] {
        let game = board::central_access(server);
        let binding = Binding {
            seed: "puzzle/blocked",
            key: &[37; 32],
            id: "blocked",
            formats: ["puzzle"; 2],
            step: game.revision() as u32,
        };
        let (_, frame) = binding.save_step(&game, &(), None).unwrap();
        let (restored, ()) = binding.resume_step(&frame).unwrap();
        for mut active in [game, restored] {
            let state = active.trusted_game();
            let [mut corp, mut runner] = [Side::Corp, Side::Runner].map(|side| {
                let mut v = view::view(state, side, active.menu(side));
                v["log"] = json!([]);
                v["logCount"] = 0.into();
                v
            });
            let raw = state.uid(state.accessed_card().unwrap());
            let hints = explain(&runner, state).unwrap();
            let blocked = hints[runner["focus"]["uid"].as_str().unwrap()][0].clone();
            assert_eq!(blocked["access"], "steal");
            assert_eq!(blocked["terms"]["cost"], credits(5));
            assert_eq!(blocked["reason"], runner["pickHintMessage"]);
            assert!(blocked.get("key").is_none());
            assert_eq!(runner["actions"].as_array().unwrap().len(), 1);
            assert_eq!(runner["actions"][0]["access"], "leave");
            runner["unavailable"] = hints;
            let masked = runner["focus"]["uid"].as_str().unwrap();
            assert_ne!(masked, raw);
            assert!(!runner.to_string().contains(&raw));
            assert_eq!(runner["unavailable"][masked], json!([blocked]));
            assert!(
                playback::compact(runner.clone())
                    .unwrap()
                    .get("unavailable")
                    .is_none()
            );
            if let Some(hints) = explain(&corp, state) {
                assert!(rows(&hints[&raw]).iter().all(|h| h.get("access").is_none()));
                corp["unavailable"] = hints;
            }
            let public = perspective::project(&[corp, runner], "public").unwrap();
            assert!(public.get("unavailable").is_none());
            active.apply(Side::Runner, active.revision(), 0).unwrap();
            let state = active.trusted_game();
            assert_eq!(state.runner.credits, 4);
            let zone = if server == "hq" {
                &state.corp.hand
            } else {
                &state.corp.deck
            };
            assert_eq!(zone[0].id, id("bellona").unwrap());
        }
    }
}
