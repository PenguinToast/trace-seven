//! Order simultaneous abilities by physical copy. A pending trigger
//! survives nested access and payment choices without repeating its cost.
use super::*;
use crate::runner::Observer;

impl Trigger {
    fn successful_end(source: Uid) -> Self {
        Self::new(source, RunEvent::Emit(Event::SuccessfulRunAfterActivation))
    }

    pub(super) fn new(uid: Uid, event: RunEvent) -> Self {
        Self {
            uid,
            event,
            binding: Default::default(),
            upgrade_handle: None,
        }
    }

    pub(super) fn order(self) -> Choice {
        match self.binding.part() {
            Some(id) => Choice::OrderPart(self.uid, id),
            None => Choice::Order(self.uid),
        }
    }

    fn success_ready(&self, g: &Game) -> bool {
        match self.event {
            RunEvent::BuyAccess(cost) => crate::pay::stealth(g, self.uid) >= cost,
            _ => true,
        }
    }

    /// Encounter orders can fold in ordinary Runner reactions. Their
    /// lifetimes must be the same whichever queue owns the order.
    pub(super) fn observer(&self, run_source: Option<Uid>) -> Observer {
        match self.event {
            RunEvent::Emit(event) | RunEvent::EncounterReaction(event) => {
                Observer::for_event(event, self.uid, run_source)
            }
            RunEvent::RunBypass | RunEvent::FollowUp => Observer::Run,
            RunEvent::BottomRd(_) | RunEvent::Income(_) | RunEvent::Trash(_) => Observer::Delayed,
            RunEvent::Source
            | RunEvent::BuyAccess(_)
            | RunEvent::EncounterPrefix
            | RunEvent::EncounterSubtype(_) => Observer::Active,
        }
    }
}

pub(super) fn replace_pending(g: &mut Game, mut pending: Vec<Trigger>) -> Result<()> {
    g.bind_instructions(&mut pending, |t| t.uid, |t| &mut t.binding)?;
    let r = current(g)?;
    r.clear_pending();
    r.pending = pending;
    Ok(())
}

impl RunEvent {
    pub(super) fn reaction(self) -> Option<Event> {
        match self {
            Self::Emit(event) | Self::EncounterReaction(event) => Some(event),
            Self::Source => Some(Event::SuccessfulRun),
            Self::FollowUp => Some(Event::OwnRunEnded),
            _ => None,
        }
    }
}

/// A delayed trash can be granted by another card. Keep the affected
/// installation separate from the ability that created the instruction.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct DelayedTrash {
    source: Uid,
    pub(super) target: Uid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) origin: Option<crate::Origin>,
}

impl DelayedTrash {
    fn trigger(self) -> Trigger {
        Trigger::new(self.source, RunEvent::Trash(self.target))
    }
}

impl Run {
    /// Query the obligation independently of the visibility and wording
    /// of its reminder. Self-trash still distinguishes a copy for Smart.
    pub(super) fn trash_at_end(&self) -> impl Iterator<Item = (Uid, Uid)> + '_ {
        self.run_effects()
            .trash_on_end
            .iter()
            .map(|t| (t.source, t.target))
    }

    /// The ability has resolved. The run now owes a reaction on success,
    /// regardless of later blanking, trashing or reinstalling the source.
    pub(crate) fn defer_successful_end(&mut self, source: Uid) {
        self.run_effects_mut().successful_end.push(source);
    }

    /// Public commitments that mark another installed program for
    /// removal. A self-trash is already described by its own ability.
    pub fn deferred_programs<'a>(
        &'a self,
        g: &'a Game,
    ) -> impl Iterator<Item = (&'a crate::Piece, &'a crate::Piece)> + 'a {
        self.trash_at_end().filter_map(move |(source, target)| {
            if source == target {
                return None;
            }
            let source = g.public_piece(source)?;
            let target = g.rig.iter().find(|p| p.uid == target && p.faceup)?;
            (target.id.card().kind == crate::Kind::Program).then_some((source, target))
        })
    }

    pub(crate) fn defer_trash(&mut self, source: Uid, target: Uid, origin: Option<crate::Origin>) {
        let run = self.run_effects_mut();
        if !run.trash_on_end.iter().any(|t| t.target == target) {
            run.trash_on_end.push(DelayedTrash {
                source,
                target,
                origin,
            });
        }
    }

    /// A run can reach the server without being declared successful. Keep
    /// the distinction even if the suppressing upgrade leaves during access.
    pub(super) fn reached_server(&self) -> bool {
        self.successful || self.phase == Window::Success || self.reached_by_breach
    }

    /// CR 6.9.6c. A vanished server also ends the run without a failure.
    /// Merely blocking success in advance does not protect a Runner who
    /// jacks out or hits an end-the-run subroutine before reaching it.
    pub(crate) fn unsuccessful(&self, g: &Game) -> bool {
        !self.reached_server() && g.server(&self.server).is_some()
    }

    pub(crate) fn follows(&self, g: &Game) -> bool {
        self.spec.follow_up.is_some_and(|next| {
            self.instruction_source(g).is_some()
                && next.matches(&self.server, self.successful, self.unsuccessful(g))
                && g.offers_follow_up(next)
        })
    }

    pub(super) fn root_modifier<'a>(
        &self,
        g: &'a Game,
        modifier: trace7_cards::Modifier,
    ) -> Option<&'a Piece> {
        g.server(&self.server)?.non_ice().find(|p| {
            p.rezzed
                && !g.suppressed(p.uid)
                && definition(p.id).is_some_and(|d| d.modifiers.contains(&modifier))
        })
    }

    pub(crate) fn success_blocked(&self, g: &Game) -> bool {
        self.run_effects().prevent_success
            || self
                .root_modifier(g, trace7_cards::Modifier::SuppressSuccess)
                .is_some()
    }

    /// A redirected run does not grant a reward for the original server.
    pub(super) fn matches_destination(&self, g: &Game) -> bool {
        use trace7_cards::Target::*;
        match self.spec.target {
            // The declaration is already recorded, and redirects do not
            // add a second visit. Earlier declarations alone determine
            // which destinations were unvisited at the start of this run.
            UnrunCentral => {
                central(&self.server)
                    && !g
                        .this_turn
                        .ran
                        .servers()
                        .iter()
                        .rev()
                        .skip(1)
                        .any(|s| s == &self.server)
            }
            Rd => self.server == "rd",
            Hq => self.server == "hq",
            Archives => self.server == "archives",
            HqOrRd => matches!(self.server.as_str(), "rd" | "hq"),
            _ => true,
        }
    }
    pub(super) fn successful_at_target(&self, g: &Game) -> bool {
        self.successful && self.matches_destination(g)
    }

    /// An order applies only to the particular group that offered it.
    pub(super) fn clear_pending(&mut self) {
        self.schedule = None;
        self.pending.clear();
    }

    pub fn order_key(&self) -> Option<&'static str> {
        if self.pending.len() < 2 {
            return None;
        }
        match self.phase {
            Window::Success => Some("success"),
            Window::RunEnd => Some("runEnd"),
            Window::ApproachOrder => Some("approachServer"),
            Window::Bypass if self.focus.is_none() => Some("encounter"),
            _ => None,
        }
    }

    pub(crate) fn order_binding(
        &self,
        choice: &Choice,
    ) -> Option<(crate::InstructionId, Uid, Option<Event>)> {
        self.pending
            .iter()
            .find(|t| t.order() == *choice)
            .map(|t| (t.binding.id, t.uid, t.event.reaction()))
    }

    pub fn order_source(&self, choice: &Choice) -> Option<(Uid, Option<Event>)> {
        self.order_binding(choice)
            .map(|(_, uid, event)| (uid, event))
    }

    /// A dormant reaction stays pending and can become ready
    /// after another effect. A Smart order covers only its current offers.
    pub(super) fn offered_instructions<'a>(
        &'a self,
        g: &'a Game,
    ) -> impl Iterator<Item = &'a Trigger> + 'a {
        self.pending.iter().filter(move |t| {
            self.manual
                || match self.phase {
                    Window::Bypass => t.bypass_ready(g, self),
                    Window::Success => t.success_ready(g),
                    _ => true,
                }
        })
    }

    pub fn order_hint(
        &self,
        g: &Game,
        choice: &Choice,
        p: &Piece,
    ) -> Option<trace7_cards::ability::Text> {
        match self.phase {
            Window::Bypass => self.bypass_hint(g, p),
            Window::Success => self
                .pending
                .iter()
                .find(|t| t.order() == *choice)
                .filter(|t| !t.success_ready(g))
                .map(|_| trace7_cards::ability::Text::Key("Can’t use this ability right now.")),
            _ => None,
        }
    }

    pub fn pending_order<'a>(
        &'a self,
        g: &'a Game,
    ) -> impl Iterator<Item = (Uid, Option<Event>)> + 'a {
        self.offered_instructions(g)
            .map(|t| (t.uid, t.event.reaction()))
    }
}

/// Recheck the original group on return from a child, including
/// manual play and cancelled orders. A resolving event still owns its run.
pub(super) fn reconcile_pending(g: &mut Game) -> Result<()> {
    // During a successful run a nested install can replace a console
    // awaiting its own reaction. A trashed copy no longer participates,
    // even though its UID still exists in the heap.
    if g.side == Side::Runner {
        let run = current(g)?;
        let source = run.attack_source();
        let mut pending = std::mem::take(&mut run.active.current.pending);
        pending.retain(|t| {
            t.observer(source).available(g, t.uid)
                || (source == Some(t.uid) && g.runner.resolving.iter().any(|p| p.uid == t.uid))
        });
        current(g)?.active.current.pending = pending;
    }
    Ok(())
}

/// An order can select only among the ordinary offers still available.
pub(super) fn scheduled(g: &mut Game) -> Option<Choice> {
    let mut schedule = g.run.as_mut()?.schedule.take()?;
    let run = g.run.as_ref()?;
    let id = schedule.next(g, run.offered_instructions(g).map(|t| t.binding.id))?;
    let choice = run.pending.iter().find(|t| t.binding.id == id)?.order();
    if !schedule.is_empty() {
        g.run.as_mut()?.schedule = Some(schedule);
    }
    Some(choice)
}

impl Game {
    /// Before granted identities could observe this event, only the
    /// identity's use marker was saved. Preserve that evidence on reopen.
    pub(crate) fn success_after_subroutine(&self, owner: &Piece) -> bool {
        self.runner_state.this_turn.subroutine_success || owner.used == Some(self.serial)
    }
}

pub(super) fn success(g: &mut Game) -> Result<()> {
    // The reached server gets its suppression check first. If success
    // moves, all subsequent checks and history refer to the destination.
    if let Some(server) = active(g)?.spec.success_server
        && !active(g)?.success_blocked(g)
    {
        current(g)?.server = server.id().into();
    }
    g.start_rule(crate::Rule::Run);
    let run = active(g)?;
    if run.success_blocked(g) {
        // Reaching a server still starts a normal breach. Neither side
        // receives its successful-run reactions or rewards. Preserve this
        // outcome if the blocking upgrade is trashed during the breach.
        let server = run.server.clone();
        let source = run.run_effects().suppressor;
        if source.is_none()
            && let Some(p) = run.root_modifier(g, trace7_cards::Modifier::SuppressSuccess)
        {
            g.start_source(p.uid, crate::Cause::CardOnly);
        }
        g.remind_from(crate::Occurrence::RunSuccessSuppressed(server), source);
        g.start_rule(crate::Rule::Run);
        let run = current(g)?;
        run.run_effects_mut().prevent_success = true;
        run.open(Window::Success);
        run.clear_pending();
        return Ok(());
    }
    let mut pending = Vec::new();
    let run = active(g)?;
    let identity = &g.runner.identity;
    let resolved = run.run_effects().resolved_subroutine;
    let first_mark = !g.runner_state.this_turn.mark_success
        && g.runner_state.this_turn.mark.as_deref() == Some(run.server.as_str());
    let first_archives = run.server == "archives"
        && !g
            .this_turn
            .successful
            .servers()
            .iter()
            .any(|s| s == "archives");
    let first_hq = run.server == "hq"
        && !g
            .this_turn
            .successful
            .servers()
            .iter()
            .any(|server| server == "hq");
    let first_main = trace7_cards::Central::first_hq_or_rd_success(&run.server, |site| {
        g.this_turn.successful.servers().iter().any(|s| s == site)
    });
    let first_central =
        central(&run.server) && !g.this_turn.successful.servers().iter().any(|s| central(s));
    // Follow active-card order. An installed run source keeps its rig slot,
    // while a resolving event follows the rig.
    let event_source = run
        .source
        .and_then(|uid| g.piece(uid))
        .filter(|p| p.id.card().kind == Kind::Event);
    for p in std::iter::once(identity)
        .chain(g.rig.iter().filter(|p| p.faceup))
        .chain(g.current(Side::Runner))
        .chain(event_source)
    {
        pending.extend(routes::offer_access(g, run, p));
        for event in [
            Event::FirstMatchingSuccess,
            Event::SuccessfulRun,
            Event::SuccessfulCentral,
            Event::FirstCentralSuccess,
            Event::SuccessfulHq,
            Event::SuccessfulRd,
            Event::GeneticsSuccess,
            Event::FirstSuccessfulRun,
            Event::FirstHqSuccess,
            Event::FirstHqOrRdSuccess,
            Event::FirstArchivesSuccess,
            Event::SuccessfulArchives,
            Event::FirstMarkSuccess,
        ] {
            if (event != Event::FirstMatchingSuccess || resolved && !g.success_after_subroutine(p))
                && (event != Event::SuccessfulCentral || central(&run.server))
                && (event != Event::FirstCentralSuccess || first_central)
                && (event != Event::SuccessfulHq || run.server == "hq")
                && (event != Event::SuccessfulRd || run.server == "rd")
                && (event != Event::FirstSuccessfulRun || g.this_turn.successful.is_empty())
                && (event != Event::GeneticsSuccess
                    || crate::runner::genetics(
                        g,
                        u8::try_from(g.this_turn.successful.servers().len() + 1).unwrap_or(u8::MAX),
                    ))
                && (event != Event::FirstHqOrRdSuccess || first_main)
                && (event != Event::FirstHqSuccess || first_hq)
                && (event != Event::FirstArchivesSuccess || first_archives)
                && (event != Event::SuccessfulArchives || run.server == "archives")
                && (event != Event::FirstMarkSuccess || first_mark)
                && g.matches_trigger(p, event)
            {
                pending.push(Trigger::new(p.uid, RunEvent::Emit(event)));
            }
        }
        if (run.spec.draw_on_success > 0
            || run.spec.take_on_success > 0
            || run.spec.store_on_success > 0)
            && run.matches_destination(g)
            && run.source == Some(p.uid)
            && g.can_trigger_from(p.uid, Event::SuccessfulRun)
        {
            pending.push(Trigger::new(p.uid, RunEvent::Source));
        }
    }
    if let Some(source) = run.instruction_source(g)
        && run.matches_destination(g)
        && g.matches_trigger(source, Event::OwnTargetSuccessful)
    {
        pending.push(Trigger::new(
            source.uid,
            RunEvent::Emit(Event::OwnTargetSuccessful),
        ));
    }
    if let Some(source) = run.instruction_source(g)
        && g.matches_trigger(source, Event::OwnRunSuccessful)
    {
        pending.push(Trigger::new(
            source.uid,
            RunEvent::Emit(Event::OwnRunSuccessful),
        ));
    }
    if let Some(next) = run
        .suspended
        .as_ref()
        .and_then(|r| r.continuation(run.source, run.spec.target))
        && next.gain_on_success > 0
        && run.matches_destination(g)
        && let Some(source) = run.instruction_source(g)
    {
        pending.push(Trigger::new(
            source.uid,
            RunEvent::Income(next.gain_on_success),
        ));
    }
    let server = run.server.clone();
    g.runner_state.this_turn.mark_success |= first_mark;
    if resolved && !g.runner_state.this_turn.subroutine_success {
        g.runner_state.this_turn.subroutine_success = true;
        // Preserve the first-use marker for older identity-only readers,
        // including a first occurrence while the identity was blank.
        g.claim_identity_occurrence(Side::Runner, Event::FirstMatchingSuccess, None);
    }
    let success = g.record_run_event(crate::Occurrence::SuccessfulRun(server.clone()));
    let grip = super::replacement::installed::grip_candidates(g, &server);
    g.this_turn.successful.push(server);
    let run = current(g)?;
    run.breach.grip_replacements = grip;
    run.successful = true;
    run.trigger_parent = success;
    run.open(Window::Success);
    replace_pending(g, pending)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RunStop {
    Jack,
    Ice,
    Stop,
    /// A run ends by rule, for instance when the last card in a remote leaves.
    Rule,
}

impl RunStop {
    pub fn name(self) -> &'static str {
        match self {
            Self::Jack => "jack",
            Self::Ice => "ice",
            Self::Stop | Self::Rule => "stop",
        }
    }
}

pub(crate) fn finish_jack(g: &mut Game) -> Result<()> {
    finish_run(g, End::Jack)
}

pub(crate) fn finish_by(g: &mut Game, source: Uid) -> Result<()> {
    finish_run(g, End::Card(source))
}

pub(crate) fn finish(g: &mut Game) -> Result<()> {
    finish_run(g, End::Rule)
}

enum End {
    Rule,
    Jack,
    Card(Uid),
}

fn end_current_encounter(g: &mut Game) -> Result<()> {
    let run = active(g)?;
    // Movement still retains the rows after the normal pass emitted this.
    if run.resolving_encounter() {
        let had_rows = !run.subs.is_empty();
        super::delayed::end_encounter(g)?;
        if had_rows {
            crate::runner::after_break(g)?;
        }
    }
    Ok(())
}

fn finish_run(g: &mut Game, end: End) -> Result<()> {
    // Outside a run an end-the-run instruction ends only the forced
    // encounter. Resume the interrupted access with its remaining quota.
    let run = active(g)?;
    if run.attack().is_none() && !run.forced.is_empty() {
        current(g)?.open(Window::LeaveEncounter);
        super::cascade::leave(g);
        super::delayed::end_encounter(g)?;
        return crate::runner::after_break(g);
    }
    if run.attack().is_none() && matches!(end, End::Card(_)) {
        // With neither an attack nor an encounter there is nothing to end.
        return Ok(());
    }
    // A vanished server is an outcome of the run. An explicit end-the-run
    // instruction belongs to its source even if that source is private.
    let (reason, via) = match end {
        End::Rule => (RunStop::Rule, None),
        End::Jack => (RunStop::Jack, None),
        End::Card(source) => {
            let via = g.public_piece(source).map(crate::Source::from);
            let ice = via.is_some_and(|s| s.print.card().kind == Kind::Ice);
            (if ice { RunStop::Ice } else { RunStop::Stop }, via)
        }
    };
    // CR 6.1.4a. Completing a breach returns to its caller. Ending an
    // attack closes every access borrowing it, even several levels deep.
    // Only the actual firing receives the end-the-run receipt.
    let mut stopped = matches!(reason, RunStop::Ice | RunStop::Jack);
    loop {
        current(g)?.breach.active = None;
        super::cascade::finish_run(g, stopped);
        stopped = false;
        g.complete_mission_breach();
        g.complete_raid_breach();
        if !active(g)?.is_interruption() {
            break;
        };
        let ending_attack = !matches!(end, End::Rule) && active(g)?.borrows_attack();
        if ending_attack {
            end_current_encounter(g)?;
            while !active(g)?.forced.is_empty() {
                super::forced::resume(g)?;
            }
        }
        return_window(g)?;
        if !ending_attack {
            return Ok(());
        }
    }
    g.runner_state.turn_effects.painted.clear();
    if g.is_finished() {
        return Ok(());
    }
    end_current_encounter(g)?;
    let mut delayed = std::mem::take(&mut current(g)?.run_effects_mut().successful_end);
    let run = active(g)?;
    if !run.successful {
        delayed.clear();
    }
    let mut pending = Vec::new();
    let income = i16::from(run.spec.gain_after)
        + i16::from(run.spec.gain_after_per_passed) * run.run_effects().passed_ice.len() as i16
        + if run.successful {
            run.spec.gain_after_success
        } else {
            0
        };
    let identity = &g.runner.identity;
    if run.successful
        && central(&run.server)
        && g.matches_trigger(identity, Event::SuccessfulCentralEnded)
    {
        pending.push(Trigger::new(
            identity.uid,
            RunEvent::Emit(Event::SuccessfulCentralEnded),
        ));
    }
    if run.run_effects().actual_accesses > 0
        && matches!(run.server.as_str(), "hq" | "rd")
        && identity.used != Some(g.serial)
        && g.matches_trigger(identity, Event::CentralAccessEnded)
    {
        pending.push(Trigger::new(
            identity.uid,
            RunEvent::Emit(Event::CentralAccessEnded),
        ));
    }
    let first_remote_no_steal = run.successful
        && !central(&run.server)
        && run.breached_attacked_server()
        && !run.run_effects().stolen
        && g.this_turn
            .successful
            .servers()
            .iter()
            .filter(|s| !central(s))
            .count()
            == 1;
    let first_mark_end = !g.runner_state.this_turn.mark_run_ended
        && g.runner_state.this_turn.mark.as_deref() == Some(run.server.as_str());
    let unsuccessful = run.unsuccessful(g);
    for p in g.rig.iter().filter(|p| p.faceup) {
        // Preserve the existing ordering of simultaneous instructions.
        // Presence in the rig affects placement only, never eligibility.
        if let Some(i) = delayed.iter().position(|&source| source == p.uid) {
            pending.push(Trigger::successful_end(delayed.remove(i)));
        }
        if matches!(run.server.as_str(), "hq" | "rd")
            && g.matches_trigger(p, Event::CentralAccessEnded)
        {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::CentralAccessEnded),
            ));
        }
        if first_remote_no_steal
            && !g.suppressed(p.uid)
            && g.matches_trigger(p, Event::FirstRemoteBreachEndedWithoutSteal)
        {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::FirstRemoteBreachEndedWithoutSteal),
            ));
        }
        if run.successful
            && run.server == "rd"
            && run.run_effects().rd_accessed > 0
            && g.matches_trigger(p, Event::FirstRdAccessEnded)
            && g.this_turn
                .successful
                .servers()
                .iter()
                .filter(|s| s.as_str() == "rd")
                .count()
                == 1
        {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::FirstRdAccessEnded),
            ));
        }
        if run.successful
            && p.used != Some(g.serial)
            && !g.suppressed(p.uid)
            && g.matches_trigger(p, Event::SuccessfulRunEnded)
        {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::SuccessfulRunEnded),
            ));
        }
        if unsuccessful && g.matches_trigger(p, Event::UnsuccessfulRunEnded) {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::UnsuccessfulRunEnded),
            ));
        }
        if run.successful
            && matches!(run.server.as_str(), "hq" | "rd")
            && g.matches_trigger(p, Event::FirstSuccessfulHqOrRdEnded)
            && g.this_turn
                .successful
                .servers()
                .iter()
                .filter(|s| matches!(s.as_str(), "hq" | "rd"))
                .count()
                == 1
        {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::FirstSuccessfulHqOrRdEnded),
            ));
        }
        if matches!(run.server.as_str(), "hq" | "rd")
            && !run.run_effects().stolen
            && g.matches_trigger(p, Event::HqOrRdEndedWithoutSteal)
        {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::HqOrRdEndedWithoutSteal),
            ));
        }
        if first_mark_end && g.matches_trigger(p, Event::FirstMarkRunEnded) {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::FirstMarkRunEnded),
            ));
        }
        if let Some(trash) = run
            .run_effects()
            .trash_on_end
            .iter()
            .find(|t| t.target == p.uid)
        {
            pending.push(trash.trigger());
        }
        if run.successful
            && run.break_history().remembered(p.uid)
            && g.matches_trigger(p, Event::SuccessfulRunAfterBreak)
        {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::SuccessfulRunAfterBreak),
            ));
        }
        if run.successful && run.server == "rd" && g.matches_trigger(p, Event::SuccessfulRdEnded) {
            pending.push(Trigger::new(
                p.uid,
                RunEvent::Emit(Event::SuccessfulRdEnded),
            ));
        }
    }
    if let Some(source) = run.instruction_source(g)
        && g.matches_trigger(source, Event::OwnRunEnded)
    {
        pending.push(Trigger::new(source.uid, RunEvent::Emit(Event::OwnRunEnded)));
    }
    if run.follows(g)
        && let Some(uid) = run.source
    {
        pending.push(Trigger::new(uid, RunEvent::FollowUp));
    }
    if income > 0
        && let Some(uid) = run.source
    {
        pending.push(Trigger::new(uid, RunEvent::Income(income)));
    }
    pending.extend(
        run.run_effects()
            .deferred_rd
            .iter()
            .map(|&(uid, target)| Trigger::new(uid, RunEvent::BottomRd(target))),
    );
    let successful = run.successful;
    let stopped = (!successful && (!run.reached_server() || !matches!(end, End::Rule)))
        .then(|| (run.server.clone(), reason));
    let ice_ahead = run.ice_ahead(g);
    pending.extend(delayed.into_iter().map(Trigger::successful_end));
    // Match now, before a Runner run-end ability changes the tag count.
    // Resolve only after all of the active player's abilities have finished.
    let mut corp_end: Vec<_> = run
        .run_effects()
        .trash_on_end
        .iter()
        .copied()
        .filter(|t| g.corp_targets().any(|p| p.uid == t.target))
        .map(DelayedTrash::trigger)
        .collect();
    for site in &g.servers {
        let local = site.id == run.server;
        if !successful && !(local && unsuccessful) {
            continue;
        }
        for p in site.non_ice().filter(|p| p.rezzed) {
            let local_event = if successful {
                Event::SuccessfulRunEndedHere
            } else {
                Event::FailedRunEndedHere
            };
            let event = if local && g.matches_trigger(p, local_event) {
                local_event
            } else if successful && g.matches_trigger(p, Event::SuccessfulRunEnded) {
                Event::SuccessfulRunEnded
            } else {
                continue;
            };
            corp_end.push(Trigger::new(p.uid, RunEvent::Emit(event)));
        }
    }
    // A replacement breach may have accessed a different server. Match
    // the actual run target, including sources trashed during access, once
    // before the active player's run-end abilities can move any cards.
    if run.run_effects().stolen {
        let event = Event::RunEndedWithSteal;
        let active = g
            .server(&run.server)
            .into_iter()
            .flat_map(|s| s.root_contents())
            .filter(|p| p.rezzed);
        corp_end.extend(
            active
                .filter(|p| g.matches_trigger(p, event))
                .map(crate::Source::from)
                .chain(g.persistent_observers(&run.server, event))
                .map(|p| Trigger {
                    upgrade_handle: Some(p.handle),
                    ..Trigger::new(p.uid, RunEvent::Emit(event))
                }),
        );
    }
    // Even a failed run consumes the first occurrence. Redirected breaches
    // still refer to the server the Runner attacked.
    g.runner_state.run_responses = if run.successful {
        crate::runner::targets::responses(g, &run.server)
    } else {
        Vec::new()
    };
    g.runner_state.this_turn.mark_run_ended |= first_mark_end;
    let first_failure = unsuccessful && g.failed_run.replace(g.serial) != Some(g.serial);
    // A follow-up can suspend this run while resolving its end abilities.
    // Record the result now, before that second run can start.
    if matches!(end, End::Jack) {
        g.start_rule_from(crate::Rule::JackOut, active(g)?.started);
    }
    let ended = g.record_run_event(crate::Occurrence::RunEnded {
        successful,
        stopped,
        ice_ahead,
        via: if successful { None } else { via },
    });
    g.resolved_by_run(ended);
    g.during_event(ended, crate::heist::systems::run_end)?;
    // A forced encounter can end the entire run. Keep its actual cause
    // above, then unwind suspended ice without passing any of them.
    while !active(g)?.forced.is_empty() {
        super::forced::resume(g)?;
    }
    let run = current(g)?;
    run.trigger_parent = ended;
    run.external.clear();
    run.corp_end = corp_end;
    replace_pending(g, pending)?;
    g.side = Side::Runner;
    // The first failure precedes the run-end window (NRDB 1268). During
    // its reactions and any interruptions, run-scoped prevention applies.
    if first_failure
        && crate::runner::active(g).any(|p| g.matches_trigger(p, Event::FirstFailedRun))
    {
        g.queue.push(crate::effects::Task::OpenRunEnd);
        return g.during_event(ended, |g| crate::runner::notify(g, Event::FirstFailedRun));
    }
    open_run_end(g)
}

pub(crate) fn open_run_end(g: &mut Game) -> Result<()> {
    breakers::retain_run_boosts(g)?;
    let run = current(g)?;
    run.open(Window::RunEnd);
    let expired = std::mem::take(&mut run.credits);
    let ended = run.trigger_parent;
    run.added_types.clear();
    run.card_types.clear();
    run.weakened = 0;
    run.zero_intrinsic = false;
    if expired > 0 {
        g.record_child(ended, crate::Occurrence::RunCreditsExpired(expired));
    }
    Ok(())
}

impl Game {
    /// Move the quoted count into the breach budget once. Both parts live
    /// on the run, so restoring before or after the trigger cannot apply it
    /// again as a passive bonus when the breach starts.
    pub(crate) fn grant_run_access(&mut self, uid: Uid) -> Result<()> {
        use trace7_cards::Access;
        let run = current(self)?;
        let Access::Extra(count) = run.spec.extra_access else {
            return Err("No pending run access bonus");
        };
        if !run.successful || run.source != Some(uid) {
            return Err("Invalid run access source");
        }
        run.spec.extra_access = Access::None;
        extra_access(self, usize::from(count))
    }

    pub(crate) fn resolving_run_play(&self, source: Uid) -> Option<crate::Origin> {
        let run = self.run.as_ref()?;
        if run.source != Some(source) || !self.runner.resolving.iter().any(|p| p.uid == source) {
            return None;
        }
        run.initiating_play()
    }
}

pub(super) fn resolve(g: &mut Game, choice: Choice) -> Result<()> {
    let run = current(g)?;
    let i = run
        .pending
        .iter()
        .position(|t| t.order() == choice)
        .ok_or("Missing run trigger")?;
    let instruction = run.pending.remove(i);
    let Trigger {
        uid, event: effect, ..
    } = instruction;
    let outcome = run.trigger_parent;
    let started = run.started;
    let continuation = match effect {
        RunEvent::Trash(target) => run
            .run_effects()
            .trash_on_end
            .iter()
            .find(|t| t.target == target)
            .and_then(|t| t.origin),
        // A payout on an installed run source is a fresh triggered
        // ability. Only a still-resolving run event continues its play.
        RunEvent::Source | RunEvent::Income(_) | RunEvent::FollowUp => g.resolving_run_play(uid),
        _ => None,
    };
    if let (Some(origin), Some(parent)) = (continuation, outcome.or(started)) {
        // The run's outcome opened this window. A different card or a
        // rule may have ended the run, while the original play owns the reward.
        g.queue.resume_invocation(origin, parent.id);
    } else if !matches!(effect, RunEvent::Emit(_)) {
        g.start_card_from(uid, outcome);
    }
    match effect {
        RunEvent::RunBypass
        | RunEvent::EncounterReaction(_)
        | RunEvent::EncounterPrefix
        | RunEvent::EncounterSubtype(_) => Err("Expected an encounter reaction"),
        RunEvent::Emit(event) => g.during_event(outcome, |g| {
            g.trigger_instruction(uid, event, None, None, instruction.upgrade_handle)
        }),
        RunEvent::BuyAccess(n) => {
            if instruction.success_ready(g) {
                let r = current(g)?;
                r.open(Window::AccessCost);
                r.focus = Some(uid);
                r.stealth = n;
            }
            Ok(())
        }
        RunEvent::Trash(target) if g.corp_targets().any(|p| p.uid == target) => g.trash(target),
        RunEvent::Trash(target) if g.rig.iter().any(|p| p.uid == target) => {
            g.trash_by(Side::Runner, target)
        }
        RunEvent::Trash(_) => Ok(()),
        RunEvent::BottomRd(target) => {
            if let Some(card) = g.take_resolving(Side::Corp, target) {
                g.place_in_deck(card, true);
            }
            Ok(())
        }
        RunEvent::Income(n) => g.effects(Side::Runner, uid, &[Effect::Gain(n)]),
        RunEvent::FollowUp => {
            if active(g)?.follows(g) {
                g.ask(Side::Runner, Side::Runner, uid, Effect::FollowUpRun)?;
            }
            Ok(())
        }
        RunEvent::Source => {
            let spec = active(g)?.spec;
            // Source rewards form one ordered trigger. Queue the access
            // grant beneath any draw or counter effects that precede it.
            if matches!(spec.extra_access, trace7_cards::Access::Extra(_)) {
                g.effects(
                    Side::Runner,
                    uid,
                    &[Effect::Runner(trace7_cards::RunnerEffect::GrantRunAccess)],
                )?;
            }
            if spec.store_on_success > 0 {
                g.effects(Side::Runner, uid, &[Effect::Load(spec.store_on_success)])?;
            }
            // Queue is a stack. Run the draw before collecting counters.
            if spec.take_on_success > 0 {
                g.effects(Side::Runner, uid, &[Effect::Take(spec.take_on_success)])?;
            }
            if spec.draw_on_success > 0 {
                g.effects(Side::Runner, uid, &[Effect::Draw(spec.draw_on_success)])?;
            }
            Ok(())
        }
    }
}
