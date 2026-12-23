//! Prepared responses are private requests against one physical activation.
//! Confirm changes of priority and resources through ordinary live moves.
use super::*;
use trace7_rules::Uid;

const YAGI: &str = "project_yagi_uda";
const MAL: &str = "malandragem";
const ICE: &str = "palisade";
const SMC: &str = "self_modifying_code";
const SHIP: &str = "stoneship_chart_room";
const CAMPAIGN: &str = "nico_campaign";

fn movement(kind: &str) -> Movement {
    let mut pos = json!({
        "side":"runner","clicks":4,"runner":{"credits":20},"corp":{"credits":20},"rig":["cleaver"],
        "servers":[{"id":"rd","ice":[{"id":ICE,"rezzed":false},ICE]}]
    });
    if matches!(kind, "artist" | "faceup") {
        pos["runner"]["identity"] = ARTIST.into();
        pos["runner"]["hand"] = json!([MAL]);
    }
    match kind {
        "yagi" => {
            pos["corp"]["scored"] = json!([{"id":YAGI,"counters":{"agenda":1}}]);
            pos["corp"]["hand"] = json!(["diviner"]);
        }
        "faceup" | "nico" => {
            if kind == "faceup" {
                pos["servers"][0]["ice"][0] = ICE.into();
            }
            pos["servers"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"remote1","root":[CAMPAIGN]}));
        }
        "double" => pos["servers"][0]["ice"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"id":ICE,"rezzed":false})),
        "toll" => {
            pos["servers"][0]["ice"] = json!([ICE]);
            pos["servers"][0]["root"] = json!(["manegarm_skunkworks"]);
        }
        _ => {}
    }
    let mut t = Movement::position(pos, &[]);
    t.advance_to(|g| g.actions().contains(&Action::Credit));
    t.step(Action::Credit);
    t.step(Action::Run("rd".into()));
    t.advance_to(|g| g.window() == Some("encounter-ice") && g.side == Runner);
    t.full_break();
    assert_eq!(t.view(Runner)["phase"], "movement");
    t
}

impl Movement {
    fn full_break(&mut self) {
        self.take(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
    }
    fn take(&mut self, choose: impl Fn(&Action) -> bool) {
        let actions = self.game.menu(self.state().side);
        let action = actions.iter().find(|a| choose(a)).unwrap_or_else(|| {
            panic!(
                "missing choice in {actions:?} at {:?}",
                self.state().window()
            )
        });
        self.step(action.clone());
    }
    fn window(&self, side: Side, key: &str) {
        assert_eq!(
            (self.state().side, self.state().window()),
            (side, Some(key)),
            "{:?}",
            self.state().actions()
        );
    }
    fn offer(&self, side: Side, kind: &str, id: Option<&str>) -> Value {
        let v = self.view(side);
        let preparation = &v["prepare"];
        let row = preparation["actions"]
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .find(|a| a["kind"] == kind && id.is_none_or(|id| a["id"] == id))
            })
            .unwrap_or_else(|| {
                panic!(
                    "no {kind} for {side:?} {id:?} at {:?}: {preparation}",
                    self.state().window()
                )
            });
        assert!(row["key"].as_str().unwrap().starts_with("prepare/"));
        row.clone()
    }
    fn prepare(&mut self, side: Side, kind: &str, id: Option<&str>) {
        let row = self.offer(side, kind, id);
        self.timing
            .prepare(&room(), &self.game, side, row["key"].as_str().unwrap())
            .unwrap();
    }
    fn active_ice(&self) -> Uid {
        self.state().run.as_ref().unwrap().ice.unwrap()
    }
    fn rez_copy(&mut self, target: Uid) {
        self.take(|a| matches!(a,Action::Rez{uid,..} if *uid==target));
    }
    fn sees(&self, side: Side, id: &str) -> bool {
        self.view(side)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == id)
    }
    fn spectator(&self, seat: &str) -> Value {
        perspective::project(&SIDES.map(|s| board::view(&self.game, s)), seat).unwrap()
    }
    fn has_rez(&self) -> bool {
        self.game
            .menu(Corp)
            .iter()
            .any(|a| matches!(a, Action::Rez { .. }))
    }
    fn install_from_grip(&mut self) {
        self.step(Action::Runner(Pick(self.state().runner.hand[0].uid)));
        assert!(self.state().rig.iter().any(|p| p.id.name() == MAL));
    }
}

// preparedResponse:70
#[test]
fn a_private_rez_costs_once_and_returns_the_same_live_priority() {
    let mut t = movement("yagi");
    let mut manual = movement("yagi");
    let credits = t.state().corp.credits;
    let v = t.view(Corp);
    assert_eq!(v["prepare"]["when"], "continue");
    assert_eq!(v["prepare"]["window"], "approach-ice");
    assert_eq!(t.offer(Corp, "rez", Some(ICE))["creditCost"], 3);
    t.prepare(Corp, "rez", Some(ICE));
    assert_eq!(t.view(Runner), manual.view(Runner));
    for audience in ["public", "omni"] {
        assert_eq!(t.spectator(audience), manual.spectator(audience));
    }
    assert_eq!(t.state().corp.credits, credits);
    let mut restored = t.resume();
    t.step(Continue);
    restored.step(Continue);
    assert_eq!(t.save(), restored.save());
    manual.step(Continue);
    manual.rez_copy(manual.active_ice());
    assert_eq!(t.state().corp.credits, credits - 3);
    t.window(Corp, "approach-ice");
    assert!(t.sees(Corp, YAGI));
    assert_eq!(t.game.menu(Corp), manual.game.menu(Corp));
    assert_eq!(t.active_ice(), manual.active_ice());
    t.step(Continue);
    t.window(Runner, "encounter-ice");
}

// preparedResponse:98
#[test]
fn leaving_unrezzed_waits_for_initial_runner_priority() {
    let mut t = movement("artist");
    t.prepare(Corp, "continue", None);
    t.step(Continue);
    t.window(Runner, "approach-ice");
    assert!(t.sees(Runner, ARTIST));
    t.step(Continue);
    assert_eq!(t.view(Runner)["phase"], "movement");
    assert_eq!(t.state().run.as_ref().unwrap().position, 1);
    assert!(!t.state().server("rd").unwrap().ice[0].rezzed);
}

// preparedResponse:111
#[test]
fn installing_before_the_rez_preserves_the_price_and_interrupts_the_request() {
    let mut t = movement("artist");
    let credits = t.state().corp.credits;
    t.prepare(Corp, "rez", None);
    t.step(Continue);
    t.ability(ARTIST);
    t.install_from_grip();
    assert_eq!(t.state().corp.credits, credits);
    assert!(!t.state().piece(t.active_ice()).unwrap().rezzed);
    t.window(Corp, "approach-ice");
    assert!(t.has_rez());
}

// preparedResponse:125
#[test]
fn jack_out_cancellation_hold_and_manual_each_expire_the_preparation() {
    for change in ["jack", "cancel", "hold", "windows"] {
        let mut t = movement("plain");
        let credits = t.state().corp.credits;
        t.prepare(Corp, "rez", None);
        if change == "jack" {
            t.step(LEAVE);
            assert!(t.state().run.is_none());
        } else {
            if change == "cancel" {
                t.timing
                    .prepare(&room(), &t.game, Corp, "prepare/cancel")
                    .unwrap();
            } else {
                t.preference(Corp, change);
            }
            t.step(Continue);
            if change != "cancel" {
                t.window(Corp, "movement");
                t.step(Continue);
            }
            if change == "windows" {
                t.window(Corp, "inward");
                t.step(Continue);
            }
            t.window(Corp, "approach-ice");
            assert!(t.has_rez());
            t.step(Continue);
        }
        assert_eq!(t.state().corp.credits, credits);
        assert!(!t.state().server("rd").unwrap().ice[0].rezzed);
    }
}

// preparedResponse:157
#[test]
fn the_next_identical_copy_does_not_accept_the_first_preparation() {
    let mut t = movement("double");
    let first = t.offer(Corp, "rez", None);
    t.step(Continue);
    t.step(Continue);
    let second = t.offer(Corp, "rez", None);
    for field in ["key", "card"] {
        assert_ne!(second[field], first[field]);
    }
    assert!(
        t.timing
            .prepare(&room(), &t.game, Corp, first["key"].as_str().unwrap())
            .is_err()
    );
    t.step(Continue);
    t.window(Corp, "approach-ice");
    assert!(!t.state().piece(t.active_ice()).unwrap().rezzed);
    assert!(
        t.view(Corp)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "rez" && a["card"] != first["card"])
    );
}

// preparedResponse:172
#[test]
fn asking_on_rez_waits_for_the_corp_followup_and_expires_if_declined() {
    for rez in [false, true] {
        let mut t = movement("yagi");
        t.step(Continue);
        let v = t.view(Runner);
        assert_eq!(v["prepare"]["when"], "rez");
        assert_eq!(v["prepare"]["actions"].as_array().unwrap().len(), 1);
        t.prepare(Runner, "ask", None);
        if rez {
            t.rez_copy(t.active_ice());
            t.window(Corp, "approach-ice");
            assert!(t.sees(Corp, YAGI));
        }
        t.step(Continue);
        assert_eq!(t.state().side, Runner);
        if rez {
            t.window(Runner, "approach-ice");
            t.step(Continue);
            t.window(Runner, "encounter-ice");
        } else {
            let v = t.view(Runner);
            assert_eq!(v["phase"], "movement");
            assert!(v.get("window").is_none());
        }
    }
}

// preparedResponse:198
#[test]
fn rezzing_a_different_card_preserves_the_requested_ice_notification() {
    for rez in [false, true] {
        let mut t = movement("nico");
        t.step(Continue);
        t.prepare(Runner, "ask", None);
        t.rez_copy(t.by_name(CAMPAIGN));
        assert_eq!(t.state().side, Corp);
        let v = t.view(Runner);
        assert_eq!(v["prepare"]["when"], "rez");
        assert!(v["prepared"].is_string());
        if rez {
            t.rez_copy(t.active_ice());
        } else {
            t.step(Continue);
        }
        assert_eq!(t.state().side, Runner);
        let v = t.view(Runner);
        assert_eq!(v["phase"], if rez { "approach-ice" } else { "movement" });
        assert!(v.get("prepared").is_none());
    }
}

// preparedResponse:216
#[test]
fn an_inward_rez_invalidates_the_pass_even_with_an_unchanged_install() {
    for rez in [true, false] {
        let mut t = movement("faceup");
        assert_eq!(t.view(Corp)["prepare"]["window"], "inward");
        t.prepare(Corp, if rez { "rez" } else { "continue" }, None);
        t.queue(false);
        t.window(Runner, if rez { "approach-ice" } else { "encounter-ice" });
        if rez {
            assert!(t.sees(Runner, ARTIST));
        }
    }
}

// preparedResponse:229
#[test]
fn replacing_the_pass_with_an_install_leaves_the_target_to_the_runner() {
    let mut t = movement("artist");
    t.preference(Corp, "stop/inward/always");
    t.queue(false);
    t.window(Corp, "inward");
    t.prepare(Runner, "ability", Some(ARTIST));
    t.step(Continue);
    assert_eq!(t.view(Runner)["phase"], "choice");
    assert!(t.sees(Runner, MAL));
    t.install_from_grip();
    t.window(Corp, "approach-ice");
}

// preparedResponse:385
#[test]
fn the_final_toll_is_rezzed_only_after_the_runner_continues() {
    let mut t = movement("toll");
    let credits = t.state().corp.credits;
    assert_eq!(t.view(Corp)["prepare"]["window"], "approach-server");
    t.prepare(Corp, "rez", Some("manegarm_skunkworks"));
    assert_eq!(t.state().corp.credits, credits);
    t.step(Continue);
    assert_eq!(t.state().corp.credits, credits - 2);
    assert_eq!(t.view(Runner)["phase"], "choice");
    assert!(t.game.menu(Runner).iter().any(|a| matches!(
        a,
        Action::Answer(true) | Action::Encounter(RunChoice::Pay(_))
    )));
}

fn before_draw(tool: &str, root: &str, doctor: bool) -> Movement {
    let mut config = json!({
        "side":"corp","active":"runner","clicks":0,
        "runner":{"deck":["unity","cleaver","sure_gamble"]},"rig":[tool],
        "servers":[{"id":"remote1","root":[root]}]
    });
    if doctor {
        config["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote2","root":[{"id":"spin_doctor","rezzed":true}]}));
        config["corp"]["discard"] = json!(["hedge_fund"]);
    }
    let mut t = Movement::position(config, &[]);
    t.advance_to(|g| g.side == Corp && g.window() == Some("start-window"));
    t
}

// preparedResponse:244
#[test]
fn a_prepared_draw_hides_the_opposing_card_and_precedes_the_mandatory_draw() {
    let mut t = before_draw(SHIP, CAMPAIGN, false);
    let mut manual = before_draw(SHIP, CAMPAIGN, false);
    let mut bluff = before_draw(SHIP, "offworld_office", false);
    assert_eq!(t.view(Runner), bluff.view(Runner));
    let hand = t.state().corp.hand.len();
    let grip = t.state().runner.hand.len();
    let source = t.by_name(SHIP);
    t.prepare(Runner, "ability", Some(SHIP));
    assert_eq!(t.view(Corp), manual.view(Corp));
    let mut restored = t.resume();
    for m in [&mut t, &mut restored] {
        m.game.begin_recording();
    }
    t.step(Continue);
    bluff.prepare(Runner, "ability", Some(SHIP));
    bluff.step(Continue);
    assert_eq!(t.view(Runner), bluff.view(Runner));
    restored.step(Continue);
    assert_eq!(t.save(), restored.save());
    manual.preference(Runner, "hold");
    manual.step(Continue);
    manual.ability(SHIP);
    assert_eq!(t.game.menu(Corp), manual.game.menu(Corp));
    assert_eq!(t.state().runner.hand.len(), grip + 2);
    assert!(t.state().runner.discard.iter().any(|p| p.uid == source));
    assert_eq!(t.state().corp.hand.len(), hand);
    t.window(Corp, "start-window");
    assert!(t.has_rez());
    assert_eq!(t.view(Runner)["prepare"]["when"], "act");
    t.prepare(Runner, "ask", None);
    t.step(Continue);
    assert_eq!(t.state().corp.hand.len(), hand + 1);
    assert_eq!(t.state().corp.clicks, 3);
    assert!(t.view(Runner).get("prepare").is_none());
}

// preparedResponse:275
#[test]
fn both_the_no_free_lunch_mode_and_copy_are_preserved() {
    let mut t = Movement::position(
        json!({
            "side":"corp","active":"runner","clicks":0,
            "rig":["no_free_lunch","no_free_lunch"],"runner":{"tags":1}
        }),
        &[(Corp, "stop/start-window/always")],
    );
    t.advance_to(|g| g.side == Corp && g.window() == Some("start-window"));
    let g = t.state();
    let (first, second) = (g.rig[0].uid, g.rig[1].uid);
    let credits = g.runner.credits;
    let v = t.view(Runner);
    let actions = v["prepare"]["actions"].as_array().unwrap();
    let entry = actions
        .iter()
        .find(|a| a["card"] == g.uid(second) && a["abilityMode"] == "remove-tag")
        .unwrap_or_else(|| panic!("{actions:?}"));
    t.timing
        .prepare(&room(), &t.game, Runner, entry["key"].as_str().unwrap())
        .unwrap();
    t.step(Continue);
    assert!(t.state().rig.iter().any(|p| p.uid == first));
    assert!(t.state().runner.discard.iter().any(|p| p.uid == second));
    assert_eq!(t.state().runner.credits, credits);
    assert_eq!(t.state().runner.tags, 0);
}

// preparedResponse:293
#[test]
fn a_rez_or_nested_choice_converts_a_prepared_draw_to_a_question() {
    for doctor in [true, false] {
        let mut t = before_draw(SHIP, CAMPAIGN, doctor);
        let hand = t.state().corp.hand.len();
        let grip = t.state().runner.hand.len();
        let source = t.by_name(SHIP);
        t.prepare(Runner, "ability", Some(SHIP));
        if doctor {
            t.ability("spin_doctor");
            t.take(|a| matches!(a, Action::Select(_)));
            assert_eq!(t.state().side, Corp);
            t.step(Continue);
        } else {
            t.rez_copy(t.by_name(CAMPAIGN));
        }
        t.window(Runner, "start-window");
        assert!(t.sees(Runner, SHIP));
        assert_eq!(t.state().corp.hand.len(), hand);
        t.step(Continue);
        assert_eq!(t.state().runner.hand.len(), grip);
        assert!(t.state().rig.iter().any(|p| p.uid == source));
    }
}

// preparedResponse:314
#[test]
fn a_prepared_search_pays_before_opening_the_private_picker() {
    let mut t = before_draw(SMC, CAMPAIGN, false);
    let credits = t.state().runner.credits;
    let program = t.by_name(SMC);
    t.prepare(Runner, "ability", Some(SMC));
    assert_eq!(t.state().runner.credits, credits);
    t.step(Continue);
    assert_eq!(t.state().runner.credits, credits - 2);
    assert!(t.state().runner.discard.iter().any(|p| p.uid == program));
    let v = t.view(Runner);
    assert_eq!(v["phase"], "choice");
    assert!(
        v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "select")
    );
    assert_eq!(t.view(Corp)["actions"], json!([]));
}

fn stack_search(id: &str, live: bool) -> Movement {
    let mut config = json!({
        "side":"runner","clicks":4,
        "runner":{"credits":if live{10}else{2},"deck":[id,"sure_gamble"]},"rig":[SMC],
        "servers":[{"id":"rd","ice":[{"id":ICE,"rezzed":live}]}]
    });
    if live {
        config["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]}));
    }
    let mut t = Movement::position(config, &[(Runner, "stop/approach-ice/able")]);
    let attack = Action::Run("rd".into());
    t.advance_to(|g| g.actions().contains(&attack));
    t.step(attack);
    t.window(Runner, "approach-ice");
    if live {
        t.step(Continue);
        t.window(Runner, "encounter-ice");
        t.prepare(Corp, "ability", Some("spin_doctor"));
    } else {
        t.prepare(Corp, "rez", None);
    }
    let program = t.by_name(SMC);
    t.game.begin_recording();
    t.ability(SMC);
    assert!(t.state().runner.discard.iter().any(|p| p.uid == program));
    assert_eq!(t.view(Runner)["phase"], "choice");
    assert_eq!(t.view(Corp)["actions"], json!([]));
    t
}

// preparedResponse:327
#[test]
fn a_stack_search_never_discloses_if_a_zero_cost_program_was_found() {
    let miss = stack_search("cleaver", false);
    let hit = stack_search(SMC, false);
    for m in [&miss, &hit] {
        assert_eq!(m.state().runner.credits, 0);
        assert!(
            plan::Request::parse(Corp, &json!({"key":"respond"}))
                .unwrap()
                .response(&room(), &m.game, &m.timing, Corp)
                .is_err()
        );
    }
    assert_eq!(miss.view(Corp), hit.view(Corp));
    assert_eq!(miss.spectator("public"), hit.spectator("public"));
    let v = miss.view(Runner);
    let rows = v["actions"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["mode"], "decline");
    assert!(v["pickHintMessage"].is_object());
    for (mut t, install) in [(miss.resume(), false), (miss, false), (hit, true)] {
        t.game.begin_recording();
        let i = t.view(Runner)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| {
                if install {
                    a["kind"] == "select"
                } else {
                    a["mode"] == "decline"
                }
            })
            .unwrap();
        t.step(t.game.menu(Runner)[i].clone());
        assert_eq!(t.state().rig.len(), usize::from(install));
        assert_eq!(
            t.state()
                .activity()
                .events
                .iter()
                .filter(|e| matches!(
                    e.fact,
                    trace7_rules::Occurrence::Shuffled { side: Runner, .. }
                ) && e
                    .origin
                    .cause
                    .source()
                    .is_some_and(|s| s.print.name() == SMC))
                .count(),
            1,
            "{:?}",
            t.state().activity().events,
        );
        t.window(Corp, "approach-ice");
        assert!(t.has_rez());
    }
}

// preparedResponse:363
#[test]
fn searching_and_using_a_breaker_interrupts_a_prepared_corp_action() {
    let mut t = stack_search("cleaver", true);
    let i = t.view(Runner)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .position(|a| a["id"] == "cleaver")
        .unwrap();
    t.step(t.game.menu(Runner)[i].clone());
    t.full_break();
    let r = t.state().run.as_ref().unwrap();
    assert!(!r.subs.is_empty() && r.subs.iter().all(|s| s.broken));
    assert!(t.sees(Corp, "spin_doctor"));
    assert!(t.state().piece(t.by_name("spin_doctor")).unwrap().rezzed);
}

// preparedResponse:396
#[test]
fn a_queued_rez_requires_the_original_generation_and_an_affordable_quote() {
    let mut t = movement("yagi");
    let rez = t.offer(Corp, "rez", Some(ICE));
    let key = rez["key"].as_str().unwrap();
    let mut later = room();
    later.head += 1;
    assert!(t.timing.prepare(&later, &t.game, Corp, key).is_err());
    let mutated = key.replacen("prepare/", "prepare/1", 1);
    assert!(t.timing.prepare(&room(), &t.game, Corp, &mutated).is_err());
    let mut unaffordable = t.state().clone();
    unaffordable.corp.credits = 0;
    unaffordable.generation = 0;
    let game = ManualMatch::opened(unaffordable);
    assert!(t.timing.prepare(&room(), &game, Corp, key).is_err());
    let price = t.state().corp.credits;
    t.timing.prepare(&room(), &t.game, Corp, key).unwrap();
    let mut restored = t.resume();
    restored.step(Continue);
    assert_eq!(restored.state().corp.credits, price - 3);
}

mod priority;

mod passes;
mod turns;
