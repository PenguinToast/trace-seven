//! Legal options, prominence and automatic passes must stay distinct.
use super::*;
use trace7_rules::run::strength;

impl Movement {
    pub(super) fn rows(&self, side: Side) -> Vec<Value> {
        self.view(side)["actions"].as_array().unwrap().clone()
    }
    pub(super) fn option(&self, side: Side, choose: impl Fn(&Value) -> bool) -> Action {
        let rows = self.rows(side);
        let row = rows
            .iter()
            .find(|a| choose(a))
            .unwrap_or_else(|| panic!("missing in {rows:?}"));
        let i = board::SignedMenu::new(&room(), &self.game, side)
            .authorize(row["key"].as_str().unwrap())
            .unwrap();
        self.game.menu(side)[i].clone()
    }
    pub(super) fn attack_at(mut position: Value, prefs: &[(Side, &str)], site: &str) -> Self {
        position["side"] = "runner".into();
        position["clicks"] = 4.into();
        if position["runner"]["hand"].is_null() {
            position["runner"]["hand"] = json!(["sure_gamble", "diesel", "dirty_laundry"]);
        }
        let mut t = Self::position(position, prefs);
        let attack = Action::Run(site.into());
        t.advance_to(|g| g.actions().contains(&attack));
        t.step(attack);
        t
    }
}

// priority:21
#[test]
fn an_explicit_hold_restores_priority_for_an_available_search_between_corp_clicks() {
    let mut t = Movement::position(
        json!({"side":"runner","clicks":0,"turns":2,"rig":[SMC],
        "runner":{"credits":5,"deck":["cleaver","unity"]}}),
        &[],
    );
    let smc = t.by_name(SMC);
    t.advance_to(|g| g.side == Corp && g.actions().contains(&Action::Credit));
    assert_eq!(t.view(Corp)["phase"], "action");
    assert!(
        t.view(Runner)["responses"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["card"] == t.state().uid(smc))
    );
    let before = t.state().disclosure();
    t.step(Action::Credit);
    assert_eq!(t.view(Corp)["phase"], "action");
    t.preference(Runner, "hold");
    t.window(Runner, "response");
    assert_eq!(t.state().corp.clicks, 2);
    assert!(t.state().reversible_since(before));
    t.ability(SMC);
    assert!(t.state().runner.discard.iter().any(|p| p.uid == smc));
    assert_eq!(t.state().runner.credits, 3);
    assert!(t.rows(Runner).iter().any(|a| a["kind"] == "select"));
}

// priority:42
#[test]
fn a_hold_invalidates_the_current_combined_menu_without_reopening_closed_priority() {
    let mut t = Movement::position(json!({"side":"corp","clicks":3}), &[]);
    let old = t.rows(Corp)[0]["key"].as_str().unwrap().to_owned();
    t.preference(Runner, "hold");
    t.window(Runner, "response");
    assert!(
        board::SignedMenu::new(&room(), &t.game, Corp)
            .authorize(&old)
            .is_err()
    );
    t.step(Continue);
    t.preference(Runner, "hold");
    assert_eq!(t.view(Corp)["phase"], "action");
    t.step(Action::Credit);
    t.window(Runner, "response");
}

// priority:58
#[test]
fn scoring_is_available_through_the_final_response_but_never_from_discard_or_the_runner_turn() {
    let mut t = Movement::position(
        json!({
            "side":"corp","turns":2,"active":"runner","clicks":0,
            "servers":[{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]}]
        }),
        &[(Corp, "windows")],
    );
    t.advance_to(|g| g.active == Corp);
    let mut windows = Vec::new();
    for _ in 0..50 {
        let g = t.state();
        let menu = t.game.menu(g.side);
        let score = menu.iter().any(|a| matches!(a, Action::Score(_)));
        if let Some(window) = g.window() {
            assert_eq!(
                score,
                g.side == Corp && g.active == Corp && window != "end-window",
                "{:?}, {:?}, {window}: {menu:?}",
                g.side,
                g.active
            );
            windows.push((g.active, window, g.corp.clicks));
            t.step(Continue);
        } else {
            assert!(!score);
            if g.active == Runner {
                break;
            }
            t.step(if g.corp.clicks > 0 {
                Action::Credit
            } else {
                Action::EndTurn
            });
        }
    }
    for expected in [
        (Corp, "start-window", 3),
        (Corp, "response", 0),
        (Corp, "end-window", 0),
        (Runner, "start-window", 0),
        (Runner, "response", 0),
    ] {
        assert!(windows.contains(&expected), "{windows:?}");
    }
}

// priority:92
#[test]
fn recurring_credits_refresh_only_after_the_early_window() {
    let id = "mahkota_langit_grid";
    let mut t = Movement::position(
        json!({
            "side":"corp","active":"runner","clicks":0,
            "servers":[{"id":"rd","root":[{"id":id,"rezzed":true,"counters":{"credit":0}}]}]
        }),
        &[(Corp, "windows")],
    );
    t.advance_to(|g| g.active == Corp);
    t.window(Corp, "start-window");
    let grid = t.by_name(id);
    assert_eq!(t.state().piece(grid).unwrap().credits, 0);
    t.step(Continue);
    t.window(Corp, "response");
    assert_eq!(t.state().piece(grid).unwrap().credits, 2);
}

// priority:114
#[test]
fn activating_retains_priority_then_both_seats_may_respond_in_each_run_window() {
    const SPIN: &str = "spin_doctor";
    for window in [
        "initiation",
        "approach-ice",
        "encounter-ice",
        "movement",
        "inward",
        "approach-server",
    ] {
        let pref = format!("stop/{window}/able");
        let mut t = Movement::attack_at(
            json!({
                "runner":{"credits":40,"deck":["sure_gamble"]},"rig":[SMC],
                "servers":[{"id":"rd","ice":[{"id":"tithe","rezzed":false},"rime"]},
                {"id":"hq","ice":[{"id":ICE,"rezzed":false}]},
                {"id":"remote1","root":[{"id":SPIN,"rezzed":true}]},
                {"id":"remote2","root":[CAMPAIGN]},
                {"id":"remote3","root":[{"id":"offworld_office","counters":{"advancement":5}}]}]
            }),
            &[(Corp, &pref), (Runner, &pref)],
            "rd",
        );
        let mut seen = vec![];
        let unrelated = t.by_name(ICE);
        let campaign = t.by_name(CAMPAIGN);
        let (spin, smc) = (t.by_name(SPIN), t.by_name(SMC));
        for _ in 0..80 {
            let g = t.state();
            let side = g.side;
            let menu = t.game.menu(side);
            if let Some(current) = g.window() {
                assert!(
                    !menu
                        .iter()
                        .any(|a| matches!(a, Action::Score(_) | Action::Play { .. })
                            || matches!(a,Action::Rez{uid,..} if *uid==unrelated))
                );
                if side == Corp {
                    assert_eq!(
                        menu.iter()
                            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==campaign)),
                        !matches!(current, "movement" | "encounter-ice"),
                        "{current}: {menu:?}"
                    );
                }
                if window == current {
                    seen.push(side);
                    if seen.len() == 5 {
                        break;
                    }
                    let (source, id) = if side == Corp {
                        (spin, SPIN)
                    } else {
                        (smc, SMC)
                    };
                    if g.installed().any(|p| p.uid == source) {
                        t.preference(side, &format!("stop/{window}/always"));
                        t.ability(id);
                        continue;
                    }
                }
            }
            let rows = t.rows(side);
            let next = menu
                .iter()
                .find(|a| **a == Continue)
                .or_else(|| {
                    rows.iter()
                        .position(|a| a["mode"] == "decline" || a["answer"] == false)
                        .map(|i| &menu[i])
                })
                .or_else(|| menu.first())
                .unwrap_or_else(|| panic!("{window}: {seen:?}"));
            t.step(next.clone());
        }
        assert_eq!(seen, [Runner, Runner, Corp, Corp, Runner], "{window}");
        assert!(t.state().corp.removed.iter().any(|p| p.uid == spin));
        assert!(t.state().runner.discard.iter().any(|p| p.uid == smc));
    }
}

// priority:209
#[test]
fn explicit_stops_can_recover_a_card_before_reaching_an_open_server() {
    let id = "buffer_drive";
    for key in [
        "hold",
        "stop/approach-server/able",
        "stop/approach-server/always",
        "windows",
    ] {
        // A sole card can be selected automatically after activation.
        // An alternate target must leave the explicit choice intact.
        for discard in [vec!["diesel"], vec!["diesel", "sure_gamble"]] {
            let mut t =
                Movement::attack_at(json!({"rig":[id],"runner":{"discard":discard}}), &[], "rd");
            let source = t.by_name(id);
            let target = t.state().runner.discard[0].uid;
            assert!(t.game.menu(Runner).contains(&LEAVE));
            t.preference(Runner, key);
            t.step(Continue);
            t.window(Runner, "approach-server");
            let use_it = t.option(Runner, |a| a["id"] == id && a["secondary"] != true);
            t.step(use_it);
            if discard.len() > 1 || key == "windows" {
                let pick = t.option(Runner, |a| a["card"] == t.state().uid(target));
                t.step(pick);
            }
            assert_eq!(t.state().runner.deck[0].uid, target, "{key} {discard:?}");
            assert!(t.state().runner.removed.iter().any(|p| p.uid == source));
        }
    }
}

// priority:233
#[test]
fn private_pass_preferences_can_be_overridden_and_never_skip_jack_out() {
    let mut t = Movement::position(json!({"side":"runner","clicks":4,"rig":[SMC]}), &[]);
    let attack = Action::Run("rd".into());
    t.advance_to(|g| g.actions().contains(&attack));
    let other = t.view(Corp)["stops"].clone();
    for id in [
        "start-window",
        "response",
        "end-window",
        "initiation",
        "approach-ice",
        "encounter-ice",
        "movement",
        "inward",
        "approach-server",
    ] {
        t.preference(Runner, &format!("stop/{id}/pass"));
    }
    assert_eq!(t.view(Corp)["stops"], other);
    assert!(t.timing.update(Runner, "stop/__proto__/always").is_err());
    t.preference(Runner, "hold");
    t.step(attack);
    t.window(Runner, "initiation");
    assert!(t.sees(Runner, SMC));
    t.step(Continue);
    assert!(t.state().window().is_none());
    assert!(t.game.menu(Runner).contains(&LEAVE));
    t.step(LEAVE);
    assert!(t.state().run.is_none());
}

fn encounter(ice: &str, rig: Value, always: bool) -> Movement {
    let prefs = [(Runner, "stop/encounter-ice/always")];
    let t = Movement::attack_at(
        json!({
            "rig":rig,"runner":{"credits":20},
            "servers":[{"id":"rd","ice":[ice]}]
        }),
        if always { &prefs } else { &[] },
        "rd",
    );
    t.window(Runner, "encounter-ice");
    t
}

// priority:174
#[test]
fn stack_setup_can_wait_for_the_encounters_and_an_actual_damage_trash() {
    let mut t = Movement::attack_at(
        json!({
            "rig":["buffer_drive",{"id":"read_write_share","hosted":["diesel"]},"cleaver"],
            "runner":{"discard":["sure_gamble"]},
            "servers":[{"id":"rd","ice":["tithe",ICE]}]
        }),
        &[],
        "rd",
    );
    let buffer = t.by_name("buffer_drive");
    let mut windows = vec![];
    let mut jack = 0;
    let mut recovered = false;
    for _ in 0..40 {
        let g = t.state();
        if g.run.is_none() {
            break;
        }
        let side = g.side;
        let rows = t.rows(side);
        let menu = t.game.menu(side);
        if side == Runner {
            if menu.contains(&LEAVE) {
                jack += 1;
            } else if let Some(window) = g.window() {
                windows.push(window);
                for print in ["buffer_drive", "read_write_share"] {
                    assert!(
                        rows.iter()
                            .any(|r| r["id"] == print && r["secondary"] != true),
                        "{window}: {rows:?}"
                    );
                }
                if g.run.as_ref().unwrap().ice == Some(t.by_name(ICE))
                    && !g.run.as_ref().unwrap().subs[0].broken
                {
                    t.full_break();
                    continue;
                }
            }
            if t.view(side)["focus"]["uid"] == g.uid(buffer)
                && rows.iter().any(|r| r["pickPurpose"] == "recover")
            {
                recovered = true;
            }
        }
        let next = menu
            .iter()
            .find(|a| **a == Continue)
            .or_else(|| menu.first())
            .unwrap();
        t.step(next.clone());
    }
    assert_eq!(windows, ["encounter-ice", "encounter-ice"]);
    assert_eq!(jack, 2);
    assert!(recovered);
}

// priority:276
#[test]
fn both_off_encounter_pumps_pay_but_only_the_hosted_boost_lasts() {
    for retained in [false, true] {
        let rig = if retained {
            json!([{"id":"cleaver","hosted":["gamedragon_pro"]}])
        } else {
            json!(["cleaver"])
        };
        let mut t = Movement::attack_at(
            json!({"runner":{"credits":5},"rig":rig}),
            &[(Runner, "stop/initiation/always")],
            "hq",
        );
        let breaker = t.by_name("cleaver");
        let before = strength(t.state(), breaker).unwrap();
        t.window(Runner, "initiation");
        let label = if retained {
            "this run"
        } else {
            "expires immediately"
        };
        assert!(
            t.rows(Runner)
                .iter()
                .any(|a| a["id"] == "cleaver" && a["labelMessage"].to_string().contains(label))
        );
        t.ability("cleaver");
        assert_eq!(t.state().runner.credits, 3);
        assert_eq!(
            strength(t.state(), breaker),
            Some(before + i16::from(retained))
        );
    }
}

// priority:298
#[test]
fn the_chosen_grip_payment_changes_the_preferred_action_from_pumping_to_breaking() {
    let mut t = encounter(
        ICE,
        json!([{"id":"audrey_v2","counters":{"virus":1}}]),
        false,
    );
    let breaker = t.by_name("audrey_v2");
    let pump = t.option(Runner, |r| {
        r["id"] == "audrey_v2" && r["dynamic"] == "pump" && r["secondary"] != true
    });
    t.step(pump);
    let g = t.state();
    let (keep, pay) = (g.runner.hand[0].uid, g.runner.hand[1].uid);
    let choice = t.option(Runner, |r| r["card"] == g.uid(pay));
    t.step(choice);
    assert!(t.state().runner.hand.iter().any(|p| p.uid == keep));
    assert!(t.state().runner.discard.iter().any(|p| p.uid == pay));
    assert!(
        t.rows(Runner)
            .iter()
            .any(|r| r["dynamic"] == "pump" && r["secondary"] == true)
    );
    let action = t.option(Runner, |r| r["id"] == "audrey_v2" && r["secondary"] != true);
    t.step(action);
    assert_eq!(t.state().piece(breaker).unwrap().virus, 0);
    assert!(t.game.menu(Runner).contains(&LEAVE));
}

// priority:325
#[test]
fn a_pump_without_a_usable_interface_remains_legal_and_secondary() {
    for (id, ice, ready, useful) in [
        ("audrey_v2", "pharos", false, false),
        ("audrey_v2", "semak_samun", true, false),
        ("lobisomem", "pharos", true, true),
        ("lobisomem", "pharos", false, false),
        ("matryoshka", "pharos", false, false),
        ("tunnel_vision", "pharos", false, false),
        ("hyperbaric", "pharos", true, false),
    ] {
        let n = i16::from(ready);
        let t = encounter(
            ice,
            json!([{"id":id,"counters":{"virus":n,"power":n}}]),
            false,
        );
        let rows = t.rows(Runner);
        let pump = rows
            .iter()
            .find(|a| a["id"] == id && a["dynamic"] == "pump")
            .unwrap_or_else(|| panic!("{id}: {rows:?}"));
        assert_eq!(pump["secondary"] != true, useful, "{id}: {pump}");
    }
}

// priority:348
#[test]
fn a_secret_grip_trigger_never_forces_a_stop_but_can_be_funded_after_a_hold() {
    let mut t = Movement::attack_at(
        json!({"runner":{"hand":["strike_fund"]},"rig":["audrey_v2"]}),
        &[],
        "rd",
    );
    let before = t.state().runner.credits;
    let breaker = t.by_name("audrey_v2");
    let card = t.state().runner.hand[0].uid;
    assert!(t.game.menu(Runner).contains(&LEAVE));
    t.preference(Runner, "hold");
    t.step(Continue);
    t.window(Runner, "approach-server");
    let pump = t.option(Runner, |a| {
        a["dynamic"] == "pump"
            && a["labelMessage"]
                .to_string()
                .contains("expires immediately")
    });
    t.step(pump);
    let choice = t.option(Runner, |a| a["card"] == t.state().uid(card));
    t.step(choice);
    let yes = t.option(Runner, |a| a["answer"] == true);
    t.step(yes);
    assert_eq!(t.state().runner.credits, before + 2);
    assert_eq!(strength(t.state(), breaker), Some(0));
}

// priority:370
#[test]
fn retained_strength_never_requests_a_prepayment_on_either_side_of_the_encounter() {
    let mut t = encounter(
        ICE,
        json!([{"id":"cleaver","hosted":["gamedragon_pro"]}]),
        false,
    );
    t.full_break();
    assert!(t.game.menu(Runner).contains(&LEAVE));
}

// priority:383
#[test]
fn a_public_agenda_has_no_bluff_pause_but_the_two_hidden_installations_do() {
    for id in ["sacrifice_zone_expansion", "offworld_office", CAMPAIGN] {
        let mut t = Movement::attack_at(
            json!({"corp":{"credits":0},"servers":[{"id":"remote1","root":[id]}]}),
            &[],
            "remote1",
        );
        assert!(t.game.menu(Runner).contains(&LEAVE));
        t.step(Continue);
        assert_eq!(
            t.state().window() == Some("approach-server"),
            id != "sacrifice_zone_expansion",
            "{id}"
        );
    }
}

// priority:396
#[test]
fn a_fracter_only_row_never_offers_the_hosted_virus() {
    let mut t = Movement::attack_at(
        json!({
            "servers":[{"id":"rd","ice":[{"id":"semak_samun","rezzed":true,"hosted":[{"id":"botulus","counters":{"virus":1}}]}]}]
        }),
        &[(Runner, "stop/encounter-ice/always")],
        "rd",
    );
    t.advance_to(|g| g.window() == Some("encounter-ice"));
    t.window(Runner, "encounter-ice");
    let bot = t.by_name("botulus");
    assert_eq!(t.state().piece(bot).unwrap().host, Some(t.active_ice()));
    assert!(
        !t.rows(Runner)
            .iter()
            .any(|a| a["card"] == t.state().uid(bot))
    );
}

// priority:410
#[test]
fn a_mismatched_pump_stays_secondary_and_all_broken_rows_leave_only_a_preferred_pass() {
    let mut t = encounter(ICE, json!(["unity", "cleaver"]), true);
    assert!(
        t.rows(Runner)
            .iter()
            .any(|r| r["id"] == "unity" && r["secondary"] == true)
    );
    t.full_break();
    let rows = t.rows(Runner);
    let preferred: Vec<_> = rows
        .iter()
        .filter(|a| a["secondary"] != true)
        .map(|a| a["kind"].as_str().unwrap())
        .collect();
    assert_eq!(preferred, ["continue"]);
    assert!(
        t.state()
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .all(|s| s.broken)
    );
}

// priority:434
#[test]
fn replacement_details_are_private_and_the_install_is_reversible() {
    let mut t = Movement::position(
        json!({
            "side":"corp","clicks":3,"corp":{"hand":["offworld_office"]},
            "servers":[{"id":"remote1","root":[CAMPAIGN]}]
        }),
        &[],
    );
    t.advance_to(|g| g.actions().contains(&Action::Credit));
    let source = t.by_name(CAMPAIGN);
    let agenda = t.state().corp.hand[0].uid;
    let install = t.option(Corp, |r| {
        r["card"] == t.state().uid(agenda)
            && r["server"] == "remote1"
            && r["replaces"] == json!(["Nico Campaign"])
    });
    assert!(!t.view(Runner).to_string().contains("Nico Campaign"));
    let before = t.state().disclosure();
    t.step(install);
    assert!(t.state().corp.discard.iter().any(|p| p.uid == source));
    assert!(t.state().installed().any(|p| p.uid == agenda));
    assert!(t.state().reversible_since(before));
}

// priority:451
#[test]
fn able_offers_the_only_cross_server_rez_and_stops_again_only_for_a_relevant_play() {
    let mut t = Movement::attack_at(
        json!({"servers":[{"id":"remote1","root":[CAMPAIGN]}]}),
        &[(Corp, "stop/initiation/able")],
        "hq",
    );
    let campaign = t.by_name(CAMPAIGN);
    t.window(Corp, "initiation");
    t.rez_copy(campaign);
    assert!(t.state().piece(campaign).unwrap().rezzed);
    assert_eq!(t.view(Runner)["phase"], "movement");
    assert!(t.game.menu(Runner).contains(&LEAVE));
}
