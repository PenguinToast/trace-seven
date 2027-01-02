//! Enter the encountered ice and fire each unbroken row in order.
//! Subroutine choices keep the current row marked fired until they resume.
mod offer;
pub use offer::{RowChoice, RowOperation};

use super::at_pass::Passage;
use super::breakers::{live, retain_run_boosts};
use super::*;
use trace7_cards::ice::{AfterDamage, Penalty};
use trace7_cards::{Ice, Subroutine, ice::Row};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    pub source: Uid,
    pub site: String,
    pub spent: bool,
}

impl Game {
    /// Unanswered turn previews are private. A committed assignment remains
    /// visible through the first encounter, including its suspended choices.
    pub(crate) fn assigned_server(&self, source: Uid) -> Option<(&str, bool)> {
        let assignment = self
            .runner_state
            .turn_effects
            .assignments
            .iter()
            .find(|a| a.source == source && self.server(&a.site).is_some())?;
        let resolving = self
            .run
            .as_ref()
            .is_some_and(|r| r.resolving_assignment(source));
        Some((&assignment.site, assignment.spent && !resolving))
    }

    pub fn server_choice(&self, card: &crate::Piece) -> Option<(&str, &'static str)> {
        if let Some(rule) = definition(card.id)?.assignment {
            let (site, spent) = self.assigned_server(card.uid)?;
            return (!spent).then_some((site, rule.preview));
        }
        self.locked_server(card)
            .filter(|(site, _)| self.server(site).is_some())
    }

    /// The active face-up source replacing this ice's subroutines. A row
    /// can retain its settled label even after that source leaves play.
    pub fn assigned_sub(&self, ice: Uid) -> Option<&crate::Piece> {
        let r = self.run.as_ref()?;
        if r.ice != Some(ice)
            || !matches!(
                r.phase,
                Window::EncounterIce | Window::Fire | Window::Bypass
            )
        {
            return None;
        }
        // Suspending an encounter does not end the assignment. Its
        // replacement applies to rows in a nested encounter as well.
        self.runner_state
            .turn_effects
            .assignments
            .iter()
            .find_map(|assignment| {
                let source = assignment.source;
                (!self.suppressed(source) && r.resolving_assignment(source))
                    .then(|| self.rig.iter().find(|p| p.uid == source && p.faceup))?
            })
    }
}

pub(super) fn ice(g: &Game) -> Result<(Uid, Ice)> {
    let uid = active(g)?.ice.ok_or("Missing ice")?;
    let p = g.piece(uid).ok_or("Ice left play")?;
    let d = g.ice_text(p).ok_or("Missing ice text")?;
    Ok((uid, d))
}

/// Resolves before the movement priority window in all three paths:
/// an unrezzed ice, a bypass, and a regular encounter.
pub(super) fn movement(g: &mut Game, pass: Option<Passage>) -> Result<()> {
    current(g)?.movement(pass.map(Passage::ice));
    let Some(pass) = pass else { return Ok(()) };
    // Register against the passed copy before a swap can change its server.
    // The active side resolves first on the LIFO effect stack.
    if g.active == Side::Runner {
        g.pass_ice_reactions(pass)?;
        super::at_pass::notify(g, pass)
    } else {
        super::at_pass::notify(g, pass)?;
        g.pass_ice_reactions(pass)
    }
}

pub(super) fn enter(g: &mut Game) -> Result<()> {
    let (uid, _) = ice(g)?;
    let p = g.piece(uid).ok_or("Missing ice")?;
    if !p.rezzed {
        return movement(g, Some(Passage::Unencountered(uid)));
    }
    let encounter = g.record_occurrence(crate::Occurrence::Encountered {
        ice: crate::Source::from(p),
        forced: active(g)?.forced_encounter(),
    });
    current(g)?.trigger_parent = encounter;
    g.runner_state.this_turn.encounter_count = g
        .runner_state
        .this_turn
        .encounter_count
        .checked_add(1)
        .ok_or("Too many encounters")?;
    let r = current(g)?;
    grants::entering(r, uid);
    // Number encounters once per attack, including encounters during a
    // second breach. The window retains its own index on suspension.
    let owner = r.run_effects_mut();
    owner.encounters = owner
        .encounters
        .checked_add(1)
        .ok_or("Too many encounters")?;
    owner.last_encountered = Some(uid);
    let ordinal = owner.encounters;
    r.encounter_index = ordinal
        .checked_sub(r.legacy_encounter_base)
        .ok_or("Invalid encounter base")?;
    let p = g.piece(uid).ok_or("Missing ice")?;
    let mut next = g.next_row;
    let rows = layout(g, p, true)
        .map(|(origin, row)| new_sub(&mut next, origin, row))
        .collect::<Result<Vec<_>>>()?;
    g.next_row = next;
    if g.runner_state.this_turn.encounter_count == 1 {
        let delta = g.current_modifiers().find_map(|m| match m {
            trace7_cards::Modifier::FirstEncounterStrength(n) => Some(n),
            _ => None,
        });
        if let Some(delta) = delta {
            current(g)?.strengthen(uid, delta);
        }
    }
    let r = g.run.as_mut().ok_or("Missing run")?;
    r.assigned.clear();
    for assignment in &mut g.runner_state.turn_effects.assignments {
        if assignment.site == r.server && !assignment.spent {
            assignment.spent = true;
            r.assigned.push(assignment.source);
        }
    }
    r.subs = rows;
    r.advanced_before_removal = None;
    r.full_break = Default::default();
    r.spent_trash.clear();
    // These limits belong to the encounter, including its initial bypass
    // and reaction decisions. A nested encounter has its own allowances.
    r.begin_encounter();
    r.run_effects_mut().jack_until_encounter = false;
    r.printed_protected = false;
    r.matching_stack = 0;
    r.open(Window::EncounterIce);
    if active(g)?.bypass_once == Some(uid) {
        current(g)?.bypass_once = None;
        if routes::can_bypass(g, uid) {
            return routes::pass_bypassed(g, uid);
        }
    }
    if active(g)?.prepaid_bypass == Some(uid) {
        current(g)?.prepaid_bypass = None;
        if routes::can_bypass(g, uid) {
            return routes::pass_bypassed(g, uid);
        }
    }
    ordinary_encounter(g, uid)
}

impl Game {
    /// Historical saves use the same encounter command for a required
    /// loss and an actual spend. Read the originating trace, never the
    /// currently approached ice or the caption on the button.
    pub fn encounter_click_loss(&self, clicks: u8) -> bool {
        use trace7_cards::trace::Consequence;
        let Some(run) = self
            .run
            .as_ref()
            .filter(|r| r.phase == Window::EncounterToll)
        else {
            return false;
        };
        let stake = run
            .focus
            .and_then(|uid| self.piece(uid))
            .and_then(|card| definition(card.id)?.trace?.on_success);
        matches!(stake, Some(Consequence::LoseClicksOrEnd(n)) if n == clicks)
    }

    pub fn run_bypass(&self) -> Option<&'static trace7_cards::BypassLimit> {
        let r = self.run.as_ref()?.effect_owner();
        let p = r.instruction_source(self)?;
        definition(p.id)?
            .run_notes
            .bypass_limit(r.run_effects().encounters.into(), self.threat().into())
    }

    pub(crate) fn answer_bypass(&mut self, yes: bool) -> Result<()> {
        let uid = active(self)?.ice.ok_or("Missing ice")?;
        if !yes {
            return routes::next_bypass(self);
        }
        let (cost, _) = self
            .run_bypass()
            .and_then(|l| l.click_prompt)
            .ok_or("Missing bypass offer")?;
        self.spend_instruction(crate::Side::Runner, cost)?;
        routes::pass_bypassed(self, uid)
    }
}

fn ordinary_encounter(g: &mut Game, uid: Uid) -> Result<()> {
    if routes::offer_bypass(g, uid)? {
        return Ok(());
    }
    start_triggers(g, uid, true)
}

fn new_sub(next: &mut u64, origin: grants::RowOrigin, row: Row) -> Result<Sub> {
    *next = next.checked_add(1).ok_or("Too many subroutines")?;
    Ok(Sub {
        id: RowId(*next),
        origin,
        granted: row.is_granted(),
        ..Sub::default()
    })
}

/// Match physical sources and the order of duplicates within each source.
/// Live refresh and historical projection must agree, but only live refresh
/// may allocate new row identities. The common unchanged layout is linear
/// and requires no extra storage.
pub fn row_matcher<'a>(
    before: impl Iterator<Item = grants::RowOrigin> + 'a,
) -> impl FnMut(grants::RowOrigin) -> Option<usize> + 'a {
    use std::collections::{HashMap, VecDeque};
    let mut before = before.enumerate().peekable();
    let mut unmatched = None;
    move |origin| {
        if unmatched.is_none()
            && let Some((index, _)) = before.next_if(|&(_, row)| row == origin)
        {
            return Some(index);
        }
        let slots = unmatched.get_or_insert_with(|| {
            let mut slots = HashMap::<_, VecDeque<usize>>::new();
            for (index, row) in before.by_ref() {
                slots.entry(row).or_default().push_back(index);
            }
            slots
        });
        slots.get_mut(&origin).and_then(VecDeque::pop_front)
    }
}

fn align<'a>(
    saved: &'a [Sub],
    desired: impl Iterator<Item = (grants::RowOrigin, Row)> + 'a,
) -> impl Iterator<Item = (grants::RowOrigin, Row, Option<usize>)> + 'a {
    let mut previous = row_matcher(saved.iter().map(|s| s.origin));
    desired.map(move |(origin, row)| (origin, row, previous(origin)))
}

pub(crate) fn refresh_rows(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    let Some(card) = r.ice.and_then(|uid| g.piece(uid)).filter(|p| p.rezzed) else {
        return Ok(());
    };
    let mut next = g.next_row;
    let rows = {
        let mut desired = align(&r.subs, layout(g, card, true)).peekable();
        let mut matched = 0;
        while desired
            .peek()
            .is_some_and(|(_, _, slot)| *slot == Some(matched))
        {
            matched += 1;
            desired.next();
        }
        if matched == r.subs.len() && desired.peek().is_none() {
            return Ok(());
        }
        let mut rows = Vec::with_capacity(r.subs.len());
        rows.extend_from_slice(&r.subs[..matched]);
        for (origin, row, slot) in desired {
            let sub = match slot {
                Some(i) => r.subs[i],
                None => new_sub(&mut next, origin, row)?,
            };
            rows.push(sub);
        }
        rows
    };
    g.next_row = next;
    current(g)?.subs = rows;
    Ok(())
}

pub(super) fn start_triggers(g: &mut Game, uid: Uid, include_runner: bool) -> Result<()> {
    let encounter = current(g)?.trigger_parent.take();
    g.during_event(encounter, |g| encounter_reactions(g, uid, include_runner))
}

fn encounter_reactions(g: &mut Game, uid: Uid, include_runner: bool) -> Result<()> {
    // Push the inactive player's reactions first. On Corp turns a Grail
    // reveal can add rows before Runner abilities count them.
    for side in [g.active.other(), g.active] {
        if side == Side::Runner {
            if include_runner {
                crate::runner::notify_on(g, Event::EncounteredIce, Some(uid))?;
            } else {
                // Mixed orders already resolved the Runner's instructions.
                crate::runner::check_host_costs(g)?;
            }
        } else {
            g.trigger_conditions(uid, Event::HostEncountered)?;
            g.trigger_ice_roots(uid, Event::EncounteredHere)?;
            if g.piece(uid)
                .is_some_and(|p| g.matches_trigger(p, Event::Encountered))
            {
                let run = current(g)?;
                run.encounter_prevented = false;
                let owner = run.encounter_owner();
                g.queue
                    .push_reaction(crate::effects::Task::EncounterAbility(uid), Some(owner));
                crate::runner::notify_on(g, Event::BeforeEncounterAbility, Some(uid))?;
            }
        }
    }
    Ok(())
}

impl EncounterOwner {
    /// The Runner's simultaneous entry reactions also share their lifetime.
    /// Encounter-end and break rewards are earned in different windows.
    pub(crate) fn runner_entry(event: Event) -> bool {
        matches!(
            event,
            Event::EncounterFromHeap
                | Event::EncounteredIce
                | Event::OwnEncounter
                | Event::OwnFirstEncounter
                | Event::FirstEncounterThisRun
                | Event::EncounterAfterRez
                | Event::HostEncountered
        )
    }

    fn entry(event: Event) -> bool {
        matches!(
            event,
            Event::Encountered | Event::EncounteredHere | Event::BeforeEncounterAbility
        ) || Self::runner_entry(event)
    }

    pub(crate) fn reaction(g: &Game, event: Event, subject: Option<Uid>) -> Option<Self> {
        if subject.is_some() && Self::entry(event) {
            Self::current(g)
        } else {
            None
        }
    }
}

impl Game {
    /// Closing the encounter expires its pending reactions (CR 9.2.8f).
    /// The run can still show the same ice while passing it or ending.
    /// Only the initial trigger carries the subject. Instructions already
    /// resolving and effects earned on exit have their own continuations.
    pub(crate) fn encounter_trigger_expired(
        &self,
        event: Event,
        subject: Option<Uid>,
        owner: Option<EncounterOwner>,
    ) -> bool {
        let Some(ice) = subject else { return false };
        // Older checkpoints carried only the subject. Keep their physical
        // and phase checks without guessing the owner from another window.
        if !EncounterOwner::entry(event) {
            return false;
        }
        if owner.is_some_and(|o| !o.is_current(self)) {
            return true;
        }
        // A mixed bypass order or an unanswered entry cost can still
        // belong to this encounter. A completed bypass cannot.
        let Some(run) = &self.run else { return true };
        !matches!(
            run.phase,
            Window::EncounterIce | Window::Bypass | Window::Enter | Window::EncounterToll
        ) || run.bypassed == Some(ice)
            || run.displaced()
            || self.rezzed_encounter_ice().is_none_or(|p| p.uid != ice)
    }
}

impl Run {
    /// After encounter priority, direct damage followed by an end-run
    /// row can close the run before another opportunity to spend counters.
    pub(crate) fn damage_before_end_run(&self, g: &Game) -> Option<usize> {
        if self.phase != Window::EncounterIce
            || self.subs.len() < 2
            || self.displaced()
            || self.subroutine_end_prevented()
        {
            return None;
        }
        let ice = g.piece(self.ice?)?;
        if !ice.rezzed || self.bypassed == Some(ice.uid) || g.assigned_sub(ice.uid).is_some() {
            return None;
        }
        let mut damage = 0;
        for (_, row) in self
            .subs
            .iter()
            .zip(live_subroutines(g, ice))
            .skip(usize::from(self.allowances.skip))
            .filter(|(s, _)| live(s))
            .skip(usize::from(self.spec.stop_first_subroutine))
        {
            match row.instruction {
                Subroutine::Damage(hit)
                    if hit.requires.is_none() && matches!(hit.after, AfterDamage::Continue) =>
                {
                    damage += usize::from(hit.amount);
                }
                Subroutine::EndRun => return Some(damage),
                _ => return None,
            }
        }
        None
    }

    pub fn strengthen(&mut self, uid: Uid, bonus: i16) {
        self.run_effects_mut().strengthen(uid, bonus);
    }
}

impl RunEffects {
    pub(crate) fn strengthen(&mut self, uid: Uid, bonus: i16) {
        if let Some((_, n)) = self.ice_strength.iter_mut().find(|(id, _)| *id == uid) {
            *n += bonus;
        } else {
            self.ice_strength.push((uid, bonus));
        }
    }
}

impl Run {
    fn movement(&mut self, passed: Option<Uid>) {
        self.no_end = None;
        self.added_types.clear();
        self.card_types.clear();
        self.record_broken_rows();
        if let Some(uid) = passed {
            self.passed += 1;
            if !self.has_passed_ice(uid) {
                self.run_effects_mut()
                    .passed_ice
                    .push(InstallationRef::bind(uid));
            }
        }
        self.allowances.blocked = false;
        self.open(Window::Movement);
    }
}

pub(super) fn continue_firing(g: &mut Game) -> Result<()> {
    g.side = Side::Runner;
    current(g)?.open(Window::Fire);
    Ok(())
}

/// Only for entry and toll decisions. Elsewhere Pay can belong to the
/// Corp, and taking a tag can be a preventable consequence.
pub(super) fn payable(g: &Game, choice: Choice) -> bool {
    match choice {
        Choice::Pay(n) => n <= available(g),
        Choice::Spend(n) => n <= g.runner.clicks,
        Choice::TakeTags(_) => !g.cannot_pay_tag(),
        _ => true,
    }
}

pub(super) fn offer_payment(g: &mut Game, uid: Uid, cost: i16, penalty: Penalty) -> Result<()> {
    offer_toll(g, uid, Choice::Pay(cost), penalty)
}

pub(super) fn offer_clicks(g: &mut Game, uid: Uid, clicks: u8, penalty: Penalty) -> Result<()> {
    offer_toll(g, uid, Choice::Spend(clicks), penalty)
}

fn offer_toll(g: &mut Game, uid: Uid, cost: Choice, penalty: Penalty) -> Result<()> {
    // An older save can resume a trace during run-end cleanup. Its bids
    // still count, but there is no run to keep alive or end a second time.
    if penalty == Penalty::EndRun && g.run.as_ref().is_some_and(|r| r.phase == Window::RunEnd) {
        return Ok(());
    }
    if !payable(g, cost) {
        return resolve_penalty(g, uid, penalty);
    }
    // Paying on entry returns priority to the Runner. Paying a fired row
    // continues at the next unresolved subroutine instead.
    let phase = match active(g)?.phase {
        Window::Fire => Window::IceToll,
        window if window.paid().is_some() => {
            // A paid ability may demand clicks during another ice's
            // encounter or outside an encounter entirely.
            let side = g.side;
            current(g)?.toll_resume = Some((window, side));
            g.side = Side::Runner;
            Window::EncounterToll
        }
        _ => return Err("Unexpected ice cost"),
    };
    current(g)?.ask(phase, uid, [cost, Choice::Resolve(penalty)]);
    Ok(())
}

fn resolve_penalty(g: &mut Game, uid: Uid, penalty: Penalty) -> Result<()> {
    match penalty {
        Penalty::EndRun => super::end_from_card(g, uid),
        Penalty::Tag => g.tag(1),
        Penalty::TrashProgram => targets::trash(g, uid, trace7_cards::ice::Trash::PROGRAM),
        Penalty::NetDamage(n) => g.offer_damage(
            Some(uid),
            usize::from(n),
            trace7_cards::behavior::Damage::Net,
            crate::prevention::After::Continue,
        ),
    }
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    match (active(g)?.phase, a) {
        (phase @ (IceToll | EncounterToll), Encounter(option)) => {
            let source = active(g)?.focus.ok_or("Missing toll source")?;
            let loss = matches!(option, Choice::Spend(n) if g.encounter_click_loss(n));
            let (window, side) = current(g)?.toll_resume.take().unwrap_or((
                if phase == IceToll { Fire } else { EncounterIce },
                Side::Runner,
            ));
            current(g)?.open(window);
            g.side = side;
            match option {
                Choice::Pay(cost) => crate::pay::demand(g, cost)?,
                Choice::Spend(n) if loss => g.lose_clicks(crate::Side::Runner, n)?,
                Choice::Spend(n) => g.spend_instruction(crate::Side::Runner, n)?,
                Choice::Resolve(penalty) => resolve_penalty(g, source, penalty)?,
                _ => return Err("Invalid payment"),
            }
        }
        (CorpContinue | SufferDamage, Encounter(Choice::EndRun)) => {
            let uid = active(g)?.focus.ok_or("Missing ice source")?;
            continue_firing(g)?;
            super::end_from_card(g, uid)?;
        }
        (CorpContinue, Encounter(Choice::CoreDamage(offer))) => {
            let source = active(g)?.focus.ok_or("Missing ice source")?;
            continue_firing(g)?;
            if offer.chooser() == Side::Runner {
                return g.damage_cost(1, trace7_cards::behavior::Damage::Core);
            }
            g.damage_from(source, 1, trace7_cards::behavior::Damage::Core)?;
        }
        (PayOrTrash, Encounter(Choice::Pay(n))) => {
            continue_firing(g)?;
            crate::pay::demand(g, n)?;
        }
        (PayOrTrash, Encounter(Choice::TrashOwn)) => {
            let r = current(g)?;
            r.phase = SelectTrash;
            r.trash = Some(trace7_cards::ice::Trash::OWN);
        }
        (CorpContinue, Encounter(Choice::Pay(n))) => {
            g.pay(Side::Corp, n)?;
            continue_firing(g)?;
        }
        (JackOutOrDamage(n), Action::Answer(jack_out)) => {
            if jack_out {
                return super::jack_out(g);
            }
            let source = active(g)?.focus.ok_or("Missing damage source")?;
            continue_firing(g)?;
            resolve_penalty(g, source, Penalty::NetDamage(n))?;
        }
        (LeaveIce, Action::Answer(true)) => return super::jack_out(g),
        (Enter, Encounter(Choice::EndRun)) => {
            let source = active(g)?.focus.ok_or("Missing run stop source")?;
            current(g)?.open(EncounterIce);
            super::end_from_card(g, source)?;
        }
        (SufferDamage, Encounter(Choice::TakeDamage(n))) => {
            g.damage_cost(usize::from(n), trace7_cards::behavior::Damage::Net)?;
            current(g)?.open(Fire);
        }
        (Enter, Encounter(Choice::AcceptTag(n))) => {
            current(g)?.open(EncounterIce);
            g.tag(n.into())?;
        }
        (Enter, Encounter(Choice::TakeTags(n))) => {
            g.unpreventable_tag(n)?;
            current(g)?.open(EncounterIce);
        }
        (AvoidTag, Encounter(Choice::TakeTags(n))) => {
            g.tag(n.into())?;
            current(g)?.open(Fire);
        }
        (AvoidTag, Encounter(Choice::Pay(n))) => {
            crate::pay::demand_for(g, n, crate::PaymentReason::AvoidTag)?;
            current(g)?.open(Fire);
        }
        (LeaveIce, Action::Answer(false)) => current(g)?.open(Fire),
        _ => return Err("Invalid encounter action"),
    }
    Ok(())
}

impl Run {
    /// The replacement still holds the approached position but was never
    /// encountered. Keep priority open without identifying it as a target.
    pub fn replacement_in_place<'g>(&self, g: &'g Game) -> Option<&'g crate::Piece> {
        self.replacement_at_slot(&g.servers)
    }

    pub(super) fn replacement_at_slot<'g>(
        &self,
        servers: &'g [crate::Server],
    ) -> Option<&'g crate::Piece> {
        let replacement = self.active_replacement()?;
        let piece = servers
            .iter()
            .find(|s| s.id == self.server)?
            .ice
            .get(self.position.checked_sub(1)?)?;
        (crate::Source::from(piece) == replacement).then_some(piece)
    }
}

pub(super) fn leave(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    let passing = if let Some(replacement) = r.active_replacement() {
        let present = r.replacement_in_place(g).map(|_| replacement.uid);
        let r = current(g)?;
        r.replacement_ice = None;
        r.ice = present;
        present.map(Passage::Unencountered)
    } else {
        r.ice
            .filter(|&uid| g.installed().any(|p| p.uid == uid))
            .map(Passage::Encountered)
    };
    retain_run_boosts(g)?;
    let r = current(g)?;
    r.weakened = 0;
    r.zero_intrinsic = false;
    if !r.forced.is_empty() {
        return super::forced::resume(g);
    }

    movement(g, passing)
}

/// Advance one printed row. A payment, install or optional jack-out can
/// pause here, so mark the row fired before yielding the decision.
fn unranked(run: &Run) -> impl Iterator<Item = usize> + '_ {
    run.subs
        .iter()
        .enumerate()
        .skip(usize::from(run.allowances.skip))
        .filter_map(|(i, s)| (live(s) && s.fire_rank == 0).then_some(i))
}

pub(crate) fn firing_options(g: &Game, out: &mut Vec<Action>) {
    if let Some(r) = &g.run {
        out.extend(unranked(r).map(|i| Action::Encounter(Choice::Sub(i))));
    }
}

/// Commit the whole order before any row can fire or alter another row.
pub(crate) fn rank_subroutine(g: &mut Game, index: usize) -> Result<()> {
    let r = current(g)?;
    let count = unranked(r).count();
    if count < 2 || !unranked(r).any(|i| i == index) {
        return Err("Invalid firing order");
    }
    r.subs[index].fire_rank = count;
    if count == 2 {
        let last = unranked(r).next().ok_or("Missing remaining subroutine")?;
        r.subs[last].fire_rank = 1;
        Ok(())
    } else {
        let ice = r.ice.ok_or("Missing ice")?;
        g.ask(Side::Runner, Side::Corp, ice, Effect::ChooseFiringOrder)
    }
}

pub(super) fn fire(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    // The encounter can outlive the installation. Its end effects still
    // resolve, but only a live, rezzed encounter target can fire a row.
    let firing = r.ice.filter(|&uid| {
        r.bypassed != Some(uid)
            && g.installed()
                .chain(r.temporary_ice())
                .any(|p| p.uid == uid && p.rezzed)
    });
    let first = usize::from(r.allowances.skip);
    if let Some(uid) = firing
        && unranked(r).nth(1).is_some()
        && !r.subs.iter().any(|s| s.fire_rank > 0)
        && crate::runner::active(g).any(|p| {
            definition(p.id).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::ChooseFiringOrder)
            })
        })
    {
        return g.ask(Side::Runner, Side::Corp, uid, Effect::ChooseFiringOrder);
    }
    let r = current(g)?;
    let next = r
        .subs
        .iter()
        .enumerate()
        .skip(first)
        .filter(|(_, row)| live(row))
        .min_by_key(|(_, row)| std::cmp::Reverse(row.fire_rank))
        .map(|(i, _)| i);
    let Some((uid, index)) = firing.zip(next) else {
        // An encounter-end choice can redirect the run. Resolve it before
        // recording the pass, informing observers, or consuming a slot.
        let bypassed = r.bypassed.is_some() && r.bypassed == r.ice;
        r.open(Window::LeaveEncounter);
        super::cascade::leave(g);
        // A bypass ends the encounter in its own window, before movement.
        if !bypassed {
            super::delayed::end_encounter(g)?;
        }
        return crate::runner::after_break(g);
    };
    r.subs[index].no_end = r.subroutine_end_prevented();
    r.subs[index].fired = true;
    if std::mem::take(&mut r.spec.stop_first_subroutine) {
        // Ignore the first subroutine that actually fires. Broken rows do
        // not consume this effect and a fully broken ice carries it forward.
        super::cascade::sync(g, uid);
        return Ok(());
    }
    fire_row(g, uid, index, false)
}

/// Fire the original printed row even if granted prefixes or copies moved it.
pub(crate) fn fire_printed(g: &mut Game, uid: Uid, printed: u16) -> Result<()> {
    if g.active_run().is_none() {
        return Ok(());
    }
    let p = g.piece(uid).ok_or("Missing ice")?;
    let index = live_subroutines(g, p).position(|row| {
        matches!(row.label, trace7_cards::ice::RowLabel::Printed(i) if i == usize::from(printed))
    });
    if let Some(i) = index {
        fire_row(g, uid, i, true)?;
    }
    Ok(())
}

/// A copied subroutine belongs to the chosen card, but does not consume
/// any row of that card or restart the current encounter.
pub(super) fn fire_row(g: &mut Game, uid: Uid, index: usize, copied: bool) -> Result<()> {
    let piece = g.piece(uid).ok_or("Missing ice")?;
    let instruction = live_subroutines(g, piece)
        .nth(index)
        .ok_or("Invalid firing row")?;
    resolve_row(g, uid, index, copied, instruction)
}

impl crate::effects::Task {
    /// Capture spending restrictions at firing time. The firing retains its
    /// own source even if the ice moves before a nested choice is answered.
    pub fn subroutine_resolved(g: &Game, ice: Uid) -> Result<Self> {
        let blocks_spending = g.piece(ice).is_some_and(|p| {
            p.rezzed
                && !g.suppressed(ice)
                && definition(p.id).is_some_and(|d| d.blocks_sub_spending(g.threat()))
        });
        Ok(Self::SubroutineResolved {
            run: RunOwner::current(g).ok_or("Missing firing run")?,
            ice,
            blocks_spending,
        })
    }
}

pub(super) fn resolve_row(
    g: &mut Game,
    uid: Uid,
    index: usize,
    copied: bool,
    instruction: Row,
) -> Result<()> {
    current(g)?.copied_rule = None;
    let replacement = if copied {
        None
    } else {
        g.assigned_sub(uid).map(crate::Source::from)
    };
    if copied {
        g.start_nested_source(uid, crate::Cause::Subroutine);
    } else {
        g.start_source(uid, crate::Cause::Subroutine);
    }
    if let Some(firing) = g.record_occurrence(crate::Occurrence::Fired {
        index,
        copied,
        replaced_by: replacement,
    }) {
        // The instruction can pause across bids or choices. Keep its
        // causal parent until this invocation completes or is replaced.
        g.queue.resume_event(firing);
        super::cascade::firing(g, firing, index, copied, instruction);
    }
    g.queue
        .push(crate::effects::Task::subroutine_resolved(g, uid)?);
    use Subroutine::*;
    let sub = if let Some(id) = replacement.map(|c| c.print)
        && let Some(rule) = definition(id).and_then(|d| d.assignment)
    {
        current(g)?.subs[index].replacement = Some(id);
        Damage(trace7_cards::ice::Hit::net(rule.net))
    } else {
        instruction.instruction
    };
    let label = instruction.label;
    let host = g.instruction_print(uid).ok_or("Missing ice")?;
    let print = if replacement.is_some() {
        host
    } else {
        instruction.text_print(host)
    };
    if print != host {
        current(g)?.copied_rule = Some((uid, print));
    }
    match sub {
        Trace(_) => {
            let row = trace7_cards::ice::Template::capture(print, label)
                .ok_or("Invalid trace template")?;
            crate::trace::begin(
                g,
                uid,
                trace7_cards::trace::Bid {
                    row: Some(row),
                    ..trace7_cards::trace::Bid::ABILITY
                },
            )?;
        }
        EndRun => super::end_from_card(g, uid)?,
        Copy(scope) => copying::offer(g, uid, scope)?,
        Choose { first, otherwise } => targets::choose(g, uid, first, otherwise)?,
        GrantOtherIce => current(g)?
            .run_effects_mut()
            .grants
            .push(grants::Grant::Other(InstallationRef::bind(uid), print)),
        GrantNextIce => current(g)?
            .run_effects_mut()
            .grants
            .push(grants::Grant::Next(print)),
        CopyNextRows => {
            let r = current(g)?.run_effects_mut();
            r.next_copies = r.next_copies.checked_add(1).ok_or("Too many copied rows")?;
        }
        LoseClicks(n) => g.lose_clicks(crate::Side::Runner, n)?,
        Resolve(effects) => {
            let source = crate::Source::from(g.piece(uid).ok_or("Missing firing ice")?);
            g.queue.extend(
                effects
                    .iter()
                    .rev()
                    .map(|&effect| crate::effects::Task::SubroutineEffect { source, effect }),
            );
        }
        PayOr { credits, penalty } => offer_payment(g, uid, credits, penalty)?,
        NetUnlessJackOut(amount) if active(g)?.jack_locked() || !active(g)?.can_afford_exit(g) => {
            resolve_penalty(g, uid, Penalty::NetDamage(amount))?;
        }
        NetUnlessJackOut(amount) => {
            let r = current(g)?;
            r.open(Window::JackOutOrDamage(amount));
            r.focus = Some(uid);
        }
        CorpPayToContinue(cost) => {
            if g.corp.credits < cost {
                return super::end_from_card(g, uid);
            }
            current(g)?.ask(
                Window::CorpContinue,
                uid,
                [Choice::Pay(cost), Choice::EndRun],
            );
            g.side = Side::Corp;
        }
        CoreOrEnd(offer) => {
            let chooser = offer.chooser();
            if chooser == Side::Runner && (g.runner.hand.is_empty() || g.damage_cost_blocked()) {
                return super::end_from_card(g, uid);
            }
            current(g)?.ask(
                Window::CorpContinue,
                uid,
                [Choice::CoreDamage(offer), Choice::EndRun],
            );
            g.side = chooser;
        }
        PayOrTrash(cost) => {
            if available(g) < cost {
                if !g.rig.is_empty() {
                    let r = current(g)?;
                    r.open(Window::SelectTrash);
                    r.focus = Some(uid);
                    r.trash = Some(trace7_cards::ice::Trash::OWN);
                }
            } else if g.rig.is_empty() {
                crate::pay::mandatory(g, cost)?;
            } else {
                current(g)?.ask(
                    Window::PayOrTrash,
                    uid,
                    [Choice::Pay(cost), Choice::TrashOwn],
                );
            }
        }
        RunnerGain(amount) => g.gain(Side::Runner, amount)?,
        // The live row was selected above. Its card callback is part of
        // that row, even on an ice whose non-subroutine text is blank.
        // Borrowed rows use their own instructions on the firing copy.
        OnFire(_) => g.enqueue_effects(
            Side::Corp,
            uid,
            Some(Event::Subroutine),
            trace7_cards::effects(print, Event::Subroutine),
        ),
        IfSubtype(kind, _, effects) => {
            if g.piece(uid).is_some_and(|card| g.ice_has_type(card, kind)) {
                g.effects(Side::Corp, uid, effects)?;
            }
        }
        Dynamic(_, instruction) => {
            let card = g.piece(uid).ok_or("Missing source")?;
            if let Some(next) = instruction(&IceContext::new(g, card)) {
                g.effects(Side::Corp, uid, &[next])?;
            }
        }
        Strengthen(amount) => {
            // Ice installed later in the run was outside this effect's scope.
            let origin = g
                .queue
                .origin()
                .filter(|o| matches!(o.cause, crate::Cause::Subroutine(card) if card.uid == uid))
                .filter(|_| g.piece(uid).is_some_and(|ice| ice.rezzed || ice.faceup));
            let run = g.run.as_mut().ok_or("Missing run")?.run_effects_mut();
            for ice in g.servers.iter().flat_map(crate::Server::installed_ice) {
                run.strengthen(ice.uid, amount);
                if let Some(origin) = origin {
                    run.lasting_strength
                        .push((crate::Source::from(ice), origin, amount));
                }
            }
        }
        EndIf(test) => {
            if test.met(g.stats()) {
                super::end_from_card(g, uid)?;
            }
        }
        Damage(hit) => {
            if g.ice_hit_applies(hit) {
                let after = if matches!(hit.after, AfterDamage::Continue) {
                    let bonus = g
                        .piece(uid)
                        .and_then(|p| g.ice_text(p))
                        .and_then(|ice| ice.chosen_bonus(hit.kind));
                    let chosen = active(g)?.card_types.iter().find(|(src, _)| *src == uid);
                    match (bonus, chosen) {
                        (Some(amount), Some(&(_, kind))) => {
                            crate::prevention::After::MatchingType { kind, amount }
                        }
                        _ => crate::prevention::After::Continue,
                    }
                } else {
                    crate::prevention::After::Ice {
                        row: trace7_cards::ice::Template::capture(print, label)
                            .ok_or("Invalid damage template")?,
                    }
                };
                g.offer_damage(Some(uid), usize::from(hit.amount), hit.kind, after)?;
            }
        }
        EndUnlessNetDamage(n) => {
            let can_pay = super::alternatives::can_pay_net(g, n);
            // An earlier writer could stop here even with insufficient cards.
            // Preserve the decision, offering only today's legal alternatives.
            if !can_pay && g.recovery_stop != Some(crate::RecoveryStop::EncounterCost(uid)) {
                return super::end_from_card(g, uid);
            }
            current(g)?.ask(
                Window::SufferDamage,
                uid,
                std::iter::once(Choice::EndRun).chain(can_pay.then_some(Choice::TakeDamage(n))),
            );
        }
        Tag(n) => g.tag(n.into())?,
        TrashAll(target) => targets::trash_all(g, uid, target)?,
        Trash(rule) => targets::trash(g, uid, rule)?,
        Install(source) => targets::install(g, uid, source)?,
        InstallIceInward => targets::inward(g, uid)?,
        Gain(n) => g.card_gain(uid, Side::Corp, n)?,
        LoseCredits(n) => {
            g.lose_to_corp(n);
        }
        TagUnlessPay { credits, tags } => {
            if credits > available(g) {
                g.tag(tags.into())?;
            } else {
                current(g)?.ask(
                    Window::AvoidTag,
                    uid,
                    [Choice::TakeTags(tags), Choice::Pay(credits)],
                );
            }
        }
    }
    Ok(())
}

/// Derive instructions available to a firing or copying ability now.
pub fn live_subroutines<'a>(g: &'a Game, p: &'a Piece) -> impl Iterator<Item = Row> + 'a {
    live_layout(g, p).1.map(|(_, row)| row)
}

/// The index refers to the saved encounter, not the order in which the
/// current card text displays the rows. A new row has no historical status.
pub fn displayed_subroutines<'a>(
    g: &'a Game,
    p: &'a Piece,
) -> impl Iterator<Item = (Option<usize>, Row)> + 'a {
    displayed_layout(g, p).map(|(_, row, index)| (index, row))
}

/// Receipts compare the same visible layout even outside an encounter, when
/// there are no live row handles. Keep the physical origin server-side.
pub fn displayed_layout<'a>(
    g: &'a Game,
    p: &'a Piece,
) -> impl Iterator<Item = (grants::RowOrigin, Row, Option<usize>)> + 'a {
    let live = current_ice(g, p);
    let status = live.map_or(&[][..], |r| r.subs.as_slice());
    // A pass reaction and the movement window still show the encounter's
    // broken/fired rows. Its temporary grants expire for gameplay, but the
    // display retains their identities until the Runner moves inward.
    let retain =
        !status.is_empty() || live.is_some_and(|r| r.current_window().stage() == Stage::Encounter);
    align(status, layout(g, p, retain))
}

fn current_ice<'a>(g: &'a Game, p: &Piece) -> Option<&'a Run> {
    g.run
        .as_ref()
        .map(Run::displayed_encounter)
        .filter(|r| r.ice == Some(p.uid))
}

fn live_layout<'a>(
    g: &'a Game,
    p: &'a Piece,
) -> (
    Option<&'a Run>,
    impl Iterator<Item = (grants::RowOrigin, Row)> + 'a,
) {
    let live = current_ice(g, p);
    let entering = live.is_some_and(Run::resolving_encounter);
    (live, layout(g, p, entering))
}

/// Display, activation and refresh all use this order.
fn layout<'a>(
    g: &'a Game,
    p: &'a Piece,
    entering: bool,
) -> impl Iterator<Item = (grants::RowOrigin, Row)> + 'a {
    use grants::RowOrigin;
    let copies = current_ice(g, p)
        .filter(|_| entering && !g.silenced_by_host(p.uid))
        .map_or(0, |r| r.copies);
    let facts = IceContext::new(g, p);
    let native = g
        .ice_text(p)
        // Unrezzed ice keeps its printed arrows. Its own modifiers cannot
        // add or remove rows yet. Independent grants still apply below.
        .map(|ice| if p.rezzed { ice } else { ice.printed_only() })
        .map(|ice| ice.rows(&facts))
        .into_iter()
        .flatten()
        .map(|row| {
            let origin = match row.label {
                trace7_cards::ice::RowLabel::Printed(index) => RowOrigin::Printed(index),
                _ => RowOrigin::Variable,
            };
            (origin, row)
        });
    grants::prefixes(g, p, entering)
        .chain(native)
        .chain(grants::rows(g, p.uid, entering))
        .flat_map(move |(origin, row)| grants::repeated(row, copies).map(move |row| (origin, row)))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum AfterHit {
    EndRun,
    OfferJackOut,
}

pub(crate) fn damage_outcome(
    template: trace7_cards::ice::Template,
    report: &trace7_cards::behavior::DamageReport,
) -> Result<Option<AfterHit>> {
    let row = template.lookup().ok_or("Invalid damage template")?;
    let Subroutine::Damage(hit) = row.instruction else {
        return Err("Expected damage row");
    };
    Ok(if hit.ends_run(report) {
        Some(AfterHit::EndRun)
    } else if matches!(hit.after, AfterDamage::OfferJackOut) {
        Some(AfterHit::OfferJackOut)
    } else {
        None
    })
}

pub(crate) fn after_damage(g: &mut Game, uid: Uid, next: AfterHit) -> Result<()> {
    if matches!(next, AfterHit::EndRun) {
        super::end_from_card(g, uid)?;
    } else if !active(g)?.jack_locked() && active(g)?.can_afford_exit(g) {
        let run = current(g)?;
        run.open(Window::LeaveIce);
        run.focus = Some(uid);
    }
    Ok(())
}
