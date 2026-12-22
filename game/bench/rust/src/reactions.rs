//! Matched manual reaction windows (engine/reactions.ts). Match all
//! occurrences of an instruction in order before starting to resolve any.
//! Only the top window can ask for an order. A selected effect owns control
//! until it calls resume, possibly after nested decisions or child windows.
use crate::catalog::{Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase, TriggerSubject};
use crate::rig::RigTarget;
use crate::servers::Site;
use std::num::NonZeroU32;

#[cfg(feature = "listener-audit")]
mod audit;
pub(crate) mod hq;
mod registry;
pub(crate) mod score;
pub(crate) mod steal;
pub(crate) use registry::{
    AccessCount, AccessListener, AccessTrash, ActionEnd, ActionListener, ApproachIce,
    ApproachServer, ArchivesFlipped, BeforeApproach, BeforeArchivesAccess, BeforeDamage,
    BeforeDraw, BeforeEncounter, Breach, BreakListener, Bypass, DamageListener, EncounterEnd,
    EncounterListener, Fire, FullBreak, IceBreakClick, Install, InstallZone, PassIce, Play, Played,
    Purge, RemoveTag, ReplaceBreach, Rez, RezSource, RunEnd, RunStart, ScoreListener, StartSource,
    Steal, Success, SuccessSource, Tag, Trash, TurnEnd, TurnStart, on_install, on_rez, success_at,
    triggers, turn_start_at, validate_sources,
};
#[cfg(test)]
mod tests;

/// Persistent text applies only to the events declared by that print.
/// The index tracks the snapshot even after its Archives path is lost.
pub(crate) fn persistent_sources<'a>(
    run: &'a crate::run::Run,
    event: &'static str,
) -> impl Iterator<Item = (&'static str, Source)> + 'a {
    run.persistent
        .iter()
        .enumerate()
        .filter_map(move |(i, grid)| {
            let id = grid.copy.id;
            registry::ability(id, event)?
                .persistent
                .then(|| (grid.server, Source::persistent(i, id)))
        })
}

/// Shared by the private tape writer and its oracle parser.
pub(crate) fn listener_event(event: &str) -> bool {
    matches!(
        event,
        "beforeApproach"
            | "advance"
            | "agendaOpCredit"
            | "badPub"
            | "beforeScore"
            | "beforeTrace"
            | "derez"
            | "discard"
            | "forfeit"
            | "moveGrid"
            | "powerAdded"
            | "spendInstalled"
            | "spendOutside"
            | "unblanked"
            | "usedHardware"
            | "wouldEndRun"
            | "beforeDraw"
            | "beforeEncounter"
            | "bypass"
            | "runEnd"
            | "runStart"
            | "passIce"
            | "install"
            | "rez"
            | "steal"
            | "score"
            | "access"
            | "accessCount"
            | "accessTrash"
            | "archivesFlipped"
            | "beforeArchivesAccess"
            | "breach"
            | "replaceBreach"
            | "success"
            | "action"
            | "play"
            | "played"
            | "trash"
            | "actionEnd"
            | "damage"
            | "tag"
            | "removeTag"
            | "purge"
            | "encounter"
            | "break"
            | "fullBreak"
            | "iceBreakClick"
            | "fire"
            | "approachIce"
            | "approachServer"
            | "encounterEnd"
            | "turnStart"
            | "turnEnd"
    )
}

/// A single listener that starts immediately after it matches, with no
/// intervening effect or priority decision. Multiple matches must go
/// through Window so their order and any invalidation stay observable.
#[inline]
pub(crate) fn immediate(g: &mut Game, event: &'static str, id: CardId) {
    #[cfg(feature = "listener-audit")]
    if let Some(tape) = &mut g.listener_tape {
        assert!(
            listener_event(event) && registry::ability(id, event).is_some_and(|a| !a.intrinsic)
        );
        let name = &card(id).id;
        tape.push("match".into());
        tape.push(format!("{event}:{name}"));
        tape.push(format!("fire:{event}:{name}"));
    }
    #[cfg(not(feature = "listener-audit"))]
    let _ = (g, event, id);
}

type Result<T = ()> = std::result::Result<T, &'static str>;
pub(crate) type Handler = fn(&mut Game, Action) -> Result;
type Finish = fn(&mut Game) -> Result;
type TrashFinish = fn(&mut Game, CardId, bool) -> Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Identity,
    Rig(RigTarget),
    Board {
        site: Site,
        instance: u32,
        // Only an ability matched on an active card requires it to stay
        // active. An intrinsic install can belong to a facedown agenda.
        epoch: Option<u32>,
    },
    // The old server still restricts a trash install after its root leaves.
    Archives(usize, Option<&'static str>),
    // A root matched while active and witnessed its own removal. Its
    // Archives slot is now a path to that copy, not a discard trigger.
    RemovedRoot(usize),
    Heap(usize),
    // A delayed effect survives losing the zone path to its source.
    DelayedHeap(Option<usize>),
    Retained,
    Persistent(usize),
    CorpScore(usize),
    DelayedDerez(usize),
    RunnerScore(usize),
    // Intrinsics matched outside the active board follow a returned card.
    RetainedScore(usize),
    Hq(usize),
    Event,
    Lockdown,
}

/// Referee-only reference. A public menu receives the current slot, never
/// the instance number or the opposing player's pending matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Source {
    id: CardId,
    origin: Origin,
}

impl Source {
    pub(crate) fn delayed_heap(id: CardId, slot: Option<usize>) -> Self {
        Self {
            id,
            origin: Origin::DelayedHeap(slot),
        }
    }
    pub(crate) fn retained(id: CardId) -> Self {
        Self {
            id,
            origin: Origin::Retained,
        }
    }

    pub(crate) fn heap(g: &Game, slot: usize) -> Result<Self> {
        Ok(Self {
            id: *g.discard[1].get(slot).ok_or("Missing heap source")?,
            origin: Origin::Heap(slot),
        })
    }

    pub(crate) fn identity(g: &Game, side: Side) -> Self {
        Self {
            id: g.identities[side as usize],
            origin: Origin::Identity,
        }
    }

    // An identity blank at the occurrence never joins the matched queue.
    // Checking liveness at resolution still handles later text loss.
    pub(crate) fn active_identity(g: &Game, side: Side) -> Option<Self> {
        (!crate::identity::text(g, side).is_empty()).then(|| Self::identity(g, side))
    }

    pub(crate) fn rig(g: &Game, slot: usize) -> Result<Self> {
        let p = g.rig.pieces.get(slot).ok_or("Missing rig source")?;
        Ok(Self {
            id: p.id,
            origin: Origin::Rig(p.target()),
        })
    }

    pub(crate) fn installed(g: &Game, site: Site) -> Result<Self> {
        Self::board(g, site, true)
    }

    pub(crate) fn entering(g: &Game, site: Site) -> Result<Self> {
        Self::board(g, site, false)
    }

    fn board(g: &Game, site: Site, requires_active: bool) -> Result<Self> {
        let p = g.servers.get(site).ok_or("Missing installed source")?;
        Ok(Self {
            id: p.id,
            origin: Origin::Board {
                site,
                instance: p.instance,
                epoch: requires_active.then(|| p.derez_epoch()),
            },
        })
    }

    pub(crate) fn event(g: &Game) -> Result<Self> {
        let id = g.resolving.ok_or("Missing run event")?;
        Ok(Self {
            id,
            origin: Origin::Event,
        })
    }

    pub(crate) fn lockdown(id: CardId) -> Self {
        Self {
            id,
            origin: Origin::Lockdown,
        }
    }

    pub(crate) fn delayed_derez(id: CardId, index: usize) -> Self {
        Self {
            id,
            origin: Origin::DelayedDerez(index),
        }
    }

    pub(crate) fn corp_score(g: &Game, slot: usize) -> Result<Self> {
        let id = *g.scored[0].get(slot).ok_or("Missing scored agenda")?;
        Ok(Self {
            id,
            origin: Origin::CorpScore(slot),
        })
    }

    pub(crate) fn runner_score(g: &Game, slot: usize, requires_active: bool) -> Result<Self> {
        let id = *g.scored[1].get(slot).ok_or("Missing stolen agenda")?;
        let origin = if requires_active {
            Origin::RunnerScore(slot)
        } else {
            Origin::RetainedScore(slot)
        };
        Ok(Self { id, origin })
    }

    pub(crate) fn persistent(index: usize, id: CardId) -> Self {
        Self {
            id,
            origin: Origin::Persistent(index),
        }
    }

    pub(crate) fn archive(g: &Game, slot: usize) -> Result<Self> {
        Self::from_archive(g, slot, None)
    }

    pub(crate) fn from_archive(
        g: &Game,
        slot: usize,
        server: Option<&'static str>,
    ) -> Result<Self> {
        let id = *g.discard[0].get(slot).ok_or("Missing Archives source")?;
        Ok(Self {
            id,
            origin: Origin::Archives(slot, server),
        })
    }

    pub(crate) fn removed_root(g: &Game, id: CardId) -> Result<Self> {
        let slot = g.discard[0]
            .len()
            .checked_sub(1)
            .ok_or("Missing trash receipt")?;
        if g.discard[0][slot] != id {
            return Err("Wrong removed root");
        }
        Ok(Self {
            id,
            origin: Origin::RemovedRoot(slot),
        })
    }

    // CR 9.6.10. Check whether the original physical source still applies.
    // Never rematch the ability's condition or admit a newly installed copy.
    pub(crate) fn resolve(self, g: &Game) -> Option<Action> {
        let mut a = Action {
            kind: "choice",
            id: Some(self.id),
            ..Action::default()
        };
        match self.origin {
            Origin::Identity => {
                if crate::identity::text(g, card(self.id).side) != card(self.id).id {
                    return None;
                }
            }
            Origin::Rig(target) => {
                let i = target.slot(g)?;
                if g.rig.pieces[i].id != self.id || crate::rig::muted(g, i) {
                    return None;
                }
                a.rig = Some(i);
            }
            Origin::Board {
                site,
                instance,
                epoch,
            } => {
                let same =
                    |p: &crate::servers::Installed| p.instance == instance && p.id == self.id;
                let site = if g.servers.get(site).is_some_and(same) {
                    site
                } else {
                    g.servers.iter().find_map(|s| {
                        let row = if site.1 { &s.ice } else { &s.root };
                        row.iter().position(same).map(|i| (s.id, site.1, i))
                    })?
                };
                let p = g.servers.get(site)?;
                if let Some(epoch) = epoch
                    && (!p.active_text()
                        || p.derez_epoch() != epoch
                        || site.1 && crate::rig::hosts::suppressed(g, site)
                        || !site.1 && crate::rig::fire::blank(g, site.0))
                {
                    return None;
                }
                a.site = Some(site);
            }
            Origin::RunnerScore(i) | Origin::RetainedScore(i) => {
                if g.scored[1].get(i) != Some(&self.id) {
                    return None;
                }
                a.runner_score = Some(i);
            }
            Origin::Hq(i) => {
                if g.deal.corp.hand.get(i) != Some(&self.id) {
                    return None;
                }
                a.hand = Some(i);
            }
            Origin::CorpScore(i) => {
                if g.scored[0].get(i) != Some(&self.id) {
                    return None;
                }
                a.corp_score = Some(i);
            }
            Origin::DelayedDerez(index) => {
                use crate::corp::agendas::AgendaPath;
                let effect = g.identity.agendas.lab_end.get(index)?;
                match effect.path {
                    AgendaPath::Score(i) => {
                        if g.scored[0].get(i) != Some(&self.id) {
                            return None;
                        }
                        a.corp_score = Some(i);
                    }
                    AgendaPath::Other(i) => {
                        if crate::run::other_cards(g, Side::Corp).nth(i) != Some(self.id) {
                            return None;
                        }
                        a.corp_other = Some(i);
                    }
                }
            }
            Origin::Event => {
                if g.resolving != Some(self.id) {
                    return None;
                }
                a.other = Some(crate::run::event_slot(g));
            }
            Origin::Lockdown => {
                if g.delayed.lockdown != Some(self.id) {
                    return None;
                }
                let removed = &g.servers.removed;
                let slot = g.delayed.lockdown_slot.unwrap_or(removed.len());
                a.corp_other = Some(
                    removed
                        .get(..slot)?
                        .iter()
                        .filter(|&&id| card(id).side == Side::Corp)
                        .count(),
                );
            }
            Origin::DelayedHeap(slot) => {
                a.heap = slot.filter(|&i| g.discard[1].get(i) == Some(&self.id));
            }
            Origin::Retained => {}
            Origin::Persistent(index) => {
                let grid = g.run.as_ref()?.persistent.get(index)?;
                // The matched source is the pre-trash snapshot. Its Archives
                // path disappears when the physical card moves to HQ.
                a.archives = grid.archive;
            }
            Origin::Heap(i) => {
                if g.discard[1].get(i) != Some(&self.id) {
                    return None;
                }
                a.heap = Some(i);
            }
            Origin::Archives(i, _) | Origin::RemovedRoot(i) => {
                if g.discard[0].get(i) != Some(&self.id) {
                    return None;
                }
                a.archives = Some(i);
            }
        }
        Some(a)
    }
}

/// Unlike a listener, an occurrence target need not stay active. Track
/// the installation across movement and derez, but never a replacement.
pub(crate) fn installed_site(g: &Game, instance: NonZeroU32) -> Option<Site> {
    g.servers.iter().find_map(|s| {
        [(true, &s.ice), (false, &s.root)]
            .into_iter()
            .find_map(|(ice, row)| {
                row.iter()
                    .position(|p| p.instance == instance.get())
                    .map(|i| (s.id, ice, i))
            })
    })
}

#[derive(Clone, Copy, Debug)]
enum Subject {
    Label(TriggerSubject),
    // A grouped occurrence can be published after uniqueness moved
    // the target to Archives. Keep the private installation identity
    // separate from its current public label.
    Installed {
        instance: NonZeroU32,
        archive: Option<usize>,
    },
}

impl Subject {
    fn public(self, g: &Game) -> Option<TriggerSubject> {
        match self {
            Self::Label(label) => Some(label),
            Self::Installed {
                archive: Some(slot),
                ..
            } => (g.archives_public.get(slot) == Some(&true))
                .then_some(TriggerSubject::Archive(slot)),
            Self::Installed { instance, .. } => {
                let site = installed_site(g, instance)?;
                let p = g.servers.get(site)?;
                (p.rezzed || p.faceup()).then_some(TriggerSubject::Server(site))
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    source: Source,
    event: &'static str,
    subject: Option<Subject>,
    run: Handler,
}

impl Pending {
    fn option(self, g: &Game, siblings: &[Pending], index: usize) -> Option<Action> {
        let mut a = Action {
            purpose: Some("order"),
            trigger: Some(self.event),
            ..self.source.resolve(g)?
        };
        // Match explainOrder in engine/reactions.ts. The last occurrence
        // still owns its target even though no label is needed on the menu.
        if let Some(subject) = self.subject
            && siblings.len() > 1
            && siblings
                .iter()
                .enumerate()
                .any(|(i, p)| i != index && p.source == self.source)
        {
            a.trigger_subject = subject.public(g);
            if matches!(subject, Subject::Installed { .. }) {
                // Like the engine's private choiceValue, disambiguate
                // otherwise identical options (e.g. two derezzed targets).
                // stack_slot is an unencoded private selection index. Only
                // an ordinal among identical choices goes here, never an ID.
                let mut ordinal = 0;
                for (i, p) in siblings.iter().enumerate() {
                    if i != index
                        && p.source == self.source
                        && p.event == self.event
                        && p.subject.and_then(|s| s.public(g)) == a.trigger_subject
                    {
                        ordinal += usize::from(i < index);
                        a.stack_slot = Some(ordinal);
                    }
                }
            }
        }
        Some(a)
    }
}

/// Data captured at the transfer, before any earlier ability can change a
/// target. Parent priority is independent of how many prompts a child takes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Score {
    pub id: CardId,
    pub parent: Phase,
    pub advanced: u8,
}

#[derive(Clone, Copy, Debug)]
enum NestedFinish {
    Plain(Finish),
    Installed(Source, fn(&mut Game, Site) -> Result),
}

#[derive(Clone, Copy, Debug)]
enum Continuation {
    Score {
        award: Score,
        finish: Finish,
    },
    Return(Finish),
    Forfeit(crate::corp::AfterForfeit),
    Activation(crate::rig::credits::Activation),
    EffectRez(crate::effects::rez::Pending),
    Install(crate::servers::AfterInstall),
    Ob(crate::identity::ob::Offer),
    ObTrash(crate::identity::ob::Offer),
    Restore {
        parent: Phase,
        side: Side,
        finish: NestedFinish,
    },
    Steal {
        recovered: bool,
        finish: Finish,
    },
    AccessTrash {
        id: CardId,
        draw: bool,
        finish: TrashFinish,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct Window {
    event: &'static str,
    phase: Phase,
    after: Continuation,
    interrupted: Option<(Phase, Side)>,
    pending: Vec<Pending>,
}

impl Window {
    pub(crate) fn new(event: &'static str, phase: Phase, finish: Finish) -> Self {
        Self {
            event,
            phase,
            after: Continuation::Return(finish),
            interrupted: None,
            pending: Vec::new(),
        }
    }

    /// These abilities run at an existing priority window. A child prompt
    /// suspends the frame until that timing point returns.
    pub(crate) fn interrupt(g: &Game, event: &'static str, phase: Phase, finish: Finish) -> Self {
        Self {
            interrupted: Some((g.phase, g.side)),
            ..Self::new(event, phase, finish)
        }
    }

    pub(crate) fn install(after: crate::servers::AfterInstall) -> Self {
        Self {
            event: "install",
            phase: Phase::RootChoice,
            after: Continuation::Install(after),
            interrupted: None,
            pending: Vec::new(),
        }
    }

    pub(crate) fn ob_trash(offer: crate::identity::ob::Offer) -> Self {
        Self {
            event: "trash",
            phase: Phase::Identity,
            after: Continuation::ObTrash(offer),
            interrupted: None,
            pending: Vec::new(),
        }
    }

    pub(crate) fn effect_rez(g: &Game, effect: crate::effects::rez::Pending) -> Self {
        Self {
            event: "rez",
            phase: Phase::RootChoice,
            after: Continuation::EffectRez(effect),
            interrupted: Some((g.phase, g.side)),
            pending: Vec::new(),
        }
    }

    pub(crate) fn ob_rez(g: &Game, offer: crate::identity::ob::Offer) -> Self {
        Self {
            event: "rez",
            phase: Phase::RootChoice,
            after: Continuation::Ob(offer),
            interrupted: Some((g.phase, g.side)),
            pending: Vec::new(),
        }
    }

    /// A child instruction whose handlers explicitly resume the frame.
    /// Restore the caller once, after the last owner has finished, even
    /// when the last prompt was answered by the other player.
    pub(crate) fn nested(g: &Game, event: &'static str, phase: Phase, finish: Finish) -> Self {
        Self::restoring(g, event, phase, NestedFinish::Plain(finish))
    }

    /// The caller must continue on the same physical card after a child
    /// occurrence. The continuation's target can still be facedown and is
    /// never included in the order menu or the child's public subject.
    pub(crate) fn nested_on(
        g: &Game,
        event: &'static str,
        phase: Phase,
        target: Site,
        finish: fn(&mut Game, Site) -> Result,
    ) -> Result<Self> {
        let target = Source::entering(g, target)?;
        Ok(Self::restoring(
            g,
            event,
            phase,
            NestedFinish::Installed(target, finish),
        ))
    }

    fn restoring(g: &Game, event: &'static str, phase: Phase, finish: NestedFinish) -> Self {
        Self {
            event,
            phase,
            after: Continuation::Restore {
                parent: g.phase,
                side: g.side,
                finish,
            },
            interrupted: None,
            pending: Vec::new(),
        }
    }

    pub(crate) fn score(award: Score, finish: Finish) -> Self {
        Self {
            after: Continuation::Score { award, finish },
            ..Self::new("score", Phase::Trigger, finish)
        }
    }

    pub(crate) fn forfeit(phase: Phase, after: crate::corp::AfterForfeit) -> Self {
        Self {
            event: "forfeit",
            phase,
            after: Continuation::Forfeit(after),
            interrupted: None,
            pending: Vec::new(),
        }
    }

    pub(crate) fn activation(paid: crate::rig::credits::Activation) -> Self {
        Self {
            event: "payment",
            phase: Phase::Effect,
            after: Continuation::Activation(paid),
            interrupted: None,
            pending: Vec::new(),
        }
    }

    pub(crate) fn steal(finish: Finish) -> Self {
        Self {
            after: Continuation::Steal {
                recovered: false,
                finish,
            },
            ..Self::new("steal", Phase::Trigger, finish)
        }
    }

    pub(crate) fn trash(phase: Phase, id: CardId, draw: bool, finish: TrashFinish) -> Self {
        Self {
            event: "trash",
            phase,
            interrupted: None,
            after: Continuation::AccessTrash { id, draw, finish },
            pending: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, source: Source, event: &'static str, run: Handler) {
        self.push_for(source, event, None, run);
    }

    pub(crate) fn push_for(
        &mut self,
        source: Source,
        event: &'static str,
        subject: Option<TriggerSubject>,
        run: Handler,
    ) {
        self.pending.push(Pending {
            source,
            event,
            subject: subject.map(Subject::Label),
            run,
        });
    }

    /// Capture the target while matching, separately from the listener.
    /// Live server installations are numbered from one.
    pub(crate) fn push_installed(
        &mut self,
        g: &Game,
        source: Source,
        event: &'static str,
        target: Site,
        run: Handler,
    ) -> Result {
        let instance = g
            .servers
            .get(target)
            .and_then(|p| NonZeroU32::new(p.instance))
            .ok_or("Missing installed reaction target")?;
        self.push_installation(source, event, instance, None, run);
        Ok(())
    }

    pub(crate) fn push_installation(
        &mut self,
        source: Source,
        event: &'static str,
        instance: NonZeroU32,
        archive: Option<usize>,
        run: Handler,
    ) {
        self.pending.push(Pending {
            source,
            event,
            subject: Some(Subject::Installed { instance, archive }),
            run,
        });
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    // Check the complete group before the first player acts, including
    // singletons, the hidden opposing queue and effects that will fizzle.
    // The instruction name can differ from a receipt (e.g. fullBreak).
    fn prepare(&mut self) -> Result {
        let mut i = 0;
        while i < self.pending.len() {
            let p = &self.pending[i];
            let key = registry::ability(p.source.id, p.event)
                .ok_or("Missing printed reaction for queued event")?;
            match p.source.origin {
                Origin::Persistent(_) if !key.persistent => {
                    return Err("Listener cannot persist for this event");
                }
                Origin::RemovedRoot(_) if p.event != "trash" || key.intrinsic => {
                    return Err("Expected listener on its own trash");
                }
                Origin::Heap(_) | Origin::Archives(..) if !key.intrinsic && !key.discard => {
                    return Err("Listener cannot match from discard for this event");
                }
                _ => {}
            }
            // One or more trash targets match only the first receipt
            // for this physical source. Identical copies remain distinct.
            if key.once_per_trash
                && self.pending[..i]
                    .iter()
                    .any(|other| other.source == p.source && other.event == p.event)
            {
                self.pending.remove(i);
            } else {
                i += 1;
            }
        }
        Ok(())
    }

    pub(crate) fn start(self, g: &mut Game) -> Result {
        let frame = self.matched(g)?;
        let depth = g.reactions.0.len();
        dispatch(g, frame)?;
        unwind(g, depth)
    }

    // Mandatory removals and the resulting MU check happen after matching,
    // before either player can order or resolve the matched listeners.
    pub(crate) fn wait_for_removals(self, g: &mut Game) -> Result {
        let mut frame = self.matched(g)?;
        frame.state = FrameState::WaitingForRemovals;
        g.reactions.0.push(frame);
        Ok(())
    }

    fn matched(mut self, g: &mut Game) -> Result<Frame> {
        crate::encounter::refresh_rows(g)?;
        if ordering(g) {
            return Err("Unanswered reaction order");
        }
        self.prepare()?;
        #[cfg(feature = "listener-audit")]
        if let Some(tape) = &mut g.listener_tape {
            audit::matched(tape, &self.pending);
        }
        Ok(Frame {
            encounter: if self.event == "encounter" {
                Some(
                    g.run
                        .as_ref()
                        .and_then(|r| r.encounter.as_ref())
                        .ok_or("Missing encounter window")?
                        .instance,
                )
            } else {
                None
            },
            window: self,
            first: g.active,
            state: FrameState::Selecting,
        })
    }
}

#[derive(Debug, Clone)]
struct Frame {
    window: Window,
    first: Side,
    // A forced encounter can reach the same phase as its interrupted
    // parent while a different physical installation holds priority.
    encounter: Option<u32>,
    state: FrameState,
}

/// A frame has one owner at a time. Only a resolving handler may return
/// to its window. Matching the old phase while a child effect is active
/// cannot consume its callback or resume the next listener.
#[derive(Debug, Clone, Copy)]
enum FrameState {
    Selecting,
    WaitingForRemovals,
    Resolving(Selection),
    WaitingForEffect(Selection, Finish),
}

#[derive(Debug, Clone, Copy)]
struct Selection {
    // The pending occurrence is consumed before its first choice. Keep the
    // physical address through child windows, without rematching by print.
    origin: Origin,
    target: Option<Target>,
}

// Menu labels are transient. A resolving handler may instead need the
// exact installed copy it matched, or a card it has since turned faceup.
#[derive(Debug, Clone, Copy)]
enum Target {
    Installed(NonZeroU32),
    Archives(usize),
}

impl FrameState {
    fn selection(self) -> Option<Selection> {
        match self {
            Self::Selecting | Self::WaitingForRemovals => None,
            Self::Resolving(s) | Self::WaitingForEffect(s, _) => Some(s),
        }
    }

    fn selected_origin(&mut self) -> Option<&mut Origin> {
        match self {
            Self::Resolving(s) | Self::WaitingForEffect(s, _) => Some(&mut s.origin),
            Self::Selecting | Self::WaitingForRemovals => None,
        }
    }

    fn can_resume(self) -> bool {
        matches!(self, Self::Resolving(_))
    }
}

/// The usual zone change clears every counter. A pending instruction can
/// still place a new counter on its original physical target after the
/// move, e.g. when Ob replaces the target while Hype Machine pays its cost.
#[derive(Debug, Clone)]
struct ArchivedTarget {
    instance: u32,
    slot: usize,
    advancement: u8,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Stack(
    Vec<Frame>,
    Vec<ArchivedTarget>,
    // Corp abilities can pay by returning or trashing their source.
    // They have no parent listener frame, but their prompts can span many
    // child frames. This address is independent of advancement eligibility.
    Option<Origin>,
);

impl Stack {
    pub(crate) fn paid_to_hq(&mut self, slot: usize) {
        self.2 = Some(Origin::Hq(slot));
    }

    pub(crate) fn paid_to_archives(&mut self, slot: usize) {
        self.2 = Some(Origin::Archives(slot, None));
    }

    pub(crate) fn clear_paid_source(&mut self) {
        self.2 = None;
    }

    pub(crate) fn paid_source(&self) -> Option<crate::tensor::focus::Source> {
        use crate::tensor::focus::Source;
        match self.2? {
            Origin::Hq(i) => Some(Source::Hq(i)),
            Origin::Archives(i, _) => Some(Source::Archive(i)),
            _ => None,
        }
    }

    pub(crate) fn archive_target(&mut self, instance: u32, slot: usize) {
        self.1.push(ArchivedTarget {
            instance,
            slot,
            advancement: 0,
        });
    }

    pub(crate) fn advance_archived(&mut self, instance: u32) -> Result {
        let p = self
            .1
            .iter_mut()
            .find(|p| p.instance == instance)
            .ok_or("Unsupported movement of pending advancement target")?;
        p.advancement = p.advancement.checked_add(1).ok_or("Too many counters")?;
        Ok(())
    }

    pub(crate) fn archive_advancement(&self, slot: usize) -> u8 {
        self.1
            .iter()
            .find(|p| p.slot == slot)
            .map_or(0, |p| p.advancement)
    }

    /// Bypass or removal retires the innermost encounter only. Leave the
    /// interrupted outer encounter and any unrelated windows intact.
    pub(crate) fn close_encounter(&mut self, instance: u32) -> Result {
        let frame = self.0.last().ok_or("No encounter to close")?;
        if frame.encounter != Some(instance) || !frame.state.can_resume() {
            return Err("Wrong encounter continuation");
        }
        self.0.pop();
        Ok(())
    }

    pub(crate) fn end_run(&mut self) {
        self.0.retain(|f| !closes_with_run(f.window.event));
    }

    fn rebase(&mut self, slot: usize, index: fn(&mut Origin) -> Option<&mut usize>) {
        let keep = |origin: &mut Origin| {
            if let Some(i) = index(origin) {
                if *i == slot {
                    return false;
                }
                *i -= usize::from(*i > slot);
            }
            true
        };
        if self.2.as_mut().is_some_and(|p| !keep(p)) {
            self.2 = None;
        }
        for frame in &mut self.0 {
            frame
                .window
                .pending
                .retain_mut(|p| keep(&mut p.source.origin));
            if let Some(origin) = frame.state.selected_origin()
                && !keep(origin)
            {
                // Losing the address does not cancel an ability in progress.
                *origin = Origin::Retained;
            }
        }
    }

    // A selected installation may move itself as a cost. Track its address
    // through any subsequent child windows without moving pending listeners,
    // which still require the original installation to remain active.
    fn move_selected(&mut self, instance: u32, to: Origin) {
        if instance != 0
            && let Some(origin) = self.0.last_mut().and_then(|f| f.state.selected_origin())
            && matches!(*origin, Origin::Board { instance: i, .. } if i == instance)
        {
            *origin = to;
        }
    }

    pub(crate) fn selected_to_hq(&mut self, instance: u32, slot: usize) {
        self.move_selected(instance, Origin::Hq(slot));
    }

    pub(crate) fn selected_to_archives(&mut self, instance: u32, slot: usize) {
        self.move_selected(instance, Origin::RemovedRoot(slot));
    }

    // Losing a host or resolving a memory prompt can trash the selected
    // source of an interrupted ability. Only selected occurrences follow
    // the physical copy. Pending abilities still require a live installation.
    pub(crate) fn selected_rig_to_heap(&mut self, target: RigTarget, slot: usize) {
        if target.0 == 0 {
            return;
        }
        for frame in &mut self.0 {
            if let Some(origin) = frame.state.selected_origin()
                && matches!(*origin, Origin::Rig(i) if i == target)
            {
                *origin = Origin::Heap(slot);
            }
        }
    }

    pub(crate) fn recover_agenda(&mut self, slot: usize, hq: usize) {
        for frame in self.0.iter_mut().rev() {
            if let Continuation::Steal { recovered, .. } = &mut frame.window.after {
                *recovered = true;
                let origins = frame
                    .window
                    .pending
                    .iter_mut()
                    .map(|p| &mut p.source.origin);
                for origin in origins.chain(frame.state.selected_origin()) {
                    if *origin == Origin::RetainedScore(slot) {
                        *origin = Origin::Hq(hq);
                    }
                }
                break;
            }
        }
    }

    pub(crate) fn heap_removed(&mut self, slot: usize) {
        for frame in &mut self.0 {
            if let Some(Origin::DelayedHeap(path)) = frame.state.selected_origin() {
                *path = path.and_then(|i| (i != slot).then(|| i - usize::from(i > slot)));
            }
            for p in &mut frame.window.pending {
                if let Origin::DelayedHeap(path) = &mut p.source.origin {
                    *path = path.and_then(|i| (i != slot).then(|| i - usize::from(i > slot)));
                }
                // A label such as Hiram's is not the listener. Losing the
                // target hides its path without cancelling the identity.
                if let Some(Subject::Label(TriggerSubject::Heap(i))) = p.subject {
                    p.subject = (i != slot)
                        .then(|| Subject::Label(TriggerSubject::Heap(i - usize::from(i > slot))));
                }
            }
        }
        self.rebase(slot, |source| match source {
            Origin::Heap(i) => Some(i),
            _ => None,
        });
    }

    pub(crate) fn hq_removed(&mut self, slot: usize) {
        self.rebase(slot, |source| match source {
            Origin::Hq(i) => Some(i),
            _ => None,
        });
    }

    pub(crate) fn score_removed(&mut self, side: Side, slot: usize) {
        match side {
            Side::Corp => self.rebase(slot, |source| match source {
                Origin::CorpScore(i) => Some(i),
                _ => None,
            }),
            Side::Runner => self.rebase(slot, |source| match source {
                Origin::RunnerScore(i) | Origin::RetainedScore(i) => Some(i),
                _ => None,
            }),
        }
    }

    // Like rig and server instances, remember the original physical card
    // even if a neighbor leaves. Re-archiving the same print cannot revive it.
    pub(crate) fn remove_archive(
        &mut self,
        visibility: &mut Vec<bool>,
        run: Option<&mut crate::run::Run>,
        slot: usize,
    ) -> bool {
        self.1.retain_mut(|p| {
            if p.slot == slot {
                return false;
            }
            p.slot -= usize::from(p.slot > slot);
            true
        });
        let rebase = |i: usize| (i != slot).then_some(i - usize::from(i > slot));
        let mut current = run;
        while let Some(r) = current {
            // A nested encounter can recover or install an Archives card
            // before the interrupted breach offers its next access.
            r.leave_archive(slot);
            for grid in &mut r.persistent {
                grid.archive = grid.archive.and_then(rebase);
            }
            r.archived_ice = r.archived_ice.and_then(|ice| {
                rebase(ice.slot).map(|slot| crate::run::ArchivedIce { slot, ..ice })
            });
            current = r.suspended.as_deref_mut();
        }
        // A Yákov payout can refer to another card in the same batch.
        // Losing the label must not remove the listener itself.
        for frame in &mut self.0 {
            for p in &mut frame.window.pending {
                if let Some(Subject::Label(TriggerSubject::Archive(i))) = p.subject {
                    p.subject = rebase(i).map(|i| Subject::Label(TriggerSubject::Archive(i)));
                }
                if let Some(Subject::Installed { archive, .. }) = &mut p.subject {
                    *archive = archive.and_then(rebase);
                }
            }
            if let FrameState::Resolving(s) | FrameState::WaitingForEffect(s, _) = &mut frame.state
                && let Some(Target::Archives(i)) = s.target
            {
                s.target = rebase(i).map(Target::Archives);
            }
        }
        self.rebase(slot, |source| match source {
            Origin::Archives(i, _) | Origin::RemovedRoot(i) => Some(i),
            _ => None,
        });
        visibility.remove(slot)
    }
}

pub(crate) fn scoring(g: &Game) -> Result<Score> {
    match g.reactions.0.last().map(|f| f.window.after) {
        Some(Continuation::Score { award, .. }) => Ok(award),
        _ => Err("Missing parent score window"),
    }
}

pub(crate) fn recovered_agenda(g: &Game) -> bool {
    g.reactions
        .0
        .iter()
        .rev()
        .find_map(|f| match f.window.after {
            Continuation::Steal { recovered, .. } => Some(recovered),
            _ => None,
        })
        .unwrap_or(false)
}

pub(crate) fn access_trash(g: &Game) -> Option<(CardId, bool)> {
    g.reactions
        .0
        .iter()
        .rev()
        .find_map(|f| match f.window.after {
            Continuation::AccessTrash { id, draw, .. } => Some((id, draw)),
            _ => None,
        })
}

/// True only when this window can receive the next continuation. A suspended
/// outer event still resolves, but cannot be resumed through a child window.
pub(crate) fn current(g: &Game, event: &str) -> bool {
    g.reactions
        .0
        .last()
        .is_some_and(|f| f.window.event == event)
}

pub(crate) fn resolving(g: &Game, event: &str) -> bool {
    g.reactions.0.iter().rev().any(|f| f.window.event == event)
}

/// A reaction order hides the prompt focus, but an access remains visible
/// to the original audience until the interrupted instruction completes.
pub(crate) fn suspended_access(g: &Game) -> bool {
    g.reactions.0.iter().rev().any(|frame| {
        matches!(
            frame.window.after,
            Continuation::Restore {
                parent: Phase::Access | Phase::AccessChoice,
                ..
            } | Continuation::AccessTrash { .. }
        )
    })
}

/// An install produced by a swap can itself cause another install. The
/// initiating run window remains visible throughout the whole chain.
pub(crate) fn swap_phase(g: &Game) -> Option<&'static str> {
    g.reactions
        .0
        .iter()
        .rev()
        .find_map(|f| match f.window.after {
            Continuation::Install(parent @ crate::servers::AfterInstall::Swap(_)) => {
                Some(parent.run_phase())
            }
            _ => None,
        })
}

pub(crate) fn install_parent(g: &Game) -> Option<crate::servers::AfterInstall> {
    // A Teia's bonus resumes the enclosing installation. Its replacement
    // and listener choices still belong to that original timing point.
    g.reactions
        .0
        .iter()
        .rev()
        .find_map(|f| match f.window.after {
            Continuation::Install(crate::servers::AfterInstall::Bonus) => None,
            Continuation::Install(parent) => Some(parent),
            _ => None,
        })
}

pub(crate) fn ob_trash(g: &Game) -> Option<crate::identity::ob::Offer> {
    match g.reactions.0.last()?.window.after {
        Continuation::ObTrash(offer) => Some(offer),
        _ => None,
    }
}

pub(crate) fn ob_rez(g: &Game) -> Option<crate::identity::ob::Offer> {
    match g.reactions.0.last()?.window.after {
        Continuation::Ob(offer) => Some(offer),
        _ => None,
    }
}

pub(crate) fn interrupt_parent(g: &Game, event: &str) -> Option<Phase> {
    g.reactions
        .0
        .last()
        .filter(|f| f.window.event == event)
        .and_then(|f| f.window.interrupted.map(|p| p.0))
}

/// Project the run window throughout a tag packet and its children. Only
/// an immediate rez -> tag edge relates the two occurrences.
pub(crate) fn rez_tag_phase(g: &Game) -> Option<&'static str> {
    let pair = g
        .reactions
        .0
        .windows(2)
        .rev()
        .find(|pair| pair[0].window.event == "rez" && pair[1].window.event == "tag")?;
    let rez = &pair[0].window;
    if let Continuation::Ob(offer) = rez.after {
        return Some(offer.run_phase());
    }
    Some(match rez.interrupted?.0 {
        Phase::Agenda | Phase::Access => "breach",
        phase => phase.name(),
    })
}

/// A detached row can trash a memory provider before its caller resumes.
/// The memory choices and any listeners remain in the original run window.
pub(crate) fn trash_run_phase(g: &Game) -> Option<Phase> {
    g.reactions
        .0
        .iter()
        .rev()
        .take_while(|f| f.window.event == "trash")
        .find_map(|f| match f.window.after {
            Continuation::Restore {
                parent: phase @ (Phase::ApproachServer | Phase::EncounterIce),
                ..
            } => Some(phase),
            _ => None,
        })
}

pub(crate) fn interrupted_phase(g: &Game) -> Option<Phase> {
    let f = g.reactions.0.last()?;
    // Activation and nested payments retain the paying window through
    // both listener ordering and each spend listener's choices.
    if !matches!(f.state, FrameState::Selecting) && f.window.event != "payment" {
        return None;
    }
    match f.window.after {
        Continuation::Activation(paid) => Some(paid.phase),
        Continuation::Restore { parent, .. } => Some(parent),
        _ => f.window.interrupted.map(|(phase, _)| phase),
    }
}

/// A listener may initiate a complete run or play an operation. A child
/// can itself open any number of windows. Only the registering frame can
/// take the continuation, once ordinary action priority would return.
pub(crate) fn after_effect(g: &mut Game, then: Finish) -> Result {
    let frame = g.reactions.0.last_mut().ok_or("Missing reaction parent")?;
    let FrameState::Resolving(selection) = frame.state else {
        return Err("Reaction already suspended");
    };
    frame.state = FrameState::WaitingForEffect(selection, then);
    Ok(())
}

pub(crate) fn effect_returned(g: &mut Game) -> Result {
    if g.phase == Phase::Response
        && g.run.is_none()
        && g.resolving.is_none()
        && g.winner.is_none()
        && let Some(frame) = g.reactions.0.last_mut()
        && let FrameState::WaitingForEffect(selection, then) = frame.state
    {
        frame.state = FrameState::Resolving(selection);
        then(g)?;
    }
    Ok(())
}

/// Only implicit continuations with a saved priority window can advance
/// here. Explicit child prompts must call resume from their own handler.
pub(crate) fn returned(g: &mut Game) -> Result {
    unwind(g, 0)
}

/// Only the top handler can return to its caller. The normal unwind
/// checks for child windows before advancing to the next matched source.
pub(crate) fn restore_interrupt(g: &mut Game, event: &str) -> Result {
    let (phase, side) = g
        .reactions
        .0
        .last()
        .filter(|f| f.window.event == event && f.state.can_resume())
        .and_then(|f| f.window.interrupted)
        .ok_or("Missing interrupted reaction")?;
    g.side = side;
    g.phase = phase;
    Ok(())
}

fn unwind(g: &mut Game, depth: usize) -> Result {
    if g.winner.is_some() {
        g.reactions.0.clear();
        return Ok(());
    }
    while g.reactions.0.len() > depth
        && g.reactions.0.last().is_some_and(|f| {
            f.state.can_resume()
                && f.encounter.is_none_or(|id| {
                    g.run
                        .as_ref()
                        .and_then(|r| r.encounter.as_ref())
                        .is_some_and(|e| e.instance == id)
                })
                && f.window
                    .interrupted
                    .is_some_and(|(phase, _)| phase == g.phase)
        })
    {
        resume(g)?;
    }
    Ok(())
}

pub(crate) fn ordering(g: &Game) -> bool {
    g.reactions
        .0
        .last()
        .is_some_and(|f| matches!(f.state, FrameState::Selecting))
}

pub(crate) fn options(g: &Game, out: &mut Vec<Action>) {
    let frame = g.reactions.0.last().expect("missing reaction order");
    for (i, p) in frame.window.pending.iter().enumerate() {
        if card(p.source.id).side == g.side {
            out.push(
                p.option(g, &frame.window.pending, i)
                    .expect("invalidated offered reaction"),
            );
        }
    }
}

pub(crate) fn choose(g: &mut Game, action: Action) -> Result {
    if !ordering(g) {
        return Err("No reaction order");
    }
    // Validate against the offered seat before changing the stack. A stale
    // submission must leave the order menu and interrupted parent intact.
    let pending = &g.reactions.0.last().unwrap().window.pending;
    let selected = pending
        .iter()
        .enumerate()
        .position(|(i, p)| {
            card(p.source.id).side == g.side && p.option(g, pending, i) == Some(action)
        })
        .ok_or("Invalid reaction selection")?;
    let frame = g.reactions.0.pop().unwrap();
    fire(g, frame, selected, action)?;
    returned(g)
}

pub(crate) fn removals_done(g: &mut Game) -> Result {
    after_removals(g, "install")
}

pub(crate) fn trash_removals_done(g: &mut Game) -> Result {
    after_removals(g, "trash")
}

fn after_removals(g: &mut Game, event: &'static str) -> Result {
    if !g.reactions.0.last().is_some_and(|frame| {
        matches!(frame.state, FrameState::WaitingForRemovals) && frame.window.event == event
    }) || g.rig.memory() > g.max_memory()
    {
        return Err("Missing or incomplete memory selection");
    }
    let frame = g.reactions.0.pop().unwrap();
    let depth = g.reactions.0.len();
    dispatch(g, frame)?;
    unwind(g, depth)
}

/// A replacement takes over the original instruction. Drop its normal
/// continuation and unresolved siblings together, leaving any parent intact.
/// A declined offer instead resumes this window like any other listener.
pub(crate) fn replace(g: &mut Game, event: &str) -> Result {
    if !g.reactions.0.last().is_some_and(|frame| {
        frame.window.event == event
            && matches!(frame.state, FrameState::Resolving(_))
            && matches!(frame.window.after, Continuation::Return(_))
    }) {
        return Err("Missing replacement window");
    }
    g.reactions.0.pop();
    Ok(())
}

pub(crate) fn resume(g: &mut Game) -> Result {
    match g.reactions.0.last().map(|f| f.state) {
        Some(FrameState::Selecting) => return Err("Missing reaction order decision"),
        Some(FrameState::WaitingForRemovals) => return Err("Pending mandatory removals"),
        Some(FrameState::WaitingForEffect(..)) => {
            return Err("Reaction still waiting for an effect");
        }
        Some(FrameState::Resolving(_)) => {}
        None => return Err("Missing reaction continuation"),
    }
    let frame = g.reactions.0.pop().unwrap();
    dispatch(g, frame)
}

fn fire(g: &mut Game, mut frame: Frame, selected: usize, mut a: Action) -> Result {
    // Remove before executing. A new child order cannot select the same
    // occurrence a second time.
    let p = frame.window.pending.remove(selected);
    #[cfg(feature = "listener-audit")]
    if let Some(tape) = &mut g.listener_tape {
        audit::fired(tape, &p);
    }
    if let Some((phase, side)) = frame.window.interrupted {
        g.phase = phase;
        g.side = side;
    }
    a.stack_slot = None;
    frame.state = FrameState::Resolving(Selection {
        origin: p.source.origin,
        target: match p.subject {
            Some(Subject::Installed { instance, .. }) => Some(Target::Installed(instance)),
            _ => None,
        },
    });
    g.reactions.0.push(frame);
    (p.run)(g, a)
}

/// Only the currently resolving delayed listener names a heap copy.
pub(crate) fn running_delayed_heap(g: &Game) -> Option<usize> {
    let FrameState::Resolving(s) = g.reactions.0.last()?.state else {
        return None;
    };
    match s.origin {
        Origin::DelayedHeap(slot) => slot,
        _ => None,
    }
}

pub(crate) fn running_archive(g: &Game) -> Option<usize> {
    let FrameState::Resolving(s) = g.reactions.0.last()?.state else {
        return None;
    };
    let Origin::Archives(i, _) = s.origin else {
        return None;
    };
    Some(i)
}

/// Capture only the owner of this install. An older, suspended access
/// is still visible but does not receive the trash continuation.
pub(crate) fn trash_install_phase(g: &Game) -> Option<Phase> {
    let f = g.reactions.0.last()?;
    match (f.window.event, f.window.phase, f.state) {
        ("trash", phase @ (Phase::Trigger | Phase::AccessChoice), FrameState::Resolving(_)) => {
            Some(phase)
        }
        _ => None,
    }
}

pub(crate) fn former_server(g: &Game) -> Option<&'static str> {
    let FrameState::Resolving(s) = g.reactions.0.last()?.state else {
        return None;
    };
    let Origin::Archives(_, server) = s.origin else {
        return None;
    };
    server
}

/// After a child instruction, identify the original installation even
/// when a neighbor moved or multiple copies of this print are installed.
pub(crate) fn running_rig(g: &Game) -> Option<usize> {
    let frame = g.reactions.0.last()?;
    let Origin::Rig(target) = frame.state.selection()?.origin else {
        return None;
    };
    target.slot(g)
}

/// Only the listener currently requesting a choice can supply a scored
/// source. A suspended agenda in a parent frame must not claim that prompt.
pub(crate) fn running_corp_score_slot(g: &Game) -> Option<usize> {
    let FrameState::Resolving(s) = g.reactions.0.last()?.state else {
        return None;
    };
    let Origin::CorpScore(i) = s.origin else {
        return None;
    };
    Some(i)
}

pub(crate) fn running_corp_score(g: &Game) -> Option<CardId> {
    g.scored[0].get(running_corp_score_slot(g)?).copied()
}

pub(crate) fn delayed_derez(g: &Game) -> Option<crate::corp::agendas::DelayedDerez> {
    let FrameState::Resolving(s) = g.reactions.0.last()?.state else {
        return None;
    };
    let Origin::DelayedDerez(index) = s.origin else {
        return None;
    };
    g.identity.agendas.lab_end.get(index).copied()
}

/// Physical origin of the selected listener, for prompts that focus that
/// listener itself. Never borrow the origin of an interrupted parent.
pub(crate) fn running_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source as Focus;
    let FrameState::Resolving(s) = g.reactions.0.last()?.state else {
        return None;
    };
    match s.origin {
        Origin::Board { instance, .. } => {
            installed_site(g, NonZeroU32::new(instance)?).map(Focus::Site)
        }
        Origin::Archives(i, _) | Origin::RemovedRoot(i) => Some(Focus::Archive(i)),
        Origin::Heap(i) => Some(Focus::Heap(i)),
        Origin::Hq(i) if g.side.is_corp() => Some(Focus::Hq(i)),
        Origin::CorpScore(i) => Some(Focus::Score(i)),
        Origin::DelayedDerez(index) => {
            use crate::corp::agendas::AgendaPath;
            match g.identity.agendas.lab_end.get(index)?.path {
                AgendaPath::Score(i) => Some(Focus::Score(i)),
                AgendaPath::Other(i) => Some(Focus::OtherCorp(i)),
            }
        }
        Origin::RunnerScore(i) | Origin::RetainedScore(i) => Some(Focus::RunnerScore(i)),
        Origin::Persistent(i) => {
            let grid = g.run.as_ref()?.persistent.get(i)?;
            Some(grid.archive.map_or(Focus::RetainedGrid(i), Focus::Archive))
        }
        _ => None,
    }
}

/// An agenda's own prompt sees only the top resolving frame. A suspended
/// parent's address must never be attached to a nested decision.
pub(crate) fn agenda_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source as Focus;
    let frame = g.reactions.0.last()?;
    let FrameState::Resolving(s) = frame.state else {
        return None;
    };
    match (frame.window.after, s.origin) {
        (Continuation::Score { .. }, Origin::CorpScore(i)) => Some(Focus::Score(i)),
        (Continuation::Steal { .. }, Origin::RunnerScore(i) | Origin::RetainedScore(i)) => {
            Some(Focus::RunnerScore(i))
        }
        (Continuation::Steal { .. }, Origin::Hq(i)) if g.side.is_corp() => Some(Focus::Hq(i)),
        _ => None,
    }
}

/// Selected occurrence of the current frame only, even after a child
/// instruction has moved or derezzed the installation.
pub(crate) fn target_instance(g: &Game) -> Option<NonZeroU32> {
    let frame = g.reactions.0.last()?;
    let Target::Installed(instance) = frame.state.selection()?.target? else {
        return None;
    };
    Some(instance)
}

pub(crate) fn target_site(g: &Game) -> Option<Site> {
    installed_site(g, target_instance(g)?)
}

/// A resolving listener can reveal its target after ordering. Keep the
/// listener's own origin distinct and follow only this public Archives copy.
pub(crate) fn reveal_target(g: &mut Game, slot: usize) -> Result {
    let Some(FrameState::Resolving(s)) = g.reactions.0.last_mut().map(|f| &mut f.state) else {
        return Err("Missing reveal window");
    };
    if s.target.is_some() || g.archives_public.get(slot) != Some(&true) {
        return Err("Invalid revealed Archives target");
    }
    s.target = Some(Target::Archives(slot));
    Ok(())
}

pub(crate) fn target_archive(g: &Game, id: CardId) -> Option<usize> {
    let FrameState::Resolving(s) = g.reactions.0.last()?.state else {
        return None;
    };
    let Target::Archives(i) = s.target? else {
        return None;
    };
    (g.archives_public.get(i) == Some(&true) && g.discard[0].get(i) == Some(&id)).then_some(i)
}

// Match engine/reactions.ts windowClosed. An end request suppresses
// prospective priority windows, not reactions to an ice already passed.
fn closes_with_run(event: &str) -> bool {
    matches!(
        event,
        "runStart" | "approachIce" | "approachServer" | "encounter"
    )
}

fn dispatch(g: &mut Game, mut frame: Frame) -> Result {
    if g.winner.is_some() {
        g.reactions.0.clear();
        return Ok(());
    }
    let w = &mut frame.window;
    if closes_with_run(w.event)
        && g.run.as_ref().is_some_and(|r| {
            r.stop_requested
                || r.ended
                || r.redirected
                // Returning outside ice ends this approach even when the
                // destination server has not changed (TS windowClosed).
                || (g.menu_pool.is_some() && w.event == "approachServer" && r.position > 0)
        })
    {
        w.pending.clear();
    }
    // Check only the seat about to resolve. A child can change the
    // opposing player's available sources before their queue opens.
    for owner in [frame.first, frame.first.other()] {
        let mine = |p: &Pending| card(p.source.id).side == owner;
        w.pending
            .retain(|p| !mine(p) || p.source.resolve(g).is_some());
        let mut ready = w.pending.iter().enumerate().filter(|(_, p)| mine(p));
        let Some((first, _)) = ready.next() else {
            continue;
        };
        g.phase = match w.event {
            "turnStart" | "turnEnd" if owner == Side::Corp => Phase::CorpTrigger,
            "turnStart" | "turnEnd" => Phase::Trigger,
            _ => w.phase,
        };
        g.side = owner;
        if ready.next().is_some() {
            frame.state = FrameState::Selecting;
            g.reactions.0.push(frame);
            return Ok(());
        }
        let a = w.pending[first]
            .option(g, &w.pending, first)
            .ok_or("Missing reaction source")?;
        return fire(g, frame, first, a);
    }
    match w.after {
        Continuation::Return(finish) | Continuation::Steal { finish, .. } => finish(g),
        Continuation::Forfeit(after) => after.resume(g),
        Continuation::Activation(paid) => paid.resume(g),
        Continuation::Restore {
            parent,
            side,
            finish,
        } => {
            g.phase = parent;
            g.side = side;
            match finish {
                NestedFinish::Plain(done) => done(g),
                NestedFinish::Installed(source, done) => {
                    let site = source
                        .resolve(g)
                        .and_then(|a| a.site)
                        .ok_or("Missing installation after nested reaction")?;
                    done(g, site)
                }
            }
        }
        Continuation::Score { award, finish } => {
            g.phase = award.parent;
            g.side = Side::Corp;
            finish(g)
        }
        Continuation::AccessTrash { id, draw, finish } => finish(g, id, draw),
        Continuation::EffectRez(effect) => effect.resume(g),
        Continuation::Install(after) => after.resume(g),
        Continuation::Ob(offer) | Continuation::ObTrash(offer) => {
            crate::identity::ob::resume(g, offer)
        }
    }
}
