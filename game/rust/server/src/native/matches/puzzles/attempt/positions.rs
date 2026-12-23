//! The editor's blank and sample openings, with a deterministic draft ID.
pub(super) use super::super::Condition;
use super::*;
pub(super) use crate::native::puzzles::{intel, validate_draft};
use serde_json::json;
use trace7_live::manual::{Binding, CURRENT_CARD_POOL, CURRENT_TIMING, Frame};

pub(super) fn blank(side: Side) -> Value {
    json!({
       "id":"draft-fixture","title":"New puzzle","side":side,"clicks":if side==Runner{4}else{3},
       "turns":1,"difficulty":1, "solutionPool":CURRENT_CARD_POOL,"solutionVersion":CURRENT_TIMING,
       "art":"haas_bioroid_precision_design","hints":["",""],"insight":"","moves":[],
       "target":{"kind":if side==Runner{"steal"}else{"score"}},
       "corp":{"identity":"haas_bioroid_precision_design","credits":5},
       "runner":{"identity":"barry_baz_wong_tri_maf_veteran","credits":5}
    })
}

pub(in crate::native) fn sample(side: Side) -> Value {
    let mut p = blank(side);
    p["corp"]["hand"] = json!(["hedge_fund"]);
    p["corp"]["deck"] = json!(["hedge_fund", "maskirovka", "offworld_office", "hedge_fund"]);
    p["runner"]["hand"] = json!(["sure_gamble", "creative_commission", "mayfly"]);
    p["runner"]["deck"] = json!(["unity", "endurance", "fermenter"]);
    p["rig"] = json!(["cleaver", "unity"]);
    p["servers"] = json!([{"id":"hq","ice":["kessleroid"]},{"id":"remote1","ice":["maskirovka"],"root":["offworld_office"]}]);
    p["target"]["server"] = json!("remote1");
    p["target"]["card"] = json!("offworld_office");
    p["clicks"] = if side == Runner { 2 } else { 1 }.into();
    if side == Corp {
        p["servers"][1]["root"][0] = json!({"id":"offworld_office","counters":{"advancement":3}});
    }
    p
}

pub(super) fn test(g: &Game, condition: Value) -> bool {
    Condition::deserialize(&condition).unwrap().matches(g)
}

pub(super) fn author(p: &Value, mode: &str) -> Value {
    solution::author_play(&json!({"mode":mode}), validate_draft(p).unwrap()).unwrap()
}

pub(super) fn history(p: &Value) -> Vec<Value> {
    let tape = solution::tape(p, Runner, 0, &json!({"formatVersion":3})).unwrap();
    let mut current = json!({});
    let mut views = Vec::new();
    for step in tape["steps"].as_array().unwrap() {
        let patch = &step["board"];
        for (key, value) in patch.as_object().unwrap() {
            if key == "serverChanges" {
                for (index, fields) in value.as_object().unwrap() {
                    let site = &mut current["servers"][index.parse::<usize>().unwrap()];
                    for (field, v) in fields.as_object().unwrap() {
                        site[field] = v.clone();
                    }
                }
            } else {
                current[key] = value.clone();
            }
        }
        views.push(current.clone());
    }
    views
}

fn binding(seed: &str, step: u32) -> Binding<'_> {
    Binding {
        key: &[17; 32],
        id: "attempt",
        seed,
        formats: ["puzzle"; 2],
        step,
    }
}

impl Attempt {
    pub(super) fn position(p: &Value) -> Self {
        Self::open(&validate_draft(p).unwrap(), 0)
    }

    pub(super) fn resume(&mut self) {
        self.resume_from(None);
    }

    pub(super) fn opening_frame(&self) -> Frame {
        let seed = format!("puzzle/{}", self.id);
        let binding = binding(&seed, 0);
        let (bytes, _) = binding.save_step(&self.game, &(), None).unwrap();
        binding.open_step(&bytes, None).unwrap()
    }

    pub(super) fn resume_from(&mut self, parent: Option<&Frame>) {
        let seed = format!("puzzle/{}", self.id);
        let binding = binding(&seed, 1);
        let (bytes, _) = binding.save_step(&self.game, &(), parent).unwrap();
        assert_eq!(Frame::is_delta(&bytes), parent.is_some());
        let frame = binding.open_step(&bytes, parent).unwrap();
        let (restored, ()) = binding.resume_step(&frame).unwrap();
        for side in [Corp, Runner] {
            assert_eq!(restored.menu(side), self.game.menu(side));
            assert_eq!(restored.view(side), self.game.view(side));
        }
        self.game = restored;
    }
}
