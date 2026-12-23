//! Resolve a Runner's concurrent bypasses, grants and host instructions.
//! The pending order is scoped to one encounter. A quoted payment or
//! suspended host reaction must resume the remaining live instructions.
use super::*;

/// Run instructions share the encounter with hosted and installed reactions.
/// A different bypass can end this occurrence, but cannot postpone a
/// first-encounter instruction to the next piece of ice.
fn run_bypass(g: &Game, ice: Uid) -> Option<Trigger> {
    use trace7_cards::BypassAt;
    let r = g.run.as_ref()?;
    let source = r.source?;
    let spec = definition(g.piece(source)?.id)?.run_notes.automatic;
    let automatic = match spec {
        Some(BypassAt::First(n)) => r.encounters <= n,
        Some(BypassAt::Innermost) => g.server(&r.server)?.ice.first()?.uid == ice,
        None => false,
    };
    let available = g.run_bypass().is_some_and(|limit| {
        limit
            .click_prompt
            .is_none_or(|(cost, _)| g.runner.clicks >= cost)
    });
    (r.retry_ice == Some(ice) || automatic || available)
        .then_some(Trigger::new(source, RunEvent::RunBypass))
}

/// Refresh only the unspent instructions. A newly eligible bypass joins
/// in installation order after a change of strength or number of rows.
fn reactions(g: &Game, ice: &Piece, resume: Option<&[Uid]>) -> Result<Vec<Trigger>> {
    let run = active(g)?;
    let allowed = can_bypass(g, ice.uid);
    let pending = |uid, test: fn(RunEvent) -> bool| {
        resume.is_none() || run.pending.iter().any(|t| t.uid == uid && test(t.event))
    };
    let mut sources = Vec::new();
    for p in g.rig.iter().filter(|p| p.faceup && !g.suppressed(p.uid)) {
        if allowed
            && eligible(g, ice, p)
            && (pending(p.uid, |e| {
                matches!(e, RunEvent::Emit(Event::EncounteredIce))
            }) || resume.is_some_and(|latent| latent.contains(&p.uid)))
        {
            sources.push(Trigger::new(p.uid, RunEvent::Emit(Event::EncounteredIce)));
        }
        if p.host == Some(ice.uid)
            && g.matches_subject(p, Event::HostEncountered, Some(ice.uid))
            && pending(p.uid, |e| {
                matches!(e, RunEvent::Emit(Event::HostEncountered))
            })
        {
            sources.push(Trigger::new(p.uid, RunEvent::Emit(Event::HostEncountered)));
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
    Ok(sources)
}

pub(in crate::run) fn offer_bypass(g: &mut Game, uid: Uid) -> Result<bool> {
    let ice = g.piece(uid).ok_or("Missing encountered ice")?;
    let sources = reactions(g, ice, None)?;
    // Without competing bypasses, hosted effects belong in the normal
    // Runner order alongside other encounter instructions.
    if sources
        .iter()
        .all(|t| matches!(t.event, RunEvent::Emit(Event::HostEncountered)))
    {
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
    if matches!(trigger.event, RunEvent::Emit(Event::HostEncountered)) {
        let ice = r.ice.ok_or("Missing encountered ice")?;
        let parent = r.trigger_parent;
        let hosted = trigger.uid;
        let original = g.piece(ice).ok_or("Missing encountered ice")?;
        // Only previously *ineligible* tools may join after this effect.
        // A declined bypass must not be offered again in the same encounter.
        let latent = g
            .rig
            .iter()
            .filter(|p| {
                p.faceup
                    && !g.suppressed(p.uid)
                    && definition(p.id).is_some_and(|d| d.bypass.is_some())
                    && !eligible(g, original, p)
            })
            .map(|p| p.uid)
            .collect();
        g.queue
            .push(crate::effects::Task::ResumeBypasses { ice, latent });
        return g.during_event(parent, |g| {
            g.trigger_on(hosted, Event::HostEncountered, Some(ice))
        });
    }
    r.focus = Some(trigger.uid);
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
        // These instructions precede the first paid window. If the ice
        // leaves play now, close the encounter without granting priority
        // over a missing target. Removal during an open window is different.
        let r = current(g)?;
        r.clear_pending();
        r.open(Window::Fire);
        return Ok(());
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
