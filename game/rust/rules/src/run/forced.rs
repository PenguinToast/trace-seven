//! Forced encounters interrupt traversal, another encounter, or an access.
//! Save only the interrupted instruction and encounter-scoped values. The
//! run, its payments, the current server and persistent effects stay live.
use super::*;

/// A public encounter uses its own handle and temporary strength, counters
/// and rez state. A zone change still addresses the original physical card.
/// The link is private and expires as soon as that card moves.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct EncounterCopy {
    face: Piece,
    original: crate::Source,
    from: crate::Location,
}

impl EncounterCopy {
    fn physical<'a>(&self, g: &'a Game) -> Option<&'a Piece> {
        // Even an already public card set aside from R&D stops being
        // encountered when it moves, although its public handle can survive.
        g.piece(self.original.uid).filter(|p| {
            crate::Source::from(*p) == self.original && g.location_before_move(p.uid) == self.from
        })
    }
}

impl Game {
    /// Zone changes, bulk draws and shuffles can all invalidate a physical
    /// copy. Check the binding before the next effect or decision, including
    /// on return from a nested encounter. Never transfer a row to a new copy.
    pub(crate) fn retire_lost_encounters(&mut self) {
        while let Some((index, uid)) = self.run.as_ref().and_then(|run| {
            run.forced.iter().enumerate().find_map(|(index, frame)| {
                let copy = frame.temporary.as_ref()?;
                copy.physical(self)
                    .is_none()
                    .then_some((index, copy.original.uid))
            })
        }) {
            let run = self.run.as_mut().expect("active encounter");
            if let Some(copy) = run.forced[index].temporary.take() {
                self.forget_installation(&copy.face);
            }
            if self.accessed_card() == Some(uid) {
                self.defer_access_end(uid);
            }
        }
    }
}

/// Both a separately fired row and a forced encounter borrow priority.
/// Keep the existing flat save fields for either kind of caller.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SuspendedPriority {
    #[serde(rename = "depth")]
    boundary: Boundary,
    phase: Window,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    in_priority: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approach: Option<Box<crate::priority::IcePass>>,
    side: Side,
    passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    copied_rule: Option<(Uid, trace7_catalog::PrintId)>,
    focus: Option<Uid>,
    choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answer: Option<SuspendedAnswer>,
}

/// Payloads another firing or encounter can also use. Access choices,
/// approach costs and movement belong to the underlying run, which a
/// nested encounter cannot advance. Older saves left these fields on Run.
#[derive(Clone, Debug, Serialize, Deserialize)]
enum SuspendedAnswer {
    Toll(Window, Side),
    Break(Box<breakers::Selection>),
    Trash(trace7_cards::ice::Trash),
    Install(trace7_cards::ice::InstallFrom, Option<Uid>),
}

impl SuspendedAnswer {
    // Some choices use several windows but share a single payload.
    fn slot(window: Window) -> Window {
        use Window::*;
        match window {
            TrashProgram => SelectTrash,
            InstallAt | InwardInstall => Install,
            other => other,
        }
    }

    fn belongs_to(&self, window: Window) -> bool {
        Self::slot(window)
            == match self {
                Self::Toll(..) => Window::EncounterToll,
                Self::Break(_) => Window::Break,
                Self::Trash(_) => Window::SelectTrash,
                Self::Install(..) => Window::Install,
            }
    }

    fn take(window: Window, r: &mut Run) -> Option<Self> {
        use Window::*;
        Some(match Self::slot(window) {
            EncounterToll => {
                let (window, side) = r.toll_resume.take()?;
                Self::Toll(window, side)
            }
            Break => Self::Break(Box::new(r.breaking.take()?)),
            SelectTrash => Self::Trash(r.trash.take()?),
            Install => Self::Install(r.install_source, r.installing.take()),
            _ => return None,
        })
    }

    fn restore(self, r: &mut Run) {
        match self {
            Self::Toll(window, side) => r.toll_resume = Some((window, side)),
            Self::Break(selection) => r.breaking = Some(*selection),
            Self::Trash(rule) => r.trash = Some(rule),
            Self::Install(from, card) => {
                r.install_source = from;
                r.installing = card;
            }
        }
    }
}

impl SuspendedPriority {
    fn take(g: &mut Game) -> Result<Self> {
        let boundary = g.boundary();
        let side = g.side;
        let passed = g.passed;
        let r = current(g)?;
        Ok(Self {
            boundary,
            side,
            passed,
            phase: r.phase,
            in_priority: r.in_priority,
            approach: r.approach_pass.take(),
            copied_rule: r.copied_rule.take(),
            focus: r.focus.take(),
            choices: std::mem::take(&mut r.choices),
            answer: SuspendedAnswer::take(r.phase, r),
        })
    }

    fn restore(self, run: &mut Run) -> (Side, bool) {
        run.phase = self.phase;
        run.in_priority = self.in_priority;
        run.approach_pass = self.approach;
        run.copied_rule = self.copied_rule;
        run.focus = self.focus;
        run.choices = self.choices;
        if let Some(answer) = self.answer {
            answer.restore(run);
        }
        (self.side, self.passed)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Outer {
    #[serde(flatten)]
    priority: SuspendedPriority,
    #[serde(flatten, with = "SuspendedEncounter")]
    pub(super) encounter: EncounterState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    temporary: Option<Box<EncounterCopy>>,
}

/// Pre-existing saves use different names for suspended fields and
/// store the five encounter-only breaker allowances at frame level.
#[derive(Serialize, Deserialize)]
#[serde(remote = "EncounterState")]
struct SuspendedEncounter {
    ice: Option<Uid>,
    pending: Vec<Trigger>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trigger_parent: Option<crate::EventRef>,
    schedule: Option<crate::triggers::Schedule>,
    subs: Vec<Sub>,
    copies: u16,
    bypassed: Option<Uid>,
    assigned: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    no_end: Option<crate::Source>,
    added_types: Vec<(crate::Source, Uid, std::borrow::Cow<'static, str>)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    card_types: Vec<(Uid, Kind)>,
    boosts: Vec<(Uid, i16)>,
    zero_intrinsic: bool,
    weakened: i16,
    #[serde(rename = "protected")]
    printed_protected: bool,
    #[serde(default)]
    matching_stack: u8,
    #[serde(flatten, serialize_with = "full_break::suspended")]
    full_break: full_break::FullBreak,
    #[serde(flatten, with = "SuspendedAllowances")]
    allowances: breakers::Allowances,
    #[serde(rename = "advanced")]
    advanced_before_removal: Option<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spent_trash: Vec<Uid>,
    #[serde(rename = "prevented")]
    encounter_prevented: bool,
    #[serde(rename = "index")]
    encounter_index: u16,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "breakers::Allowances")]
struct SuspendedAllowances {
    #[serde(rename = "bonuses")]
    encounter_bonus: Vec<(Uid, i16)>,
    skip: u8,
    blocked: bool,
    activated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    used: Vec<Uid>,
}

/// The two existing frame stacks interleave. A fired instruction owns
/// the return only at the encounter depth at which it fired. In a deeper
/// encounter the saved encounter window owns it instead. The outermost
/// off-run action is last. Derive this order, never persist a second stack.
enum Caller<'a> {
    Firing(&'a Firing),
    Encounter(&'a Outer),
    Action(&'a Interrupted),
}

impl Game {
    /// Legacy runs can lack a parked answer. When one is present, only
    /// the window which gave up that slot may reclaim it on return.
    pub(crate) fn validate_suspended_answers(&self) -> Result<()> {
        if !self.is_finished()
            && std::iter::successors(self.run.as_ref(), |r| r.suspended.as_deref())
                .flat_map(Run::suspended_priorities)
                .any(|p| {
                    p.answer.as_ref().is_some_and(|answer| {
                        !answer.belongs_to(p.phase) || p.boundary > self.boundary()
                    })
                })
        {
            return Err("Invalid suspended decision");
        }
        Ok(())
    }

    /// Older readers leave paused questions on the active window. Refuse
    /// that downgrade while a child owns the same slot or an instruction
    /// is waiting for the new post-payment dispatch.
    pub(crate) fn has_run_continuation(&self) -> bool {
        use crate::effects::Task;
        std::iter::successors(self.run.as_ref(), |r| r.suspended.as_deref())
            .any(|r| r.suspended_answers().next().is_some())
            || self.queue.iter().any(|task| match task {
                Task::PaidInitiation(_) | Task::BypassOnStart { .. } => true,
                Task::Breach(paid) => paid.has_paid_route(),
                _ => false,
            })
    }
}

impl Run {
    fn suspended_priorities(&self) -> impl Iterator<Item = &SuspendedPriority> {
        self.forced
            .iter()
            .map(|frame| &frame.priority)
            .chain(self.external.iter().map(|frame| &frame.priority))
    }

    fn suspended_answers(&self) -> impl Iterator<Item = &SuspendedAnswer> {
        self.suspended_priorities()
            .filter_map(|p| p.answer.as_ref())
    }

    /// Pre-frame saves kept the suspended answer in the shared run slot.
    /// Move it only when there is one unambiguous waiting parent. An
    /// active child can already be using its own answer in the same slot.
    pub(super) fn bind_legacy_answers(&mut self) {
        if self.forced.is_empty() && self.external.is_empty() {
            return;
        }
        for slot in [
            Window::EncounterToll,
            Window::Break,
            Window::SelectTrash,
            Window::Install,
        ] {
            let waiting = |p: &SuspendedPriority| {
                p.answer.is_none() && SuspendedAnswer::slot(p.phase) == slot
            };
            if SuspendedAnswer::slot(self.phase) == slot
                || self.suspended_priorities().filter(|p| waiting(p)).count() != 1
            {
                continue;
            }
            let answer = SuspendedAnswer::take(slot, self);
            if let Some(parent) = self
                .forced
                .iter_mut()
                .map(|frame| &mut frame.priority)
                .chain(self.external.iter_mut().map(|frame| &mut frame.priority))
                .find(|p| waiting(p))
            {
                parent.answer = answer;
            }
        }
    }

    /// Paid breaks remain live for receipts and compatibility checks
    /// even when a child has a separate selection on the same ice.
    pub(super) fn break_selections(&self) -> impl Iterator<Item = &breakers::Selection> {
        self.breaking
            .iter()
            .chain(self.suspended_answers().filter_map(|answer| match answer {
                SuspendedAnswer::Break(selection) => Some(selection.as_ref()),
                _ => None,
            }))
    }

    /// An attachment carries a suspended encounter's ordinary increase
    /// through a nested encounter. Leave the original in its own frame so
    /// removing the attachment there cannot erase the parent's increase.
    pub(super) fn host_boosts(&self, uid: Uid) -> i16 {
        // A borrowed access can itself suspend an encounter. Include its
        // parked increases without walking through an unrelated attack.
        let owner = self.run_effects();
        let windows = self.effect_windows();
        owner
            .retained_boosts
            .iter()
            .chain(
                windows
                    .flat_map(|r| r.encounter_frames())
                    .skip(1)
                    .flat_map(|(_, e)| e.boosts.iter().chain(&e.allowances.encounter_bonus)),
            )
            .filter_map(|&(id, n)| (id == uid).then_some(n))
            .fold(0, i16::saturating_add)
    }

    fn caller(&self) -> Option<Caller<'_>> {
        if let Some(row) = self.external.last()
            && row.encounters == self.forced.len()
        {
            return Some(Caller::Firing(row));
        }
        self.forced
            .last()
            .map(Caller::Encounter)
            .or_else(|| self.interrupted.as_ref().map(Caller::Action))
    }

    /// A child can only run effects pushed above its caller's queue.
    pub(crate) fn caller_boundary(&self) -> Option<Boundary> {
        Some(match self.caller()? {
            Caller::Firing(row) => row.priority.boundary,
            Caller::Encounter(outer) => outer.priority.boundary,
            Caller::Action(action) => action.pending,
        })
    }

    pub(crate) fn waiting_on_access(&self, pending: usize) -> bool {
        self.caller_boundary()
            .is_some_and(|boundary| pending <= boundary.depth())
    }

    /// CR 6.2.5d–e, 6.2.8c. A forced encounter or a separately fired
    /// subroutine borrows the underlying run's timing. It cannot give the
    /// Runner a new position during a breach or create a run of its own.
    pub(crate) fn can_move_to_position(&self) -> bool {
        use Window::*;
        let phase = self.borrowed_window().unwrap_or(self.phase);
        !self.is_interruption()
            && !self.breach.single_access
            && !self.reached_server()
            && self.phase != RunEnd
            && !matches!(
                phase,
                Success
                    | AccessCost
                    | Breach
                    | SelectAccess
                    | Access
                    | GripCost
                    | RootFee { .. }
                    | OtherRoot
                    | RunEnd
            )
    }

    /// The outermost caller owns traversal, even if a separately fired
    /// row itself forces one or more encounters.
    pub(super) fn borrowed_window(&self) -> Option<Window> {
        self.borrowed_priority(0).map(|priority| priority.phase)
    }

    /// Firing an arrow outside its encounter does not move the Runner.
    /// A real nested encounter gets its own window until it returns.
    fn borrowed_priority(&self, depth: usize) -> Option<&SuspendedPriority> {
        self.external
            .iter()
            .find(|frame| frame.encounters == depth)
            .map(|frame| &frame.priority)
            .or_else(|| self.forced.get(depth).map(|outer| &outer.priority))
    }

    /// A fired instruction and a paid toll both borrow the window at
    /// this depth. Neither makes a new encounter at the approached ice.
    fn frame_window(&self, depth: usize, phase: Window) -> Window {
        if phase == Window::RunEnd {
            return phase;
        }
        let caller = self.borrowed_priority(depth);
        match caller.map_or(phase, |p| p.phase) {
            Window::EncounterToll => match caller.and_then(|p| p.answer.as_ref()) {
                Some(SuspendedAnswer::Toll(window, _)) => *window,
                _ => self.toll_resume.map_or(Window::EncounterToll, |(w, _)| w),
            },
            window => window,
        }
    }

    pub(super) fn current_window(&self) -> Window {
        self.frame_window(self.forced.len(), self.phase)
    }

    /// The encounter has closed by the time its ending reactions
    /// resolve. Its layout can still be retained for presentation.
    pub(crate) fn resolving_encounter(&self) -> bool {
        self.current_window().resolving_encounter()
    }

    pub(super) fn encounter_frames(&self) -> impl Iterator<Item = (Window, &EncounterState)> {
        std::iter::once((self.current_window(), &self.active.current)).chain(
            self.forced.iter().enumerate().map(|(depth, outer)| {
                (
                    self.frame_window(depth, outer.priority.phase),
                    &outer.encounter,
                )
            }),
        )
    }

    /// Nested encounters temporarily change the encountered ice but leave
    /// the traversal cursor at the interrupted movement window.
    pub(crate) fn traversal(&self) -> (Window, Option<Uid>) {
        let phase = self
            .borrowed_window()
            .unwrap_or_else(|| self.displayed_phase());
        let ice = self
            .forced
            .first()
            .map_or(self.ice, |outer| outer.encounter.ice);
        (phase, ice)
    }

    pub(super) fn traversing_past_ice(&self) -> bool {
        // A vacated slot still owes the inward movement step. Position
        // zero is movement on a server with no ice left to approach.
        self.redirecting.is_none()
            && self.position > 0
            && matches!(self.traversal().0, Window::Movement | Window::JackOut)
    }
}

/// A central ice is not installed. Encounter a temporary rezzed copy
/// without rotating the original, advancing its handle or disclosing it.
pub(crate) fn encounter_copy(g: &mut Game, uid: Uid) -> Result<()> {
    let source = g.piece(uid).ok_or("Missing encounter source")?;
    if source.id.card().kind != Kind::Ice {
        return Err("Only ice can be encountered");
    }
    // Physical pieces are allocated from zero up. Allocate the temporary
    // objects downwards, uniquely even across nested encounters this turn.
    let temporary = Uid::MAX - u32::from(g.runner_state.this_turn.encounter_count);
    if g.piece(temporary).is_some() {
        return Err("Encounter limit reached");
    }
    let mut copy = Piece::issued(temporary, source.id);
    copy.handle =
        crate::state::encounter_handle(g.serial, g.runner_state.this_turn.encounter_count);
    copy.rezzed = true;
    let copy = Box::new(EncounterCopy {
        face: copy,
        original: source.into(),
        from: g.location_before_move(uid),
    });
    if g.run.is_none() {
        return standalone(g, temporary, "rd", Some(copy));
    }
    enter(g, temporary, Some(copy))
}

pub(crate) fn encounter_ice(g: &mut Game, uid: Uid) -> Result<()> {
    let site = g.servers.iter().find(|s| {
        s.ice
            .iter()
            .chain(&s.root)
            .any(|p| p.uid == uid && p.rezzed && p.id.card().kind == trace7_catalog::Kind::Ice)
    });
    let Some(site) = site else { return Ok(()) };
    if g.run.is_none() {
        let id = site.id.clone();
        return standalone(g, uid, &id, None);
    }
    enter(g, uid, None)
}

fn standalone(
    g: &mut Game,
    uid: Uid,
    server: &str,
    copy: Option<Box<EncounterCopy>>,
) -> Result<()> {
    interrupt(g, server, false, Relation::Standalone)?;
    enter(g, uid, copy)
}

fn enter(g: &mut Game, uid: Uid, temporary: Option<Box<EncounterCopy>>) -> Result<()> {
    let priority = SuspendedPriority::take(g)?;
    // Run-long pumps remain live. A host's conditional extension reads
    // the original from its own frame, so never duplicate that increase.
    let (long, short) = std::mem::take(&mut current(g)?.boosts)
        .into_iter()
        .partition(|&(program, _)| {
            g.pump_retention(program) == Some(breakers::Retention::Independent)
        });
    let r = current(g)?;
    r.encounter_index = r.active_encounter();
    r.boosts = short;
    let encounter = std::mem::replace(
        &mut r.active.current,
        EncounterState {
            ice: Some(uid),
            boosts: long,
            ..EncounterState::default()
        },
    );
    r.forced.push(Outer {
        priority,
        encounter,
        temporary,
    });
    g.side = Side::Runner;
    g.passed = false;
    encounter::enter(g)
}

pub(super) fn resume(g: &mut Game) -> Result<()> {
    let r = g.run.as_mut().ok_or("Missing run")?;
    let Outer {
        priority,
        mut encounter,
        temporary,
    } = r.forced.pop().ok_or("Missing outer encounter")?;
    // An end-the-run instruction can close this encounter without
    // returning to its firing window. Retire only firings inside it.
    // Reusing its depth later must not revive an abandoned return.
    r.external.retain(|row| row.encounters <= r.forced.len());
    let seat = priority.restore(r);
    r.record_broken_rows();
    r.boosts.append(&mut encounter.boosts);
    encounter.boosts = std::mem::take(&mut r.boosts);
    r.active.current = encounter;
    r.apply_replacement(&g.servers);
    // A temporary face owns its own grants, even when its physical card
    // never moved. Drop them after restoring any suspended effects.
    if let Some(copy) = temporary {
        g.forget_installation(&copy.face);
    }
    return_priority(g, seat)
}

fn return_priority(g: &mut Game, (side, passed): (Side, bool)) -> Result<()> {
    let run = active(g)?;
    if run.phase == Window::Initiation && matches!(run.caller(), Some(Caller::Action(_))) {
        return finish(g);
    }
    g.passed = passed;
    g.side = side;
    Ok(())
}

impl EncounterState {
    /// Preserve any fired or broken instruction and its original row ID.
    fn forget(&mut self, uid: Uid) {
        self.assigned.retain(|&source| source != uid);
        self.added_types.retain(|(_, ice, _)| *ice != uid);
        self.card_types.retain(|&(ice, _)| ice != uid);
        self.boosts.retain(|&(p, _)| p != uid);
        self.allowances.encounter_bonus.retain(|&(p, _)| p != uid);
        self.allowances.used.retain(|&p| p != uid);
        self.spent_trash.retain(|&source| source != uid);
        for row in &mut self.subs {
            if row.by == Some(uid) {
                row.retired_breaker = true;
            }
            // A host or root can supply a new row before the suspended
            // encounter refreshes. It must not inherit the old row's state.
            if let grants::RowOrigin::Source(source) = &mut row.origin {
                source.retire(uid);
            }
        }
    }
}

// Borrow just this run's groups, in place, for both validation and retirement.
// A parked run visits these same owners with its own source and persistent text.
macro_rules! reaction_groups {
    ($run:ident $(, $mutable:ident)?) => {
        std::iter::once(&$($mutable)? $run.corp_end)
            .chain(std::iter::once(&$($mutable)? $run.active.current.pending))
            .chain(IntoIterator::into_iter(&$($mutable)? $run.forced)
                .map(|outer| &$($mutable)? outer.encounter.pending))
    };
}

impl Run {
    /// Once this copy enters play again, an interrupted approach or
    /// encounter can finish but can no longer address an installed card.
    pub(crate) fn installed_ice(&mut self, uid: Uid) {
        self.including_suspended(|r| {
            // Bravado still counts the old pass. En Passant can only target
            // the new installation if it too is passed, earning its own slot.
            if let Some(owner) = r.active.owned_mut() {
                for passed in &mut owner.passed_ice {
                    passed.retire(uid);
                }
            }
            for encounter in r.encounter_states_mut() {
                if encounter.ice == Some(uid) {
                    encounter.ice = None;
                }
            }
        });
    }

    /// The encounter remembers that its ice was advanced, even if the
    /// counters leave while a different encounter is resolving.
    pub(crate) fn advanced_ice_left(&mut self, uid: Uid) {
        for encounter in self.encounter_states_mut() {
            if encounter.ice == Some(uid) {
                encounter.advanced_before_removal = Some(uid);
            }
        }
    }

    pub(super) fn encounter_states_mut(&mut self) -> impl Iterator<Item = &mut EncounterState> {
        std::iter::once(&mut self.active.current)
            .chain(self.forced.iter_mut().map(|frame| &mut frame.encounter))
    }

    pub(crate) fn pending_reactions(
        &self,
    ) -> impl Iterator<Item = (Uid, crate::triggers::Binding)> + '_ {
        std::iter::successors(Some(self), |r| r.suspended.as_deref())
            .flat_map(|run| reaction_groups!(run))
            .flatten()
            .map(|t| (t.uid, t.binding))
    }

    pub(crate) fn persistent_upgrade(
        &self,
        uid: Uid,
        handle: Option<u64>,
    ) -> Option<crate::Source> {
        self.persistent_upgrades()
            .iter()
            .find_map(|(_, p)| (p.uid == uid && handle.is_none_or(|h| h == p.handle)).then_some(*p))
    }

    pub(crate) fn lose_observer(&mut self, card: crate::Source, loss: crate::triggers::Loss) {
        use crate::triggers::{Loss, Observer};
        let source = self.attack_source();
        let lingering = self.persistent_upgrade(card.uid, None).is_some();
        let original = lingering
            && self
                .persistent_upgrade(card.uid, Some(card.handle))
                .is_some();
        let keep = |t: &Trigger| {
            // A delayed trash follows its target, independently of its source.
            if let RunEvent::Trash(target) = t.event {
                return loss != Loss::LeftPlay || target != card.uid;
            }
            if t.uid != card.uid {
                return true;
            }
            let observer = match t.event {
                RunEvent::Emit(e) if card.print.card().side == Side::Corp => Observer::Corp(e),
                _ => t.observer(source),
            };
            let persists = match t.upgrade_handle {
                None => lingering,
                Some(h) if h != card.handle => return true,
                Some(_) => original,
            };
            !loss.ends(observer, card, persists)
        };
        for group in reaction_groups!(self, mut) {
            group.retain(keep);
        }
    }

    /// A physical card can return with the same UID. Its new installation
    /// inherits no temporary effects, even from a suspended encounter.
    pub(crate) fn forget_installation(&mut self, piece: &Piece) {
        let uid = piece.uid;
        // Virus bonuses and hosted payouts need this installation.
        // Retire its binding in the existing save field. Even earlier
        // readers see no live source. A breach already owns its quota.
        if self.uses_installation() && self.source == Some(uid) {
            self.source = None;
        }
        if let Some(effects) = self.active.owned_mut() {
            effects.forget_installation(uid);
        }
        for target in [
            &mut self.retry_ice,
            &mut self.bypass_once,
            &mut self.prepaid_bypass,
            &mut self.restore_ice,
        ] {
            if *target == Some(uid) {
                *target = None;
            }
        }
        // Bribery has already found the first unrezzed ice. Neither the
        // next approach nor another installation can be taxed in its place.
        if matches!(self.first_unrezzed, Some((Some(ice), _)) if ice == uid) {
            self.first_unrezzed = None;
        }
        self.rezzed_on_approach.retain(|&ice| ice != uid);
        self.breach.archive_uses.retain(|owner| !matches!(owner,
            crate::installation::CardBinding::Installed { installation } if installation.uid == uid
        ));
        for encounter in self.encounter_states_mut() {
            encounter.forget(uid);
        }
    }

    pub(super) fn resolving_assignment(&self, source: Uid) -> bool {
        self.encounter_frames()
            .any(|(phase, frame)| phase.resolving_encounter() && frame.assigned.contains(&source))
    }

    pub fn temporary_ice(&self) -> Option<&Piece> {
        Some(&self.forced.last()?.temporary.as_ref()?.face)
    }

    pub(crate) fn temporary_ice_mut(&mut self) -> Option<&mut Piece> {
        Some(&mut self.forced.last_mut()?.temporary.as_mut()?.face)
    }

    /// Do not infer a movement target from the current access, print or
    /// position in the deck. An encounter may itself have been interrupted.
    pub(super) fn physical_ice<'a>(&self, g: &'a Game) -> Option<&'a Piece> {
        let ice = self.ice?;
        if let Some(copy) = self
            .forced
            .last()
            .and_then(|outer| outer.temporary.as_ref())
        {
            return copy.physical(g).filter(|_| copy.face.uid == ice);
        }
        g.corp_targets().find(|p| p.uid == ice)
    }

    /// Finishing the interrupted access changes its continuation, leaving
    /// the current paid window open until both players have passed.
    pub(super) fn resume_breach(&mut self) {
        if let Some(outer) = self
            .forced
            .iter_mut()
            .rev()
            .find(|outer| outer.priority.phase == Window::Access)
        {
            outer.priority.phase = Window::Breach;
            outer.priority.focus = None;
            outer.priority.choices.clear();
        } else {
            self.open(Window::Breach);
        }
    }

    /// Import a queued instruction from before it carried an encounter.
    /// The first forced encounter above it saved the interrupted index.
    pub(super) fn queued_encounter(&self, task: usize) -> u16 {
        self.forced
            .iter()
            .find(|outer| task < outer.priority.boundary.depth())
            .map_or_else(
                || self.active_encounter(),
                |outer| outer.encounter.encounter_index,
            )
    }

    pub(crate) fn active_encounter(&self) -> u16 {
        if self.encounter_index == 0 {
            self.run_effects().encounters
        } else {
            self.encounter_index
        }
    }
}

/// An external effect fires one live row. Unlike a forced encounter it
/// does not replace the current ice, expire boosts or create a pass event.
/// A row may still suspend on a bid, disclosure or another encounter.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Firing {
    #[serde(flatten)]
    priority: SuspendedPriority,
    encounters: usize,
}

pub(crate) fn fire_external(g: &mut Game, uid: Uid, index: u16) -> Result<()> {
    let ice = g.piece(uid).ok_or("Missing source ice")?;
    let row = live_subroutines(g, ice)
        .nth(index.into())
        .ok_or("Missing chosen row")?;
    fire_captured(g, uid, index, row)
}

/// Capture the row before paying a cost that trashes its source. Resolving
/// by index alone would address a different row if the ice lost a grant.
pub(crate) fn fire_captured(
    g: &mut Game,
    uid: Uid,
    index: u16,
    row: trace7_cards::ice::Row,
) -> Result<()> {
    if g.run.is_none() {
        let server = g
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|p| p.uid == uid))
            .map_or_else(|| "archives".to_owned(), |s| s.id.clone());
        interrupt(g, &server, false, Relation::Standalone)?;
    }
    let priority = SuspendedPriority::take(g)?;
    let run = current(g)?;
    run.external.push(Firing {
        priority,
        encounters: run.forced.len(),
    });
    encounter::continue_firing(g)?;
    encounter::resolve_row(g, uid, index.into(), true, row)
}

pub(super) fn resume_external(g: &mut Game) -> Result<bool> {
    let run = current(g)?;
    if !matches!(run.caller(), Some(Caller::Firing(_))) {
        return Ok(false);
    }
    let frame = run.external.pop().ok_or("Missing interrupted firing")?;
    let seat = frame.priority.restore(run);
    return_priority(g, seat)?;
    Ok(true)
}

impl RunEffects {
    fn forget_installation(&mut self, uid: Uid) {
        self.history.forget_installation(uid);
        if self.last_encountered == Some(uid) {
            self.last_encountered = None;
        }
        grants::forget_ice(self, uid);
        self.trash_on_end.retain(|t| t.target != uid);
        self.ice_boosts.retain(|(_, _, ice, _)| *ice != uid);
        self.ice_strength.retain(|&(ice, _)| ice != uid);
        self.lasting_strength
            .retain(|(target, _, _)| target.uid != uid);
        self.rezzed_ice.retain(|&ice| ice != uid);
        self.broken_ice.retain(|ice| ice.uid() != Some(uid));
        self.printed_limits.retain(|&(ice, _)| ice != uid);
        self.disabled.retain(|&program| program != uid);
        self.break_locks.retain(|lock| lock.target.uid != uid);
        self.activated.retain(|&source| source != uid);
        self.retained_boosts.retain(|&(p, _)| p != uid);
        self.marked_programs.retain(|&program| program != uid);
        self.used_breakers.retain(|&program| program != uid);
    }
}
