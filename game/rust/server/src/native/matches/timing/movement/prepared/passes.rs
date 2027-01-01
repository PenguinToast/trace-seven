//! Remembered responses span the transition from discard to the next
//! player's first click. A material change permits a new decision.
use super::*;
use trace7_rules::{Game, Phase};
const LOOP: &str = "prognostic_q_loop";
const LUNCH: &str = "no_free_lunch";
const CAFE: &str = "paules_cafe";
const HOST: &str = "madani";
const CHIP: &str = "simulchip";
const RECUR: &str = "rezeki";
const INSTALLERS: [&str; 6] = [SMC, LOOP, "gachapon", HOST, CAFE, CHIP];

fn rig(id: &str, ship: bool) -> Vec<Value> {
    let mut slots = vec![];
    if ship {
        slots.push(json!(SHIP));
    }
    match id {
        HOST | CAFE => slots.push(json!({"id":id,"hosted":[RECUR]})),
        CHIP => slots.extend([json!(CHIP), json!(RECUR)]),
        _ => slots.push(json!(id)),
    }
    slots
}

/// Start from the same last action as the fixtures, so a newly installed
/// tool has not already been passed in an earlier response window.
fn after_clicks(mut config: Value, edit: impl FnOnce(&mut Game)) -> Movement {
    config["side"] = "runner".into();
    config["turns"] = 2.into();
    config["clicks"] = 0.into();
    if config["runner"]["hand"].is_null() {
        config["runner"]["hand"] = json!(vec!["sure_gamble"; 5]);
    }
    if config["corp"]["hand"].is_null() {
        config["corp"]["hand"] = json!(vec!["hedge_fund"; 4]);
    }
    let table = Movement::position(config, &[]);
    let mut g = table.state().clone();
    edit(&mut g);
    g.generation = 0;
    g.phase = Phase::Action;
    g.side = Runner;
    let mut t = Movement {
        game: ManualMatch::opened(g),
        timing: Timing::smart(),
    };
    t.timing.configure(&mut t.game);
    t.step(Action::EndTurn);
    t
}

fn setup(config: Value) -> Movement {
    after_clicks(config, |_| {})
}

impl Movement {
    fn has_response(&self, side: Side, id: &str) -> bool {
        self.view(side)["responses"]
            .as_array()
            .is_some_and(|a| a.iter().any(|a| a["id"] == id))
    }
    fn decision_phase(&self, side: Side, phase: &str) {
        assert_eq!(
            (self.state().side, self.state().phase_name()),
            (side, phase),
            "{:?}",
            self.game.menu(self.state().side)
        );
    }
    fn play_operation(&mut self, name: &str) {
        let play = self.option(Corp, |a| a["id"] == name && a["kind"] == "play");
        self.step(play);
    }
}

// responsePass:21
#[test]
fn a_quiet_draw_keeps_the_declined_install_across_all_corp_clicks() {
    for id in INSTALLERS {
        for ship in [false, true] {
            let mut t = setup(json!({"rig":rig(id,ship)}));
            t.window(Runner, if ship { "end-window" } else { "start-window" });
            t.step(Continue);
            let mut restored = t.resume();
            for path in [&mut t, &mut restored] {
                for clicks in (0..=3).rev() {
                    path.decision_phase(Corp, "action");
                    assert_eq!(path.state().corp.clicks, clicks);
                    assert!(
                        path.has_response(Runner, id),
                        "{id} {clicks}: {:?}",
                        path.view(Runner)["responses"]
                    );
                    if clicks > 0 {
                        path.step(Action::Credit);
                    }
                }
            }
        }
    }
}

// responsePass:48
#[test]
fn income_keeps_a_pass_until_it_changes_the_public_threat_or_board() {
    for (tool, kind) in [
        (LOOP, "income"),
        (SMC, "income"),
        (LOOP, "damage"),
        (LOOP, "last"),
        (LOOP, "mixed"),
    ] {
        let mut config = json!({
            "rig":rig(tool,kind=="mixed"),
            "corp":{"credits":8},
            "servers":[{"id":"remote1","root":[{"id":CAMPAIGN,"rezzed":true,"counters":{"credit":if kind=="last"{3}else{9}}}]}]
        });
        if kind == "damage" {
            config["corp"]["credits"] = 2.into();
            config["runner"] = json!({"tags":1,"hand":["sure_gamble","diesel","dirty_laundry"]});
        }
        let mut t = setup(config);
        if kind == "income" {
            t.window(Runner, "start-window");
            let mut restored = t.resume();
            t.step(Continue);
            restored.step(Continue);
            assert_eq!(t.save(), restored.save());
            assert_eq!(t.state().corp.credits, 11);
            t.decision_phase(Corp, "action");
            assert!(t.has_response(Runner, tool));
        } else {
            t.step(Continue);
            t.window(Runner, "response");
            assert!(t.sees(Runner, LOOP), "{kind}");
        }
    }
}

// responsePass:82
#[test]
fn a_credit_drain_renews_a_pass_on_a_still_affordable_installer() {
    let id = "idiosyncresis";
    let mut t = setup(
        json!({"rig":[SMC],"servers":[{"id":"remote1","root":[{"id":id,"rezzed":true,"counters":{"advancement":1}}]}]}),
    );
    let balance = t.state().runner.credits;
    assert_eq!(t.view(Corp)["earlyChoice"]["id"], id);
    t.step(Action::Answer(true));
    t.window(Runner, "start-window");
    assert_eq!(t.state().runner.credits, balance);
    t.step(Continue);
    assert_eq!(t.state().runner.credits, balance - 2);
    t.window(Runner, "response");
    assert!(t.sees(Runner, SMC));
}

// responsePass:98
#[test]
fn discounts_and_newly_reset_click_costs_change_the_next_install_offer() {
    for id in [SMC, LOOP, CAFE, CHIP] {
        let mut slots = rig(id, true);
        let mut extra = json!({});
        match id {
            SMC => slots.push(json!("dzmz_optimizer")),
            CAFE => slots.push(json!("beatriz_friere_gonzalez")),
            LOOP => extra["identity"] = "az_mccaffrey_mechanical_prodigy".into(),
            CHIP => slots.push(json!("cleaver")),
            _ => unreachable!(),
        }
        let mut t = after_clicks(json!({"runner":extra,"rig":slots}), |g| match id {
            LOOP => g.runner.identity.used = Some(g.serial),
            SMC => g.runner_state.this_turn.installed_program = Some(g.serial),
            CHIP => {
                let uid = g.rig.last().unwrap().uid;
                g.trash(uid).unwrap();
            }
            _ => {}
        });
        assert!(t.sees(Runner, id), "{id}");
        t.step(Continue);
        t.window(Runner, "start-window");
        assert!(t.sees(Runner, id), "{id}");
    }
}

// responsePass:122
#[test]
fn once_per_turn_uses_refresh_and_host_targets_are_tracked_per_copy() {
    let mut t = after_clicks(json!({"rig":[SHIP,LOOP]}), |g| {
        g.rig.iter_mut().find(|p| p.id.name() == LOOP).unwrap().used = Some(g.serial);
    });
    assert!(!t.sees(Runner, LOOP));
    t.step(Continue);
    t.window(Runner, "start-window");
    assert!(t.sees(Runner, LOOP));
    t.step(Continue);
    t.decision_phase(Corp, "action");

    let mut t = setup(json!({"rig":rig(HOST,false),"runner":{"deck":["leech"]}}));
    let source = t.by_name(HOST);
    t.step(Continue);
    t.decision_phase(Corp, "action");
    let mut g = t.state().clone();
    let mut target = g.runner.deck.pop().unwrap();
    target.host = Some(source);
    target.faceup = true;
    g.hosted.push(target);
    g.generation = 0;
    t.game = ManualMatch::opened(g);
    t.step(Action::Credit);
    t.window(Runner, "response");
    assert!(t.sees(Runner, HOST));
}

// responsePass:147
#[test]
fn the_same_funding_threshold_and_a_reveal_do_not_repeat_an_installer() {
    let mut t = setup(json!({
        "rig":[LOOP],"runner":{"hand":["sure_gamble"],"tags":1,"scored":["send_a_message"]},
        "corp":{"credits":2,"scored":[{"id":"flower_sermon","counters":{"agenda":5}}]},
        "flags":{"success":1}
    }));
    t.step(Continue);
    t.window(Runner, "start-window");
    t.step(Continue);
    for _ in 0..3 {
        t.step(Action::Credit);
    }
    t.ability("flower_sermon");
    t.take(|a| matches!(a, Action::Select(_)));
    t.decision_phase(Corp, "action");
    assert_eq!(t.state().corp.clicks, 0);
}

// responsePass:167
#[test]
fn a_new_stack_reveal_renews_the_pass_once_even_after_a_grip_reveal() {
    let id = "hyoubu_institute_absolute_clarity";
    for top in ["cleaver", "sure_gamble"] {
        let mut t = setup(json!({"rig":[LOOP],"corp":{"identity":id},"runner":{"deck":[top]}}));
        t.step(Continue);
        use trace7_rules::cards::orders::modes::ModeId::{Grip, Stack};
        for pile in [Grip, Stack, Stack] {
            t.ability(id);
            let choice = Action::CorpChoice(trace7_rules::corp_extra::orders::Choice::Mode(pile));
            t.step(choice);
            if pile == Stack && t.state().corp.clicks == 1 {
                assert_eq!(t.state().side, Runner);
                assert!(t.sees(Runner, LOOP));
                t.step(Continue);
            }
            t.decision_phase(Corp, "action");
        }
    }
}

// responsePass:189
#[test]
fn an_automatic_priority_split_keeps_a_facedown_agenda_indistinguishable_before_and_after_draw() {
    let mut games=["offworld_office",CAMPAIGN].map(|id|{
        let mut t=setup(json!({
            "corp":{"credits":2},"runner":{"tags":1,"hand":["sure_gamble","diesel","dirty_laundry"]},
            "rig":[SHIP],"servers":[{"id":"remote1","root":[id]}]
        }));
        t.step(Continue);
        t.step(Continue);
        t.step(Action::Credit);
        t
    });
    let same = |games: &[Movement; 2]| {
        assert_eq!(games[0].view(Runner), games[1].view(Runner));
        assert_eq!(games[0].spectator("public"), games[1].spectator("public"));
    };
    same(&games);
    for t in &mut games {
        t.window(Corp, "response");
        t.step(Continue);
        t.ability(SHIP);
        assert_eq!(t.state().runner.hand.len(), 5);
        t.decision_phase(Corp, "action");
    }
    same(&games);
    assert!(games[1].has_rez());
}

// responsePass:326
#[test]
fn limited_emergency_cash_uses_actual_funding_and_the_remaining_copies() {
    for (balance, needed) in [(2, 2), (5, 1), (1, 0), (8, 0)] {
        let mut t = setup(json!({
            "rig":[LUNCH,LUNCH],
            "flags":{"success":1},
            "runner":{"credits":balance,"hand":["unity","diesel","sure_gamble"],"scored":["offworld_office","offworld_office"]},
            "corp":{"credits":4,"hand":["measured_response"]}
        }));
        t.step(Action::Credit);
        for _ in 0..needed {
            t.window(Runner, "response");
            t.ability(LUNCH);
        }
        t.decision_phase(Corp, "action");
        if needed > 0 {
            t.play_operation("measured_response");
            let pay = t.option(Runner, |a| a["creditCost"] == 8 || a["answer"] == true);
            t.step(pay);
            assert!(t.state().winner.is_none());
            assert_eq!(t.state().runner.hand.len(), 3);
            assert_eq!(t.state().runner.credits, 0);
        }
    }
}

// responsePass:354
#[test]
fn a_changed_cash_target_renews_the_defense_with_the_same_two_legal_modes() {
    let mut t = setup(json!({
        "rig":[LUNCH,LUNCH],"flags":{"success":1},
        "runner":{"tags":2,"credits":7,"hand":["unity","diesel","sure_gamble"],"scored":["offworld_office","offworld_office"]},
        "corp":{"credits":10,"hand":["measured_response","bigger_picture"]}
    }));
    t.step(Continue);
    t.window(Runner, "response");
    t.step(Continue);
    t.play_operation("bigger_picture");
    let take = t.option(Corp, |a| a["mode"] == "take");
    t.step(take);
    let one = t.option(Corp, |a| a["mode"] == 1);
    t.step(one);
    assert_eq!(t.state().runner.tags, 1);
    assert_eq!(t.state().runner.credits, 2);
    t.window(Runner, "response");
    t.step(Continue);
    t.step(Action::Credit);
    t.decision_phase(Corp, "action");
}
