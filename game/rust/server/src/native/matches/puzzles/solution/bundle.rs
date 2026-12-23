//! A selection travels with its original command. Resolve every referenced
//! copy and every choice against the *same* private position before applying
//! anything. The regular board validator owns costs, ordering and eligibility.
use super::{
    BoardChoice, ManualMatch, Result, Step, UNAVAILABLE,
    author::encode,
    location,
    plan::{Plan, Target},
    slot_of,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use trace7_command::board_move;
use trace7_live::manual::{Side, TriggerPlan};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CopyRef {
    slot: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
}

impl CopyRef {
    fn capture(view: &Value, uid: &str) -> Option<Self> {
        let slot = slot_of(view, &Value::from(uid))?;
        let face = location(view, &slot)?;
        (face["uid"] == uid).then(|| Self {
            slot,
            id: face["id"].as_str().map(str::to_owned),
        })
    }

    fn resolve(&self, view: &Value) -> Option<String> {
        let face = location(view, &self.slot)?;
        if face["id"].as_str() != self.id.as_deref() {
            return None;
        }
        Some(face["uid"].as_str()?.to_owned())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum Review<C> {
    All(bool),
    Program(C),
}

/// The wire form uses handles and signed keys. The recording uses locations
/// and complete commands, including the first command in an ordered group.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Selection<C = CopyRef, K = Value> {
    OrderKeys(Vec<K>),
    PickKeys(Vec<K>),
    RunServer(String),
    IceHost(C),
    ReviewPrograms(Review<C>),
    TrashInstalled(Vec<C>),
    Discards(Vec<C>),
    BreakPlan { ice: C, subs: Vec<usize> },
}

impl<C, K> Selection<C, K> {
    fn map<D, L>(
        &self,
        copy: impl Fn(&C) -> Option<D>,
        action: impl Fn(&K) -> Option<L>,
    ) -> Option<Selection<D, L>> {
        use Selection::*;
        Some(match self {
            OrderKeys(keys) => OrderKeys(keys.iter().map(action).collect::<Option<_>>()?),
            PickKeys(keys) => PickKeys(keys.iter().map(action).collect::<Option<_>>()?),
            RunServer(server) => RunServer(server.clone()),
            IceHost(ice) => IceHost(copy(ice)?),
            ReviewPrograms(Review::All(true)) => ReviewPrograms(Review::All(true)),
            ReviewPrograms(Review::All(false)) => return None,
            ReviewPrograms(Review::Program(target)) => {
                ReviewPrograms(Review::Program(copy(target)?))
            }
            TrashInstalled(cards) => TrashInstalled(cards.iter().map(copy).collect::<Option<_>>()?),
            Discards(cards) => Discards(cards.iter().map(copy).collect::<Option<_>>()?),
            BreakPlan { ice, subs } => BreakPlan {
                ice: copy(ice)?,
                subs: subs.clone(),
            },
        })
    }
}

pub(super) fn record(view: &Value, index: usize, plan: &Map<String, Value>) -> Option<Value> {
    let actions = view["actions"].as_array()?;
    use board_move::Plan as Wire;
    let key = actions.get(index)?["key"].as_str()?;
    let copy = |uid| CopyRef::capture(view, uid);
    let action = |key| encode::record(view, actions.iter().position(|a| a["key"] == key)?);
    let portable: Selection = match board_move::detached(view["side"] == "runner", key, plan)? {
        Wire::Order(keys) => {
            Selection::OrderKeys(keys.into_iter().map(action).collect::<Option<_>>()?)
        }
        Wire::Pick(keys) => {
            Selection::PickKeys(keys.into_iter().map(action).collect::<Option<_>>()?)
        }
        Wire::Run(server) => Selection::RunServer(server.into()),
        Wire::IceHost(ice) => Selection::IceHost(copy(ice)?),
        Wire::Review(None) => Selection::ReviewPrograms(Review::All(true)),
        Wire::Review(Some(uid)) => Selection::ReviewPrograms(Review::Program(copy(uid)?)),
        Wire::Install(ids) => {
            Selection::TrashInstalled(ids.into_iter().map(copy).collect::<Option<_>>()?)
        }
        Wire::Discards(ids) => {
            Selection::Discards(ids.into_iter().map(copy).collect::<Option<_>>()?)
        }
        Wire::Break { ice, subs } => {
            // A portable script addresses the rows of one authored position.
            // Live handles belong only to the particular attempt being played.
            let ice = copy(ice)?;
            let rows = location(view, &ice.slot)?["subs"].as_array()?;
            let subs = subs
                .into_iter()
                .map(|handle| rows.iter().position(|row| row["rowId"] == handle))
                .collect::<Option<Vec<_>>>()?;
            Selection::BreakPlan { ice, subs }
        }
        _ => return None,
    };
    serde_json::to_value(portable).ok()
}

impl Step {
    pub(in super::super) fn selection(
        &self,
        game: &ManualMatch,
        view: &Value,
    ) -> Result<BoardChoice> {
        let index = self.index(view).ok_or(UNAVAILABLE)?;
        if let super::Command::Pay { remaining, .. } = &self.command {
            if self.bundle.is_some() {
                return Err(UNAVAILABLE.into());
            }
            if let Some(rest) = remaining {
                let parts = super::payment::resolve(view, self.credits.ok_or(UNAVAILABLE)?, rest)
                    .ok_or(UNAVAILABLE)?;
                return BoardChoice::planned(game, self.actor, index, Plan::Funding(parts));
            }
        }
        let Some(bundle) = &self.bundle else {
            return Ok(index.into());
        };
        let plan = bundle
            .map(
                |copy| copy.resolve(view),
                |m| {
                    if m.get("bundle").is_some() || m.get("resumeTiming").is_some() {
                        return None;
                    }
                    Step::deserialize(m).ok()?.resolve(view)
                },
            )
            .ok_or(UNAVAILABLE)?;
        use Selection::*;
        let plan = match plan {
            PickKeys(ids) => Plan::group(game, self.actor, index, ids, TriggerPlan::Collect)?,
            OrderKeys(ids) => Plan::group(game, self.actor, index, ids, TriggerPlan::Order)?,
            TrashInstalled(cards) => Plan::Install(cards),
            Discards(cards) => Plan::Discards(cards),
            _ if self.actor != Side::Runner => return Err(UNAVAILABLE.into()),
            RunServer(server) => Plan::Target(Target::Run(server)),
            IceHost(uid) => Plan::Target(Target::Host(uid)),
            ReviewPrograms(Review::All(true)) => Plan::Review(None),
            ReviewPrograms(Review::All(false)) => return Err(UNAVAILABLE.into()),
            ReviewPrograms(Review::Program(uid)) => Plan::Review(Some(uid)),
            BreakPlan { ice, subs } => {
                let g = game.trusted_game();
                let run = g.run.as_ref().ok_or(UNAVAILABLE)?.displayed();
                let subs = subs
                    .into_iter()
                    .map(|i| run.row_id(i).map(|id| g.row_handle(id)))
                    .collect::<Option<_>>()
                    .ok_or(UNAVAILABLE)?;
                Plan::Break { ice, subs }
            }
        };
        BoardChoice::planned(game, self.actor, index, plan)
    }
}

#[test]
fn a_recorded_encounter_order_resolves_each_duplicate_copy_against_the_new_offer() {
    use serde_json::json;
    let mut board = json!({
        "side":"runner",
        "rig":[
            {"id":"malandragem","uid":"a"},
            {"id":"curupira","uid":"b"},
            {"id":"malandragem","uid":"c"}
        ],
        "actions":[
            {"kind":"choice","pickPurpose":"order","card":"a","id":"malandragem","key":"5.1"},
            {"kind":"choice","pickPurpose":"order","card":"b","id":"curupira","key":"5.2"},
            {"kind":"choice","pickPurpose":"order","card":"c","id":"malandragem","key":"5.3"},
            {"kind":"choice","mode":"skip-encounter","key":"5.4"}
        ]
    });
    let plan = json!({"orderKeys":["5.3","5.1","5.2"]});
    let recorded = record(&board, 2, plan.as_object().unwrap()).unwrap();
    let bundle: Selection = serde_json::from_value(recorded).unwrap();
    for i in 0..3 {
        board["actions"][i]["key"] = format!("8.{i}").into();
    }
    let Selection::OrderKeys(keys) = bundle
        .map(
            |copy| copy.resolve(&board),
            |m| {
                let index = Step::deserialize(m).ok()?.resolve(&board)?;
                board["actions"][index]["key"].as_str()
            },
        )
        .unwrap()
    else {
        panic!("lost the ordered group");
    };
    assert_eq!(keys, ["8.2", "8.0", "8.1"]);
}

#[test]
fn archives_bundle_round_trips_tool_titles_and_both_identical_discards_without_live_keys() {
    use serde_json::json;
    let mut view = json!({
        "side":"runner",
        "corp":{"discard":[
            {"id":"hedge_fund","uid":"a"},{"id":"hedge_fund","uid":"b"},
            {"id":"project_atlas","uid":"c"},{"id":"offworld_office","uid":"d"}
        ]},
        "actions":[
            {"kind":"choice","mode":"skip-faceup","accessSource":"archives_interface","key":"5.0"},
            {"kind":"choice","mode":"skip-faceup","accessSource":"film_critic","key":"5.1"},
            {"kind":"choice","pickPurpose":"access","id":"hedge_fund","card":"a","key":"5.2"},
            {"kind":"choice","pickPurpose":"access","id":"hedge_fund","card":"b","key":"5.3"},
            {"kind":"choice","pickPurpose":"access","id":"project_atlas","card":"c","key":"5.4"},
            {"kind":"choice","pickPurpose":"access","id":"offworld_office","card":"d","key":"5.5"}
        ]
    });
    let plan = json!({"pickKeys":["5.0","5.1","5.2","5.3","5.4"]});
    let recorded = record(&view, 0, plan.as_object().unwrap()).unwrap();
    assert!(!recorded.to_string().contains("5."));
    let bundle: Selection = serde_json::from_value(recorded).unwrap();
    for (i, a) in view["actions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        a["key"] = format!("9.{i}").into();
        a["labelMessage"] = json!({"key":"reworded"});
    }
    view["actions"].as_array_mut().unwrap().reverse();
    let resolve = |v: &Value| {
        bundle.map(
            |copy| copy.resolve(v),
            |m| {
                let i = Step::deserialize(m).ok()?.resolve(v)?;
                v["actions"][i]["key"].as_str().map(str::to_owned)
            },
        )
    };
    let Some(Selection::PickKeys(keys)) = resolve(&view) else {
        panic!("lost the portable decline")
    };
    assert_eq!(keys, ["9.0", "9.1", "9.2", "9.3", "9.4"]);
    let mut stale = view.clone();
    stale["actions"][5]["accessSource"] = "film_critic".into();
    assert!(resolve(&stale).is_none());
    view["corp"]["discard"][1]["id"] = "offworld_office".into();
    assert!(resolve(&view).is_none());
}
