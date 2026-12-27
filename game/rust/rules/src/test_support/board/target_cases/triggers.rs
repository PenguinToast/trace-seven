//! Encounter, pass, access and turn-boundary events from iceTriggers.test.ts.
use super::*;

fn hosted(print: &str, count: i16) -> Value {
    json!({"id":print, "rezzed":true, "hosted":[{"id":"botulus","counters":{"virus":count}}]})
}

fn active_server(b: &Board) -> Option<&str> {
    b.game.run.as_ref().map(|r| r.server.as_str())
}

fn setup(ice: Value, config: Value) -> Board {
    let mut b = Board::open(position(ice, config, Runner));
    b.until_action();
    b
}

#[track_caller]
fn advance_to(b: &mut Board, predicate: impl Fn(&Value) -> bool) {
    for _ in 0..12 {
        let offers = b.offers();
        if offers.iter().any(&predicate) {
            return;
        }
        b.choose(|a| a["kind"] == "continue" || a["kind"] == "trigger");
    }
    panic!("did not reach requested decision")
}

fn end_turn(b: &mut Board) {
    for _ in 0..4 {
        b.kind("credit");
    }
    b.kind("end-turn");
}

#[test]
fn miraju_only_redirects_and_derezzes_after_a_break() {
    ruling!(
        [975],
        "Breaking Mirāju redirects to Archives and derezzes it, unlike letting its subroutine resolve"
    );
    let mut b = encounter("miraju");
    picks(&mut b, &["no", "ice_wall"]);
    resolve(&mut b);
    assert_eq!(b.game.corp.hand.len(), 3);
    assert_eq!(active_server(&b), Some("hq"));

    for leave in [true, false] {
        let mut b = attack(hosted("miraju", 1), json!({}));
        break_row(&mut b, "botulus", 0);
        choose(&mut b, if leave { "yes" } else { "no" });
        assert_eq!(active_server(&b), (!leave).then_some("archives"));
        assert!(!ice(&b)[0].rezzed);
        assert_eq!(b.game.corp.hand.len(), 4);
    }
}

#[test]
fn broken_ice_can_exchange_with_hq_or_another_server_or_spend_power_to_tag() {
    for print in ["tatu_bola", "thimblerig", "reboot_almenara"] {
        for accept in [true, false] {
            let mut slot = hosted(print, 1);
            slot["counters"] = json!({"power":1});
            let mut b = attack(slot, json!({"neighbors":[{"id":"rd","ice":["pup"]}]}));
            let original = ice(&b)[0].uid;
            break_row(&mut b, "botulus", 0);
            let pick = match (print, accept) {
                ("reboot_almenara", true) => "yes",
                ("reboot_almenara", false) => "no",
                (_, false) => "decline",
                ("thimblerig", true) => "pup",
                _ => "ice_wall",
            };
            choose(&mut b, pick);
            let delta = match (print, accept) {
                ("tatu_bola", true) => 4,
                ("reboot_almenara", true) => -1,
                _ => 0,
            };
            assert_eq!(b.game.corp.credits, 16 + delta, "{print}");
            if print == "reboot_almenara" {
                assert_eq!(b.game.runner.tags, u16::from(accept));
                assert_eq!(b.game.piece(original).unwrap().power, i16::from(!accept));
            } else {
                assert_eq!(ice(&b)[0].uid == original, !accept);
                let other = if print == "tatu_bola" {
                    &b.game.corp.hand
                } else {
                    &b.game.server("rd").unwrap().ice
                };
                assert_eq!(copies(other).contains(&original), accept);
            }
        }
    }
}

#[test]
fn tributary_intercepts_then_draws_and_installs_on_another_server() {
    let mut b = attack(
        json!("ice_wall"),
        json!({"neighbors":[{"id":"rd","ice":["tributary"]}]}),
    );
    let original = b.game.server("rd").unwrap().ice[0].uid;
    let mut leave = b.reopen();
    choose(&mut leave, "no");
    resolve(&mut leave);
    assert_eq!(leave.game.server("rd").unwrap().ice[0].uid, original);
    assert!(leave.game.run.is_none());

    choose(&mut b, "yes");
    assert_eq!(ice(&b)[1].uid, original);
    for accept in [true, false] {
        let mut branch = b.reopen();
        if accept {
            picks(&mut branch, &["yes", "ice_wall", "rd"]);
        } else {
            picks(&mut branch, &["no", "decline"]);
        }
        resolve(&mut branch);
        assert_eq!(ice(&branch)[1].uid, original);
        assert_eq!(
            branch.game.server("rd").unwrap().ice.len(),
            usize::from(accept)
        );
        assert_eq!(run::strength(&branch.game, ice(&branch)[0].uid), Some(3));
        assert_eq!(branch.game.corp.hand.len(), 4);
    }
}

fn rd_access(print: &str) -> Board {
    let mut b = setup(json!("pup"), json!({"corp":{"deck":[print,"hedge_fund"]}}));
    b.run("rd");
    advance_to(&mut b, |a| a["answer"] == true);
    b
}

#[test]
fn declining_archangel_keeps_the_card_in_rd_without_charging_for_an_encounter() {
    let mut b = rd_access("archangel");
    choose(&mut b, "no");
    assert_eq!(b.game.corp.credits, 16);
    assert_eq!(b.game.corp.deck[0].id.name(), "archangel");
    assert_eq!(b.game.rig.len(), 7);
}

#[test]
fn formicary_may_rez_on_approach_to_another_server_or_remain_unrezzed() {
    for accept in [true, false] {
        let mut b = setup(json!({"id":"formicary","rezzed":false}), json!({}));
        let uid = ice(&b)[0].uid;
        b.run("rd");
        advance_to(&mut b, |a| a["answer"] == true);
        choose(&mut b, if accept { "yes" } else { "no" });
        let target = b.game.server(if accept { "rd" } else { "hq" }).unwrap();
        assert_eq!(target.ice[0].uid, uid);
        assert_eq!(target.ice[0].rezzed, accept);
        if accept {
            choose(&mut b, "no");
            assert!(b.game.run.is_none());
        }
    }
}

#[test]
fn start_of_turn_descent_can_return_to_hq_or_remain_rezzed() {
    let mut b = setup(json!("descent"), json!({}));
    let uid = ice(&b)[0].uid;
    end_turn(&mut b);
    advance_to(&mut b, |a| a["answer"] == true);
    let mut take = b.reopen();
    choose(&mut take, "yes");
    assert!(copies(&take.game.corp.hand).contains(&uid));
    assert!(ice(&take).is_empty());
    choose(&mut b, "no");
    assert_eq!(ice(&b)[0].uid, uid);
    assert!(ice(&b)[0].rezzed);
}

#[test]
fn archangel_access_pays_for_the_trace_then_returns_the_selected_program() {
    let mut b = rd_access("archangel");
    choose(&mut b, "yes");
    assert_eq!(b.game.corp.credits, 13);
    picks(&mut b, &["#zero", "#zero", "aurora"]);
    assert_eq!(b.game.runner.hand.last().unwrap().id.name(), "aurora");
}

#[test]
fn tyr_click_break_adds_a_corp_click_and_empowers_both_zed_rows() {
    let mut b = attack(json!("tyr"), json!({"inner":["zed_1_0"]}));
    break_row(&mut b, "tyr", 2);
    assert_eq!(b.game.next_clicks, 1);
    resolve(&mut b);
    assert_eq!(b.game.runner.core, 2);
    b.kind("continue");
    resolve(&mut b);
    assert_eq!(b.game.runner.core, 4);
}

#[test]
fn breaking_every_row_or_bypassing_applies_the_matching_encounter_and_pass_triggers() {
    for print in [
        "bailiff",
        "chiyashi",
        "gold_farmer",
        "kakugo",
        "lethe",
        "paper_wall",
    ] {
        let mut b = attack(hosted(print, 3), json!({}));
        let original = ice(&b)[0].uid;
        if b.game.run.as_ref().unwrap().phase != run::Window::EncounterIce {
            advance_to(&mut b, |a| a["id"] == "botulus" && a["kind"] == "ability");
        }
        let count = b.game.run.as_ref().unwrap().subs.len();
        assert!(count > 0);
        for row in 0..count {
            break_row(&mut b, "botulus", row);
        }
        resolve(&mut b);
        assert_eq!(b.game.runner.tags, u16::from(print == "lethe"), "{print}");
        assert_eq!(
            b.game.corp.credits,
            16 + i16::from(print == "bailiff"),
            "{print}"
        );
        assert_eq!(
            b.game.runner.credits,
            if print == "gold_farmer" { 14 } else { 16 },
            "{print}"
        );
        assert_eq!(
            b.game.runner.deck.len(),
            if print == "chiyashi" { 1 } else { 7 },
            "{print}"
        );
        assert_eq!(
            b.game.runner.hand.len(),
            if print == "kakugo" { 4 } else { 5 },
            "{print}"
        );
        assert_eq!(
            copies(&b.game.corp.discard).contains(&original),
            print == "paper_wall",
            "{print}"
        );
    }
    let mut b = attack(
        json!({"id":"lethe","hosted":["physarum_entangler"]}),
        json!({}),
    );
    choose(&mut b, "yes");
    resolve(&mut b);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 5);
}

#[test]
fn successful_run_removes_bandwidth_tag_and_applies_pending_checkpoint_damage() {
    for print in ["bandwidth", "checkpoint"] {
        let mut b = attack(json!(print), json!({"corp":{"hand":["hedge_fund"]}}));
        resolve(&mut b);
        assert_eq!(b.game.runner.tags, u16::from(print == "bandwidth"));
        assert_eq!(b.game.runner.hand.len(), 5);
        b.kind("continue");
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(
            b.game.runner.hand.len(),
            if print == "checkpoint" { 2 } else { 5 }
        );
    }
}

#[test]
fn sapper_chrysalis_and_herald_initiate_encounters_during_rd_access() {
    for print in ["sapper", "chrysalis", "herald"] {
        let mut b = setup(
            json!("ice_wall"),
            json!({"corp":{"deck":[print,"hedge_fund"]}}),
        );
        b.run("rd");
        for _ in 0..12 {
            if b.game.run.is_none() {
                break;
            }
            let index = b
                .offers()
                .iter()
                .position(|a| a["kind"] == "continue" || a["mode"] == "decline")
                .unwrap_or(0);
            b.choose_index(index, None);
        }
        assert!(b.game.run.is_none(), "{print}");
        assert_eq!(
            b.game.runner.hand.len(),
            if print == "chrysalis" { 3 } else { 5 }
        );
        assert_eq!(names(&b.game.rig).contains(&"corroder"), print != "sapper");
        assert_eq!(b.game.corp.credits, if print == "herald" { 18 } else { 16 });
    }
}

#[test]
fn exposing_its_a_trap_damages_the_runner_but_keeps_the_defender_unrezzed() {
    let mut b = setup(
        json!({"id":"its_a_trap","rezzed":false}),
        json!({"runner":{"hand":["infiltration","diesel","sure_gamble"]}}),
    );
    b.choose(|a| a["id"] == "infiltration" && a["kind"] == "play");
    pick_action(&mut b, |a| *a == Action::Answer(false));
    assert!(b.game.runner.hand.is_empty());
    assert!(!ice(&b)[0].rezzed);
}

#[test]
fn howler_derezzes_the_new_bioroid_and_trashes_itself_on_jack_out() {
    let mut b = attack(json!("howler"), json!({"corp":{"hand":["eli_1_0"]}}));
    let howler = ice(&b)[0].uid;
    choose(&mut b, "eli_1_0");
    finish_install(&mut b);
    b.kind("jack-out");
    assert!(copies(&b.game.corp.discard).contains(&howler));
    assert_eq!(ice(&b)[0].id.name(), "eli_1_0");
    assert!(!ice(&b)[0].rezzed);
}

#[test]
fn lamplighter_is_trashed_when_the_agenda_it_protects_is_scored_or_stolen() {
    for side in [Runner, Corp] {
        let setup = json!({"server":"remote1","root":[{"id":"project_atlas","counters":{"advancement":3}}]});
        let mut b = Board::open(position(json!("lamplighter"), setup, side));
        b.until_action();
        if side == Runner {
            b.run("remote1");
            choose(&mut b, "pay");
            resolve(&mut b);
            b.kind("continue");
            advance_to(&mut b, |a| a["access"] == "steal");
            b.choose(|a| a["access"] == "steal");
        } else {
            b.kind("score");
            choose(&mut b, "lamplighter");
        }
        assert!(names(&b.game.corp.discard).contains(&"lamplighter"));
        assert_eq!(b.game.player(side).points, 2);
    }
}

#[test]
fn turn_boundary_derezzes_loses_power_or_swaps_positions_by_card() {
    for print in [
        "chimera",
        "lycian_multi_munition",
        "envelopment",
        "thimblerig",
    ] {
        let mut b = setup(
            json!({"id":print,"counters":{"power":2}}),
            json!({"inner":["pup"]}),
        );
        let original = ice(&b)[1].uid;
        end_turn(&mut b);
        match print {
            "thimblerig" => {
                advance_to(&mut b, |a| a["id"] == "pup");
                choose(&mut b, "pup");
                assert_eq!(ice(&b)[0].uid, original);
            }
            "envelopment" => {
                b.until_action();
                assert_eq!(b.game.piece(original).unwrap().power, 1);
            }
            _ => assert!(!b.game.piece(original).unwrap().rezzed, "{print}"),
        }
    }
}
