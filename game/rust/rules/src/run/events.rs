//! Order simultaneous abilities by physical copy. A pending trigger
//! survives nested access and payment choices without repeating its cost.
use super::*;

impl RunEvent {
    fn reaction(self) -> Option<Event> {
        match self {
            Self::Emit(event) => Some(event),
            Self::Source => Some(Event::SuccessfulRun),
            Self::FollowUp => Some(Event::OwnRunEnded),
            _ => None,
        }
    }
}

impl Run {
    fn follows(&self, g: &Game) -> bool {
        match self.spec.follow_up {
            Some(trace7_cards::FollowUp::RepeatRd { .. }) => self.successful && self.server == "rd",
            Some(trace7_cards::FollowUp::Remote) => g.has_run_target(trace7_cards::Target::Remote),
            None => false,
        }
    }

    pub(super) fn root_modifier<'a>(
        &self,
        g: &'a Game,
        modifier: trace7_cards::Modifier,
    ) -> Option<&'a Piece> {
        g.server(&self.server)?.root.iter().find(|p| {
            p.rezzed
                && !g.suppressed(p.uid)
                && definition(p.id).is_some_and(|d| d.modifiers.contains(&modifier))
        })
    }

    pub(crate) fn success_blocked(&self, g: &Game) -> bool {
        self.prevent_success
            || self
                .root_modifier(g, trace7_cards::Modifier::SuppressSuccess)
                .is_some()
    }

    /// A redirected run does not grant a reward for the original server.
    pub(super) fn success_target(&self) -> bool {
        use trace7_cards::Target::*;
        match self.spec.target {
            Rd => self.server == "rd",
            Hq => self.server == "hq",
            Archives => self.server == "archives",
            HqOrRd => matches!(self.server.as_str(), "rd" | "hq"),
            _ => true,
        }
    }
    /// An order applies only to the particular group that offered it.
    pub(super) fn replace_pending(&mut self, pending: Vec<Trigger>) {
        self.schedule = None;
        self.pending = pending;
    }

    pub(crate) fn order_key(&self) -> Option<&'static str> {
        if self.pending.len() < 2 {
            return None;
        }
        match self.phase {
            Window::Success => Some("success"),
            Window::RunEnd => Some("runEnd"),
            Window::ApproachOrder => Some("approachServer"),
            _ => None,
        }
    }

    pub(crate) fn pending_order(&self) -> impl Iterator<Item = (Uid, Option<Event>)> + '_ {
        self.pending.iter().map(|t| (t.uid, t.event.reaction()))
    }
}

/// A nested choice may have moved or replaced a source. Drop a stale
/// schedule and let the normal decision for the live group take over.
pub(super) fn scheduled(g: &mut Game) -> Option<Uid> {
    let run = g.run.as_mut()?;
    // During a successful run a nested install can replace a console
    // awaiting its own reaction. A trashed copy no longer participates,
    // even though its UID still exists in the heap.
    if matches!(run.phase, Window::Success | Window::RunEnd) && g.side == Side::Runner {
        run.pending.retain(|t| {
            matches!(t.event, RunEvent::Emit(Event::SuccessfulRunAfterActivation))
                || t.uid == g.runner.identity.uid
                || g.rig.iter().any(|p| p.uid == t.uid && p.faceup)
                || (run.source == Some(t.uid)
                    && (matches!(
                        t.event,
                        RunEvent::Emit(Event::OwnRunSuccessful | Event::OwnTargetSuccessful)
                    ) || g.runner.resolving.iter().any(|p| p.uid == t.uid)))
        });
    }
    let mut schedule = run.schedule.take()?;
    let uid = schedule.next(g, g.run.as_ref()?.pending_order().map(|(uid, _)| uid))?;
    if !schedule.is_empty() {
        g.run.as_mut()?.schedule = Some(schedule);
    }
    Some(uid)
}

pub(super) fn automatic_success(g: &Game, run: &Run) -> bool {
    g.automatic_order(
        run.pending_order()
            .map(|(uid, event)| g.order_hint(uid, event?)),
    )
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
        // receives its successful-run reactions or rewards.
        let run = current(g)?;
        run.open(Window::Success);
        run.replace_pending(Vec::new());
        return Ok(());
    }
    let mut pending = Vec::new();
    let identity = &g.runner.identity;
    let first_mark =
        !g.runner_state.mark_success && g.runner_state.mark.as_deref() == Some(run.server.as_str());
    let first_archives =
        run.server == "archives" && !g.successful.servers().iter().any(|s| s == "archives");
    let first_hq =
        run.server == "hq" && !g.successful.servers().iter().any(|server| server == "hq");
    let main = |s: &str| matches!(s, "hq" | "rd");
    let first_main = main(&run.server) && !g.successful.servers().iter().any(|s| main(s));
    let first_central = central(&run.server) && !g.successful.servers().iter().any(|s| central(s));
    // Follow active-card order. An installed run source keeps its rig slot,
    // while a resolving event follows the rig.
    let event_source = run
        .source
        .and_then(|uid| g.piece(uid))
        .filter(|p| p.id.card().kind == Kind::Event);
    for p in std::iter::once(identity)
        .chain(g.rig.iter().filter(|p| p.faceup))
        .chain(event_source)
    {
        pending.extend(routes::offer_access(g, run, p));
        for event in [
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
            if (event != Event::SuccessfulCentral || central(&run.server))
                && (event != Event::FirstCentralSuccess || first_central)
                && (event != Event::SuccessfulHq || run.server == "hq")
                && (event != Event::SuccessfulRd || run.server == "rd")
                && (event != Event::FirstSuccessfulRun || g.successful.is_empty())
                && (event != Event::GeneticsSuccess
                    || crate::runner::genetics(
                        g,
                        u8::try_from(g.successful.servers().len() + 1).unwrap_or(u8::MAX),
                    ))
                && (event != Event::FirstHqOrRdSuccess || first_main)
                && (event != Event::FirstHqSuccess || first_hq)
                && (event != Event::FirstArchivesSuccess || first_archives)
                && (event != Event::SuccessfulArchives || run.server == "archives")
                && (event != Event::FirstMarkSuccess || first_mark)
                && g.matches_trigger(p, event)
            {
                pending.push(Trigger {
                    uid: p.uid,
                    event: RunEvent::Emit(event),
                });
            }
        }
        if (run.spec.draw_on_success > 0
            || run.spec.take_on_success > 0
            || run.spec.store_on_success > 0)
            && run.success_target()
            && run.source == Some(p.uid)
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Source,
            });
        }
    }
    if let Some(source) = run.source.and_then(|uid| g.piece(uid))
        && run.success_target()
        && g.matches_trigger(source, Event::OwnTargetSuccessful)
    {
        pending.push(Trigger {
            uid: source.uid,
            event: RunEvent::Emit(Event::OwnTargetSuccessful),
        });
    }
    if let Some(source) = run.source.and_then(|uid| g.piece(uid))
        && g.matches_trigger(source, Event::OwnRunSuccessful)
    {
        pending.push(Trigger {
            uid: source.uid,
            event: RunEvent::Emit(Event::OwnRunSuccessful),
        });
    }
    if let Some(trace7_cards::FollowUp::RepeatRd { gain }) =
        run.suspended.as_ref().and_then(|r| r.spec.follow_up)
        && run.server == "rd"
        && gain > 0
        && let Some(uid) = run.source
    {
        pending.push(Trigger {
            uid,
            event: RunEvent::Income(gain),
        });
    }
    let server = run.server.clone();
    g.runner_state.mark_success |= first_mark;
    if g.activity.is_some() {
        g.record_occurrence(crate::Occurrence::SuccessfulRun(server.clone()));
    }
    g.successful.push(server);
    let run = current(g)?;
    run.successful = true;
    run.open(Window::Success);
    run.replace_pending(pending);
    Ok(())
}

pub(crate) fn finish(g: &mut Game) -> Result<()> {
    g.complete_mission_breach();
    g.complete_raid_breach();
    if let Some(resume) = active(g)?.interrupted {
        g.run = current(g)?.suspended.take().map(|r| *r);
        g.phase = resume.phase;
        g.side = resume.side;
        g.passed = resume.passed;
        return Ok(());
    }
    g.runner_state.painted.clear();
    if g.winner.is_some() {
        return Ok(());
    }
    let run = active(g)?;
    // The normal pass already emitted this event. Movement retains the
    // rows for pass abilities until the Runner continues inward.
    if run.phase.name() == "encounter-ice" && run.phase != Window::LeaveEncounter {
        let had_rows = !run.subs.is_empty();
        super::delayed::end_encounter(g)?;
        if had_rows {
            crate::runner::after_break(g)?;
        }
    }
    let run = active(g)?;
    let mut pending = Vec::new();
    let income = i16::from(run.spec.gain_after)
        + i16::from(run.spec.gain_after_per_passed) * run.passed_ice.len() as i16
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
        pending.push(Trigger {
            uid: identity.uid,
            event: RunEvent::Emit(Event::SuccessfulCentralEnded),
        });
    }
    if run.index > 0
        && matches!(run.server.as_str(), "hq" | "rd")
        && identity.used != Some(g.serial)
        && g.matches_trigger(identity, Event::CentralAccessEnded)
    {
        pending.push(Trigger {
            uid: identity.uid,
            event: RunEvent::Emit(Event::CentralAccessEnded),
        });
    }
    let first_remote_no_steal = run.successful
        && !central(&run.server)
        && run.breached_target
        && !run.stolen
        && g.successful
            .servers()
            .iter()
            .filter(|s| !central(s))
            .count()
            == 1;
    let first_mark_end = !g.runner_state.mark_run_ended
        && g.runner_state.mark.as_deref() == Some(run.server.as_str());
    for p in g.rig.iter().filter(|p| p.faceup) {
        if matches!(run.server.as_str(), "hq" | "rd")
            && g.matches_trigger(p, Event::CentralAccessEnded)
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::CentralAccessEnded),
            });
        }
        if first_remote_no_steal
            && !g.suppressed(p.uid)
            && g.matches_trigger(p, Event::FirstRemoteBreachEndedWithoutSteal)
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::FirstRemoteBreachEndedWithoutSteal),
            });
        }
        if run.successful
            && run.server == "rd"
            && run.rd_accessed > 0
            && g.matches_trigger(p, Event::FirstRdAccessEnded)
            && g.successful
                .servers()
                .iter()
                .filter(|s| s.as_str() == "rd")
                .count()
                == 1
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::FirstRdAccessEnded),
            });
        }
        if run.successful
            && p.used != Some(g.serial)
            && !g.suppressed(p.uid)
            && g.matches_trigger(p, Event::SuccessfulRunEnded)
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::SuccessfulRunEnded),
            });
        }
        if !run.successful && g.matches_trigger(p, Event::UnsuccessfulRunEnded) {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::UnsuccessfulRunEnded),
            });
        }
        if run.successful
            && matches!(run.server.as_str(), "hq" | "rd")
            && g.matches_trigger(p, Event::FirstSuccessfulHqOrRdEnded)
            && g.successful
                .servers()
                .iter()
                .filter(|s| matches!(s.as_str(), "hq" | "rd"))
                .count()
                == 1
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::FirstSuccessfulHqOrRdEnded),
            });
        }
        if matches!(run.server.as_str(), "hq" | "rd")
            && !run.stolen
            && g.matches_trigger(p, Event::HqOrRdEndedWithoutSteal)
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::HqOrRdEndedWithoutSteal),
            });
        }
        if first_mark_end && g.matches_trigger(p, Event::FirstMarkRunEnded) {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::FirstMarkRunEnded),
            });
        }
        if run.trash_on_end.contains(&p.uid) {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Trash,
            });
        }
        if run.successful
            && run.breaks.remembered(p.uid)
            && g.matches_trigger(p, Event::SuccessfulRunAfterBreak)
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::SuccessfulRunAfterBreak),
            });
        }
        if run.successful && run.server == "rd" && g.matches_trigger(p, Event::SuccessfulRdEnded) {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::SuccessfulRdEnded),
            });
        }
    }
    if let Some(source) = run.source.and_then(|uid| g.piece(uid))
        && g.matches_trigger(source, Event::OwnRunEnded)
    {
        pending.push(Trigger {
            uid: source.uid,
            event: RunEvent::Emit(Event::OwnRunEnded),
        });
    }
    if run.follows(g)
        && let Some(uid) = run.source
    {
        pending.push(Trigger {
            uid,
            event: RunEvent::FollowUp,
        });
    }
    if income > 0
        && let Some(uid) = run.source
    {
        pending.push(Trigger {
            uid,
            event: RunEvent::Income(income),
        });
    }
    let successful = run.successful;
    if successful {
        pending.extend(run.deferred.iter().map(|&uid| Trigger {
            uid,
            event: RunEvent::Emit(Event::SuccessfulRunAfterActivation),
        }));
    }
    // Match now, before a Runner run-end ability changes the tag count.
    // Resolve only after all of the active player's abilities have finished.
    let mut corp_end = Vec::new();
    for site in &g.servers {
        let local = site.id == run.server;
        if !local && !successful {
            continue;
        }
        for p in site.root.iter().filter(|p| p.rezzed) {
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
            corp_end.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(event),
            });
        }
    }
    if run.index > 0 {
        g.accessed_turn = Some(g.serial);
    }
    // Even a failed run consumes the first occurrence. Redirected breaches
    // still refer to the server the Runner attacked.
    g.runner_state.mark_run_ended |= first_mark_end;
    let first_failure = !successful && g.failed_run.replace(g.serial) != Some(g.serial);
    // A follow-up can suspend this run while resolving its end abilities.
    // Record the result now, before that second run can start.
    g.record_occurrence(crate::Occurrence::RunEnded { successful });
    crate::heist::systems::run_end(g)?;
    let run = current(g)?;
    run.forced.clear();
    run.external.clear();
    run.open(Window::RunEnd);
    run.corp_end = corp_end;
    run.credits = 0;
    run.boosts.clear();
    run.breaks.encounter_bonus.clear();
    run.added_types.clear();
    run.weakened = 0;
    run.zero_intrinsic = false;
    run.replace_pending(pending);
    g.side = Side::Runner;
    if first_failure {
        crate::runner::notify(g, Event::FirstFailedRun)?;
    }
    Ok(())
}

pub(super) fn resolve(g: &mut Game, uid: Uid) -> Result<()> {
    let run = current(g)?;
    let i = run
        .pending
        .iter()
        .position(|t| t.uid == uid)
        .ok_or("Missing run trigger")?;
    let effect = run.pending.remove(i).event;
    if !matches!(effect, RunEvent::Emit(_)) {
        g.start_card(uid);
    }
    match effect {
        RunEvent::Emit(event) => g.trigger(uid, event),
        RunEvent::BuyAccess(n) => {
            if crate::pay::stealth(g, uid) >= n {
                let r = current(g)?;
                r.open(Window::AccessCost);
                r.focus = Some(uid);
                r.stealth = n;
            }
            Ok(())
        }
        RunEvent::Trash => g.trash_by(Side::Runner, uid),
        RunEvent::Income(n) => g.effects(Side::Runner, uid, &[Effect::Gain(n)]),
        RunEvent::FollowUp => {
            if active(g)?.follows(g) {
                g.ask(Side::Runner, Side::Runner, uid, Effect::FollowUpRun)?;
            }
            Ok(())
        }
        RunEvent::Source => {
            let spec = active(g)?.spec;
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
