//! Validate the whole shortcut against one signed menu. Each subsequent
//! choice must still be legal after all intervening triggers. PostgreSQL
//! commits ordinary decisions atomically, with no intermediate publication.
mod archives;
pub(super) use archives::quote as archives_quote;
mod grip;
mod queued;
pub(super) use queued::Intent;
mod respond;
mod shortcuts;
use super::{INVALID, ManualMatch, Match, Result, Side, board};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use trace7_command::board_move::{self, Discard};
pub(super) use trace7_live::manual::ClickTarget as Target;
use trace7_live::manual::{Action, Phase, TriggerPlan};

pub(super) struct Request<'a> {
    pub key: &'a str,
    submission: Submission<'a>,
}

enum Submission<'a> {
    Direct(Plan),
    Archives(board_move::Archives<'a>),
    Group {
        keys: Vec<&'a str>,
        kind: TriggerPlan,
    },
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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
        subs: Vec<String>,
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

impl<'a> Request<'a> {
    pub fn parse(side: Side, frame: &'a Value) -> Result<Self> {
        use board_move::Plan as Wire;
        // The command decoder alone knows wire names and prefixes. Only
        // narrow public quantities and map protocol terms to engine types.
        let board_move::Move { key, plan } = board_move::selection(side == Side::Runner, frame)
            .map_err(board_move::Invalid::message)?;
        let strings = |ids: Vec<&str>| ids.into_iter().map(str::to_owned).collect();
        let submission = match plan {
            Wire::Archives(order) => Submission::Archives(order),
            Wire::Pick(keys) => Submission::Group {
                keys,
                kind: TriggerPlan::Collect,
            },
            Wire::Order(keys) => Submission::Group {
                keys,
                kind: TriggerPlan::Order,
            },
            Wire::Single => Submission::Direct(Plan::Single),
            Wire::KeepTurnPass => Submission::Direct(Plan::KeepTurnPass),
            Wire::ReverseGroups => {
                if side != Side::Corp {
                    return Err(INVALID.into());
                }
                Submission::Direct(Plan::ReverseGroups)
            }
            Wire::PassOnApproach => Submission::Direct(Plan::PassOnApproach),
            Wire::Discards(ids) => Submission::Direct(Plan::Discards(strings(ids))),
            Wire::Install(ids) => Submission::Direct(Plan::Install(strings(ids))),
            Wire::Review(id) => Submission::Direct(Plan::Review(id.map(str::to_owned))),
            Wire::Run(server) => Submission::Direct(Plan::Target(Target::Run(server.into()))),
            Wire::IceHost(ice) => Submission::Direct(Plan::Target(Target::Host(ice.into()))),
            Wire::RigHost(uid) => Submission::Direct(Plan::Target(Target::Rig(uid.into()))),
            Wire::Break { ice, subs } => Submission::Direct(Plan::Break {
                ice: ice.into(),
                subs: strings(subs),
            }),
            Wire::GripBreak { ice, cards, subs } => {
                Submission::Direct(Plan::Grip(grip::Selection {
                    ice: ice.map(str::to_owned),
                    cards: strings(cards),
                    subs: strings(subs),
                }))
            }
            Wire::Funding(entries) => {
                if entries.len() < 2 {
                    return Err(INVALID.into());
                }
                let mut parts = Vec::with_capacity(entries.len());
                let mut seen = std::collections::HashSet::with_capacity(entries.len());
                for (source, amount) in entries {
                    if amount < 0 || !seen.insert(source) {
                        return Err(INVALID.into());
                    }
                    parts.push((
                        source.to_owned(),
                        i16::try_from(amount).map_err(|_| INVALID)?,
                    ));
                }
                Submission::Direct(Plan::Funding(parts))
            }
        };
        Ok(Self { key, submission })
    }

    pub fn resolve(self, m: &Match, game: &ManualMatch, side: Side) -> Result<Choice> {
        let signed = board::SignedMenu::new(m, game, side);
        let index = signed.authorize(self.key)?;
        let plan = match self.submission {
            Submission::Direct(plan) => plan,
            Submission::Archives(request) => {
                Plan::Archives(archives::Order::read(m, game, side, request, &signed)?)
            }
            Submission::Group { keys, kind } => {
                // The envelope binds the first key. Authenticate every other
                // choice against the same seat, branch, head and menu.
                if keys.len() > game.menu(side).len() {
                    return Err(INVALID.into());
                }
                let mut indices = vec![index];
                for key in keys.iter().skip(1) {
                    indices.push(signed.authorize(key)?);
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
            target
                .bind(game.trusted_game(), &game.menu(side)[index])
                .ok_or(INVALID)?;
        }
        Ok(Choice { index, plan })
    }
}

#[derive(PartialEq, Eq)]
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
    pub(super) fn replacements(&self) -> Option<&[String]> {
        match &self.plan {
            Plan::Install(ids) => Some(ids),
            _ => None,
        }
    }

    pub(super) fn break_rows(&self) -> Option<&[String]> {
        match &self.plan {
            Plan::Break { subs, .. } => Some(subs),
            _ => None,
        }
    }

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

    pub(super) fn break_subs(&self) -> Option<&[String]> {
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

    pub fn apply(self, game: &mut ManualMatch, side: Side) -> Result<()> {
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
                return Ok(game.apply_break(side, generation, index, &ice, &subs)?);
            }
            Plan::Target(target) => {
                let action = game.menu(side).get(index).ok_or(INVALID)?;
                let bound = target.bind(game.trusted_game(), action).ok_or(INVALID)?;
                game.apply(side, generation, index)?;
                if let Some(next) = bound.follow(game.trusted_game(), game.menu(side)) {
                    game.apply_automatic(side, game.revision(), next)?;
                }
                return Ok(());
            }
            Plan::Discards(ids) => return Self::discard(game, side, index, ids),
            Plan::Funding(parts) => {
                let decisions = Self::funding_decisions(game, side, index, &parts)?;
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

    // Authored opponents may reach a familiar decision with different resources.
    // Reject a stale script before advancing its cursor or updating AI memory.
    pub(super) fn check_scripted(&self, game: &ManualMatch, side: Side) -> Result<()> {
        match &self.plan {
            Plan::Discards(ids) => {
                Self::discard_slots(game, side, self.index, ids)?;
            }
            Plan::Funding(parts) => {
                Self::funding_decisions(game, side, self.index, parts)?;
            }
            Plan::Review(target) => {
                game.review_target(side, self.index, target.as_deref())?;
            }
            Plan::Install(ids) => game.check_install(side, self.index, ids)?,
            Plan::Break { ice, subs } => game.check_break(side, self.index, ice, subs)?,
            Plan::Triggers { indices, kind } => game.check_order(side, indices, *kind)?,
            // Validated on construction by planned() and group().
            Plan::Target(_) | Plan::Picks(_) | Plan::Single => {}
            // Only live controls can request these shortcuts.
            Plan::Grip(_)
            | Plan::Archives(_)
            | Plan::KeepTurnPass
            | Plan::ReverseGroups
            | Plan::PassOnApproach => return Err(INVALID.into()),
        }
        Ok(())
    }

    fn funding_decisions(
        game: &ManualMatch,
        side: Side,
        index: usize,
        parts: &[(String, i16)],
    ) -> Result<Vec<i16>> {
        let Some(Action::Funding(chosen)) = game.menu(side).get(index) else {
            return Err(INVALID.into());
        };
        let state = game.trusted_game();
        Ok(state
            .funding
            .as_ref()
            .ok_or(INVALID)?
            .plan(state, *chosen, parts)?)
    }

    fn discard_slots(
        game: &ManualMatch,
        side: Side,
        index: usize,
        ids: &[String],
    ) -> Result<(bool, Vec<u32>)> {
        let state = game.trusted_game();
        let action = game.menu(side).get(index).ok_or(INVALID)?;
        let first = match action {
            Action::Discard(uid) => Some(state.uid(*uid)),
            Action::EndTurn => None,
            _ => return Err(INVALID.into()),
        };
        let end = first.is_none();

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
        let plan = Discard {
            required: state.discard_count(action),
            first: first.as_deref(),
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
        Ok((end, slots))
    }

    fn discard(game: &mut ManualMatch, side: Side, index: usize, ids: Vec<String>) -> Result<()> {
        let (end, slots) = Self::discard_slots(game, side, index, &ids)?;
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
