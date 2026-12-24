//! Trigger order, scored abilities and delayed effects from tests/matches/agendaTriggers.test.ts.
use super::super::{answer, focus};
use super::*;
use crate::Occurrence;

fn trash_remote(print: &str) -> Board {
    let mut b = Board::open(observer(
        print,
        json!([{"id":"remote1","root":[{"id":"pad_campaign","rezzed":true}]}]),
    ));
    b.run("remote1");
    proceed(&mut b);
    b.choose(|a| a["access"] == "trash");
    b
}

fn turn_end(print: &str) -> Board {
    let mut b = score(print);
    end(&mut b);
    b
}

fn skip_window(b: &mut Board) {
    b.choose(|a| a["mode"] == "skip-window");
}

#[test]
fn both_salvos_can_decline_the_same_score() {
    let mut b = legacy::opening();
    legacy::hand(&mut b, "sure_gamble");
    let first = legacy::agenda(&mut b, "salvo_testing", "new");
    let second = legacy::agenda(&mut b, "salvo_testing", "new");
    legacy::start(&mut b, Side::Corp);
    for uid in [first, second] {
        let handle = b.game.uid(uid);
        b.choose(|a| a["kind"] == "score" && a["card"] == handle);
        if uid == first {
            answer(&mut b, false);
        } else {
            skip_window(&mut b);
        }
    }
    assert_eq!(b.game.runner.core, 0);
    assert_eq!(b.game.phase, Phase::Action);
}

#[test]
fn first_trash_and_first_breaker_offer_independent_responses() {
    for yes in [false, true] {
        let mut b = trash_remote("aggressive_trendsetting");
        answer(&mut b, yes);
        assert_eq!(b.game.runner.clicks, if yes { 1 } else { 2 });
        assert_eq!(b.game.next_clicks, if yes { 0 } else { 1 });
        let mut p = observer("better_citizen_program", json!([]));
        p["runner"]["hand"] = json!(["mimic"]);
        let mut better = Board::open(p);
        better.card("mimic");
        answer(&mut better, yes);
        assert_eq!(better.game.runner.tags, if yes { 3 } else { 2 });
    }
}

#[test]
fn advancement_can_be_spent_on_success_at_another_server() {
    let print = "sacrifice_zone_expansion";
    for yes in [false, true] {
        let mut b = Board::open(runner(advanced(print, 1)["servers"].take()));
        b.run("rd");
        proceed(&mut b);
        answer(&mut b, yes);
        assert_eq!(b.game.runner.hand.len(), if yes { 4 } else { 5 });
        assert_eq!(
            installed(&b, print).unwrap().advancement,
            if yes { 0 } else { 1 }
        );
    }
}

#[test]
fn end_turn_decline_preserves_all_counters_on_one_or_two_copies() {
    for print in [
        "embedded_reporting",
        "sericulture_expansion",
        "project_ingatan",
        "off_the_books",
    ] {
        for copies in [1, 2] {
            let mut b = legacy::opening();
            legacy::install(&mut b, "ice_wall", "hq");
            legacy::discard(&mut b, "pad_campaign");
            super::super::access::hold_agendas(&mut b, print, copies, 1);
            legacy::start(&mut b, Side::Corp);
            end(&mut b);
            if copies == 1 {
                answer(&mut b, false);
            } else {
                skip_window(&mut b);
            }
            assert_eq!(b.game.active, Side::Runner, "{print}");
            assert_eq!(b.game.corp.scored.len(), copies);
            assert!(b.game.corp.scored.iter().all(|p| p.agenda == 1));
        }
    }
}

#[test]
fn counter_search_can_install_retain_or_only_shuffle() {
    for install in [false, true] {
        let mut books = turn_end("off_the_books");
        answer(&mut books, true);
        assert_eq!(books.game.corp.scored[1].agenda, 0);
        books.card("ice_wall");
        assert_eq!(focus(&books), "ice_wall");
        answer(&mut books, install);
        if install {
            pick(&mut books, "rd");
            assert!(installed(&books, "ice_wall").unwrap().runner_seen);
        }
        assert_eq!(books.game.corp.hand.len(), if install { 3 } else { 4 });
        assert_eq!(installed(&books, "ice_wall").is_some(), install);

        let mut p = setup("embedded_reporting");
        p["corp"]["deck"]
            .as_array_mut()
            .unwrap()
            .push("neural_emp".into());
        let mut b = score_position(p);
        end(&mut b);
        answer(&mut b, true);
        assert_eq!(b.game.corp.scored[1].agenda, 1);
        pick(&mut b, if install { "neural_emp" } else { "decline" });
        let reveal = b.game.activity().events.iter().find_map(|e| match &e.fact {
            Occurrence::Reveal { ids, .. } => {
                Some(ids.iter().map(|p| p.name()).collect::<Vec<_>>())
            }
            _ => None,
        });
        assert_eq!(reveal, install.then_some(vec!["neural_emp"]));
        if install {
            assert_eq!(b.game.corp.deck[0].id.name(), "neural_emp");
        }
    }
    let mut b = turn_end("sericulture_expansion");
    answer(&mut b, true);
    assert_eq!(b.game.corp.scored[1].agenda, 0);
    b.card("pad_campaign");
    assert_eq!(installed(&b, "pad_campaign").unwrap().advancement, 2);
}

#[test]
fn voting_machine_spends_or_saves_before_first_runner_action() {
    for yes in [false, true] {
        let mut b = turn_end("voting_machine_initiative");
        answer(&mut b, yes);
        proceed(&mut b);
        assert_eq!(b.game.corp.scored[1].agenda, if yes { 2 } else { 3 });
        assert_eq!(b.game.runner.clicks, if yes { 3 } else { 4 });
    }
}

#[test]
fn flood_income_depends_on_end_turn_choice() {
    for yes in [false, true] {
        let mut p = table(json!([{"id":"hq","ice":["pharos"]}]));
        p["rig"] = json!([]);
        p["corp"]["hand"] = json!(["reboot_flood_the_zone"]);
        let mut b = Board::open(p);
        end(&mut b);
        answer(&mut b, yes);
        let before = b.game.corp.credits;
        end(&mut b);
        assert_eq!(b.game.corp.credits, before + if yes { 2 } else { 0 });
    }
}

#[test]
fn optional_turn_start_effects_through_mandatory_draw() {
    for yes in [false, true] {
        let mut p = runner(json!([{"id":"remote1","root":["reboot_gish_gallop"]}]));
        p["rig"] = json!([]);
        let mut gallop = Board::open(p);
        end(&mut gallop);
        answer(&mut gallop, yes);
        assert_eq!(gallop.game.corp.scored.len(), if yes { 2 } else { 1 });

        let mut shared = Board::open(observer("reboot_zero_waste_agrefineries", json!([])));
        end(&mut shared);
        answer(&mut shared, yes);
        assert_eq!(shared.game.runner.hand.len(), if yes { 6 } else { 5 });
        assert_eq!(shared.game.corp.credits, if yes { 21 } else { 20 });

        let mut ssl = Board::open(observer("ssl_endorsement", json!([])));
        ssl.game.corp.scored[0].credits = 9;
        end(&mut ssl);
        answer(&mut ssl, yes);
        assert_eq!(ssl.game.corp.credits, if yes { 23 } else { 20 });
        assert_eq!(ssl.game.corp.scored[0].credits, if yes { 6 } else { 9 });

        for print in ["hades_fragment", "reboot_hades_fragment"] {
            let mut b = Board::open(observer(print, json!([])));
            end(&mut b);
            pick(&mut b, if yes { "pad_campaign" } else { "decline" });
            if b.game.phase == Phase::Choice {
                pick(&mut b, "decline");
            }
            assert_eq!(b.game.corp.discard.len(), if yes { 3 } else { 4 });
            if yes {
                assert_eq!(b.game.corp.deck.last().unwrap().id.name(), "pad_campaign");
            }
        }
    }
}

fn mark(server: &str, remote: bool) -> Board {
    let mut p = setup("reboot_project_oskoreia");
    p["rig"] = json!([]);
    if remote {
        p["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote3","root":[{"id":"pad_campaign","rezzed":true}]}));
    }
    let mut b = score_position(p);
    pick(&mut b, server);
    assert_eq!(
        b.game.chosen_servers,
        [(b.game.corp.scored[1].uid, server.to_owned())]
    );
    finish_turn(&mut b);
    b
}

#[test]
fn marked_central_tax_accepts_either_price() {
    for server in ["rd", "hq", "archives"] {
        let mut b = mark(server, false);
        let click = server == "rd";
        b.run(server);
        proceed(&mut b);
        pick(&mut b, if click { "click" } else { "lose" });
        assert_eq!(b.game.runner.clicks, if click { 2 } else { 3 });
        assert_eq!(b.game.runner.credits, if click { 12 } else { 9 });
    }
}

#[test]
fn only_marked_remote_is_taxed_even_after_another_run() {
    for (marked, other) in [("remote2", "remote3"), ("remote3", "remote2")] {
        let mut b = mark(marked, true);
        b.run(other);
        proceed(&mut b);
        b.choose(|a| a["access"] == "leave");
        assert_eq!(b.game.runner.credits, 12);
        assert_eq!(b.game.runner.clicks, 3);
        proceed(&mut b);
        b.run(marked);
        proceed(&mut b);
        pick(&mut b, "lose");
        assert_eq!(b.game.runner.credits, 9);
        assert_eq!(b.game.runner.clicks, 2);
    }
}

fn protects_rd(b: &Board, print: &str) -> bool {
    b.game
        .server("rd")
        .unwrap()
        .ice
        .iter()
        .any(|p| p.id.name() == print)
}

#[test]
fn card_movement_preserves_chosen_destination_including_during_a_run() {
    let mut sermon = super::super::activated::active("flower_sermon");
    sermon.card("pad_campaign");
    assert_eq!(sermon.game.corp.deck[0].id.name(), "pad_campaign");
    assert_eq!(sermon.game.corp.hand.len(), 4);

    let mut p = setup("jumon");
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote3","root":["hostile_takeover"]}));
    let mut j = score_position(p);
    end(&mut j);
    j.card("hostile_takeover");
    assert_eq!(installed(&j, "hostile_takeover").unwrap().advancement, 2);

    let mut books = turn_end("off_the_books");
    answer(&mut books, true);
    books.card("hedge_fund");
    assert_eq!(books.game.corp.hand.len(), 4);
    assert!(
        books
            .game
            .corp
            .hand
            .iter()
            .any(|p| p.id.name() == "hedge_fund")
    );

    let mut archives = turn_end("project_ingatan");
    answer(&mut archives, true);
    assert_eq!(archives.game.corp.scored[1].agenda, 0);
    archives.card("ice_wall");
    pick(&mut archives, "rd");
    assert!(protects_rd(&archives, "ice_wall"));
    assert!(!installed(&archives, "ice_wall").unwrap().runner_seen);

    let mut b = super::super::access::during_run("project_yagi_uda");
    b.card("neural_katana");
    b.card("enigma");
    answer(&mut b, false);
    assert_eq!(b.game.run.as_ref().unwrap().server, "rd");
    assert!(protects_rd(&b, "enigma"));
}

#[test]
fn turn_boundary_removes_tags_pays_income_and_settles_delayed_effects() {
    for (print, tags) in [("breaking_news", 4), ("reboot_breaking_news", 3)] {
        let mut b = score(print);
        assert_eq!(b.game.runner.tags, tags);
        end(&mut b);
        assert_eq!(b.game.runner.tags, 2);
    }
    let mut witch = score("witch_hunt");
    assert_eq!(witch.game.bad_pub, 3);
    end(&mut witch);
    assert_eq!(witch.game.runner.tags, 3);
    let mut sales = score("corporate_sales_team");
    assert_eq!(sales.game.corp.scored[1].credits, 10);
    end(&mut sales);
    assert_eq!(sales.game.corp.scored[1].credits, 9);
    assert_eq!(turn_end("viral_weaponization").game.runner.hand.len(), 0);
    let mut crisis = Board::open(observer("crisis_management", json!([])));
    end(&mut crisis);
    assert_eq!(crisis.game.runner.hand.len(), 4);

    let print = "reboot_project_camb";
    let mut camb = Board::open(advanced(print, 2));
    camb.game.bad_pub = 1;
    end(&mut camb);
    assert_eq!(installed(&camb, print).unwrap().advancement, 3);
    assert_eq!(camb.game.bad_pub, 0);
    assert_eq!(camb.game.corp.credits, 24);

    let mut chronal = steal_rd("melies_city_luxury_line", &["reboot_chronal_retrofitting"]);
    end(&mut chronal);
    assert_eq!(chronal.game.corp.clicks, 4);
}

#[test]
fn renovation_thresholds_include_the_most_recent_advance() {
    for (print, n, expected) in [
        ("oaktown_renovation", 3, [21, 23]),
        ("underway_renovation", 2, [4, 2]),
        ("sacrifice_zone_expansion", 0, [22, 21]),
    ] {
        let mut b = Board::open(advanced(print, n));
        for value in expected {
            b.choose(|a| a["kind"] == "advance" && a["id"] == print);
            if print == "underway_renovation" {
                assert_eq!(b.game.runner.deck.len(), value as usize);
            } else {
                assert_eq!(b.game.corp.credits, value, "{print}");
            }
        }
    }
}

fn expansion() -> Value {
    let mut p = advanced("sacrifice_zone_expansion", 0);
    p["corp"]["identity"] = "weyland_consortium_built_to_last".into();
    p["corp"]["credits"] = 5.into();
    p
}

#[test]
fn simultaneous_advancement_income_keeps_the_manual_order_and_both_sources() {
    let mut smart = Board::open(expansion());
    let mut manual = smart.reopen();
    manual.game.manual_windows[Side::Corp as usize] = true;
    let corp = smart.game.corp.identity.uid;
    let agenda = installed(&smart, "sacrifice_zone_expansion").unwrap().uid;
    smart.kind("advance");
    assert_eq!(smart.game.corp.credits, 9);
    assert_eq!(smart.game.phase, Phase::Action);
    let payouts: Vec<_> = smart
        .game
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Credits(t) if t.delta > 0 => Some((e.origin.cause.source()?.uid, t.delta)),
            _ => None,
        })
        .collect();
    assert_eq!(payouts, [(corp, 2), (agenda, 3)]);

    manual.kind("advance");
    assert_eq!(manual.game.corp.credits, 4);
    assert_eq!(manual.game.trigger_order(), [corp, agenda]);
    for first in [corp, agenda] {
        let mut fork = manual.reopen();
        legacy::exact(&mut fork, Action::Select(first));
        assert_eq!(fork.game.corp.credits, 9);
        // Removing the counter doesn't reset a once-per-turn benefit.
        fork.game.piece_mut(agenda).unwrap().advancement = 0;
        fork.until_action();
        fork.kind("advance");
        assert_eq!(fork.game.corp.credits, 10);
        assert!(fork.game.trigger_order().is_empty());
    }
}

#[test]
fn simultaneous_advancement_income_opens_a_checkpoint_per_gain() {
    // CR 9.2.8a and 9.11.3. A reaction to a gain resolves before the
    // second instruction. An observer of every gain can react twice.
    let mut p = expansion();
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote2","root":[{"id":"nasx","rezzed":true}]}));
    let mut b = Board::open(p);
    b.kind("advance");
    assert_eq!(b.game.corp.credits, 6);
    amount(&mut b, 2);
    assert_eq!(b.game.corp.credits, 7);
    amount(&mut b, 2);
    assert_eq!(installed(&b, "nasx").unwrap().power, 4);
    assert_eq!(b.game.corp.credits, 5);
    assert_eq!(b.game.phase, Phase::Action);

    let mut p = expansion();
    p["rig"] = json!(["pad_tap"]);
    let mut b = Board::open(p);
    let credits = b.game.runner.credits;
    b.kind("advance");
    assert_eq!(b.game.side, Side::Runner);
    assert_eq!(b.game.corp.credits, 6);
    answer(&mut b, true);
    assert_eq!(b.game.runner.credits, credits + 1);
    assert_eq!(b.game.corp.credits, 9);
    assert_eq!(b.game.phase, Phase::Action);
}

#[test]
fn simultaneous_advancement_income_does_not_skip_other_observers() {
    let mut p = expansion();
    p["servers"][0]["root"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"oberth_protocol","rezzed":true}));
    let mut b = Board::open(p);
    b.kind("advance");
    assert_eq!(b.game.corp.credits, 4);
    let sources = b.game.trigger_order();
    assert_eq!(sources.len(), 3);
    let oberth = installed(&b, "oberth_protocol").unwrap().uid;
    legacy::exact(&mut b, Action::Select(oberth));
    let agenda = installed(&b, "sacrifice_zone_expansion").unwrap();
    assert_eq!(agenda.advancement, 2);
    assert_eq!(b.game.corp.credits, 9);
}

#[test]
fn trashing_an_asset_gives_a_tag() {
    assert_eq!(trash_remote("ar_enhanced_security").game.runner.tags, 3);
}

#[test]
fn personality_profiles_reacts_to_stack_search_and_heap_install() {
    for heap in [false, true] {
        let event = if heap { "test_run" } else { "special_order" };
        let mut p = observer("personality_profiles", json!([]));
        p["runner"]["hand"] = json!([event, "sure_gamble", "diesel"]);
        p["runner"]["deck"] = json!(["mimic", "yog_0"]);
        p["runner"]["discard"] = json!(["yog_0"]);
        let mut b = Board::open(p);
        b.card(event);
        if heap {
            let action = Action::Runner(crate::runner::Choice::Area(
                trace7_cards::selection::ProgramArea::Heap,
            ));
            let i = b.game.actions().iter().position(|a| *a == action).unwrap();
            b.choose_index(i, None);
        }
        if b.game.phase != Phase::Action {
            b.card(if heap { "yog_0" } else { "mimic" });
        }
        assert_eq!(b.game.runner.discard.len(), if heap { 2 } else { 3 });
        assert_eq!(b.game.runner.hand.len(), if heap { 1 } else { 2 });
    }
}

#[test]
fn forfeited_greenmail_recovers_archer_rez_price() {
    let mut p = setup("greenmail");
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"rd","ice":[{"id":"archer","rezzed":false}]}));
    let mut b = score_position(p);
    finish_turn(&mut b);
    let before = b.game.corp.credits;
    approach_rez(&mut b, "rd", "archer");
    b.card("greenmail");
    assert_eq!(b.game.corp.scored.len(), 1);
    assert_eq!(b.game.corp.credits, before);
}

// The search happens only after the discard resolves. Drawing two cards
// in response can remove a breaker from the stack before targets are listed.
#[test]
fn interrupted_search_resumes_with_remaining_breakers_after_grip_trash() {
    for draw in [false, true] {
        let mut p = observer("personality_profiles", json!([]));
        p["runner"]["hand"] = json!(["special_order", "steelskin_scarring"]);
        p["runner"]["deck"] = json!(["mimic", "diesel", "yog_0"]);
        let mut b = Board::open(p);
        b.card("special_order");
        assert!(b.game.runner.hand.is_empty());
        b.choose(|a| a["answer"] == draw);
        assert_eq!(b.offers().iter().any(|a| a["id"] == "mimic"), !draw);
        b.card("yog_0");
        assert_eq!(b.game.runner.hand.len(), if draw { 3 } else { 1 });
        assert_eq!(b.game.runner.discard.len(), 2);
        assert!(b.game.runner.hand.iter().any(|p| p.id.name() == "yog_0"));
    }
}

#[test]
fn a_copied_search_trigger_uses_the_current_instead_of_the_stolen_card() {
    for copy in [false, true] {
        let mut p = table(json!([]));
        p["corp"]["hand"] = json!(["media_blitz"]);
        p["corp"]["scored"] = json!([]);
        p["runner"]["scored"] = json!(["hostile_takeover", "personality_profiles"]);
        p["runner"]["hand"] = json!(["special_order", "sure_gamble"]);
        p["runner"]["deck"] = json!(["mimic", "diesel"]);
        p["rig"] = json!([]);
        let mut b = Board::open(p);
        if copy {
            b.card("media_blitz");
            b.card("personality_profiles");
            let current = b.game.copied_agenda().unwrap();
            assert_eq!(b.game.ability_print(current).name(), "personality_profiles");
        }
        finish_turn(&mut b);
        b.card("special_order");
        assert_eq!(b.game.runner.hand.is_empty(), copy);
        b.card("mimic");
        assert_eq!(b.game.runner.hand.len(), if copy { 1 } else { 2 });
        assert_eq!(b.game.runner.discard.len(), if copy { 2 } else { 1 });
    }
}
