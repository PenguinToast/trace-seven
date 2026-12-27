//! Rig protection is offered before direct trash, never for a cost, a
//! replacement, damage, or the game trashing a card whose host disappeared.
use super::{Action, Choice, Game, INVALID, Modifier, Pending, Result, Side, Uid, ask, modifiers};
use crate::{Kind, Piece, PrintId, effects::Task, pay};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Batch {
    actor: Side,
    /// Preserve the firing copy across prevention and suspended payments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    firing_ice: Option<Uid>,
    targets: Vec<Uid>,
    skipped: Vec<PrintId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    grip: Vec<Uid>,
    /// Only direct, unprevented rig trashes count. The selected list can
    /// shrink before the last prevention decision, including across saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payout: Option<TrashPayout>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TrashPayout {
    source: Uid,
    per: i16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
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
pub struct Offer {
    batch: Batch,
    pub source: Uid,
    pub cost: Cost,
    pub step: Step,
    resume: (crate::Phase, Side),
}

fn protection(p: &Piece) -> Option<Cost> {
    modifiers(p).iter().find_map(|m| match *m {
        Modifier::ProtectEquipment | Modifier::ProtectOtherResources => Some(Cost::SelfTrash),
        Modifier::ProtectHardwareFor(n) => Some(Cost::Hardware(n)),
        Modifier::ProtectFromGrip => Some(Cost::Grip),
        _ => None,
    })
}

fn can_protect(g: &Game, source: &Piece, target: &Piece, actor: Side) -> bool {
    let kind = target.id.card().kind;
    modifiers(source).iter().any(|m| match *m {
        Modifier::ProtectEquipment => matches!(kind, Kind::Hardware | Kind::Program),
        Modifier::ProtectOtherResources => kind == Kind::Resource && target.uid != source.uid,
        Modifier::ProtectFromGrip => {
            actor == Side::Corp && g.runner.hand.iter().any(|p| p.id.card().kind == kind)
        }
        Modifier::ProtectHardwareFor(price) => {
            kind == Kind::Hardware
                && (source.uid != target.uid || pay::ability(g, source.uid) >= price)
        }
        _ => false,
    })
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
        .any(|p| p.faceup && !g.suppressed(p.uid) && can_protect(g, p, target, actor))
    {
        return false;
    }
    if let Some(Task::ProtectRig(batch)) = g.queue.last_mut()
        && batch.actor == actor
        && batch.firing_ice == firing_ice
        && batch.skipped.is_empty()
        && batch.payout.is_none()
    {
        if !batch.targets.contains(&uid) {
            batch.targets.push(uid);
        }
    } else {
        g.queue.push(Task::ProtectRig(Box::new(Batch {
            actor,
            firing_ice,
            targets: vec![uid],
            grip: Vec::new(),
            payout: None,
            skipped: Vec::new(),
        })));
    }
    true
}

impl Batch {
    pub(crate) fn selected(actor: Side, targets: Vec<Uid>) -> Self {
        Self {
            actor,
            firing_ice: None,
            targets,
            skipped: Vec::new(),
            grip: Vec::new(),
            payout: None,
        }
    }

    pub(crate) fn for_credits(actor: Side, targets: Vec<Uid>, source: Uid, per: i16) -> Self {
        Self {
            payout: Some(TrashPayout { source, per }),
            ..Self::selected(actor, targets)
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
                .map(|p| p.uid)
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
    pub(crate) fn offer(mut self, g: &mut Game) -> Result<()> {
        self.targets.retain(|uid| {
            g.rig.iter().any(|p| {
                p.uid == *uid && p.faceup && (self.actor != Side::Corp || g.resource_trashable(p))
            })
        });
        for p in &g.rig {
            if !p.faceup || self.skipped.contains(&p.id) || g.suppressed(p.uid) {
                continue;
            }
            if let Some(cost) = protection(p)
                && self
                    .targets
                    .iter()
                    .any(|&t| g.piece(t).is_some_and(|q| can_protect(g, p, q, self.actor)))
            {
                let offer = Offer {
                    source: p.uid,
                    cost,
                    batch: self,
                    step: Step::Protect,
                    resume: (g.phase, g.side),
                };
                return ask(g, Pending::Protection(Box::new(offer)));
            }
        }
        let mut trashed = 0i16;
        for uid in self.targets {
            if g.rig.iter().any(|p| p.uid == uid) {
                g.trash_after_protection(self.actor, uid, true, self.firing_ice)?;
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

impl Offer {
    pub(crate) fn price(&self, _: &Game, action: &Action) -> Option<(Uid, i16)> {
        match (self.step, self.cost, action) {
            (Step::Fund(_), Cost::Hardware(n), Action::Runner(Choice::Amount(0))) => {
                Some((self.source, n))
            }
            _ => None,
        }
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        let Some(source) = g.piece(self.source) else {
            return;
        };
        match self.step {
            Step::Protect => {
                for &uid in &self.batch.targets {
                    if g.piece(uid)
                        .is_some_and(|t| can_protect(g, source, t, self.batch.actor))
                    {
                        out.push(Action::Runner(Choice::Pick(uid)));
                    }
                }
                out.push(Action::Runner(Choice::Pass));
            }
            Step::TrashFromGrip(uid) => {
                if let Some(t) = g.piece(uid) {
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
                if uid != self.source {
                    out.push(Action::Runner(Choice::Amount(1)));
                }
            }
        }
    }

    pub(super) fn apply(mut self, g: &mut Game, choice: &Choice) -> Result<()> {
        (g.phase, g.side) = self.resume;
        let (target, payment) = match (self.step, choice) {
            (Step::Protect, Choice::Pass) => {
                self.batch
                    .skipped
                    .push(g.piece(self.source).ok_or(INVALID)?.id);
                return self.batch.offer(g);
            }
            (Step::Protect, Choice::Pick(target)) if self.batch.targets.contains(target) => {
                match self.cost {
                    Cost::Grip => self.step = Step::TrashFromGrip(*target),
                    Cost::Hardware(n) if pay::ability(g, self.source) >= n => {
                        self.step = Step::Fund(*target)
                    }
                    _ => {
                        let uid = self.source;
                        return self.pay(g, *target, Some(uid));
                    }
                }
                return ask(g, Pending::Protection(Box::new(self)));
            }
            (Step::TrashFromGrip(target), Choice::Pick(uid))
                if g.runner.hand.iter().any(|p| {
                    p.uid == *uid
                        && g.piece(target)
                            .is_some_and(|q| p.id.card().kind == q.id.card().kind)
                }) =>
            {
                (target, Some(*uid))
            }
            (Step::Fund(target), Choice::Amount(0)) => (target, None),
            (Step::Fund(target), Choice::Amount(1)) if target != self.source => {
                (target, Some(self.source))
            }
            _ => return Err(INVALID),
        };
        self.pay(g, target, payment)
    }

    fn pay(mut self, g: &mut Game, target: Uid, trashed: Option<Uid>) -> Result<()> {
        self.batch
            .targets
            .retain(|&t| t != target && Some(t) != trashed);
        if !self.batch.targets.is_empty() || !self.batch.grip.is_empty() {
            self.batch.skipped.clear();
            g.queue.push(Task::ProtectRig(Box::new(self.batch)));
        }
        g.start_card(self.source);
        match (self.cost, trashed) {
            (Cost::Grip, Some(uid)) => g.trash_as_cost(uid),
            (Cost::SelfTrash | Cost::Hardware(_), Some(_)) => g.trash_for_ability(self.source),
            (Cost::Hardware(n), None) => pay::ability_pay(g, self.source, n),
            _ => Err(INVALID),
        }
    }
}
