//! Rig protection is offered before direct trash, never for a cost, a
//! replacement, damage, or the game trashing a card whose host disappeared.
use super::{Action, Choice, Game, INVALID, Modifier, Pending, Result, Side, Uid, ask, modifiers};
use crate::{InstallationId, Kind, Piece, PrintId, effects::Task, installation::CardBinding, pay};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Batch {
    actor: Side,
    /// Preserve the firing copy across prevention and suspended payments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    firing_ice: Option<Uid>,
    targets: Vec<CardBinding>,
    skipped: Vec<Declined>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    grip: Vec<Uid>,
    /// Only direct, unprevented rig trashes count. The selected list can
    /// shrink before the last prevention decision, including across saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payout: Option<TrashPayout>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Declined {
    Installation(InstallationId),
    // Earlier saves already declined every copy of the named print.
    Legacy(PrintId),
}

impl Declined {
    fn covers(&self, p: &Piece) -> bool {
        match *self {
            Self::Installation(id) => p.installation_id() == id,
            Self::Legacy(print) => p.id == print,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TrashPayout {
    source: Uid,
    per: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cost {
    Grip,
    SelfTrash,
    Hardware(i16),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Step {
    Protect,
    TrashFromGrip(Uid),
    Fund(Uid),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sources {
    batch: Batch,
    eligible: Vec<(InstallationId, Cost)>,
    resume: (crate::Phase, Side),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Offer {
    batch: Batch,
    source: CardBinding,
    pub cost: Cost,
    pub step: Step,
    resume: (crate::Phase, Side),
}

/// A modifier supplies both the eligible target and the price. Use this
/// same check when opening the interrupt and offering its legal targets.
fn protection(g: &Game, source: &Piece, target: &Piece, actor: Side) -> Option<Cost> {
    if !source.faceup || g.suppressed(source.uid) {
        return None;
    }
    let kind = target.id.card().kind;
    modifiers(source).iter().find_map(|m| match *m {
        Modifier::ProtectEquipment if matches!(kind, Kind::Hardware | Kind::Program) => {
            Some(Cost::SelfTrash)
        }
        Modifier::ProtectOtherResources if kind == Kind::Resource && target.uid != source.uid => {
            Some(Cost::SelfTrash)
        }
        Modifier::ProtectFromGrip
            if actor == Side::Corp && g.runner.hand.iter().any(|p| p.id.card().kind == kind) =>
        {
            Some(Cost::Grip)
        }
        Modifier::ProtectHardwareFor(price)
            if kind == Kind::Hardware
                && (source.uid != target.uid || pay::ability(g, source.uid) >= price) =>
        {
            Some(Cost::Hardware(price))
        }
        _ => None,
    })
}

impl Game {
    pub fn has_bound_protection(&self) -> bool {
        match &self.runner_pending {
            Some(Pending::ProtectWith(_)) => return true,
            Some(Pending::Protection(offer))
                if matches!(offer.source, CardBinding::Installed { .. }) || offer.batch.bound() =>
            {
                return true;
            }
            _ => {}
        }
        self.queue
            .iter()
            .any(|t| matches!(t, Task::ProtectRig(batch) if batch.bound()))
    }
}

/// Gather adjacent members of a direct trash batch, including targets
/// against which more than one protection source can be used.
pub(crate) fn intercept(g: &mut Game, actor: Side, uid: Uid, firing_ice: Option<Uid>) -> bool {
    let Some(target) = g.rig.iter().find(|p| p.uid == uid) else {
        return false;
    };
    if actor == Side::Corp && !g.resource_trashable(target) {
        return true;
    }
    if !g
        .rig
        .iter()
        .any(|p| protection(g, p, target, actor).is_some())
    {
        return false;
    }
    let target = CardBinding::from(target.installation_id());
    if let Some(Task::ProtectRig(batch)) = g.queue.last_mut()
        && batch.actor == actor
        && batch.firing_ice == firing_ice
        && batch.skipped.is_empty()
        && batch.payout.is_none()
    {
        if !batch.targets.contains(&target) {
            batch.targets.push(target);
        }
    } else {
        g.queue.push(Task::ProtectRig(Box::new(Batch {
            actor,
            firing_ice,
            targets: vec![target],
            grip: Vec::new(),
            payout: None,
            skipped: Vec::new(),
        })));
    }
    true
}

impl Batch {
    fn bound(&self) -> bool {
        self.targets
            .iter()
            .any(|t| matches!(t, CardBinding::Installed { .. }))
            || self
                .skipped
                .iter()
                .any(|s| matches!(s, Declined::Installation(_)))
    }

    pub(crate) fn selected(g: &Game, actor: Side, targets: Vec<Uid>) -> Self {
        Self {
            actor,
            firing_ice: None,
            targets: targets
                .into_iter()
                .filter_map(|uid| {
                    g.rig
                        .iter()
                        .find(|p| p.uid == uid)
                        .map(|p| p.installation_id().into())
                })
                .collect(),
            skipped: Vec::new(),
            grip: Vec::new(),
            payout: None,
        }
    }

    pub(crate) fn for_credits(
        g: &Game,
        actor: Side,
        targets: Vec<Uid>,
        source: Uid,
        per: i16,
    ) -> Self {
        Self {
            payout: Some(TrashPayout { source, per }),
            ..Self::selected(g, actor, targets)
        }
    }

    /// Snapshot both zones before protection. A protection cost can move
    /// one of these physical cards or draw a new card into the grip.
    pub(crate) fn select(
        g: &Game,
        actor: Side,
        grip: bool,
        installed: fn(PrintId) -> bool,
    ) -> Self {
        Self {
            actor,
            firing_ice: None,
            targets: g
                .rig
                .iter()
                .filter(|p| p.faceup && installed(p.id))
                .map(|p| p.installation_id().into())
                .collect(),
            skipped: Vec::new(),
            payout: None,
            grip: if grip {
                g.runner.hand.iter().map(|p| p.uid).collect()
            } else {
                Vec::new()
            },
        }
    }

    fn target<'a>(&self, g: &'a Game, uid: Uid) -> Option<&'a Piece> {
        self.targets.iter().find(|t| t.uid() == uid)?.in_rig(g)
    }

    fn eligible(&self, g: &Game) -> Vec<(InstallationId, Cost)> {
        let mut eligible: Vec<_> = g
            .rig
            .iter()
            .filter(|p| !self.skipped.iter().any(|s| s.covers(p)))
            .filter_map(|p| {
                let cost = self
                    .targets
                    .iter()
                    .find_map(|t| protection(g, p, t.in_rig(g)?, self.actor))?;
                Some((p.installation_id(), cost))
            })
            .collect();
        // The menu and any joint decline bind installations in the same
        // stable order even if the player rearranges the rig.
        eligible.sort_unstable_by_key(|(source, _)| source.uid);
        eligible
    }

    fn groups(&self, g: &Game, eligible: &[(InstallationId, Cost)]) -> Vec<Vec<Uid>> {
        // A suspended outer batch or a threat to the protector itself
        // can distinguish otherwise identical installations.
        if !g.group_sources(Side::Runner)
            || g.queue.iter().any(|t| matches!(t, Task::ProtectRig(_)))
        {
            return vec![];
        }
        g.groups(
            None,
            eligible.iter().map(|(source, cost)| {
                let threatened = self.targets.iter().any(|t| t.uid() == source.uid);
                (source.uid, (*cost, threatened.then_some(source.uid)))
            }),
        )
    }

    pub(crate) fn offer(mut self, g: &mut Game) -> Result<()> {
        self.targets.retain(|target| {
            target
                .in_rig(g)
                .is_some_and(|p| p.faceup && (self.actor != Side::Corp || g.resource_trashable(p)))
        });
        let eligible = self.eligible(g);
        match eligible.as_slice() {
            [] => self.finish(g),
            &[(source, cost)] => self.protect_with(g, source, cost),
            _ => {
                // Bind consent to the installations and prices, never their
                // order on the board. No target or payment has been chosen.
                let sources = Sources {
                    batch: self,
                    eligible,
                    resume: (g.phase, g.side),
                };
                ask(g, Pending::ProtectWith(Box::new(sources)))
            }
        }
    }

    fn protect_with(self, g: &mut Game, source: InstallationId, cost: Cost) -> Result<()> {
        let offer = Offer {
            source: source.into(),
            cost,
            batch: self,
            step: Step::Protect,
            resume: (g.phase, g.side),
        };
        ask(g, Pending::Protection(Box::new(offer)))
    }

    fn finish(self, g: &mut Game) -> Result<()> {
        let mut trashed = 0i16;
        for target in self.targets {
            if target.in_rig(g).is_some() {
                g.trash_after_protection(self.actor, target.uid(), true, self.firing_ice)?;
                trashed += 1;
            }
        }
        if let Some(payout) = self.payout {
            g.card_gain(
                payout.source,
                self.actor,
                payout.per.saturating_mul(trashed),
            )?;
        }
        if !self.grip.is_empty() {
            let hand: Vec<_> = g
                .runner
                .hand
                .extract_if(.., |p| self.grip.contains(&p.uid))
                .collect();
            g.runner_state.check_grip |= !hand.is_empty() && g.runner.hand.is_empty();
            g.trash_grip_batch(hand)?;
        }
        Ok(())
    }
}

impl Sources {
    pub fn single_target<'a>(&self, g: &'a Game) -> Option<&'a Piece> {
        let [target] = self.batch.targets.as_slice() else {
            return None;
        };
        target.in_rig(g)
    }

    pub(crate) fn groups(&self, g: &Game) -> Vec<Vec<Uid>> {
        self.batch.groups(g, &self.eligible)
    }

    pub(crate) fn automatic_source(&self, g: &Game, menu: &[Action]) -> Option<Choice> {
        let groups = g.interchangeable(Side::Runner, menu);
        let group = groups.first()?;
        (group.len() == self.eligible.len() && group.len() + 1 == menu.len())
            .then(|| Choice::Pick(group[0]))
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        out.extend(
            self.eligible.iter().filter_map(|(source, _)| {
                Some(Action::Runner(Choice::Pick(source.in_rig(g)?.uid)))
            }),
        );
        out.push(Action::Runner(Choice::Pass));
    }

    pub(super) fn apply(self, g: &mut Game, choice: &Choice) -> Result<()> {
        (g.phase, g.side) = self.resume;
        match choice {
            Choice::Pass => self.batch.finish(g),
            Choice::Pick(uid) => {
                let &(source, cost) = self
                    .eligible
                    .iter()
                    .find(|(p, _)| p.uid == *uid && p.in_rig(g).is_some())
                    .ok_or(INVALID)?;
                self.batch.protect_with(g, source, cost)
            }
            _ => Err(INVALID),
        }
    }
}

impl Offer {
    pub fn source(&self) -> Uid {
        self.source.uid()
    }

    pub fn has_alternative(&self, g: &Game) -> bool {
        self.batch
            .eligible(g)
            .iter()
            .any(|(id, _)| id.uid != self.source())
    }

    /// Only the target question can decline a group. Once payment starts
    /// the exact source and target own it, even if other copies remain.
    fn copies(&self, g: &Game) -> Option<(Vec<InstallationId>, bool)> {
        if !matches!(self.step, Step::Protect)
            || !matches!(self.source, CardBinding::Installed { .. })
            || !g.group_sources(Side::Runner)
        {
            return None;
        }
        let eligible = self.batch.eligible(g);
        let current = self.source.in_rig(g)?.installation_id();
        if eligible.len() < 2 || !eligible.contains(&(current, self.cost)) {
            return None;
        }
        let group = self
            .batch
            .groups(g, &eligible)
            .into_iter()
            .find(|ids| ids.contains(&current.uid))?;
        let all = group.len() == eligible.len();
        let others = eligible
            .into_iter()
            .filter_map(|(id, _)| (id != current && group.contains(&id.uid)).then_some(id))
            .collect();
        Some((others, all))
    }

    pub fn repeated(&self, g: &Game) -> Option<usize> {
        let (others, all) = self.copies(g)?;
        all.then_some(others.len() + 1)
    }

    pub(super) fn joint_decline(&self, g: &Game) -> Option<Choice> {
        let (others, _) = self.copies(g)?;
        Some(Choice::SkipProtectionCopies {
            source: self.source(),
            others,
        })
    }

    pub(crate) fn price(&self, _: &Game, action: &Action) -> Option<(Uid, i16)> {
        match (self.step, self.cost, action) {
            (Step::Fund(_), Cost::Hardware(n), Action::Runner(Choice::Amount(0))) => {
                Some((self.source(), n))
            }
            _ => None,
        }
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        let Some(source) = self.source.in_rig(g) else {
            return;
        };
        match self.step {
            Step::Protect => {
                for &target in &self.batch.targets {
                    if target.in_rig(g).is_some_and(|t| {
                        protection(g, source, t, self.batch.actor) == Some(self.cost)
                    }) {
                        out.push(Action::Runner(Choice::Pick(target.uid())));
                    }
                }
                out.push(Action::Runner(Choice::Pass));
            }
            Step::TrashFromGrip(uid) => {
                if let Some(t) = self.batch.target(g, uid) {
                    out.extend(
                        g.runner
                            .hand
                            .iter()
                            .filter(|p| p.id.card().kind == t.id.card().kind)
                            .map(|p| Action::Runner(Choice::Pick(p.uid))),
                    );
                }
            }
            Step::Fund(uid) => {
                out.push(Action::Runner(Choice::Amount(0)));
                if uid != self.source() {
                    out.push(Action::Runner(Choice::Amount(1)));
                }
            }
        }
    }

    pub(super) fn apply(mut self, g: &mut Game, choice: &Choice) -> Result<()> {
        if let Choice::SkipProtectionCopies { others, .. } = choice {
            if self.joint_decline(g).as_ref() != Some(choice) {
                return Err(INVALID);
            }
            self.batch
                .skipped
                .extend(others.iter().copied().map(Declined::Installation));
        }
        (g.phase, g.side) = self.resume;
        let source = self.source.in_rig(g).ok_or(INVALID)?;
        let (target, payment) = match (self.step, choice) {
            (Step::Protect, Choice::Pass | Choice::SkipProtectionCopies { .. }) => {
                self.batch
                    .skipped
                    .push(Declined::Installation(source.installation_id()));
                return self.batch.offer(g);
            }
            (Step::Protect, Choice::Pick(target))
                if self.batch.target(g, *target).is_some_and(|p| {
                    protection(g, source, p, self.batch.actor) == Some(self.cost)
                }) =>
            {
                match self.cost {
                    Cost::Grip => self.step = Step::TrashFromGrip(*target),
                    Cost::Hardware(n) if pay::ability(g, self.source()) >= n => {
                        self.step = Step::Fund(*target)
                    }
                    _ => {
                        let uid = self.source();
                        return self.pay(g, *target, Some(uid));
                    }
                }
                return ask(g, Pending::Protection(Box::new(self)));
            }
            (Step::TrashFromGrip(target), Choice::Pick(uid))
                if g.runner.hand.iter().any(|p| {
                    p.uid == *uid
                        && self
                            .batch
                            .target(g, target)
                            .is_some_and(|q| p.id.card().kind == q.id.card().kind)
                }) =>
            {
                (target, Some(*uid))
            }
            (Step::Fund(target), Choice::Amount(0)) => (target, None),
            (Step::Fund(target), Choice::Amount(1)) if target != self.source() => {
                (target, Some(self.source()))
            }
            _ => return Err(INVALID),
        };
        self.pay(g, target, payment)
    }

    fn pay(mut self, g: &mut Game, target: Uid, trashed: Option<Uid>) -> Result<()> {
        let source = self.source();
        self.batch.target(g, target).ok_or(INVALID)?;
        self.batch
            .targets
            .retain(|t| t.uid() != target && Some(t.uid()) != trashed);
        if !self.batch.targets.is_empty() || !self.batch.grip.is_empty() {
            self.batch.skipped.clear();
            g.queue.push(Task::ProtectRig(Box::new(self.batch)));
        }
        g.start_card(source);
        match (self.cost, trashed) {
            (Cost::Grip, Some(uid)) => g.trash_as_cost(uid),
            (Cost::SelfTrash | Cost::Hardware(_), Some(_)) => g.trash_for_ability(source),
            (Cost::Hardware(n), None) => pay::ability_pay(g, source, n),
            _ => Err(INVALID),
        }
    }
}
