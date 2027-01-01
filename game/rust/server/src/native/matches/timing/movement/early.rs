//! Private conditional answers survive a restart. An intervening paid action
//! reopens the question at current terms and leaves the old quote intact.
use super::*;
use trace7_live::manual::view;
use trace7_rules::Game;

fn toll(root: &str) -> Value {
    json!({
        "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":15,
                "hand":["hedge_fund","hedge_fund"],"deck":["offworld_office","diviner","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"deck":["unity"]},
        "servers":[{"id":"rd","root":[{"id":root,"rezzed":true}]}]
    })
}

impl Movement {
    fn early(position: Value, stops: &[(Side, &str)]) -> Self {
        let mut game = ManualMatch::from_puzzle(&position).unwrap();
        let mut timing = Timing::smart();
        for &(seat, key) in stops {
            if !key.ends_with("/smart") {
                timing.update(seat, key).unwrap();
            }
        }
        timing.configure(&mut game);
        timing.settle(&mut game).unwrap();
        let mut t = Self { game, timing };
        for _ in 0..8 {
            if t.game.menu(Runner).contains(&Action::Credit) {
                break;
            }
            t.step(Continue);
        }
        t.step(Action::Credit);
        t
    }
    fn g(&self) -> &Game {
        self.game.trusted_game()
    }
    fn towards(&mut self, pass: bool) {
        self.step(Action::Run("rd".into()));
        if pass {
            self.queue(false)
        } else {
            self.step(Continue)
        }
    }
    fn respond(&mut self, pick: impl Fn(&Value) -> bool) {
        let g = self.g();
        let actions = self.game.menu(g.side);
        let selected = actions
            .iter()
            .find(|a| pick(&view::action(g, a)))
            .unwrap_or_else(|| {
                panic!(
                    "{:?} in {:?}, choices {:?}",
                    g.side,
                    g.phase_name(),
                    actions
                )
            });
        self.step(selected.clone());
    }
    fn mode(&mut self, mode: &str) {
        self.respond(|a| a["mode"] == mode)
    }
    fn answer(&mut self, yes: bool) {
        self.respond(|a| a["answer"] == yes)
    }
    fn observer(&self, side: &str) -> Value {
        let seats = SIDES.map(|s| board::view(&self.game, s));
        perspective::project(&seats, side).unwrap()
    }
    fn early_success(&self) {
        assert!(
            self.g().run.as_ref().is_some_and(|r| r.successful),
            "{:?} {:?}",
            self.g().phase_name(),
            self.game.menu(self.g().side)
        );
    }
}

const HOLD: (Side, &str) = (Corp, "stop/approach-server/always");

// earlyChoice:70
#[test]
fn newly_affordable_payment_and_end_run_are_private_until_priority_closes() {
    let mut pos = toll("manegarm_skunkworks");
    pos["runner"]["credits"] = 2.into();
    pos["rig"] = json!(["no_free_lunch"]);
    let mut t = Movement::early(pos, &[HOLD]);
    t.towards(false);
    let runner = t.view(Runner);
    assert_eq!(runner["earlyChoice"]["state"], "open");
    assert!(
        !runner["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["mode"] == "pay")
    );
    assert_eq!(t.view(Corp)["phase"], "approach-server");
    t.ability("no_free_lunch");
    let mut pay = t.resume();
    let mut end = t.resume();
    for (t, mode) in [(&mut pay, "pay"), (&mut end, "end")] {
        t.mode(mode);
        assert!(t.g().has_queued_answer());
        assert_eq!(t.g().runner.credits, 6);
        assert_eq!(t.view(Runner)["earlyChoice"]["state"], "queued");
        assert_eq!(t.g().side, Corp);
    }
    for side in ["corp", "public", "omni"] {
        let a = pay.observer(side);
        assert!(a["earlyChoice"].is_null(), "{side}");
        assert_eq!(a, end.observer(side), "{side}");
    }
    assert_eq!(pay.view(Corp), end.view(Corp));
    for mut t in [pay.resume(), pay] {
        let previous = t.g().disclosure();
        t.step(Continue);
        assert!(!t.g().reversible_since(previous));
        assert_eq!(t.g().runner.credits, 1);
        assert!(t.view(Runner)["earlyChoice"].is_null());
        t.early_success();
    }
    end.step(Continue);
    assert!(end.g().run.is_none());
    assert_eq!(end.g().runner.credits, 6);
}

// earlyChoice:103
#[test]
fn a_prepared_rez_interrupts_the_toll_before_spending() {
    let mut pos = toll("manegarm_skunkworks");
    pos["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","root":["charlotte_cacador"]}));
    let mut t = Movement::early(pos, &[]);
    t.towards(false);
    let v = t.view(Corp);
    let rez = v["prepare"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "rez")
        .unwrap();
    t.timing
        .prepare(&room(), &t.game, Corp, rez["key"].as_str().unwrap())
        .unwrap();
    let before = t.g().runner.credits;
    t.mode("pay");
    for mut m in [t.resume(), t] {
        assert_eq!(m.g().runner.credits, before);
        let choice = &m.view(Runner)["earlyChoice"];
        assert_eq!(choice["state"], "interrupted");
        assert_eq!(choice["interruptedBy"], "charlotte_cacador");
        if m.g().side == Corp {
            m.step(Continue)
        }
        m.mode("end");
        assert!(m.g().run.is_none());
    }
}

// earlyChoice:156
#[test]
fn passing_the_preview_never_consents_to_the_toll_itself() {
    for mode in ["smart", "always", "able", "pass"] {
        let mut pos = toll("manegarm_skunkworks");
        pos["rig"] = json!(["no_free_lunch"]);
        pos["runner"]["credits"] = 2.into();
        let mut t = Movement::early(pos, &[(Runner, &format!("stop/approach-server/{mode}"))]);
        t.towards(mode == "smart");
        if matches!(mode, "always" | "able") {
            let v = t.view(Runner);
            assert_eq!(v["window"], "approach-server");
            assert!(v["earlyChoice"].is_null());
            t.step(Continue);
        }
        let v = t.view(Runner);
        assert!(v["window"].is_null(), "{mode}");
        assert_eq!(v["focus"]["id"], "manegarm_skunkworks");
        let actions = v["actions"].as_array().unwrap();
        assert!(!actions.is_empty() && actions.iter().all(|a| a["kind"] == "choice"));
    }
}

// earlyChoice:176
#[test]
fn previews_require_a_live_question_without_competing_public_triggers() {
    let mut pos = toll("anoetic_void");
    pos["corp"]["credits"] = 0.into();
    let mut t = Movement::early(pos, &[]);
    t.towards(false);
    t.early_success();
    let mut pos = toll("manegarm_skunkworks");
    pos["servers"][0]["root"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"letheia_nisei","rezzed":true}));
    let mut t = Movement::early(pos, &[]);
    t.towards(false);
    assert!(t.view(t.g().side)["earlyChoice"].is_null());
    assert_eq!(t.g().run.as_ref().unwrap().approached_servers, ["rd"]);
}

// earlyChoice:190
#[test]
fn a_facedown_defense_and_a_bluff_show_identical_questions_and_waiting_views() {
    let views = ["anoetic_void", "amaze_amusements"].map(|hidden| {
        let mut pos = toll("manegarm_skunkworks");
        pos["servers"][0]["root"]
            .as_array_mut()
            .unwrap()
            .push(json!(hidden));
        let mut t = Movement::early(pos, &[]);
        t.towards(false);
        let question = t.view(Runner);
        assert_eq!(question["earlyChoice"]["id"], "manegarm_skunkworks");
        t.mode("pay");
        assert!(t.g().has_queued_answer());
        assert_eq!(t.g().side, Corp);
        (question, t.view(Runner))
    });
    assert_eq!(views[0], views[1]);
}

// earlyChoice:204
#[test]
fn a_redirect_commits_before_the_destination_defenses_but_after_the_opponent_pass() {
    let mut pos = toll("manegarm_skunkworks");
    pos["rig"] = json!([{"id":"mantle","counters":{"credit":1}},"baker"]);
    pos["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"archives","root":[{"id":"anoetic_void","rezzed":true}]}));
    let mut t = Movement::early(pos, &[HOLD]);
    t.ability("baker");
    t.step(Continue);
    assert_eq!(t.view(Runner)["earlyChoice"]["id"], "baker");
    t.mode("rd");
    assert!(t.g().has_queued_answer());
    assert_eq!(t.g().run.as_ref().unwrap().server, "archives");
    for mut m in [t.resume(), t] {
        m.step(Continue);
        let v = m.view(Runner);
        assert_eq!(v["run"]["server"], "rd");
        assert!(v["earlyChoice"].is_null() && v["window"].is_null());
        assert_eq!(v["focus"]["id"], "manegarm_skunkworks");
    }
}

// earlyChoice:252
#[test]
fn a_mandatory_unaffordable_toll_ends_the_run_without_debit() {
    let mut pos = toll("cayambe_grid");
    pos["runner"]["credits"] = 0.into();
    pos["servers"][0]["ice"] =
        json!([{"id":"palisade","rezzed":false,"counters":{"advancement":1}}]);
    let mut t = Movement::early(pos, &[]);
    t.towards(false);
    t.step(Continue);
    assert!(t.g().run.is_none() && t.g().this_turn.successful.is_empty());
    assert_eq!(t.g().runner.credits, 1);
}

// earlyChoice:264
#[test]
fn private_movement_and_cost_answers_resume_with_their_original_terms() {
    let mut t = Movement::early(
        toll("manegarm_skunkworks"),
        &[(Corp, "stop/movement/always"), HOLD],
    );
    t.towards(false);
    let move_choice = t.view(Runner)["movementChoice"].clone();
    assert_eq!(move_choice["state"], "queued");
    let mut t = t.resume();
    assert_eq!(t.view(Runner)["movementChoice"], move_choice);
    t.step(Continue);
    t.mode("pay");
    assert_eq!(
        t.g().run.as_ref().unwrap().phase,
        trace7_rules::run::Window::ApproachServer
    );
    let expected = t.view(Runner)["earlyChoice"].clone();
    assert_eq!(expected["state"], "queued");
    let mut t = t.resume();
    assert_eq!(t.view(Runner)["earlyChoice"], expected);
    let balance = t.g().runner.credits;
    t.step(Continue);
    t.early_success();
    assert_eq!(t.g().runner.credits, balance - 5);
}

// earlyChoice:28
#[test]
fn an_interrupted_first_swap_still_allows_a_private_swap_at_the_inner_ice() {
    let mut pos = toll("mitra_aman");
    pos["servers"][0]["ice"] =
        json!([{"id":"palisade","rezzed":false},{"id":"palisade","rezzed":false}]);
    pos["corp"]["hand"] = json!(["diviner"]);
    pos["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","root":["nico_campaign"]}));
    pos["rig"] = json!(["rising_tide"]);
    let mut t = Movement::early(pos, &[(Runner, "stop/initiation/always")]);
    let inner = t.g().server("rd").unwrap().ice[0].uid;
    t.towards(false);
    assert_eq!(t.view(Corp)["earlyChoice"]["id"], "mitra_aman");
    t.respond(|a| a["kind"] == "rez" && a["id"] == "nico_campaign");
    let credits = t.g().corp.credits;
    let mut decline = t.resume();
    t.answer(true);
    assert!(t.g().has_queued_answer());
    decline.answer(false);
    assert_eq!(
        t.view(Corp)["earlyChoice"]["answer"],
        json!({"key":"Trash"})
    );
    assert_eq!(
        decline.view(Corp)["earlyChoice"]["answer"],
        json!({"key":"Keep upgrade"})
    );
    assert_eq!(t.view(Runner), decline.view(Runner));
    assert_eq!(t.view(Corp), t.resume().view(Corp));
    assert_eq!(t.g().server("rd").unwrap().root[0].id.name(), "mitra_aman");
    assert_eq!(t.g().corp.credits, credits);
    t.ability("rising_tide");
    t.step(Continue);
    assert_eq!(t.view(Corp)["earlyChoice"]["state"], "interrupted");
    assert_eq!(
        t.view(Corp)["earlyChoice"]["answer"],
        json!({"key":"Trash"})
    );
    t.answer(false);
    assert_eq!(t.view(Corp)["window"], "approach-ice");
    t.step(Continue);
    t.step(Continue);
    let v = t.view(Corp);
    assert_eq!(v["window"], "inward");
    assert_eq!(v["earlyChoice"]["id"], "mitra_aman");
    assert_eq!(t.view(Runner)["phase"], "movement");
    assert_eq!(t.observer("public")["phase"], "movement");
    assert!(
        !v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "select")
    );
    t.answer(true);
    assert_eq!(t.g().run.as_ref().unwrap().ice, Some(inner));
    assert!(
        t.g()
            .corp
            .discard
            .iter()
            .any(|p| p.id.name() == "mitra_aman")
    );
    assert_eq!(t.g().corp.credits, credits + 3);
    t.respond(|a| a["kind"] == "select" && a["id"] == "diviner");
    let encountered = t.g().run.as_ref().unwrap().ice.unwrap();
    assert_eq!(t.g().piece(encountered).unwrap().id.name(), "diviner");
}

// earlyChoice:123
#[test]
fn refilling_hq_adds_the_affirmative_answer_and_payment_waits_for_passes() {
    let mut pos = toll("anoetic_void");
    pos["corp"]["hand"] = json!([]);
    pos["corp"]["credits"] = 5.into();
    pos["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","root":["spin_doctor"]}));
    pos["rig"] = json!(["rising_tide"]);
    let mut t = Movement::early(pos, &[(Runner, "stop/approach-server/always")]);
    t.towards(false);
    t.step(Continue);
    let v = t.view(Corp);
    assert_eq!(v["earlyChoice"]["state"], "open");
    let choices = v["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["kind"] == "choice")
        .map(|a| a["answer"].clone())
        .collect::<Vec<_>>();
    assert_eq!(choices, [false]);
    t.respond(|a| a["kind"] == "rez");
    t.answer(true);
    assert!(t.g().has_queued_answer());
    assert_eq!(
        t.view(Corp)["earlyChoice"]["answer"],
        json!({"key":"Pay 2₡ and choose cards"})
    );
    let balance = t.g().corp.credits;
    assert_eq!(t.g().corp.hand.len(), 2);
    t.ability("rising_tide");
    t.step(Continue);
    for mut m in [t.resume(), t] {
        let v = m.view(Corp);
        assert_eq!(v["earlyChoice"]["state"], "interrupted");
        assert_eq!(v["earlyChoice"]["interruptedBy"], "rising_tide");
        assert_eq!(m.g().corp.credits, balance);
        m.answer(true);
        assert_eq!(m.g().corp.credits, balance - 2);
        assert!(m.view(Corp)["earlyChoice"].is_null());
        m.respond(|a| a["kind"] == "select");
        assert!(m.g().corp.hand.is_empty());
        assert!(m.g().run.is_none());
    }
}

// earlyChoice:227
#[test]
fn a_changed_price_displays_the_old_quote_and_requires_a_new_answer() {
    let mut pos = toll("cayambe_grid");
    pos["corp"]["hand"] = json!(["palisade"]);
    pos["servers"][0]["ice"] =
        json!([{"id":"palisade","rezzed":false,"counters":{"advancement":2}}]);
    pos["corp"]["scored"] = json!([{"id":"project_yagi_uda","counters":{"agenda":1}}]);
    let mut t = Movement::early(pos, &[]);
    let old = t.g().server("rd").unwrap().ice[0].uid;
    let new = t.g().corp.hand[0].uid;
    t.towards(false);
    t.step(Continue);
    let balance = t.g().runner.credits;
    t.answer(true);
    assert!(t.g().has_queued_answer());
    t.ability("project_yagi_uda");
    // After the Corp commits the ability there is one valid pair.
    // The Runner still owns the jack-out and the repriced toll.
    assert!(t.g().corp.hand.iter().any(|p| p.uid == old));
    assert_eq!(t.g().server("rd").unwrap().ice[0].uid, new);
    assert_eq!(t.g().side, Runner);
    assert_eq!(t.g().runner.credits, balance);
    t.answer(false);
    if t.g().side == Corp {
        t.step(Continue);
    }
    let mut t = t.resume();
    let v = t.view(Runner);
    assert_eq!(v["earlyChoice"]["state"], "interrupted");
    assert_eq!(
        v["earlyChoice"]["answer"],
        json!({"key":"Pay {0}₡","args":{"0":2}})
    );
    t.respond(|a| a["answer"] == true && a["labelMessage"]["key"] == "Continue run");
    assert_eq!(t.g().runner.credits, balance);
    t.early_success();
}
