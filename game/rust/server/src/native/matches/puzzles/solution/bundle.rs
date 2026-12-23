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
    let wire = board_move::with_plan(actions.get(index)?["key"].as_str()?, plan)?;
    board_move::selection(view["side"] == "runner", &wire)?;
    let selection = Selection::<String, String>::deserialize(&Value::Object(plan.clone())).ok()?;
    let portable = selection.map(
        |uid| CopyRef::capture(view, uid),
        |key| encode::record(view, actions.iter().position(|a| a["key"] == key.as_str())?),
    )?;
    serde_json::to_value(portable).ok()
}

impl Step {
    pub(super) fn selection(&self, game: &ManualMatch, view: &Value) -> Result<BoardChoice> {
        let index = self.index(view).ok_or(UNAVAILABLE)?;
        let Some(bundle) = &self.bundle else {
            return Ok(index.into());
        };
        let plan = bundle
            .map(
                |copy| copy.resolve(view),
                |m| {
                    if m.get("bundle").is_some() {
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
            BreakPlan { ice, subs } => Plan::Break { ice, subs },
        };
        BoardChoice::planned(game, self.actor, index, plan)
    }
}
