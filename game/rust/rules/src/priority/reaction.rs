//! Policy consumes canonical simultaneous offers. It cannot add or remove
//! instructions, change a saved prompt, or remember consent on the user's behalf.
use crate::{Action, Effect, Event, Game, Phase, Result, Side, Uid, runner};

/// Defer currently unusable sources, without dropping them. A preceding
/// trigger can make one of them useful. Re-evaluate after each instruction.
fn first(g: &Game, choices: impl Iterator<Item = (Uid, Event)> + Clone) -> Option<usize> {
    let mut available = choices
        .enumerate()
        .filter(|(_, (uid, event))| g.trigger_available(*uid, *event));
    let mut ready = available.clone();
    let Some((first, _)) = ready.next() else {
        return Some(0);
    };
    if ready.next().is_none() {
        return Some(first);
    }
    let next = g.automatic_first(
        available
            .clone()
            .map(|(_, (uid, event))| (uid, g.order_hint(uid, event))),
    )?;
    available.nth(next).map(|(index, _)| index)
}

fn corp_order(g: &Game, event: Event, menu: &[Action]) -> Option<Action> {
    let choices = g.corp_instructions();
    let first_choice = choices.first()?;
    if g.matching_window().is_some() {
        return Some(first_choice.action());
    }
    // Settling an inert instruction cannot affect the order or eligibility
    // of any remaining live abilities.
    if let Some(inert) = choices.iter().find(|t| t.inactive()) {
        return Some(inert.action());
    }
    if let Some(i) = first(g, choices.iter().map(|t| (t.source, t.event))) {
        return choices.get(i).map(|t| t.action());
    }
    // The first payout can open an intervening decision. When the
    // whole order picker is one group, advance just one instruction.
    if event == Event::TurnStarted
        || g.group_has_order(choices.iter().map(|t| t.binding.id))
        || !choices
            .iter()
            .all(|t| t.event == event && t.target.is_none() && g.trigger_available(t.source, event))
    {
        return None;
    }
    let groups = g.interchangeable(Side::Corp, menu);
    (groups.first()?.len() == choices.len()).then(|| first_choice.action())
}

fn runner_order(g: &Game, pending: &[runner::Trigger]) -> Option<usize> {
    let trigger = pending.first()?;
    if trigger.event != Event::TurnStarted
        && !g.group_has_order(pending.iter().map(|t| t.binding.id))
        && pending.iter().all(|t| {
            !t.deferred
                && t.event == trigger.event
                && t.target == trigger.target
                && g.trigger_available(t.source, t.event)
        })
        && g.equivalent_order(
            Side::Runner,
            trigger.target,
            &pending.iter().map(|t| t.source).collect::<Vec<_>>(),
        )
    {
        return Some(0);
    }
    first(
        g,
        pending
            .iter()
            .filter(|t| !t.deferred)
            .map(|t| (t.source, t.event)),
    )
}

pub(crate) fn take_reaction(g: &mut Game, menu: &[Action]) -> Result<bool> {
    if g.prevention.is_some() || g.funding.is_some() {
        return Ok(false);
    }
    let selected = match g.phase {
        Phase::Choice => {
            let Some(prompt) = g.prompt else {
                return Ok(false);
            };
            match prompt.effect {
                Effect::Order(event) if g.side == Side::Corp => corp_order(g, event, menu),
                Effect::Resolve(event)
                    if g.side == prompt.owner
                        && super::decline_trigger(g, prompt.source, event) =>
                {
                    Some(Action::Answer(false))
                }
                _ if g.side == prompt.owner
                    && prompt.event.is_some_and(|event| {
                        g.piece(prompt.source)
                            .and_then(|p| crate::definition(g.ability_print(p)))
                            .and_then(|d| d.reaction(event))
                            .is_some_and(|rule| rule.decline_when_unavailable)
                            && !g.trigger_available(prompt.source, event)
                    }) =>
                {
                    Some(Action::Answer(false))
                }
                _ => None,
            }
        }
        Phase::Runner => match g.runner_pending.as_ref() {
            Some(runner::Pending::ProtectWith(sources)) => {
                sources.automatic_source(g, menu).map(Action::Runner)
            }
            Some(runner::Pending::Order { remaining }) => runner_order(g, remaining)
                .and_then(|i| remaining.iter().filter(|t| !t.deferred).nth(i))
                .map(|t| Action::Runner(t.order())),
            _ => None,
        },
        _ => None,
    };
    let Some(action) = selected.filter(|a| menu.contains(a)) else {
        return Ok(false);
    };
    g.advance_reaction(action)?;
    Ok(true)
}
