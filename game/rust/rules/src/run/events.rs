//! Order simultaneous abilities by physical copy. A pending trigger
//! survives nested access and payment choices without repeating its cost.
use super::*;

impl RunEvent {
    fn reaction(self) -> Option<Event> {
        match self {
            Self::Emit(event) => Some(event),
            Self::Source => Some(Event::SuccessfulRun),
            _ => None,
        }
    }
}

impl Run {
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
                    && (matches!(t.event, RunEvent::Emit(Event::OwnRunSuccessful))
                        || g.runner.resolving.iter().any(|p| p.uid == t.uid)))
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
    let run = active(g)?;
    let mut pending = Vec::new();
    let identity = &g.runner.identity;
    let first_mark =
        !g.runner_state.mark_success && g.runner_state.mark.as_deref() == Some(run.server.as_str());
    let first_archives = run.server == "archives" && !g.successful.iter().any(|s| s == "archives");
    let first_hq = run.server == "hq" && !g.successful.iter().any(|server| server == "hq");
    let first_central = central(&run.server) && !g.successful.iter().any(|s| central(s));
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
            Event::FirstSuccessfulRun,
            Event::FirstHqSuccess,
            Event::FirstArchivesSuccess,
            Event::FirstMarkSuccess,
        ] {
            if (event != Event::SuccessfulCentral || central(&run.server))
                && (event != Event::FirstCentralSuccess || first_central)
                && (event != Event::SuccessfulHq || run.server == "hq")
                && (event != Event::SuccessfulRd || run.server == "rd")
                && (event != Event::FirstSuccessfulRun || g.successful.is_empty())
                && (event != Event::FirstHqSuccess || first_hq)
                && (event != Event::FirstArchivesSuccess || first_archives)
                && (event != Event::FirstMarkSuccess || first_mark)
                && g.matches_trigger(p, event)
            {
                pending.push(Trigger {
                    uid: p.uid,
                    event: RunEvent::Emit(event),
                });
            }
        }
        if (run.spec.draw_on_success > 0 || run.spec.take_on_success > 0)
            && run.source == Some(p.uid)
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Source,
            });
        }
    }
    if let Some(source) = run.source.and_then(|uid| g.piece(uid))
        && g.matches_trigger(source, Event::OwnRunSuccessful)
    {
        pending.push(Trigger {
            uid: source.uid,
            event: RunEvent::Emit(Event::OwnRunSuccessful),
        });
    }
    let server = run.server.clone();
    g.runner_state.mark_success |= first_mark;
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
    if g.winner.is_some() {
        return Ok(());
    }
    let run = active(g)?;
    // The normal pass already emitted this event. Movement retains the
    // rows for pass abilities until the Runner continues inward.
    if !run.subs.is_empty() && !matches!(run.phase, Window::Movement | Window::JackOut) {
        crate::runner::after_break(g)?;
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
    for p in g.rig.iter().filter(|p| p.faceup) {
        if run.used_breakers.contains(&p.uid) {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Trash,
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
    if successful {
        let event = Event::SuccessfulRunEnded;
        for p in g.servers.iter().flat_map(|s| &s.root) {
            if p.rezzed && g.matches_trigger(p, event) {
                corp_end.push(Trigger {
                    uid: p.uid,
                    event: RunEvent::Emit(event),
                });
            }
        }
    }
    if run.index > 0 {
        g.accessed_turn = Some(g.serial);
    }
    let first_failure = !successful && g.failed_run.replace(g.serial) != Some(g.serial);
    crate::heist::systems::run_end(g)?;
    let run = current(g)?;
    run.open(Window::RunEnd);
    run.corp_end = corp_end;
    run.credits = 0;
    run.boosts.clear();
    run.weakened = 0;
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
    match run.pending.remove(i).event {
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
        RunEvent::Source => {
            let spec = run.spec;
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
