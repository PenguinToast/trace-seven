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
    depth: usize,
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
}

impl SuspendedPriority {
    fn take(g: &mut Game) -> Result<Self> {
        let depth = g.queue.len();
        let side = g.side;
        let passed = g.passed;
        let r = current(g)?;
        Ok(Self {
            depth,
            side,
            passed,
            phase: r.phase,
            in_priority: r.in_priority,
            approach: r.approach_pass.take(),
            copied_rule: r.copied_rule.take(),
            focus: r.focus.take(),
            choices: std::mem::take(&mut r.choices),
        })
    }

    fn restore(self, run: &mut Run) -> (Side, bool) {
        run.phase = self.phase;
        run.in_priority = self.in_priority;
        run.approach_pass = self.approach;
        run.copied_rule = self.copied_rule;
        run.focus = self.focus;
        run.choices = self.choices;
        (self.side, self.passed)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Outer {
    #[serde(flatten)]
    priority: SuspendedPriority,
    ice: Option<Uid>,
    pending: Vec<Trigger>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) trigger_parent: Option<crate::EventRef>,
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
    bonuses: Vec<(Uid, i16)>,
    zero_intrinsic: bool,
    weakened: i16,
    protected: bool,
    #[serde(default)]
    matching_stack: u8,
    full_break: bool,
    skip: u8,
    blocked: bool,
    activated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    used: Vec<Uid>,
    advanced: Option<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spent_trash: Vec<Uid>,
    prevented: bool,
    index: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    temporary: Option<Box<EncounterCopy>>,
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

impl Run {
    /// An attachment carries a suspended encounter's ordinary increase
    /// through a nested encounter. Leave the original in its own frame so
    /// removing the attachment there cannot erase the parent's increase.
    pub(super) fn host_boosts(&self, uid: Uid) -> i16 {
        self.retained_boosts
            .iter()
            .chain(self.forced.iter().flat_map(|frame| &frame.boosts))
            .filter_map(|&(id, n)| (id == uid).then_some(n))
            .sum()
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
    pub(super) fn caller_depth(&self) -> Option<usize> {
        Some(match self.caller()? {
            Caller::Firing(row) => row.priority.depth,
            Caller::Encounter(outer) => outer.priority.depth,
            Caller::Action(action) => action.pending,
        })
    }

    pub(crate) fn waiting_on_access(&self, pending: usize) -> bool {
        self.caller_depth().is_some_and(|depth| pending <= depth)
    }

    /// CR 6.2.5d–e, 6.2.8c. A forced encounter or a separately fired
    /// subroutine borrows the underlying run's timing. It cannot give the
    /// Runner a new position during a breach or create a run of its own.
    pub(crate) fn can_move_to_position(&self) -> bool {
        use Window::*;
        let phase = self.borrowed_window().unwrap_or(self.phase);
        !self.off_run()
            && !self.single_access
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
        self.external
            .first()
            .filter(|row| row.encounters == 0)
            .map(|row| row.priority.phase)
            .or_else(|| self.forced.first().map(|outer| outer.priority.phase))
    }

    /// Firing an arrow outside its encounter does not move the Runner.
    /// A real nested encounter gets its own window until it returns.
    pub(super) fn external_window(&self) -> Option<Window> {
        self.external
            .iter()
            .find(|frame| frame.encounters == self.forced.len())
            .map(|frame| frame.priority.phase)
    }

    /// Nested encounters temporarily change the encountered ice but leave
    /// the traversal cursor at the interrupted movement window.
    pub(crate) fn traversal(&self) -> (Window, Option<Uid>) {
        let phase = self
            .borrowed_window()
            .unwrap_or_else(|| self.displayed_phase());
        let ice = self.forced.first().map_or(self.ice, |outer| outer.ice);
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
    let temporary = Uid::MAX - u32::from(g.runner_state.encounter_count);
    if g.piece(temporary).is_some() {
        return Err("Encounter limit reached");
    }
    let mut copy = Piece::issued(temporary, source.id);
    copy.handle = crate::state::encounter_handle(g.serial, g.runner_state.encounter_count);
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
    interrupt(g, server, false, false)?;
    enter(g, uid, copy)
}

fn enter(g: &mut Game, uid: Uid, temporary: Option<Box<EncounterCopy>>) -> Result<()> {
    let priority = SuspendedPriority::take(g)?;
    let mut short = Vec::new();
    let mut long = Vec::new();
    for boost in std::mem::take(&mut current(g)?.boosts) {
        if g.pump_retention(boost.0) == Some(breakers::Retention::Independent) {
            long.push(boost);
        } else {
            short.push(boost);
        }
    }
    let r = current(g)?;
    r.boosts = long;
    let index = r.active_encounter();
    r.forced.push(Outer {
        priority,
        temporary,
        ice: r.ice.replace(uid),
        index,
        pending: std::mem::take(&mut r.pending),
        trigger_parent: r.trigger_parent.take(),
        schedule: r.schedule.take(),
        subs: std::mem::take(&mut r.subs),
        copies: r.copies,
        bypassed: r.bypassed.take(),
        assigned: std::mem::take(&mut r.assigned),
        no_end: r.no_end.take(),
        added_types: std::mem::take(&mut r.added_types),
        card_types: std::mem::take(&mut r.card_types),
        boosts: short,
        bonuses: std::mem::take(&mut r.breaks.encounter_bonus),
        zero_intrinsic: std::mem::take(&mut r.zero_intrinsic),
        weakened: std::mem::take(&mut r.weakened),
        protected: r.printed_protected,
        matching_stack: r.matching_stack,
        full_break: r.full_break_triggered,
        skip: r.breaks.skip,
        blocked: r.breaks.blocked,
        activated: r.breaks.activated,
        used: std::mem::take(&mut r.breaks.used),
        advanced: r.advanced_before_removal,
        spent_trash: std::mem::take(&mut r.spent_trash),
        prevented: std::mem::take(&mut r.encounter_prevented),
    });
    g.side = Side::Runner;
    g.passed = false;
    encounter::enter(g)
}

pub(super) fn resume(g: &mut Game) -> Result<()> {
    let r = g.run.as_mut().ok_or("Missing run")?;
    let outer = r.forced.pop().ok_or("Missing outer encounter")?;
    let seat = outer.priority.restore(r);
    r.ice = outer.ice;
    r.pending = outer.pending;
    r.trigger_parent = outer.trigger_parent;
    r.schedule = outer.schedule;
    r.broke_subroutine |= r.subs.iter().any(|s| s.broken);
    r.subs = outer.subs;
    r.assigned = outer.assigned;
    r.copies = outer.copies;
    r.bypassed = outer.bypassed;
    r.no_end = outer.no_end;
    r.added_types = outer.added_types;
    r.card_types = outer.card_types;
    r.boosts.extend(outer.boosts);
    r.breaks.encounter_bonus = outer.bonuses;
    r.zero_intrinsic = outer.zero_intrinsic;
    r.weakened = outer.weakened;
    r.printed_protected = outer.protected;
    r.matching_stack = outer.matching_stack;
    r.full_break_triggered = outer.full_break;
    r.breaks.skip = outer.skip;
    r.breaks.blocked = outer.blocked;
    r.breaks.activated = outer.activated;
    r.breaks.used = outer.used;
    r.advanced_before_removal = outer.advanced;
    r.spent_trash = outer.spent_trash;
    r.encounter_prevented = outer.prevented;
    r.encounter_index = outer.index;
    r.apply_replacement(&g.servers);
    // A temporary face owns its own grants, even when its physical card
    // never moved. Drop them after restoring any suspended effects.
    if let Some(copy) = outer.temporary {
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

/// The live encounter and suspended frames store the same effects in
/// different places. Borrow just the installation-bound part of each.
/// Preserve any fired or broken instruction and its original row ID.
struct EncounterEffects<'a> {
    assigned: &'a mut Vec<Uid>,
    added_types: &'a mut Vec<(crate::Source, Uid, std::borrow::Cow<'static, str>)>,
    card_types: &'a mut Vec<(Uid, Kind)>,
    boosts: &'a mut Vec<(Uid, i16)>,
    bonuses: &'a mut Vec<(Uid, i16)>,
    used: &'a mut Vec<Uid>,
    spent_trash: &'a mut Vec<Uid>,
    subs: &'a mut [Sub],
}

impl EncounterEffects<'_> {
    fn forget(self, uid: Uid) {
        self.assigned.retain(|&source| source != uid);
        self.added_types.retain(|(_, ice, _)| *ice != uid);
        self.card_types.retain(|&(ice, _)| ice != uid);
        self.boosts.retain(|&(p, _)| p != uid);
        self.bonuses.retain(|&(p, _)| p != uid);
        self.used.retain(|&p| p != uid);
        self.spent_trash.retain(|&source| source != uid);
        for row in self.subs {
            // A host or root can supply a new row before the suspended
            // encounter refreshes. It must not inherit the old row's state.
            if row.origin == grants::RowOrigin::Source(uid) {
                row.origin = grants::RowOrigin::Source(grants::RETIRED);
            }
        }
    }
}

impl Run {
    /// Once this copy enters play again, an interrupted approach or
    /// encounter can finish but can no longer address an installed card.
    pub(crate) fn installed_ice(&mut self, uid: Uid) {
        self.including_suspended(|r| {
            // Bravado still counts the old pass. En Passant can only target
            // the new installation if it too is passed, earning its own slot.
            if let Some(passed) = r.passed_ice.iter_mut().find(|p| **p == uid) {
                *passed = grants::RETIRED;
            }
            for ice in std::iter::once(&mut r.ice).chain(r.forced.iter_mut().map(|f| &mut f.ice)) {
                if *ice == Some(uid) {
                    *ice = None;
                }
            }
        });
    }

    /// The encounter remembers that its ice was advanced, even if the
    /// counters leave while a different encounter is resolving.
    pub(crate) fn advanced_ice_left(&mut self, uid: Uid) {
        if self.ice == Some(uid) {
            self.advanced_before_removal = Some(uid);
        }
        for outer in &mut self.forced {
            if outer.ice == Some(uid) {
                outer.advanced = Some(uid);
            }
        }
    }

    /// A physical card can return with the same UID. Its new installation
    /// inherits no temporary effects, even from a suspended encounter.
    pub(crate) fn forget_installation(&mut self, piece: &Piece) {
        let uid = piece.uid;
        grants::forget_ice(self, uid);
        // A delayed trash follows its target. An unchosen active Runner
        // reaction follows its source. Both can be waiting in an outer frame.
        self.trash_on_end.retain(|t| t.target != uid);
        let keep = |t: &Trigger| match t.event {
            RunEvent::Trash(target) => target != uid,
            _ => {
                t.uid != uid
                    || piece.id.card().side != Side::Runner
                    || !matches!(t.observer(self.source), crate::runner::Observer::Active)
            }
        };
        self.pending.retain(keep);
        self.corp_end.retain(keep);
        self.breaks.forget_installation(uid);
        for target in [
            &mut self.last_encountered,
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
        self.ice_boosts.retain(|(_, _, ice, _)| *ice != uid);
        self.ice_strength.retain(|&(ice, _)| ice != uid);
        self.lasting_strength
            .retain(|(target, _, _)| target.uid != uid);
        self.rezzed_on_approach.retain(|&ice| ice != uid);
        self.rezzed_ice.retain(|&ice| ice != uid);
        self.broken_ice.retain(|&ice| ice != uid);
        self.printed_limits.retain(|&(ice, _)| ice != uid);
        self.disabled.retain(|&program| program != uid);
        self.break_locks.retain(|lock| lock.target.uid != uid);
        self.activated.retain(|&source| source != uid);
        self.retained_boosts.retain(|&(p, _)| p != uid);
        self.marked_programs.retain(|&program| program != uid);
        self.used_breakers.retain(|&program| program != uid);
        EncounterEffects {
            assigned: &mut self.assigned,
            added_types: &mut self.added_types,
            card_types: &mut self.card_types,
            boosts: &mut self.boosts,
            bonuses: &mut self.breaks.encounter_bonus,
            used: &mut self.breaks.used,
            spent_trash: &mut self.spent_trash,
            subs: &mut self.subs,
        }
        .forget(uid);
        for frame in &mut self.forced {
            frame.pending.retain(keep);
            EncounterEffects {
                assigned: &mut frame.assigned,
                added_types: &mut frame.added_types,
                card_types: &mut frame.card_types,
                boosts: &mut frame.boosts,
                bonuses: &mut frame.bonuses,
                used: &mut frame.used,
                spent_trash: &mut frame.spent_trash,
                subs: &mut frame.subs,
            }
            .forget(uid);
        }
    }

    pub(super) fn resolving_assignment(&self, source: Uid) -> bool {
        let active = |phase: Window, assigned: &[Uid]| {
            phase.name() == "encounter-ice"
                && phase != Window::LeaveEncounter
                && assigned.contains(&source)
        };
        active(self.phase, &self.assigned)
            || self
                .forced
                .iter()
                .any(|r| active(r.priority.phase, &r.assigned))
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
            .find(|outer| task < outer.priority.depth)
            .map_or_else(|| self.active_encounter(), |outer| outer.index)
    }

    pub(crate) fn active_encounter(&self) -> u16 {
        if self.encounter_index == 0 {
            self.encounters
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
        interrupt(g, &server, false, false)?;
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
