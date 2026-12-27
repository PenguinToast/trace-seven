//! Resolve a Runner's concurrent bypasses, grants and host instructions.
//! The pending order is scoped to one encounter. A quoted payment or
//! suspended host reaction must resume the remaining live instructions.
use super::*;

/// Run instructions share the encounter with hosted and installed reactions.
/// A different bypass can end this occurrence, but cannot postpone a
/// first-encounter instruction to the next piece of ice.
fn run_bypass(g: &Game, ice: Uid) -> Option<Trigger> {
    let r = g.run.as_ref()?;
    let source = r.active_source(g)?;
    let notes = definition(source.id)?.run_notes;
    let automatic = notes.automatic_bypass(
        usize::from(r.encounters),
        g.server(&r.server)
            .and_then(|s| s.ice.first())
            .is_some_and(|p| p.uid == ice),
        g.threat().into(),
    );
    let available = g.run_bypass().is_some_and(|limit| {
        limit
            .click_prompt
            .is_none_or(|(cost, _)| g.runner.clicks >= cost)
    });
    (r.retry_ice == Some(ice) || automatic || available)
        .then_some(Trigger::new(source.uid, RunEvent::RunBypass))
}

/// Collect occurrences once, then retain only unspent instructions.
/// A live price can change without creating a new encounter.
fn reactions(g: &Game, ice: &Piece, resume: Option<&[Uid]>) -> Result<Vec<Trigger>> {
    let run = active(g)?;
    let allowed = can_bypass(g, ice.uid);
    let pending = |uid, test: fn(RunEvent) -> bool| {
        resume.is_none() || run.pending.iter().any(|t| t.uid == uid && test(t.event))
    };
    let mut sources = Vec::new();
    if g.runner_state.encounter_count == 1 {
        // An encounter grant competes with bypass. Choosing bypass first
        // closes the encounter and consumes the first-encounter opportunity.
        for p in crate::runner::active(g) {
            if pending(p.uid, |e| matches!(e, RunEvent::EncounterSubtype(_))) {
                for modifier in modifiers(g, p.uid) {
                    if let Modifier::FirstEncounterSubtype(class) = *modifier {
                        sources.push(Trigger::new(p.uid, RunEvent::EncounterSubtype(class)));
                    }
                }
            }
        }
    }
    for p in g.rig.iter().filter(|p| p.faceup && !g.suppressed(p.uid)) {
        let triggered = match resume {
            None => bypass_for(g, ice, p).is_some(),
            Some(legacy) => {
                // An earlier writer omitted a pending credit threshold
                // until the Corp could meet it. A missing subtype or mark
                // at encounter time cannot qualify retroactively.
                pending(p.uid, |e| {
                    matches!(e, RunEvent::Emit(Event::EncounteredIce))
                }) || legacy.contains(&p.uid)
                    && definition(p.id).and_then(|d| d.bypass).is_some_and(|b| {
                        matches!(
                            b.target,
                            trace7_cards::ice::BypassTarget::CorpCreditsAtLeast(_)
                        )
                    })
            }
        };
        if allowed && triggered {
            sources.push(Trigger::new(p.uid, RunEvent::Emit(Event::EncounteredIce)));
        }
        if g.runner_state.encounter_count == 1
            && definition(p.id)
                .is_some_and(|d| d.modifiers.contains(&Modifier::PrefixOnFirstEncounter))
            && pending(p.uid, |e| matches!(e, RunEvent::EncounterPrefix))
        {
            sources.push(Trigger::new(p.uid, RunEvent::EncounterPrefix));
        }
    }
    if allowed
        && let Some(trigger) = run_bypass(g, ice.uid)
        && pending(trigger.uid, |e| matches!(e, RunEvent::RunBypass))
    {
        sources.push(trigger);
    }
    if resume.is_none() && sources.is_empty() {
        // Without a competing bypass, grant or prefix, the ordinary
        // Runner queue owns the entire group (including hosted abilities).
        return Ok(sources);
    }

    // An encounter is a single timing window. In particular, a credit
    // change may enable a dormant bypass or make an affordable one expire.
    // Match instructions only when the window opens. On resume the game
    // can lose a source, but cannot gain another ordinary reaction.
    let special = sources.len();
    if resume.is_none() {
        let ordinary = crate::runner::encounter_triggers(g, Some(ice.uid));
        sources.extend(
            ordinary
                .into_iter()
                .map(|t| Trigger::new(t.source, RunEvent::EncounterReaction(t.event))),
        );
    } else {
        sources.extend(run.pending.iter().filter_map(|t| {
            let RunEvent::EncounterReaction(event) = t.event else {
                return None;
            };
            let live = match event {
                Event::EncounterFromHeap => g.runner.discard.iter().any(|p| p.uid == t.uid),
                Event::OwnEncounter | Event::OwnFirstEncounter => run.source == Some(t.uid),
                _ => crate::runner::active(g).any(|p| {
                    p.uid == t.uid && (event != Event::HostEncountered || p.host == Some(ice.uid))
                }),
            };
            live.then_some(Trigger::new(t.uid, t.event))
        }));
    }
    if sources.len() > special && special != 0 {
        // Merge both sets in active source order. The run source and
        // heap reactions follow installed cards, in their original order.
        let order = std::iter::once(g.runner.identity.uid)
            .chain(g.rig.iter().map(|p| p.uid))
            .chain(g.hosted.iter().map(|p| p.uid))
            .chain(g.current(Side::Runner).map(|p| p.uid))
            .chain(run.source);
        sources.sort_by_key(|t| {
            order
                .clone()
                .position(|uid| uid == t.uid)
                .unwrap_or(usize::MAX)
        });
    }
    Ok(sources)
}

pub(in crate::run) fn offer_bypass(g: &mut Game, uid: Uid) -> Result<bool> {
    let ice = g.piece(uid).ok_or("Missing encountered ice")?;
    let sources = reactions(g, ice, None)?;
    if sources.is_empty() {
        return Ok(false);
    }
    events::replace_pending(g, sources)?;
    next_bypass(g)?;
    Ok(true)
}

pub(super) fn select_bypass(g: &mut Game, choice: Choice) -> Result<()> {
    let r = current(g)?;
    let index = r
        .pending
        .iter()
        .position(|t| t.order() == choice)
        .ok_or("Missing bypass source")?;
    let trigger = r.pending.remove(index);
    r.open(Window::Bypass);
    if matches!(trigger.event, RunEvent::RunBypass) {
        let ice = r.ice.ok_or("Missing encountered ice")?;
        let parent = r.trigger_parent;
        if let (Some(origin), Some(parent)) = (g.resolving_run_play(trigger.uid), parent) {
            g.queue.resume_invocation(origin, parent.id);
        } else {
            g.start_card_from(trigger.uid, parent);
        }
        if g.run_bypass()
            .is_some_and(|rule| rule.click_prompt.is_some())
        {
            return g.ask(
                Side::Runner,
                Side::Runner,
                trigger.uid,
                Effect::ClickToBypass,
            );
        }
        return pass_bypassed(g, ice);
    }
    if matches!(trigger.event, RunEvent::EncounterPrefix) {
        let ice = r.ice.ok_or("Missing encountered ice")?;
        let by = g.piece(trigger.uid).ok_or("Missing granting source")?.id;
        grants::add_prefix(g, ice, by)?;
        return resume_bypasses(g, ice, &[]);
    }
    if matches!(
        trigger.event,
        RunEvent::EncounterReaction(_) | RunEvent::EncounterSubtype(_)
    ) {
        let ice = r.ice.ok_or("Missing encountered ice")?;
        let parent = r.trigger_parent;
        let encounter = r.encounter_owner();
        g.queue.push(crate::effects::Task::ResumeBypasses {
            encounter: Some(encounter),
            ice,
            latent: Vec::new(),
        });
        return g.during_event(parent, |g| match trigger.event {
            RunEvent::EncounterSubtype(class) => {
                g.runner_state.painted.push((ice, class));
                g.record_type_grant(ice, trigger.uid, None);
                Ok(())
            }
            RunEvent::EncounterReaction(event) => g.trigger_on(trigger.uid, event, Some(ice)),
            _ => Err("Expected an encounter instruction"),
        });
    }
    // A dormant reaction is still an occurrence. Selecting it spends
    // the opportunity without opening a prompt or committing a payment.
    if !trigger.bypass_ready(g, active(g)?) {
        return next_bypass(g);
    }
    current(g)?.focus = Some(trigger.uid);
    Ok(())
}

/// No priority over an ice lost before the first paid window.
pub(super) fn close_missing(g: &mut Game) -> Result<()> {
    let r = current(g)?;
    r.clear_pending();
    r.open(Window::Fire);
    Ok(())
}

/// A host reaction can change the encountered ice's strength or trash it.
/// Re-evaluate the live set before following another scheduled instruction.
pub(crate) fn resume_bypasses(g: &mut Game, uid: Uid, latent: &[Uid]) -> Result<()> {
    let Some(run) = g
        .run
        .as_ref()
        .filter(|r| matches!(r.phase, Window::Bypass | Window::Displaced) && r.ice == Some(uid))
    else {
        return Ok(());
    };
    let Some(ice) = g
        .piece(uid)
        .filter(|p| p.rezzed && run.phase != Window::Displaced)
    else {
        return close_missing(g);
    };
    let pending = reactions(g, ice, Some(latent))?;
    if !run
        .pending
        .iter()
        .map(|t| t.uid)
        .eq(pending.iter().map(|t| t.uid))
    {
        events::replace_pending(g, pending)?;
    }
    next_bypass(g)
}

// Keep the pending slots separate from the currently quoted cost. A saved
// order selects a copy before Smart can fold an indistinguishable group.
pub(in crate::run) fn next_bypass(g: &mut Game) -> Result<()> {
    if let Some(source) = events::scheduled(g) {
        return select_bypass(g, source);
    }
    let r = active(g)?;
    let ice = r.ice.ok_or("Missing encountered ice")?;
    let Some(first) = r.pending.first() else {
        current(g)?.open(Window::EncounterIce);
        return encounter::start_triggers(g, ice, false);
    };
    if r.pending.len() == 1 {
        return select_bypass(g, first.order());
    }
    current(g)?.open(Window::Bypass);
    Ok(())
}
