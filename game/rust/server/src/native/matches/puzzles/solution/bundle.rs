//! A selection travels with its original command. Resolve every referenced
//! copy and every choice against the *same* private position before applying
//! anything. The regular board validator owns costs, ordering and eligibility.
mod archives;
use super::{
    BoardChoice, ManualMatch, Result, Step, UNAVAILABLE,
    menu::Menu,
    plan::{Plan, Target},
};
#[cfg(test)]
use super::{author::encode, location, slot_of};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use trace7_command::board_move;
use trace7_live::manual::{Side, TriggerPlan};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CopyRef {
    pub(super) slot: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
}

impl CopyRef {
    fn capture(menu: &Menu<'_>, uid: &str) -> Option<Self> {
        let slot = menu.slot_of(uid)?;
        let face = menu.location(&slot)?;
        (face.uid == uid).then(|| Self {
            slot,
            id: face.print.map(|p| p.name().to_owned()),
        })
    }

    #[cfg(test)]
    fn capture_wire(view: &Value, uid: &str) -> Option<Self> {
        let slot = slot_of(view, &Value::from(uid))?;
        let face = location(view, &slot)?;
        (face["uid"] == uid).then(|| Self {
            slot,
            id: face["id"].as_str().map(str::to_owned),
        })
    }

    #[cfg(test)]
    fn resolve_wire(&self, view: &Value) -> Option<String> {
        let face = location(view, &self.slot)?;
        if face["id"].as_str() != self.id.as_deref() {
            return None;
        }
        Some(face["uid"].as_str()?.to_owned())
    }

    pub(super) fn resolve(&self, menu: &Menu<'_>) -> Option<String> {
        let face = menu.location(&self.slot)?;
        if face.print.map(|p| p.name()) != self.id.as_deref() {
            return None;
        }
        Some(face.uid.to_owned())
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
    RigHost(C),
    Archives(Vec<archives::Pick>),
    GripBreak {
        #[serde(skip_serializing_if = "Option::is_none")]
        ice: Option<C>,
        cards: Vec<C>,
        subs: Vec<usize>,
    },
    ReviewPrograms(Review<C>),
    TrashInstalled(Vec<C>),
    Discards(Vec<C>),
    BreakPlan {
        ice: C,
        subs: Vec<usize>,
    },
}

/// The wire adapter checks nesting before decoding child commands. Once
/// accepted, a script keeps typed steps across replay and live dispatch.
pub(super) type Bundle = Selection<CopyRef, Step>;

pub(super) fn decode<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<Bundle>, D::Error> {
    let wire = Selection::<CopyRef, Value>::deserialize(d)?;
    if matches!(&wire,Selection::OrderKeys(keys)|Selection::PickKeys(keys) if !(1..=512).contains(&keys.len()))
    {
        return Err(serde::de::Error::custom("Invalid puzzle selection size"));
    }
    wire.map(
        |copy| Some(copy.clone()),
        |m| {
            if m.get("bundle").is_some()
                || m.get("resumeTiming").is_some()
                || m.get("remaining").is_some()
            {
                return None;
            }
            Step::deserialize(m).ok()
        },
    )
    .map(Some)
    .ok_or_else(|| serde::de::Error::custom("Invalid grouped puzzle decision"))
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
            RigHost(host) => RigHost(copy(host)?),
            Archives(rows) => Archives(rows.clone()),
            GripBreak { ice, cards, subs } => GripBreak {
                ice: match ice {
                    Some(i) => Some(copy(i)?),
                    None => None,
                },
                cards: cards.iter().map(copy).collect::<Option<_>>()?,
                subs: subs.clone(),
            },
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

#[cfg(test)]
pub(in super::super) fn record(
    view: &Value,
    index: usize,
    plan: &Map<String, Value>,
) -> Option<Value> {
    let actions = view["actions"].as_array()?;
    let key = actions.get(index)?["key"].as_str()?;
    let wire = board_move::detached(view["side"] == "runner", key, plan)?;
    let portable = encode_bundle(
        wire,
        |uid| CopyRef::capture_wire(view, uid),
        |key| encode::record(view, actions.iter().position(|a| a["key"] == key)?),
        |ice, subs| {
            let rows = location(view, &ice.slot)?["subs"].as_array()?;
            subs.into_iter()
                .map(|handle| rows.iter().position(|row| row["rowId"] == handle))
                .collect()
        },
        |entries| {
            if view["archivesQuote"] != entries.quote {
                return None;
            }
            entries
                .picks
                .into_iter()
                .map(|r| archives::Pick::record(view, r))
                .collect()
        },
    )?;
    serde_json::to_value(portable).ok()
}

/// Record only the authenticated player's offered commands and visible
/// locations. Prices, sources and eligible targets are rechecked by offered().
pub(super) fn selected(menu: &Menu<'_>, key: &str, plan: &Map<String, Value>) -> Option<Bundle> {
    let wire = board_move::detached(menu.seat.side == Side::Runner, key, plan)?;
    encode_bundle(
        wire,
        |uid| CopyRef::capture(menu, uid),
        |key| menu.record(menu.key_index(key)?),
        |ice, subs| {
            // Translate live row handles once against the current encounter.
            // Portable scripts address positions within this authored ice.
            if menu.seat.run.as_ref()?.ice.as_ref()?.uid != ice.resolve(menu)? {
                return None;
            }
            let run = menu.game.trusted_game().run.as_ref()?.displayed_encounter();
            let handles = subs.into_iter().map(str::to_owned).collect::<Vec<_>>();
            menu.game
                .break_rows(&handles)?
                .into_iter()
                .map(|id| run.row_index(id))
                .collect()
        },
        |entries| {
            if menu.archives_quote() != entries.quote {
                return None;
            }
            entries
                .picks
                .into_iter()
                .map(|pick| archives::Pick::selected(menu, pick))
                .collect()
        },
    )
}

fn encode_bundle<K>(
    wire: board_move::Plan<'_>,
    copy: impl Fn(&str) -> Option<CopyRef>,
    action: impl Fn(&str) -> Option<K>,
    positions: impl Fn(&CopyRef, Vec<&str>) -> Option<Vec<usize>>,
    archives: impl FnOnce(board_move::Archives<'_>) -> Option<Vec<archives::Pick>>,
) -> Option<Selection<CopyRef, K>> {
    use board_move::Plan as Wire;
    Some(match wire {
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
        Wire::RigHost(host) => Selection::RigHost(copy(host)?),
        Wire::Archives(entries) => Selection::Archives(archives(entries)?),
        Wire::GripBreak { ice, cards, subs } => {
            let cards = cards.into_iter().map(&copy).collect::<Option<_>>()?;
            let (ice, subs) = match ice {
                Some(handle) => {
                    let ice = copy(handle)?;
                    let rows = positions(&ice, subs)?;
                    (Some(ice), rows)
                }
                None if subs.is_empty() => (None, Vec::new()),
                _ => return None,
            };
            Selection::GripBreak { ice, cards, subs }
        }
        Wire::Break { ice, subs } => {
            let ice = copy(ice)?;
            let subs = positions(&ice, subs)?;
            Selection::BreakPlan { ice, subs }
        }
        _ => return None,
    })
}

impl Step {
    pub(in super::super) fn selection(&self, game: &ManualMatch) -> Result<BoardChoice> {
        let menu = super::menu::Menu::new(game, self.actor).ok_or(UNAVAILABLE)?;
        self.offered(&menu)
    }
    pub(in super::super) fn offered(&self, menu: &super::menu::Menu<'_>) -> Result<BoardChoice> {
        let game = menu.game;
        if let super::Command::Select {
            source: Some(incoming),
            purpose: Some(purpose),
            targets,
        } = &self.command
            && purpose == "trash"
            && game.trusted_game().program_under_review().is_some()
        {
            if self.actor != Side::Runner
                || self.bundle.is_some()
                || self.variant.is_some()
                || self.credits.is_some()
                || self.clicks.is_some()
            {
                return Err(UNAVAILABLE.into());
            }
            let (index, ids) = menu
                .replacement_copies(incoming, targets)
                .ok_or(UNAVAILABLE)?;
            return BoardChoice::planned(game, self.actor, index, Plan::Install(ids));
        }
        let index = menu.index(self).ok_or(UNAVAILABLE)?;
        if let super::Command::Pay { remaining, .. } = &self.command {
            if self.bundle.is_some() {
                return Err(UNAVAILABLE.into());
            }
            if let Some(rest) = remaining {
                let parts = super::payment::resolve(menu, self.credits.ok_or(UNAVAILABLE)?, rest)
                    .ok_or(UNAVAILABLE)?;
                return BoardChoice::planned(game, self.actor, index, Plan::Funding(parts));
            }
        }
        if let super::Command::Break { subroutines, .. } = &self.command {
            if self.bundle.is_some() {
                return Err(UNAVAILABLE.into());
            }
            let g = game.trusted_game();
            let terms = g.action_terms(&game.menu(self.actor)[index]);
            if terms.full_break.is_some() {
                return BoardChoice::single(game, self.actor, index);
            }
            let quote = terms.breaks.ok_or(UNAVAILABLE)?;
            let ice = menu
                .seat
                .run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .ok_or(UNAVAILABLE)?
                .uid
                .clone();
            let r = g.run.as_ref().ok_or(UNAVAILABLE)?.displayed_encounter();
            let subs = subroutines
                .iter()
                .map(|&i| r.row_id(i).map(|id| g.row_handle(id)))
                .collect::<Option<Vec<_>>>()
                .ok_or(UNAVAILABLE)?;
            if !quote.accepts(subroutines) {
                return Err(UNAVAILABLE.into());
            }
            game.check_break(self.actor, index, &ice, &subs)?;
            return BoardChoice::planned(game, self.actor, index, Plan::Break { ice, subs });
        }
        let Some(bundle) = &self.bundle else {
            return BoardChoice::single(game, self.actor, index);
        };
        let plan = bundle
            .map(|copy| copy.resolve(menu), |m| menu.index(m))
            .ok_or(UNAVAILABLE)?;
        let handles = |subs: Vec<usize>| {
            let g = game.trusted_game();
            subs.into_iter()
                .map(|i| {
                    let run = g.run.as_ref()?.displayed_encounter();
                    run.row_id(i).map(|id| g.row_handle(id))
                })
                .collect::<Option<Vec<_>>>()
                .ok_or(UNAVAILABLE)
        };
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
            RigHost(uid) => Plan::Target(Target::Rig(uid)),
            BreakPlan { ice, subs } => Plan::Break {
                ice,
                subs: handles(subs)?,
            },
            GripBreak { ice, cards, subs } => Plan::grip(ice, cards, handles(subs)?),
            Archives(rows) => archives::order(game, menu, index, rows)?,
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
            |copy| copy.resolve_wire(&board),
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
            |copy| copy.resolve_wire(v),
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
