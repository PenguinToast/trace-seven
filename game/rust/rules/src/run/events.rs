//! Order simultaneous abilities by physical copy. A pending trigger
//! survives nested access and payment choices without repeating its cost.
use super::*;
use trace7_cards::{Modifier, RunnerEffect};

/// Smart timing can settle independent payouts, counters and unobserved
/// Runner draws in source order. Recheck after each resolution. A payment,
/// a draw filter or a final payout that trashes its source can change what
/// the player wants to resolve next.
pub(super) fn automatic_success(g: &Game, run: &Run) -> bool {
    let unobserved_draw = || {
        !g.rig.iter().any(|p| {
            p.faceup
                && definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&Modifier::FilterFirstDraw))
        })
    };
    run.pending.iter().all(|t| {
        let Some(p) = g.piece(t.uid) else {
            return false;
        };
        match t.event {
            RunEvent::Emit(event) => effects(p.id, event).all(|effect| match effect {
                Effect::Load(_)
                | Effect::Gain(_)
                | Effect::AddVirus(_)
                | Effect::Runner(RunnerEffect::Power(_)) => true,
                Effect::Draw(_) => unobserved_draw(),
                _ => false,
            }),
            RunEvent::Source => {
                (run.spec.draw_on_success == 0 || unobserved_draw())
                    && (run.spec.take_on_success == 0 || p.credits > run.spec.take_on_success)
            }
            _ => false,
        }
    })
}

pub(super) fn success(g: &mut Game) -> Result<()> {
    let run = active(g)?;
    let mut pending = Vec::new();
    let identity = &g.runner.identity;
    if run.server == "hq"
        && !g.successful.iter().any(|server| server == "hq")
        && effects(identity.id, Event::FirstHqSuccess).next().is_some()
    {
        pending.push(Trigger {
            uid: identity.uid,
            event: RunEvent::Emit(Event::FirstHqSuccess),
        });
    }
    if let Some(source) = run.source.and_then(|uid| g.piece(uid))
        && source.id.card().kind == Kind::Event
        && effects(source.id, Event::SuccessfulRun).any(|e| {
            !matches!(
                e,
                Effect::Runner(
                    RunnerEffect::ChoosePerIce
                        | RunnerEffect::Response(trace7_cards::Response::Rewards(_))
                )
            ) || definition(source.id)
                .and_then(|d| d.modes)
                .is_some_and(|menu| menu.limit(run.passed) > 0)
        })
    {
        pending.push(Trigger {
            uid: source.uid,
            event: RunEvent::Emit(Event::SuccessfulRun),
        });
    }
    for p in g.rig.iter().filter(|p| p.faceup) {
        pending.extend(routes::offer_access(g, run, p));
        for event in [
            Event::SuccessfulRun,
            Event::SuccessfulCentral,
            Event::FirstSuccessfulRun,
        ] {
            if (event != Event::SuccessfulCentral || central(&run.server))
                && (event != Event::FirstSuccessfulRun || g.successful.is_empty())
                && effects(p.id, event).next().is_some()
            {
                pending.push(Trigger {
                    uid: p.uid,
                    event: RunEvent::Emit(event),
                });
            }
        }
    }
    if (run.spec.draw_on_success > 0 || run.spec.take_on_success > 0)
        && let Some(uid) = run.source
    {
        pending.push(Trigger {
            uid,
            event: RunEvent::Source,
        });
    }
    let server = run.server.clone();
    g.successful.push(server);
    let run = current(g)?;
    run.successful = true;
    run.open(Window::Success);
    run.pending = pending;
    Ok(())
}

pub(crate) fn finish(g: &mut Game) -> Result<()> {
    g.complete_mission_breach();
    if g.winner.is_some() {
        return Ok(());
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
    if income > 0
        && let Some(uid) = run.source
    {
        pending.push(Trigger {
            uid,
            event: RunEvent::Income(income),
        });
    }
    let identity = &g.runner.identity;
    if run.index > 0
        && matches!(run.server.as_str(), "hq" | "rd")
        && identity.used != Some(g.serial)
        && effects(identity.id, Event::CentralAccessEnded)
            .next()
            .is_some()
    {
        pending.push(Trigger {
            uid: identity.uid,
            event: RunEvent::Emit(Event::CentralAccessEnded),
        });
    }
    for p in &g.rig {
        if run.used_breakers.contains(&p.uid) {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Trash,
            });
        }
        if run.successful
            && run.server == "rd"
            && effects(p.id, Event::SuccessfulRdEnded).next().is_some()
        {
            pending.push(Trigger {
                uid: p.uid,
                event: RunEvent::Emit(Event::SuccessfulRdEnded),
            });
        }
    }
    let run = current(g)?;
    run.open(Window::RunEnd);
    run.credits = 0;
    run.boosts.clear();
    run.weakened = 0;
    run.pending = pending;
    g.side = Side::Runner;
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
        RunEvent::Trash => g.trash(uid),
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
