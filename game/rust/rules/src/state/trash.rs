//! A trash instruction survives a destination interrupt. Only the movement
//! decides whether the trash happened. Its optional journal link and the
//! physical copy's later location cannot answer that question.
use super::*;
use crate::corp_extra::batches::RezzedTrash;
use crate::effects::Task;

pub(super) enum TrashOutcome {
    Prevented,
    Trashed {
        movement: Option<EventRef>,
        reaction_depth: crate::resolution::Boundary,
    },
}

impl TrashOutcome {
    pub(super) fn receipt(self) -> Option<EventRef> {
        match self {
            Self::Prevented => None,
            Self::Trashed { movement, .. } => movement,
        }
    }
}

/// Corp installs rotate handles. Capture the original installation before
/// movement and keep the optional journal attribution separate.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Redirect {
    pub(super) source: Source,
    pub(super) origin: Option<Origin>,
}

/// The owner retains the original target separately from whichever
/// installation is deciding its destination. Losing a host can trash
/// several children without making their loss a Runner access trash.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrashDestination {
    source: Source,
    remaining: Vec<Source>,
    redirected: Vec<Redirect>,
    owner: Owner,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Owner {
    Card { uid: Uid, loss: Trash },
    Access { uid: Uid, reward: Option<Box<Task>> },
    Group { targets: Vec<Uid>, loss: Trash },
    Rezzed(RezzedTrash),
    Hosted { host: Uid },
}

impl TrashDestination {
    fn offer(g: &mut Game, mut offers: Vec<Source>, owner: Owner) -> Result<()> {
        offers.reverse();
        let source = offers.pop().ok_or("Missing interrupt source")?;
        Self {
            source,
            remaining: offers,
            redirected: Vec::new(),
            owner,
        }
        .ask(g)
    }

    fn ask(self, g: &mut Game) -> Result<()> {
        let source = self.source.uid;
        g.queue.push(Task::TrashDestination(Box::new(self)));
        // Preserve the saved event and signed answers. This is the
        // would-trash interrupt, before anything enters Archives.
        g.trigger(source, Event::TrashedRezzed)
    }

    pub(crate) fn receipts(&self) -> impl Iterator<Item = crate::Receipt> + '_ {
        self.redirected
            .iter()
            .filter_map(|r| Some(crate::Receipt::Invocation(r.origin?.invocation)))
    }

    pub(crate) fn redirect(&mut self, source: Uid, origin: Option<Origin>) -> Result<()> {
        if self.source.uid != source {
            return Err("Wrong trash interrupt");
        }
        self.redirected.push(Redirect {
            source: self.source,
            origin,
        });
        Ok(())
    }

    pub(crate) fn resume(mut self, g: &mut Game) -> Result<()> {
        if !g.installed().any(|p| Source::from(p) == self.source) {
            return Err("Missing interrupted installation");
        }
        if let Some(next) = self.remaining.pop() {
            self.source = next;
            return self.ask(g);
        }
        match self.owner {
            Owner::Card { uid, loss } => {
                g.move_trashed(loss, uid, None, &[], &self.redirected)?;
                Ok(())
            }
            Owner::Access { uid, reward } => {
                g.commit_access_trash(uid, reward.map(|t| *t), &self.redirected)
            }
            Owner::Group { targets, loss } => g
                .commit_installation_trash(loss, targets, &self.redirected)
                .map(drop),
            Owner::Rezzed(group) => g.commit_rezzed_trash(group, &self.redirected),
            Owner::Hosted { host } => g.trash_hosted_except(host, &[], &self.redirected),
        }
    }
}

impl Game {
    /// A non-trash departure moves the host first. Its children stay in
    /// the old storage until their replacement decisions have all returned.
    pub(super) fn resolving_host_loss(&self, host: Uid) -> bool {
        self.queue.iter().any(|task| {
            matches!(task, Task::TrashDestination(pending)
                if matches!(pending.owner, Owner::Hosted { host: id } if id == host))
        })
    }

    pub fn has_trash_destination(&self) -> bool {
        self.queue.iter().any(|task| {
            matches!(
                task,
                Task::TrashDestination(_) | Task::PlacePaidCorpInstall(_)
            )
        })
    }

    pub(super) fn trash_prevented(&self, actor: Option<Side>, uid: Uid) -> bool {
        self.piece(uid).is_some_and(|p| {
            self.fixed_installation(p) || (actor.is_some() && self.immune_to_trash(p))
        })
    }

    /// A simultaneous batch can name both an attachment and its host.
    /// Ask once for each eligible installation before any of them moves.
    fn destination_interrupts(&self, actor: Option<Side>, uid: Uid, offers: &mut Vec<Source>) {
        let Some(p) = self.piece(uid) else { return };
        if p.id.card().side != Side::Corp || self.trash_prevented(actor, uid) {
            return;
        }
        if p.rezzed
            && !p.created
            && self.matches_trigger(p, Event::TrashedRezzed)
            && !offers.contains(&Source::from(p))
        {
            offers.push(Source::from(p));
        }
        if matches!(p.id.card().kind, Kind::Asset | Kind::Upgrade) {
            for child in self.hosted_losses(uid) {
                self.destination_interrupts(None, child, offers);
            }
        }
    }

    pub(super) fn trash_card(
        &mut self,
        actor: Option<Side>,
        uid: Uid,
        reveal: bool,
        cause: TrashCause,
    ) -> Result<()> {
        let loss = Trash {
            actor,
            reveal,
            cause,
        };
        let mut offers = Vec::new();
        self.destination_interrupts(actor, uid, &mut offers);
        if !offers.is_empty() {
            return TrashDestination::offer(self, offers, Owner::Card { uid, loss });
        }
        self.move_trashed(loss, uid, None, &[], &[])?;
        Ok(())
    }

    pub(super) fn trash_installations(
        &mut self,
        actor: Side,
        targets: Vec<Uid>,
        reveal: bool,
        cause: TrashCause,
    ) -> Result<()> {
        let loss = Trash {
            actor: Some(actor),
            reveal,
            cause,
        };
        let offers = self.group_interrupts(actor, targets.iter().copied());
        if !offers.is_empty() {
            return TrashDestination::offer(self, offers, Owner::Group { loss, targets });
        }
        self.commit_installation_trash(loss, targets, &[]).map(drop)
    }

    fn group_interrupts(&self, actor: Side, targets: impl Iterator<Item = Uid>) -> Vec<Source> {
        let mut offers = Vec::new();
        for uid in targets {
            if self.trash_payment(Some(actor), uid).is_some() {
                self.destination_interrupts(Some(actor), uid, &mut offers);
            }
        }
        offers
    }

    pub(crate) fn trash_rezzed_group(&mut self, group: RezzedTrash) -> Result<()> {
        let offers = self.group_interrupts(Side::Corp, group.ids());
        if !offers.is_empty() {
            return TrashDestination::offer(self, offers, Owner::Rezzed(group));
        }
        self.commit_rezzed_trash(group, &[])
    }

    fn commit_rezzed_trash(&mut self, group: RezzedTrash, redirects: &[Redirect]) -> Result<()> {
        let depth = self.boundary();
        let loss = Trash {
            actor: Some(Side::Corp),
            reveal: false,
            cause: TrashCause::Direct,
        };
        let moved = self.commit_installation_trash(loss, group.ids().collect(), redirects)?;
        if self.is_finished() {
            return Ok(());
        }
        group.finish(self, &moved, depth)
    }

    /// A host may also leave without being trashed itself.
    pub(crate) fn trash_hosted(&mut self, host: Uid) -> Result<()> {
        let mut offers = Vec::new();
        for uid in self.hosted_losses(host) {
            self.destination_interrupts(None, uid, &mut offers);
        }
        if !offers.is_empty() {
            return TrashDestination::offer(self, offers, Owner::Hosted { host });
        }
        self.trash_hosted_except(host, &[], &[])
    }

    #[cfg(test)]
    pub(crate) fn trash_accessed(&mut self, uid: Uid) -> Result<()> {
        self.trash_accessed_with_reward(uid, None)
    }

    pub(crate) fn trash_accessed_with_reward(
        &mut self,
        uid: Uid,
        reward: Option<Task>,
    ) -> Result<()> {
        let mut offers = Vec::new();
        self.destination_interrupts(Some(Side::Runner), uid, &mut offers);
        if !offers.is_empty() {
            return TrashDestination::offer(
                self,
                offers,
                Owner::Access {
                    uid,
                    reward: reward.map(Box::new),
                },
            );
        }
        self.commit_access_trash(uid, reward, &[])
    }

    fn commit_access_trash(
        &mut self,
        uid: Uid,
        reward: Option<Task>,
        redirects: &[Redirect],
    ) -> Result<()> {
        let priced = self
            .piece(uid)
            .is_some_and(|p| p.id.card().trash.unwrap_or(0) > 0);
        let loss = Trash {
            actor: Some(Side::Runner),
            reveal: true,
            cause: TrashCause::Access,
        };
        let outcome = self.move_trashed(loss, uid, None, &[], redirects)?;
        let TrashOutcome::Trashed {
            movement,
            reaction_depth,
        } = outcome
        else {
            run::access_averted(self, uid);
            return Ok(());
        };
        run::access_trashed(self, uid);
        // Solving the objective closes the access and clears the stack.
        if self.is_finished() {
            return Ok(());
        }
        // Capture eligibility now. The tool follows ordinary trash reactions,
        // then the earned access observers resolve under the original trash.
        if let Some(reward) = reward {
            reaction_depth.defer(self, reward);
        }
        let pending = runner::access_trash(self, uid, priced);
        if !pending.is_empty() {
            self.during_event(movement, |g| {
                reaction_depth.defer(g, Task::RunnerTriggers(pending));
            });
        }
        Ok(())
    }
}
