//! Movement combines a pass with a private, conditional choice. Check the
//! actual signed player menus and restore both timing and the run together.
use super::super::{board, perspective, plan, selective, test_seats};
use super::{ManualMatch, Match, SIDES, Side, Timing, Value, json};
use Side::{Corp, Runner};
use trace7_live::manual::{Action, Action::Continue, RunChoice};
use trace7_rules::runner::Choice::Pick;

const LEAVE: Action = Action::Encounter(RunChoice::JackOut);
const ARTIST: &str = "arissana_rocha_nahu_street_artist";

struct Movement {
    game: ManualMatch,
    timing: Timing,
}

fn room() -> Match {
    crate::native::KEY.get_or_init(|| [42; 32]);
    serde_json::from_value(json!({
        "id":"quoted","title":"Move","seed":"puzzle/quoted","at":10,"room":"abc",
        "revision":7,"branch":1,"head":7,"score":{},"seats":test_seats()
    }))
    .unwrap()
}

impl Movement {
    fn start(stop: bool, mode: &str) -> Self {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "deck":["offworld_office"],"discard":["hedge_fund"]},
            "runner":{"identity":ARTIST,"credits":1,"hand":["rising_tide"],"deck":["unity"]},
            "rig":[{"id":"trickster_taka","counters":{"credit":1}},"the_twinning"],
            "servers":[{"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]}]
        }))
        .unwrap();
        let mut timing = Timing::smart();
        if stop {
            timing.update(Corp, "stop/movement/always").unwrap();
        }
        if mode != "smart" {
            timing
                .update(Runner, &format!("stop/movement/{mode}"))
                .unwrap();
        }
        timing.configure(&mut game);
        timing.settle(&mut game).unwrap();
        let mut table = Self { game, timing };
        let attack = Action::Run("rd".into());
        for _ in 0..4 {
            if table.game.menu(Runner).contains(&attack) {
                break;
            }
            table.step(Continue);
        }
        table.step(attack);
        table
    }

    fn resume(&self) -> Self {
        let at = selective::binding(&self.game);
        let (_, frame) = at.save_step(&self.game, &self.timing, None).unwrap();
        let (mut game, timing) = at.resume_step::<Timing>(&frame).unwrap();
        timing.resume_pending(&mut game).unwrap();
        Self { game, timing }
    }

    fn view(&self, side: Side) -> Value {
        let view = room().interactive_view(
            &self.game,
            &self.timing,
            side,
            board::view(&self.game, side),
        );
        super::super::wire::compact("movement", side.name(), &view);
        view
    }

    fn submit(&mut self, a: Action, plan: plan::Plan) {
        let side = self.game.trusted_game().side;
        let menu = self.game.menu(side);
        let i = menu
            .iter()
            .position(|option| *option == a)
            .unwrap_or_else(|| {
                panic!(
                    "{a:?} for {side:?} at {:?} in {menu:?}",
                    self.game.trusted_game().window()
                )
            });
        let choice = plan::Choice::planned(&self.game, side, i, plan).unwrap();
        self.timing.configure(&mut self.game);
        self.timing.before_choice(&self.game, i).unwrap();
        self.timing
            .plan_approach(&self.game, i, choice.pass_on_approach())
            .unwrap();
        choice.apply(&mut self.game, side).unwrap();
        self.timing.settle_move(&mut self.game, Some(side)).unwrap();
    }

    fn step(&mut self, a: Action) {
        self.submit(a, plan::Plan::Single);
    }

    fn ability(&mut self, id: &str) {
        let g = self.game.trusted_game();
        let menu = self.game.menu(g.side);
        let action = menu
            .iter()
            .find(|a| matches!(a, Action::Ability{uid,..} | Action::Encounter(RunChoice::Pump { uid, .. }) if g.piece(*uid).unwrap().id.name() == id))
            .unwrap_or_else(|| panic!("missing {id} for {:?} in {menu:?}", g.side));
        self.step(action.clone());
    }

    fn prepare_doctor(&mut self) {
        let v = self.view(Corp);
        let entry = v["prepare"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "spin_doctor")
            .unwrap_or_else(|| panic!("{}", v["prepare"]));
        let key = entry["key"].as_str().unwrap();
        self.timing.prepare(&room(), &self.game, Corp, key).unwrap();
        assert_eq!(self.view(Corp)["prepared"], key);
    }

    fn queue(&mut self, leave: bool) {
        if leave {
            self.step(LEAVE);
        } else {
            let v = self.view(Runner);
            assert!(
                v["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["kind"] == "continue" && a["passOnApproach"] == true),
                "{}",
                v["actions"]
            );
            self.submit(Continue, plan::Plan::PassOnApproach);
        }
    }

    fn approach(&mut self) {
        assert_eq!(self.game.trusted_game().side, Corp);
        assert_eq!(self.view(Corp)["window"], "approach-server");
        self.step(Continue);
        assert!(self.game.trusted_game().run.as_ref().unwrap().successful);
    }
}

#[test]
fn install_then_pump_before_committing_to_the_approach() {
    let mut t = Movement::start(false, "smart");
    assert_eq!(t.view(Runner)["movementChoice"], json!({"state":"open"}));
    t.ability(ARTIST);
    let card = t.game.trusted_game().runner.hand[0].uid;
    t.step(Action::Runner(Pick(card)));
    let mut t = t.resume();
    t.ability("rising_tide");
    assert_eq!(
        t.game
            .trusted_game()
            .rig
            .iter()
            .find(|c| c.id.name() == "the_twinning")
            .unwrap()
            .power,
        1
    );
    assert_eq!(t.view(Runner)["movementChoice"], json!({"state":"open"}));
    t.step(Continue);
    assert!(t.view(Runner).get("movementChoice").is_none());
    t.approach();
}

#[test]
fn queued_answers_are_indistinguishable_to_the_corp_and_every_observer() {
    let [onward, leave] = [false, true].map(|leave| {
        let mut t = Movement::start(true, "smart");
        t.prepare_doctor();
        t.queue(leave);
        assert!(t.timing.0.iter().all(|seat| seat.prepared.is_none()));
        t
    });
    for (a, b) in [(&onward, &leave), (&onward.resume(), &leave.resume())] {
        let others = |t: &Movement| {
            let seats = SIDES.map(|seat| board::view(&t.game, seat));
            let mut views = vec![t.view(Corp)];
            views.extend(
                ["public", "omni", "corp", "runner"]
                    .map(|seat| perspective::project(&seats, seat).unwrap()),
            );
            views
        };
        for (a, b) in others(a).into_iter().zip(others(b)) {
            assert!(a.get("movementChoice").is_none());
            assert_eq!(a, b);
        }
    }
    for (t, choice) in [(onward, "continue"), (leave, "jack-out")] {
        for mut t in [t.resume(), t] {
            assert_eq!(t.view(Corp)["window"], "movement");
            let v = t.view(Runner);
            assert_eq!(
                v["movementChoice"],
                json!({"state":"queued","choice":choice})
            );
            assert!(v.get("prepare").is_none());
            let barrier = t.game.trusted_game().disclosure();
            t.step(Continue);
            assert!(!t.game.trusted_game().reversible_since(barrier));
            assert!(t.view(Runner).get("movementChoice").is_none());
            if choice == "continue" {
                t.approach();
            } else {
                assert!(t.game.trusted_game().run.is_none());
            }
        }
    }
}

#[test]
fn a_corp_ability_cancels_both_shortcuts_before_selecting_its_targets() {
    for (leave, choice) in [(false, "continue"), (true, "jack-out")] {
        let mut t = Movement::start(true, "smart");
        t.queue(leave);
        t.ability("spin_doctor");
        let cancelled = json!({"state":"interrupted","choice":choice,"id":"spin_doctor"});
        for mut t in [t.resume(), t] {
            assert_eq!(t.view(Runner)["movementChoice"], cancelled);
            let target = t.game.trusted_game().corp.discard[0].uid;
            t.step(Action::Select(target));
            let v = t.view(Runner);
            assert!(
                v["prepare"]["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["kind"] == "ability")
            );
            t.step(Continue);
            let v = t.view(Runner);
            assert_eq!(v["movementChoice"], cancelled);
            assert!(
                v["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["kind"] == "ability")
            );
            t.step(Continue);
            let v = t.view(Runner);
            assert_eq!(v["window"], "approach-server");
            assert!(v.get("movementChoice").is_none());
            assert!(
                v["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["kind"] == "ability")
            );
        }
    }
}

#[test]
fn explicit_stops_preserve_a_separate_jack_out_after_both_passes() {
    for mode in ["able", "always", "pass"] {
        let mut t = Movement::start(true, mode);
        if mode != "pass" {
            assert_eq!(t.game.trusted_game().side, Runner);
            assert_eq!(t.view(Runner)["window"], "movement");
            t.step(Continue);
        }
        assert_eq!(t.game.trusted_game().side, Corp);
        assert_eq!(t.view(Corp)["window"], "movement");
        t.step(Continue);
        let v = t.view(Runner);
        assert!(v.get("movementChoice").is_none());
        assert_eq!(
            v["actions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["kind"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["continue", "jack-out"]
        );
    }
}

#[test]
fn a_prepared_approach_can_cross_an_automatic_movement_pass() {
    let mut t = Movement::start(false, "smart");
    t.prepare_doctor();
    let mut t = t.resume();
    t.queue(false);
    let g = t.game.trusted_game();
    assert_eq!(g.side, Corp);
    assert!(g.server("remote1").is_none());
    assert_eq!(g.run.as_ref().unwrap().phase.name(), "approach-server");
    assert!(
        t.game
            .menu(Corp)
            .contains(&Action::Select(g.corp.discard[0].uid))
    );
}
mod early;
mod open_window;
mod prepared;
mod windows;
