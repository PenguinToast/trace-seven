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
use trace7_command::board_move;
pub(super) use trace7_live::manual::ClickTarget as Target;
use trace7_live::manual::{Action, TriggerPlan};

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
    // The signed request becomes ordinary actions before validation,
    // recording, comparison or execution.
    #[serde(skip)]
    Triggers {
        actions: Vec<Action>,
        kind: TriggerPlan,
    },
}

/// Wire quantities and unique account names are common to live commands
/// and puzzle recording. The rules own the price and source order.
pub(super) fn funding_parts(entries: Vec<(&str, i64)>) -> Result<Vec<(String, i16)>> {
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
    Ok(parts)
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
            Wire::GripBreak { ice, cards, subs } => Submission::Direct(Plan::grip(
                ice.map(str::to_owned),
                strings(cards),
                strings(subs),
            )),
            Wire::Funding(entries) => Submission::Direct(Plan::Funding(funding_parts(entries)?)),
        };
        Ok(Self { key, submission })
    }

    pub fn resolve(self, m: &Match, game: &ManualMatch, side: Side) -> Result<Choice> {
        self.resolve_signed(m, game, side, &board::SignedMenu::new(m, game, side))
    }

    fn resolve_signed(
        self,
        m: &Match,
        game: &ManualMatch,
        side: Side,
        signed: &board::SignedMenu,
    ) -> Result<Choice> {
        let index = signed.authorize(self.key)?;
        let plan = match self.submission {
            Submission::Direct(plan) => plan,
            Submission::Archives(request) => {
                Plan::Archives(archives::Order::read(m, game, side, request, signed)?)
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
        if matches!(choice.selected.plan, Plan::Target(_))
            && m.option("lesson").is_string()
            && m.option("unguided") != true
        {
            return Choice::single(game, side, index);
        }
        Ok(choice)
    }
}

/// All test branches start at this one immutable parent. Sign it once,
/// including when a naming decision offers every print in the pool.
#[cfg(test)]
pub(super) fn alternatives<'g>(
    m: &'g Match,
    game: &'g ManualMatch,
    side: Side,
) -> impl Fn(&Value) -> Result<Choice> + 'g {
    let signed = board::SignedMenu::new(m, game, side);
    move |input| Request::parse(side, input)?.resolve_signed(m, game, side, &signed)
}

impl Plan {
    pub(super) fn archives(
        game: &ManualMatch,
        index: usize,
        requests: Vec<(String, trace7_live::manual::ArchiveOffer, Option<String>)>,
    ) -> Result<Self> {
        archives::Order::scripted(game, index, requests).map(Self::Archives)
    }

    pub(super) fn grip(ice: Option<String>, cards: Vec<String>, subs: Vec<String>) -> Self {
        Self::Grip(grip::Selection { ice, cards, subs })
    }

    pub(super) fn group(
        game: &ManualMatch,
        side: Side,
        index: usize,
        indices: Vec<usize>,
        kind: TriggerPlan,
    ) -> Result<Self> {
        let menu = game.menu(side);
        let first = menu.get(index).ok_or(INVALID)?;
        let actions = indices
            .into_iter()
            .map(|i| menu.get(i).cloned().ok_or(INVALID))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if actions.first() != Some(first) {
            return Err(INVALID.into());
        }
        if let Some(left) = game.trusted_game().picks_remaining() {
            if kind != TriggerPlan::Collect || actions.len() > left {
                return Err(INVALID.into());
            }
            let mut picks = Vec::with_capacity(actions.len());
            for action in actions {
                let Action::Select(uid) = action else {
                    return Err(INVALID.into());
                };
                if picks.contains(&uid) {
                    return Err(INVALID.into());
                }
                picks.push(uid);
            }
            Ok(Self::Picks(picks))
        } else {
            Ok(Self::Triggers { actions, kind })
        }
    }
}

/// An index can address an immutable menu, never a later decision. Retain
/// the chosen instruction and its signed terms across timing configuration.
/// Branch/head authority stays with the transaction that opened this parent.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Choice {
    side: Side,
    generation: u64,
    terms: [u8; 32],
    selected: Selected,
}

impl Choice {
    fn terms(game: &ManualMatch, selected: &Selected) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut bytes = Vec::new();
        game.write_decision(&mut bytes);
        let mut terms = Sha256::new();
        terms.update(&bytes);
        let removals = selected.replacements().map_or(0, <[_]>::len);
        let mut include = |action: &Action| {
            game.write_execution_terms(action, removals, &mut bytes);
            terms.update(&bytes);
        };
        match &selected.plan {
            Plan::Triggers { actions, .. } => actions.iter().for_each(include),
            Plan::Picks(cards) => cards.iter().for_each(|id| include(&Action::Select(*id))),
            _ => include(&selected.action),
        }
        terms.finalize().into()
    }

    pub(super) fn single(game: &ManualMatch, side: Side, index: usize) -> Result<Self> {
        Self::planned(game, side, index, Plan::Single)
    }

    pub(super) fn planned(
        game: &ManualMatch,
        side: Side,
        index: usize,
        plan: Plan,
    ) -> Result<Self> {
        let action = game.menu(side).get(index).ok_or(INVALID)?;
        if matches!(plan, Plan::KeepTurnPass)
            && (*action != Action::Continue || !game.trusted_game().can_keep_turn_pass())
        {
            return Err("Cannot keep that pass.".into());
        }
        match &plan {
            Plan::Target(target) => {
                target.bind(game.trusted_game(), action).ok_or(INVALID)?;
            }
            Plan::Triggers { actions, .. } if actions.first() != Some(action) => {
                return Err(INVALID.into());
            }
            Plan::Picks(ids)
                if ids.first().copied().map(Action::Select).as_ref() != Some(action) =>
            {
                return Err(INVALID.into());
            }
            _ => {}
        }
        let selected = Selected {
            action: action.clone(),
            plan,
        };
        Ok(Self {
            side,
            generation: game.revision(),
            terms: Self::terms(game, &selected),
            selected,
        })
    }

    pub(super) fn action(&self) -> &Action {
        &self.selected.action
    }

    /// Rebind after any policy refresh, including ones that keep the same
    /// generation. An ambiguous or vanished offer cannot authorize a debit.
    pub(super) fn index(&self, game: &ManualMatch) -> Result<usize> {
        if self.generation != game.revision() {
            return Err(INVALID.into());
        }
        let mut matches = game
            .menu(self.side)
            .iter()
            .enumerate()
            .filter(|(_, a)| *a == self.action());
        let (index, _) = matches.next().ok_or(INVALID)?;
        if matches.next().is_some() || Self::terms(game, &self.selected) != self.terms {
            return Err(INVALID.into());
        }
        Ok(index)
    }
}

/// Authenticated command, in terms of physical cards and explicit arguments.
/// Labels and display modes are projections of the pre-move state.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Selected {
    pub action: Action,
    #[serde(default, skip_serializing_if = "Plan::single")]
    plan: Plan,
}

impl Selected {
    #[cfg(test)]
    pub(super) fn ordinary(action: Action) -> Self {
        Self {
            action,
            plan: Plan::Single,
        }
    }

    /// A split's two group names depend on the reversal bit. Keep the
    /// signed action intact and render the assignment actually committed.
    pub(super) fn presentation(
        &self,
        g: &trace7_live::manual::Game,
    ) -> std::borrow::Cow<'_, Action> {
        if matches!(self.plan, Plan::ReverseGroups)
            && let Some(reversed) = g.reversed_partition(&self.action)
        {
            return std::borrow::Cow::Owned(reversed);
        }
        std::borrow::Cow::Borrowed(&self.action)
    }

    pub(super) fn funding(&self) -> Option<&[(String, i16)]> {
        match &self.plan {
            Plan::Funding(split) => Some(split),
            _ => None,
        }
    }

    pub(super) fn discards(&self) -> Option<&[String]> {
        self.plan.discards()
    }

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
    fn discards(&self) -> Option<&[String]> {
        match self {
            Self::Discards(ids) => Some(ids),
            _ => None,
        }
    }

    fn single(&self) -> bool {
        matches!(self, Self::Single)
    }
}

impl Choice {
    pub(super) fn selected(&self) -> Result<Selected> {
        if self.group().is_some() || self.picks().is_some() {
            return Err(INVALID.into());
        }
        Ok(self.selected.clone())
    }

    /// Keep the same public errors for malformed and ineligible selections.
    /// Never include a private engine reason or a submitted handle.
    pub(super) fn invalid_selection(&self) -> board_move::Invalid {
        match self.selected.plan {
            Plan::Discards(_) => board_move::Invalid::Discard,
            Plan::Break { .. } => board_move::Invalid::Break,
            _ => board_move::Invalid::Unavailable,
        }
    }

    pub(super) fn pass_on_approach(&self) -> bool {
        matches!(self.selected.plan, Plan::PassOnApproach)
    }

    pub(super) fn picks(&self) -> Option<&[u32]> {
        match &self.selected.plan {
            Plan::Picks(ids) => Some(ids),
            _ => None,
        }
    }

    pub(super) fn group(&self) -> Option<(&[Action], TriggerPlan)> {
        match &self.selected.plan {
            Plan::Triggers { actions, kind } => Some((actions, *kind)),
            _ => None,
        }
    }

    pub(super) fn break_subs(&self) -> Option<&[String]> {
        match &self.selected.plan {
            Plan::Break { subs, .. } => Some(subs),
            _ => None,
        }
    }

    pub(super) fn discards(&self) -> Option<&[String]> {
        self.selected.plan.discards()
    }

    pub fn apply(self, game: &mut ManualMatch, side: Side) -> Result<()> {
        self.apply_checked(game, side, |_, _| Ok(()))
    }

    // Timing may inspect this exact offer but cannot change the menu between
    // rebinding and execution.
    fn apply_checked(
        self,
        game: &mut ManualMatch,
        side: Side,
        before: impl FnOnce(&ManualMatch, usize) -> Result<()>,
    ) -> Result<()> {
        let index = self.index(game)?;
        if side != self.side {
            return Err(INVALID.into());
        }
        before(game, index)?;
        let generation = self.generation;
        match self.selected.plan {
            // A live shortcut must enter the timeline one answer at a time.
            Plan::Target(_) | Plan::Grip(_) | Plan::Archives(_) => return Err(INVALID.into()),
            Plan::Single | Plan::PassOnApproach => {}
            Plan::ReverseGroups => return Ok(game.apply_reverse_groups(side, generation, index)?),
            Plan::Picks(ids) => return Ok(game.apply_picks(side, generation, ids)?),
            Plan::KeepTurnPass => return Ok(game.apply_kept_pass(side, generation, index)?),
            Plan::Triggers { actions, kind } => {
                return Ok(game.apply_order(side, generation, &actions, kind)?);
            }
            Plan::Review(target) => {
                return Ok(game.apply_review(side, generation, index, target.as_deref())?);
            }
            Plan::Install(ids) => return Ok(game.apply_install(side, generation, index, &ids)?),
            Plan::Break { ice, subs } => {
                return Ok(game.apply_break(side, generation, index, &ice, &subs)?);
            }
            Plan::Discards(ids) => return Ok(game.apply_discards(side, generation, index, &ids)?),
            Plan::Funding(parts) => return Ok(game.apply_funding(side, generation, index, parts)?),
        }
        Ok(game.apply(side, generation, index)?)
    }

    // Authored opponents may reach a familiar decision with different resources.
    // Reject a stale script before advancing its cursor or updating AI memory.
    pub(super) fn check_scripted(&self, game: &ManualMatch, side: Side) -> Result<()> {
        if self.side != side {
            return Err(INVALID.into());
        }
        let index = self.index(game)?;
        match &self.selected.plan {
            Plan::Discards(ids) => {
                let action = game.menu(side).get(index).ok_or(INVALID)?;
                game.trusted_game().check_discards(action, ids)?;
            }
            Plan::Funding(parts) => game.check_funding(side, index, parts)?,
            Plan::Review(target) => {
                game.review_target(side, index, target.as_deref())?;
            }
            Plan::Install(ids) => game.check_install(side, index, ids)?,
            Plan::Break { ice, subs } => game.check_break(side, index, ice, subs)?,
            Plan::Triggers { actions, kind } => game.check_order(side, actions, *kind)?,
            Plan::Picks(ids) => game.trusted_game().check_picks(ids)?,
            // Validated on construction by planned().
            Plan::Target(_) | Plan::Single => {}
            Plan::Grip(selection) => selection.check(game, index)?,
            Plan::Archives(_) => {} // Fully validated on construction.
            // Only live controls can request these shortcuts.
            Plan::KeepTurnPass | Plan::ReverseGroups | Plan::PassOnApproach => {
                return Err(INVALID.into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
