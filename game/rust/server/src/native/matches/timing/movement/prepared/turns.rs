//! A shortcut answers the same instruction as the ordinary priority path.
//! Counterparty changes reopen that instruction at its live terms.
use super::*;

const TIDE: &str = "rising_tide";
const LUNCH: &str = "no_free_lunch";
const CORRIDOR: &str = "supercorridor";
const IRREGULARS: &str = "underdome_irregulars";
const BANKHAR: &str = "tsakhia_bankhar_gantulga";
const HOUSE: &str = "clearinghouse";
const HOLO: &str = "the_holo_man";

fn last(side: Side, mut position: Value, preferences: &[(Side, &str)]) -> Movement {
    position["side"] = side.name().into();
    position["turns"] = 2.into();
    position["clicks"] = 1.into();
    if position["runner"]["hand"].is_null() {
        position["runner"]["hand"] = json!(vec!["sure_gamble"; 5]);
    }
    if position["corp"]["hand"].is_null() {
        position["corp"]["hand"] = json!(vec!["hedge_fund"; 5]);
    }
    let mut t = Movement::position(position, preferences);
    t.advance_to(|g| g.actions().contains(&Action::Credit));
    t.step(Action::Credit);
    t
}

fn end(side: Side, position: Value, preferences: &[(Side, &str)]) -> Movement {
    let mut t = last(side, position, preferences);
    t.advance_to(|g| g.actions().contains(&Action::EndTurn));
    t.step(Action::EndTurn);
    t
}

impl Movement {
    fn turn_answer(&mut self, value: Value) {
        let action = self.option(self.state().side, |r| {
            r["kind"] == "choice" && (r["answer"] == value || r["mode"] == value)
        });
        self.step(action);
    }
    fn turn_question(&self, side: Side, id: &str) {
        assert_eq!(
            self.view(side)["earlyChoice"]["id"],
            id,
            "{:?} {:?}",
            self.state().window(),
            self.rows(side)
        );
        assert!(self.view(side.other()).get("earlyChoice").is_none());
    }
    fn early_answers(&self, side: Side) -> Vec<bool> {
        self.rows(side)
            .iter()
            .filter(|r| r["earlyAnswer"] == true)
            .map(|r| r["answer"].as_bool().unwrap())
            .collect()
    }
}

// turnWindowChoices:32
#[test]
fn a_private_damage_quote_waits_for_the_runner_and_reopens_after_an_interruption() {
    let mut t = end(
        Runner,
        json!({
            "rig":[LUNCH],
            "servers":[{"id":"remote1","root":[
                {"id":HOUSE,"rezzed":true,"counters":{"advancement":1}},
                {"id":"hype_machine","rezzed":true}]}]
        }),
        &[(Runner, "stop/start-window/always")],
    );
    t.window(Corp, "start-window");
    t.turn_question(Corp, HOUSE);
    let house = t.by_name(HOUSE);
    t.ability("hype_machine");
    assert_eq!(t.state().piece(house).unwrap().advancement, 2);
    let mut decline = t.resume();
    t.turn_answer(true.into());
    decline.turn_answer(false.into());
    assert!(t.state().queued_start().is_some());
    assert!(t.view(Corp).get("prepare").is_none());
    assert!(decline.view(Corp).get("prepare").is_none());
    assert_eq!(t.view(Runner), decline.view(Runner));
    for seat in ["omni", "public"] {
        assert_eq!(t.spectator(seat), decline.spectator(seat));
        assert!(t.spectator(seat).get("earlyChoice").is_none());
    }
    let grip = t.state().runner.hand.len();
    let mut committed = t.resume();
    committed.step(Continue);
    assert_eq!(committed.state().runner.hand.len(), grip - 2);
    assert!(
        committed
            .state()
            .corp
            .discard
            .iter()
            .any(|p| p.uid == house)
    );
    t.ability(LUNCH);
    let v = t.view(Corp);
    assert_eq!(v["earlyChoice"]["state"], "interrupted");
    assert_eq!(
        v["earlyChoice"]["answer"],
        json!({"key":"Trash to do {0} meat damage","args":{"0":2}})
    );
    if t.state().side == Runner {
        t.step(Continue);
    }
    t.turn_answer(false.into());
    assert_eq!(t.state().runner.hand.len(), grip);
    assert!(t.state().installed().any(|p| p.uid == house));
}

// turnWindowChoices:67
#[test]
fn an_early_assignment_applies_only_after_refills_and_opposing_priority() {
    let mut t = end(
        Corp,
        json!({"rig":[BANKHAR,TIDE,{"id":"mantle","counters":{"credit":0}}]}),
        &[(Corp, "stop/start-window/always")],
    );
    t.window(Runner, "start-window");
    let source = t.by_name(BANKHAR);
    let mantle = t.by_name("mantle");
    t.ability(TIDE);
    assert_eq!(t.state().piece(mantle).unwrap().credits, 0);
    t.turn_answer("rd".into());
    assert!(
        !t.state()
            .runner_state
            .turn_effects
            .assignments
            .iter()
            .any(|a| a.source == source)
    );
    t.step(Continue);
    assert_eq!(t.state().piece(mantle).unwrap().credits, 1);
    assert!(
        t.state()
            .runner_state
            .turn_effects
            .assignments
            .iter()
            .any(|a| a.source == source && a.site == "rd" && !a.spent)
    );
}

// turnWindowChoices:84
#[test]
fn a_boost_alone_never_adds_a_stop_for_a_dormant_income_trigger() {
    let t = end(Runner, json!({"rig":[CORRIDOR,TIDE]}), &[]);
    assert_eq!(t.state().active, Corp);
    assert_eq!(t.state().runner.credits, t.state().corp.credits + 1);
}

// turnWindowChoices:110
#[test]
fn requesting_manual_priority_does_not_blame_the_opponent_for_a_changed_dividend() {
    let mut t = end(
        Corp,
        json!({
            "corp":{"scored":[{"id":"project_ingatan","counters":{"agenda":1}}]},
            "servers":[{"id":"remote1","root":["phat_gioan_baotixita"]}]
        }),
        &[],
    );
    assert_eq!(t.early_answers(Corp), [false]);
    let uid = t.state().corp.scored[0].uid;
    let legal = t.state().actions();
    assert!(legal.contains(&Action::Answer(true)));
    let mut before = t.resume();
    for table in [&mut t, &mut before] {
        table.preference(Corp, "hold");
        assert_eq!(table.state().actions(), legal);
        assert_eq!(table.early_answers(Corp), [true, false]);
        let mut resumed = table.resume();
        assert_eq!(resumed.early_answers(Corp), [true, false]);
        let mut paid = resumed.resume();
        paid.turn_answer(true.into());
        assert_eq!(paid.state().piece(uid).unwrap().agenda, 0);
        for path in [table, &mut resumed] {
            path.turn_answer(false.into());
            assert!(path.view(Corp).get("earlyChoice").is_none());
            assert_eq!(path.state().piece(uid).unwrap().agenda, 1);
            assert_ne!(path.state().phase, trace7_rules::Phase::Choice);
        }
    }
}

// turnWindowChoices:170
#[test]
fn a_boost_at_an_existing_stop_can_enable_a_credit_tie() {
    let mut t = end(
        Runner,
        json!({"rig":[CORRIDOR,LUNCH,TIDE],"runner":{"tags":1}}),
        &[],
    );
    t.window(Runner, "end-window");
    t.turn_question(Runner, CORRIDOR);
    assert!(!t.rows(Runner).iter().any(|a| a["answer"] == true));
    let pool = t.state().corp.credits;
    t.ability(TIDE);
    assert_eq!(t.state().runner.credits, pool);
    t.turn_answer(true.into());
    assert_eq!(t.state().runner.credits, pool + 2);
}

// turnWindowChoices:188
#[test]
fn intervening_rez_reopens_the_income_question_until_a_new_tie() {
    let mut t = end(
        Runner,
        json!({
            "rig":[CORRIDOR,TIDE],"runner":{"credits":9},
            "servers":[{"id":"remote1","root":[CAMPAIGN]}]
        }),
        &[(Corp, "stop/end-window/always")],
    );
    t.turn_answer(true.into());
    t.rez_copy(t.by_name(CAMPAIGN));
    t.step(Continue);
    assert_eq!(
        t.view(Runner)["earlyChoice"]["state"],
        "interrupted",
        "{:?} {:?} {:?} {:?}",
        t.state().phase,
        t.state().side,
        t.state().actions(),
        t.state().start_answer()
    );
    assert!(!t.rows(Runner).iter().any(|a| a["answer"] == true));
    let paid = t.state().corp.credits;
    t.ability(TIDE);
    let mut t = t.resume();
    t.ability(TIDE);
    t.turn_answer(true.into());
    t.step(Continue);
    assert_eq!(t.state().runner.credits, paid + 2);
}

// turnWindowChoices:210
#[test]
fn a_final_paid_ability_can_precede_a_reward_that_changes_discard_count() {
    let mut t = last(
        Runner,
        json!({
            "rig":[IRREGULARS,TIDE],"runner":{"tags":1},
            "flags":{"iceRezzed":1},"servers":[{"id":"rd","ice":[ICE]}]
        }),
        &[],
    );
    t.turn_question(Runner, IRREGULARS);
    assert_eq!(t.state().runner.clicks, 0);
    assert!(
        !t.rows(Runner)
            .iter()
            .any(|r| r.get("discardCount").is_some())
    );
    let credits = t.state().runner.credits;
    t.ability(TIDE);
    assert_eq!(t.state().runner.credits, credits - 1);
    let mut later = t.resume();
    later.step(Action::EndTurn);
    let prompt = later.view(Runner);
    assert!(prompt.get("earlyChoice").is_none());
    assert_eq!(prompt["focus"]["id"], IRREGULARS);
    for path in [&mut t, &mut later] {
        let draw = path.option(Runner, |a| a["kind"] == "choice");
        path.step(draw);
    }
    assert_eq!(t.state().runner.hand.len(), 7);
    assert_eq!(t.rows(Runner)[0]["discardCount"], 2);
    assert_eq!(
        t.view(Runner)["runner"]["hand"],
        later.view(Runner)["runner"]["hand"]
    );
}

// turnWindowChoices:235
#[test]
fn no_reward_or_multiple_rewards_disable_the_action_end_shortcut() {
    for both in [false, true] {
        let mut t = last(
            Runner,
            if both {
                json!({"rig":[IRREGULARS,IRREGULARS],"flags":{"iceRezzed":1},"servers":[{"id":"rd","ice":[ICE]}]})
            } else {
                json!({"rig":[IRREGULARS]})
            },
            &[],
        );
        assert!(t.view(Runner).get("earlyChoice").is_none());
        t.step(Action::EndTurn);
        if !both {
            assert!(
                t.state()
                    .runner
                    .discard
                    .iter()
                    .any(|p| p.id.name() == IRREGULARS)
            );
        }
    }
}

// turnWindowChoices:250
#[test]
fn relocating_a_grid_waits_for_both_passes_then_asks_for_advancement() {
    for id in ["vovo_ozetti", "adrian_seis", "isaac_liberdade"] {
        let mut t = end(
            Corp,
            json!({"servers":[
                {"id":"hq","root":[{"id":id,"rezzed":true}]},
                {"id":"rd","ice":[{"id":ICE,"rezzed":false}]}]
            }),
            &[(Runner, "stop/end-window/always")],
        );
        t.turn_question(Corp, id);
        let grid = t.by_name(id);
        t.turn_answer("rd".into());
        assert!(t.state().queued_start().is_some());
        assert_eq!(t.state().server("hq").unwrap().root[0].uid, grid);
        t.step(Continue);
        assert_eq!(t.state().server("rd").unwrap().root[0].uid, grid);
        if id == "isaac_liberdade" {
            assert!(t.view(Corp).get("earlyChoice").is_none());
            let ice = t.by_name(ICE);
            t.step(Action::Select(ice));
            assert_eq!(t.state().piece(ice).unwrap().advancement, 1);
        }
    }
}

// turnWindowChoices:270,284
#[test]
fn a_single_grid_may_be_answered_at_start_but_never_preempts_another_trigger() {
    for duplicate in [false, true] {
        let mut position = json!({"servers":[{"id":"hq","root":[{"id":HOLO,"rezzed":true}]}]});
        if duplicate {
            position["servers"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"remote1","root":[{"id":HOUSE,"rezzed":true}]}));
        }
        let mut t = end(Runner, position, &[(Runner, "stop/start-window/always")]);
        if duplicate {
            t.window(Runner, "start-window");
            assert!(t.view(Corp).get("earlyChoice").is_none());
        } else {
            t.window(Corp, "start-window");
            t.turn_question(Corp, HOLO);
            t.turn_answer("rd".into());
            assert!(t.state().queued_start().is_some());
            assert!(t.view(Runner).get("earlyChoice").is_none());
            let grid = t.by_name(HOLO);
            assert_eq!(t.state().server("hq").unwrap().root[0].uid, grid);
            t.step(Continue);
            assert_eq!(t.state().server("rd").unwrap().root[0].uid, grid);
        }
    }
}

#[test]
fn a_signed_turn_preview_cannot_select_the_button_that_replaces_it() {
    let t = last(
        Runner,
        json!({
            "rig":[IRREGULARS,TIDE],"runner":{"tags":1},
            "flags":{"iceRezzed":1},"servers":[{"id":"rd","ice":[ICE]}]
        }),
        &[],
    );
    t.turn_question(Runner, IRREGULARS);
    let m = room();
    let menu = t.game.menu(Runner);
    let offered = board::SignedMenu::new(&m, &t.game, Runner);
    let select = |i| {
        let input = json!({"key":offered.key(i)});
        plan::Request::parse(Runner, &input)
            .unwrap()
            .resolve(&m, &t.game, Runner)
            .unwrap()
    };
    let early = menu.iter().position(|a| t.state().early_answer(a)).unwrap();
    let end = menu.iter().position(|a| *a == Action::EndTurn).unwrap();
    for mut parent in [t.game.clone(), t.resume().game] {
        let mut policy = Timing::manual();
        let mut manual = parent.clone();
        policy.configure(&mut manual);
        assert_eq!(parent.revision(), manual.revision());
        assert!(!manual.menu(Runner).contains(&menu[early]));
        assert!(
            select(early)
                .play_step(&mut parent, Runner, &mut policy)
                .is_err()
        );
        assert_eq!(parent.revision(), manual.revision());
        assert_eq!(parent.menu(Runner), manual.menu(Runner));
        for seat in SIDES {
            assert_eq!(board::view(&parent, seat), board::view(&manual, seat));
        }
        // The ordinary end is still offered. It must never buy a draw.
        let current = manual
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::EndTurn)
            .unwrap();
        assert_eq!(select(end).index(&manual).unwrap(), current);
        manual.apply(Runner, manual.revision(), current).unwrap();
        select(end)
            .play_step(&mut parent, Runner, &mut policy)
            .unwrap();
        assert_eq!(parent.trusted_game().runner.hand.len(), 5);
        assert_eq!(parent.revision(), manual.revision());
        for seat in SIDES {
            assert_eq!(board::view(&parent, seat), board::view(&manual, seat));
        }
    }
}
