//! Validate the whole shortcut against one signed menu. Each subsequent
//! choice must still be legal after all intervening triggers. PostgreSQL
//! commits ordinary decisions atomically, with no intermediate publication.
mod archives;
pub(super) use archives::quote as archives_quote;
mod grip;
mod queued;
mod respond;
mod shortcuts;
use super::{INVALID, ManualMatch, Match, Result, Side, board};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use trace7_command::board_move::{self, Discard};
use trace7_live::manual::{Action, Phase, TriggerPlan};

pub(super) struct Request<'a> {
    pub key: &'a str,
    submission: Submission<'a>,
}

enum Submission<'a> {
    Direct(Plan),
    Archives(&'a Value),
    Group {
        keys: &'a [Value],
        kind: TriggerPlan,
    },
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) enum Plan {
    #[default]
    Single,
    KeepTurnPass,
    ReverseGroups,
    PassOnApproach,
    Discards(Vec<String>),
    #[serde(skip)]
    Picks(Vec<u32>),
    Review(Option<String>),
    Install(Vec<String>),
    Break {
        ice: String,
        subs: Vec<usize>,
    },
    Target(Target),
    #[serde(skip)]
    Grip(grip::Selection),
    #[serde(skip)]
    Archives(archives::Order),
    Funding(Vec<(String, i16)>),
    // Menu indices expire at the end of this request. The recording
    // stores the authenticated ordered physical references instead.
    #[serde(skip)]
    Triggers {
        indices: Vec<usize>,
        kind: TriggerPlan,
    },
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) enum Target {
    Run(String),
    Host(String),
    Rig(String),
}

impl Target {
    fn validate(&self, offer: &Value) -> Result<()> {
        let (field, target) = match self {
            Self::Run(server) => ("runTargets", server),
            Self::Host(ice) => ("iceHosts", ice),
            Self::Rig(uid) => ("rigHosts", uid),
        };
        if !offer["card"].is_string()
            || !offer[field].as_array().is_some_and(|targets| {
                targets.iter().any(|id| {
                    let uid = if matches!(self, Self::Rig(_)) {
                        &id["uid"]
                    } else {
                        id
                    };
                    uid.as_str() == Some(target)
                })
            })
        {
            return Err(INVALID.into());
        }
        Ok(())
    }

    // As in boardMoves.ts, an intervening question cancels the follow-up.
    // Never apply a target to the next unrelated install or run.
    fn follow(&self, game: &ManualMatch, card: &Value) -> Option<usize> {
        let view = game.acting_view(Side::Runner)?;
        if !view["run"].is_null() || view["focus"]["uid"] != *card {
            return None;
        }
        let mut matches =
            view["actions"]
                .as_array()?
                .iter()
                .enumerate()
                .filter(|(_, a)| match self {
                    Self::Run(server) => {
                        view["runSource"]["uid"] == *card
                            && a["pickPurpose"] == "run"
                            && a["mode"].as_str() == Some(server)
                            && a["secondary"] != true
                    }
                    Self::Rig(host) => {
                        a["pickPurpose"] == "host" && a["card"].as_str() == Some(host)
                    }
                    Self::Host(ice) => {
                        a["pickPurpose"] == "hostOnIce" && a["card"].as_str() == Some(ice)
                    }
                });
        let (index, _) = matches.next()?;
        matches.next().is_none().then_some(index)
    }
}

impl Plan {
    fn funding(entries: &Value) -> Result<Self> {
        let entries = entries.as_array().ok_or(INVALID)?;
        let mut parts = Vec::with_capacity(entries.len());
        let mut seen = std::collections::HashSet::new();
        for entry in entries {
            let source = entry["source"].as_str().ok_or(INVALID)?;
            if !seen.insert(source) {
                return Err(INVALID.into());
            }
            let amount = entry["amount"]
                .as_u64()
                .and_then(|n| i16::try_from(n).ok())
                .ok_or(INVALID)?;
            parts.push((source.to_owned(), amount));
        }
        if parts.len() < 2 {
            return Err(INVALID.into());
        }
        Ok(Self::Funding(parts))
    }
}

impl<'a> Request<'a> {
    pub fn parse(side: Side, frame: &'a Value) -> Result<Self> {
        // selection() validates the prefix/field pairing, including
        // exclusivity. An unsupported shortcut must never lose its qualifier.
        let key = board_move::selection(side == Side::Runner, frame).ok_or(INVALID)?;
        let wire = frame["key"].as_str().ok_or(INVALID)?;
        let ids = |field: &str| -> Result<Vec<String>> {
            frame[field]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| INVALID.to_owned())
                })
                .collect()
        };
        // Only signed decisions can carry a plan. Never let a prefixed
        // action fall through to a preference or concession.
        if wire != key && (!key.contains('.') || key.starts_with("prepare/")) {
            return Err(INVALID.into());
        }
        let group = |field: &str, kind| {
            let keys = frame[field].as_array().ok_or(INVALID)?;
            Ok(Self {
                key,
                submission: Submission::Group { keys, kind },
            })
        };
        if wire.starts_with("archives/") {
            return Ok(Self {
                key,
                submission: Submission::Archives(&frame["archives"]),
            });
        }
        if wire.starts_with("pick/") {
            return group("pickKeys", TriggerPlan::Collect);
        }
        if wire.starts_with("order/") {
            return group("orderKeys", TriggerPlan::Order);
        }
        let plan = if wire.starts_with("keep-turn/") {
            Plan::KeepTurnPass
        } else if wire.starts_with("reverse-groups/") && side == Side::Corp {
            Plan::ReverseGroups
        } else if wire.starts_with("approach/") {
            Plan::PassOnApproach
        } else if wire.starts_with("discard/") {
            Plan::Discards(ids("discards")?)
        } else if wire.starts_with("review-programs/") {
            Plan::Review(frame["reviewPrograms"].as_str().map(str::to_owned))
        } else if wire.starts_with("fund/") {
            Plan::funding(&frame["fundingPlan"])?
        } else if wire.starts_with("break/") {
            let selection = &frame["breakPlan"];
            let ice = selection["ice"].as_str().ok_or(INVALID)?.to_owned();
            let subs = selection["subs"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .map(|v| {
                    v.as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or(INVALID)
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Plan::Break { ice, subs }
        } else if wire.starts_with("grip-break/") {
            Plan::Grip(grip::Selection::deserialize(&frame["gripBreak"]).map_err(|_| INVALID)?)
        } else if wire.starts_with("host/") && frame.get("rigHost").is_some() {
            Plan::Target(Target::Rig(
                frame["rigHost"].as_str().ok_or(INVALID)?.to_owned(),
            ))
        } else if wire.starts_with("host/") {
            Plan::Target(Target::Host(
                frame["iceHost"].as_str().ok_or(INVALID)?.to_owned(),
            ))
        } else if wire.starts_with("run/") {
            Plan::Target(Target::Run(
                frame["runServer"].as_str().ok_or(INVALID)?.to_owned(),
            ))
        } else if wire != key {
            return Err(INVALID.into());
        } else if frame.get("trashInstalled").is_some() {
            Plan::Install(ids("trashInstalled")?)
        } else {
            Plan::Single
        };
        // Preferences, concession and lesson controls bypass the signed menu.
        if !matches!(plan, Plan::Single) && (!key.contains('.') || key.starts_with("prepare/")) {
            return Err(INVALID.into());
        }
        Ok(Self {
            key,
            submission: Submission::Direct(plan),
        })
    }

    pub fn resolve(self, m: &Match, game: &ManualMatch, side: Side) -> Result<Choice> {
        let index = board::authorize(m, game, side, self.key)?;
        let plan = match self.submission {
            Submission::Direct(plan) => plan,
            Submission::Archives(request) => {
                Plan::Archives(archives::Order::read(m, game, side, request)?)
            }
            Submission::Group { keys, kind } => {
                // The envelope binds the first key. Authenticate every other
                // choice against the same seat, branch, head and menu.
                if keys.len() > game.menu(side).len() {
                    return Err(INVALID.into());
                }
                let mut indices = vec![index];
                for key in keys.iter().skip(1) {
                    indices.push(board::authorize(
                        m,
                        game,
                        side,
                        key.as_str().ok_or(INVALID)?,
                    )?);
                }
                Plan::group(game, side, index, indices, kind)?
            }
        };
        if matches!(plan, Plan::KeepTurnPass) && !m.allow_turn_pass() {
            return Err("Cannot keep that pass.".into());
        }
        let choice = Choice::planned(game, side, index, plan)?;
        if matches!(choice.plan, Plan::Target(_))
            && m.option("lesson").is_string()
            && m.option("unguided") != true
        {
            return Ok(index.into());
        }
        Ok(choice)
    }
}

impl Plan {
    pub(super) fn group(
        game: &ManualMatch,
        side: Side,
        index: usize,
        indices: Vec<usize>,
        kind: TriggerPlan,
    ) -> Result<Self> {
        let menu = game.menu(side);
        let mut seen = std::collections::HashSet::new();
        if indices.first() != Some(&index)
            || indices.iter().any(|&i| i >= menu.len() || !seen.insert(i))
        {
            return Err(INVALID.into());
        }
        if let Some(left) = game.trusted_game().picks_remaining() {
            if kind != TriggerPlan::Collect || indices.len() > left {
                return Err(INVALID.into());
            }
            let mut picks = Vec::with_capacity(indices.len());
            for i in indices {
                let Action::Select(uid) = menu[i] else {
                    return Err(INVALID.into());
                };
                picks.push(uid);
            }
            Ok(Self::Picks(picks))
        } else {
            Ok(Self::Triggers { indices, kind })
        }
    }
}

impl Choice {
    pub(super) fn planned(
        game: &ManualMatch,
        side: Side,
        index: usize,
        plan: Plan,
    ) -> Result<Self> {
        if index >= game.menu(side).len() {
            return Err(INVALID.into());
        }
        if matches!(plan, Plan::KeepTurnPass)
            && (game.menu(side)[index] != Action::Continue
                || !game.trusted_game().can_keep_turn_pass())
        {
            return Err("Cannot keep that pass.".into());
        }
        if let Plan::Target(target) = &plan {
            target.validate(&trace7_live::manual::view::action(
                game.trusted_game(),
                &game.menu(side)[index],
            ))?;
        }
        Ok(Choice { index, plan })
    }
}

pub(super) struct Choice {
    pub index: usize,
    plan: Plan,
}

impl From<usize> for Choice {
    fn from(index: usize) -> Self {
        Self {
            index,
            plan: Plan::Single,
        }
    }
}

/// Authenticated command, in terms of physical cards and explicit arguments.
/// Labels and display modes are projections of the pre-move state.
#[derive(Serialize, Deserialize)]
pub(super) struct Selected {
    pub action: Action,
    #[serde(default, skip_serializing_if = "Plan::single")]
    plan: Plan,
}

impl Selected {
    pub(super) fn pass_on_approach(&self) -> bool {
        matches!(self.plan, Plan::PassOnApproach)
    }
}

impl Plan {
    fn single(&self) -> bool {
        matches!(self, Self::Single)
    }
}

impl Choice {
    pub(super) fn selected(&self, action: &Action) -> Result<Selected> {
        if self.group().is_some() || self.picks().is_some() {
            return Err(INVALID.into());
        }
        Ok(Selected {
            action: action.clone(),
            plan: self.plan.clone(),
        })
    }

    pub(super) fn pass_on_approach(&self) -> bool {
        matches!(self.plan, Plan::PassOnApproach)
    }

    pub(super) fn picks(&self) -> Option<&[u32]> {
        match &self.plan {
            Plan::Picks(ids) => Some(ids),
            _ => None,
        }
    }

    pub(super) fn group(&self) -> Option<(&[usize], TriggerPlan)> {
        match &self.plan {
            Plan::Triggers { indices, kind } => Some((indices, *kind)),
            _ => None,
        }
    }

    pub(super) fn break_subs(&self) -> Option<&[usize]> {
        match &self.plan {
            Plan::Break { subs, .. } => Some(subs),
            _ => None,
        }
    }

    pub(super) fn discards(&self) -> Option<&[String]> {
        match &self.plan {
            Plan::Discards(ids) => Some(ids),
            _ => None,
        }
    }

    pub(super) fn with_discards(index: usize, ids: Vec<String>) -> Self {
        Self {
            index,
            plan: Plan::Discards(ids),
        }
    }

    pub fn apply(self, game: &mut ManualMatch, side: Side, offer: &Value) -> Result<()> {
        let index = self.index;
        let generation = game.revision();
        match self.plan {
            // A live shortcut must enter the timeline one answer at a time.
            Plan::Grip(_) | Plan::Archives(_) => return Err(INVALID.into()),
            Plan::Single | Plan::PassOnApproach => {}
            Plan::ReverseGroups => return Ok(game.apply_reverse_groups(side, generation, index)?),
            Plan::Picks(ids) => return Ok(game.apply_picks(side, generation, ids)?),
            Plan::KeepTurnPass => return Ok(game.apply_kept_pass(side, generation, index)?),
            Plan::Triggers { indices, kind } => {
                return Ok(game.apply_order(side, generation, &indices, kind)?);
            }
            Plan::Review(target) => {
                return Ok(game.apply_review(side, generation, index, target.as_deref())?);
            }
            Plan::Install(ids) => return Ok(game.apply_install(side, generation, index, &ids)?),
            Plan::Break { ice, subs } => {
                return Ok(game.apply_break(side, generation, index, &ice, subs)?);
            }
            Plan::Target(target) => {
                target.validate(offer)?;
                game.apply(side, generation, index)?;
                if let Some(next) = target.follow(game, &offer["card"]) {
                    game.apply_automatic(side, game.revision(), next)?;
                }
                return Ok(());
            }
            Plan::Discards(ids) => return Self::discard(game, side, index, offer, ids),
            Plan::Funding(parts) => {
                let Some(Action::Funding(chosen)) = game.menu(side).get(index) else {
                    return Err(INVALID.into());
                };
                let state = game.trusted_game();
                let pending = state.funding.as_ref().ok_or(INVALID)?;
                let decisions = pending.plan(state, *chosen, &parts)?;
                let mut next = game.clone();
                for amount in decisions {
                    let index = next
                        .menu(side)
                        .iter()
                        .position(|a| *a == Action::Funding(amount))
                        .ok_or(INVALID)?;
                    next.apply(side, next.revision(), index)?;
                }
                *game = next;
                return Ok(());
            }
        }
        Ok(game.apply(side, generation, index)?)
    }

    fn discard(
        game: &mut ManualMatch,
        side: Side,
        index: usize,
        offer: &Value,
        ids: Vec<String>,
    ) -> Result<()> {
        let end = offer["kind"] == "end-turn";
        let state = game.trusted_game();

        let eligible: std::collections::HashMap<_, _> = if end {
            state
                .player(side)
                .hand
                .iter()
                .map(|p| (state.handle(p), p.uid))
                .collect()
        } else {
            game.menu(side)
                .iter()
                .filter_map(|a| match a {
                    Action::Discard(uid) => Some((state.uid(*uid), *uid)),
                    _ => None,
                })
                .collect()
        };
        let first = offer["card"].as_str();
        let plan = Discard {
            required: offer["discardCount"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok()),
            first,
            end,
            eligible: eligible.keys().map(|s| Some(s.as_str())).collect(),
            ids: ids.iter().map(String::as_str).collect(),
        };
        match plan.validate() {
            "ok" => (),
            "count" => return Err("Choose exactly the required number of cards to discard".into()),
            _ => return Err("Invalid discard selection".into()),
        }
        let slots = ids
            .iter()
            .map(|id| eligible.get(id).copied().ok_or(INVALID))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if end {
            game.apply(side, game.revision(), index)?;
        }
        for slot in slots {
            if game.trusted_game().phase != Phase::Discard || game.trusted_game().winner.is_some() {
                break;
            }
            let index = game
                .menu(side)
                .iter()
                .position(|a| *a == Action::Discard(slot))
                .ok_or(INVALID)?;
            game.apply(side, game.revision(), index)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
