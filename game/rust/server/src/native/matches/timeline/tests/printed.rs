//! Cold decisions from tests/server/printedRules.test.ts. Authenticate keys
//! against the real table, replay commands from the parent, and let the
//! same saved choices take either branch of a live continuation.
use super::super::{Command, Decision, Resolution};
use super::*;
use crate::native::matches::{
    board::{self, SignedMenu},
    plan::{self, Request},
    wire,
};
use trace7_live::manual::{
    Action, Binding, RunChoice,
    Side::{Corp, Runner},
};

mod interchangeable;
mod interruptions;
mod metadata;
mod naming;
mod operations;
mod paid_responses;
mod questions;
mod replay_timing;
mod shortcuts;
mod suspended;
mod turn_pass;
mod unavailable;

struct Table {
    meta: Match,
    game: ManualMatch,
    timing: Timing,
}

fn binding(step: u32) -> Binding<'static> {
    Binding {
        key: &[42; 32],
        id: "printed",
        seed: "puzzle/printed",
        formats: ["puzzle"; 2],
        step,
    }
}

impl Table {
    fn open(side: Side, layout: Value) -> Self {
        Self::with_timing(side, layout, Timing::smart())
    }

    fn with_timing(side: Side, mut layout: Value, mut timing: Timing) -> Self {
        KEY.get_or_init(|| [42; 32]);
        let meta = serde_json::from_value(json!({
            "id":"printed","title":"Printed rules","seed":"seed","at":10,
            "revision":0,"branch":0,"head":0,"score":{},"seats":crate::native::matches::test_seats()
        }))
        .unwrap();
        let mut start = json!({
            "id":"printed","side":side.name(),"target":{"kind":"points"},"clicks":if side==Corp{3}else{4},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund","ice_wall"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble","diesel"]}
        });
        for (name, value) in layout.as_object_mut().unwrap() {
            if let Some(fields) = value.as_object_mut()
                && start[name].is_object()
            {
                start[name].as_object_mut().unwrap().append(fields);
            } else {
                start[name] = value.take();
            }
        }
        let mut game = if start.get("solutionPool").is_some() {
            ManualMatch::from_recorded_puzzle(&start)
        } else {
            ManualMatch::from_puzzle(&start)
        }
        .unwrap();
        // Use the puzzle fixture only to place the cards. The normal table
        // groups equivalent copies that a scripted puzzle must keep distinct.
        let mut state = game.trusted_game().clone();
        state.objective = None;
        game = ManualMatch::opened(state);
        timing.configure(&mut game);
        timing.settle(&mut game).unwrap();
        Self { meta, game, timing }
    }

    fn side(&self) -> Side {
        self.game.trusted_game().side
    }
    fn menu(&self) -> Vec<Value> {
        board::menu(&self.meta, &self.game, self.side())
    }
    fn view(&self, seat: Side) -> Value {
        wire::interactive("decision", &self.meta, &self.game, &self.timing, seat);
        self.game.view(seat).unwrap()
    }
    fn cold(&self) -> ManualMatch {
        let b = binding(self.meta.head as u32);
        let (bytes, _) = b.save_step(&self.game, &(), None).unwrap();
        let frame = b.open_step(&bytes, None).unwrap();
        let (restored, ()): (_, ()) = b.resume_step(&frame).unwrap();
        for side in [Corp, Runner] {
            assert_eq!(restored.menu(side), self.game.menu(side));
            assert_eq!(
                board::menu(&self.meta, &restored, side),
                board::menu(&self.meta, &self.game, side)
            );
            assert_eq!(restored.view(side), self.game.view(side));
            if !restored.trusted_game().is_finished() {
                wire::interactive("resumed", &self.meta, &restored, &self.timing, side);
            }
        }
        restored
    }

    fn fork(&self) -> Self {
        let mut meta: Match =
            serde_json::from_value(serde_json::to_value(&self.meta).unwrap()).unwrap();
        meta.branch += 1;
        Self {
            meta,
            game: self.cold(),
            timing: self.timing.clone(),
        }
    }
    #[track_caller]
    fn play(&mut self, print: &str) {
        self.take(|a| a["kind"] == "play" && a["id"] == print);
    }
    #[track_caller]
    fn stale(&self, offer: &Value) {
        assert!(
            SignedMenu::new(&self.meta, &self.game, self.side())
                .authorize(offer["key"].as_str().unwrap())
                .is_err()
        );
    }
    fn resume(&mut self) {
        self.game = self.cold();
    }
    #[track_caller]
    fn offer(&self, pick: impl Fn(&Value) -> bool) -> Value {
        let menu = self.menu();
        menu.iter()
            .find(|a| pick(a))
            .unwrap_or_else(|| panic!("missing offer: {menu:?}"))
            .clone()
    }

    #[track_caller]
    fn apply(&mut self, selected: &Value) -> Decision {
        let side = self.side();
        let choice = Request::parse(side, &json!({"key":selected["key"]}))
            .unwrap()
            .resolve(&self.meta, &self.game, side)
            .unwrap();
        let decision = Command::select(&choice, self.game.menu(side))
            .unwrap()
            .describe(side, &self.game, None);
        choice.apply(&mut self.game, side).unwrap();
        self.timing.settle(&mut self.game).unwrap();
        self.meta.head += 1;
        self.meta.revision += 1;
        decision
    }
    #[track_caller]
    fn take(&mut self, pick: impl Fn(&Value) -> bool) {
        let a = self.offer(pick);
        self.apply(&a);
    }
    #[track_caller]
    fn act(&mut self, kind: &str) {
        self.take(|a| a["kind"] == kind || a["mode"] == kind);
    }
    #[track_caller]
    fn run(&mut self, server: &str) {
        self.take(|a| a["kind"] == "run" && a["server"] == server);
        for _ in 0..15 {
            if !self.menu().iter().any(|a| a["kind"] == "continue") {
                break;
            }
            self.act("continue");
        }
    }
    /// Run an identical signed command live and after a cold handoff.
    /// Rebuild its caption independently from the saved parent and intent,
    /// without running the action a third time.
    fn private_shortcut(&mut self, selected: &Value, source: &str) {
        let side = self.side();
        let key = selected["key"].as_str().unwrap();
        let mut restored = self.cold();
        let b = binding(self.meta.head as u32);
        let mut timing = self.timing.clone();
        let choice = Request::parse(side, &json!({"key":key}))
            .unwrap()
            .resolve(&self.meta, &restored, side)
            .unwrap();
        let command = Command::select(&choice, restored.menu(side)).unwrap();
        let (bytes, _) = b.save_step(&restored, &command, None).unwrap();
        let frame = b.open_step(&bytes, None).unwrap();
        let (record, command): (_, Command) = b.read_step(&frame).unwrap();
        let replay = command.materialize(side, &record, None, Resolution::RecordedMove);
        choice.apply(&mut restored, side).unwrap();
        timing.settle(&mut restored).unwrap();
        let live = self.apply(selected);
        assert_eq!(replay.actor_message(), live.actor_message());
        assert!(
            replay.caption(Runner).contains(source),
            "{:?}",
            replay.actor_message()
        );
        assert_eq!(replay.caption(Corp), "Runner decision");
        for seat in [Corp, Runner] {
            assert_eq!(self.game.view(seat), restored.view(seat));
            assert_eq!(self.game.menu(seat), restored.menu(seat));
        }
    }
}

fn player(t: &Table, seat: Side) -> Value {
    t.meta
        .interactive_view(&t.game, &t.timing, seat, board::view(&t.game, seat))
}

fn rows(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

impl Table {
    fn normal(side: Side, layout: Value) -> Self {
        let mut t = Self::open(side, layout);
        t.meta.settings.insert("room".into(), "test".into());
        t
    }
    fn stop(&mut self, seat: Side, window: &str) {
        let key = format!("stop/{window}/always");
        self.timing.update(seat, &key).unwrap();
        self.timing.reconfigure(&mut self.game, seat, &key).unwrap();
    }
    fn pass_to(&mut self, predicate: impl Fn(&Self) -> bool) {
        for _ in 0..25 {
            if predicate(self) {
                return;
            }
            self.act("continue");
        }
        panic!("did not reach requested window")
    }
    fn approach(&mut self, window: &str) {
        self.stop(Runner, window);
        self.take(|a| a["kind"] == "run" && a["server"] == "rd");
        self.pass_to(|t| t.side() == Runner && t.game.trusted_game().window() == Some(window));
    }
    fn rig_slot(&self, index: usize) -> String {
        let g = self.game.trusted_game();
        g.handle(&g.rig[index])
    }
    fn protecting(&self, server: &str) -> String {
        let g = self.game.trusted_game();
        g.handle(&g.server(server).unwrap().ice[0])
    }
    fn root_slot(&self, server: &str) -> String {
        let g = self.game.trusted_game();
        g.handle(&g.server(server).unwrap().root[0])
    }
}

impl Table {
    fn reply(&mut self, side: Side, key: &Value) -> std::result::Result<(), String> {
        use crate::native::matches::Input;
        let input = json!({"key":key});
        let request = Request::parse(side, &input).map_err(|e| e.to_string())?;
        let Input::Respond(pick, None) = request
            .response(&self.meta, &self.game, &self.timing, side)
            .map_err(|e| e.to_string())?
        else {
            panic!("expected a paid response")
        };
        self.timing
            .respond(&mut self.game, side, pick.map(|(_, offer)| offer))
            .map_err(|e| e.to_string())?;
        self.meta.head += 1;
        self.meta.revision += 1;
        Ok(())
    }

    fn at_corp_start(seat: Side, mut layout: Value) -> Self {
        layout["clicks"] = json!(0);
        let mut t = Self::normal(Runner, layout);
        t.stop(seat, "start-window");
        t.act("end-turn");
        t.pass_to(|t| t.side() == seat && t.game.trusted_game().window() == Some("start-window"));
        t
    }
}
