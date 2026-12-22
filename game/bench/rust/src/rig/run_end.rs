//! A run ends once. Both players match against that run before the
//! active player's first decision. The dispatcher holds unselected sources
//! while another run or an off-run breach temporarily replaces g.run.
use super::*;
use crate::reactions::{self, Finish, Handler, Source, Window, triggers};

type Result<T = ()> = std::result::Result<T, &'static str>;

/// Snapshot order is creation order across cards. Delayed sources need
/// not still be active, and their current public path can disappear.
#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Deferred {
    Temporary(CardId),
    ReturnCopy(CardId, Option<usize>),
}

pub(crate) fn begin(g: &mut Game) -> Result {
    let run = g.run.as_ref().ok_or("Missing ending run")?;
    let mut window = Window::new("runEnd", Phase::Trigger, Finish::RunEnd);
    let source = g.rig.run_source.take();
    let first_mark =
        g.identity.mark == Some(run.server) && g.rig.mark_ended.replace(g.serial) != Some(g.serial);
    g.side = Side::Runner;
    if crate::identity::zahya(g) {
        window.push(
            Source::identity(g, Side::Runner),
            "runEnd",
            Handler::RunEndIdentity,
        );
    }
    for (slot, p) in g.rig.active(g.serial) {
        if !triggers(p.id).on_run_end {
            continue;
        }
        let matches = match card(p.id).id.as_str() {
            "mayfly" => p.trash_at_run_end,
            "info_bounty" => first_mark,
            "virtuoso" => run.virtuoso == Some(p.instance),
            "amelia_earhart" => matches!(run.server, "hq" | "rd") && run.index >= 3,
            "conduit" => run.successful && run.server == "rd",
            "hannah_wheels_pilintra" => source == Some(slot),
            "boomerang" => false, // delayed source matches from the heap
            _ => return Err("Unknown installed run-end source"),
        };
        if matches {
            window.push(Source::rig(g, slot)?, "runEnd", Handler::RunEndRig);
        }
    }
    if let Some(id) = g.resolving
        && triggers(id).on_run_end
    {
        let matches = match card(id).id.as_str() {
            "aircheck" | "trick_shot" => {
                !g.effect.again
                    && (card(id).id == "trick_shot" || run.successful)
                    && g.servers.iter().any(|s| s.id.starts_with("remote"))
            }
            "always_have_a_backup_plan" => !g.effect.again && !run.successful,
            _ => true,
        };
        if matches {
            window.push(Source::event(g)?, "runEnd", Handler::RunEndEvent);
        }
    }
    for &deferred in &run.deferred {
        match deferred {
            Deferred::Temporary(id) => {
                window.push(Source::retained(id), "runEnd", Handler::RunEndIdentity)
            }
            Deferred::ReturnCopy(id, slot) if run.successful => window.push(
                Source::delayed_heap(id, slot),
                "runEnd",
                Handler::RunEndBoomerang,
            ),
            Deferred::ReturnCopy(..) => {}
        }
    }
    if let Some(grid) = run.pending_amaze() {
        window.push(Source::retained(grid), "runEnd", Handler::RunEndAmaze);
    }
    window.start(g)
}

pub(crate) fn identity(g: &mut Game, a: Action) -> Result {
    match card(a.id.ok_or("Missing run-end identity")?).id.as_str() {
        "zahya_sadeghi_versatile_smuggler" => {
            crate::identity::ask_zahya(g);
            Ok(())
        }
        "arissana_rocha_nahu_street_artist" => {
            if let Some(slot) = g.rig.temporary_program.take() {
                trash_source(g, slot);
            }
            reactions::resume(g)
        }
        _ => Err("Unknown run-end identity"),
    }
}

pub(crate) fn boomerang(g: &mut Game, a: Action) -> Result {
    if nested::return_copy(g, a.id.ok_or("Missing delayed source")?) {
        return Ok(());
    }
    reactions::resume(g)
}

pub(crate) fn amaze(g: &mut Game, _: Action) -> Result {
    g.side = Side::Runner;
    if crate::identity::amaze_tags(g) {
        return Ok(());
    }
    g.run.as_mut().unwrap().ending_tags = false;
    reactions::resume(g)
}

pub(crate) fn installed(g: &mut Game, a: Action) -> Result {
    let i = a.rig.ok_or("Missing installed run-end source")?;
    let run = g.run.as_ref().ok_or("Missing parent run")?;
    match card(g.rig.pieces[i].id).id.as_str() {
        "virtuoso" => {
            g.run.as_mut().unwrap().virtuoso = None;
            return crate::run::follow_up_hq(g);
        }
        "info_bounty" => {
            if run.breached_target {
                g.credits[RUNNER] += 2;
            }
        }
        "amelia_earhart" => *g.rig.pieces[i].power.get_or_insert(0) += 1,
        "hannah_wheels_pilintra" => {
            if !run.successful && !run.no_success && g.servers.iter().any(|s| s.id == run.server) {
                if crate::identity::end_tags(g, 1) {
                    return Ok(());
                }
                g.run.as_mut().unwrap().ending_tags = false;
            }
        }
        "mayfly" => trash_source(g, i),
        "conduit" => {
            g.rig.conduit_at_end = Some(i);
            g.phase = Phase::RigChoice;
            return Ok(());
        }
        _ => return Err("Unknown run-end listener"),
    }
    reactions::resume(g)
}

pub(crate) fn event(g: &mut Game, a: Action) -> Result {
    let r = g.run.as_ref().ok_or("Missing event run")?;
    let paused = match card(a.id.ok_or("Missing run event")?).id.as_str() {
        "charm_offensive" => {
            if g.servers.iter().any(|s| {
                s.ice
                    .iter()
                    .chain(&s.root)
                    .any(|p| p.rezzed && r.charm.contains(&p.id))
            }) {
                g.phase = Phase::Effect;
                return Ok(());
            }
            false
        }
        "window_of_opportunity" => window::end(g),
        "beta_build" => {
            if let Some(i) = g.effect.installed.take() {
                let id = remove_source(g, i);
                g.deal.runner.deck.insert(0, id);
            }
            false
        }
        "aircheck" | "trick_shot" => crate::effects::offer_second(g),
        "kompromat" => r.successful && crate::effects::kompromat(g),
        "always_have_a_backup_plan" => {
            if g.servers.iter().any(|s| s.id == r.server) {
                crate::effects::offer_retry(g);
                return Ok(());
            }
            false
        }
        "raindrops_cut_stone" => {
            let count = usize::from(g.effect.power);
            if draw::interrupt(g, count, draw::Resume::Raindrops)? {
                return Ok(());
            }
            g.deal.draw(false, count)?;
            g.credits[RUNNER] += 3;
            false
        }
        "bravado" => {
            g.credits[RUNNER] += 6 + r.passed_ice as i16;
            false
        }
        _ => return Err("Unknown run-end event"),
    };
    if paused {
        return Ok(());
    }
    reactions::resume(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    #[test]
    fn delayed_choice_uses_the_ending_run_even_when_the_event_can_install_on_success() {
        for event in ["bahia_bands", "into_the_depths", "illumination"] {
            let mut g = crate::menu::test_game(Side::Runner, &[], 4, 10);
            let tool = id("boomerang").unwrap();
            g.resolving = Some(id(event).unwrap());
            g.discard[RUNNER] = vec![tool, tool];
            let r = g.run.get_or_insert_default();
            r.server = "hq";
            r.successful = true;
            r.deferred.push(Deferred::ReturnCopy(tool, Some(1)));
            crate::run::finish(&mut g);
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                "run-end"
            );
            let mut choices = Vec::new();
            g.actions(&mut choices);
            assert_eq!(
                choices.iter().map(|a| a.heap).collect::<Vec<_>>(),
                [Some(0), Some(1), None]
            );
            g.apply(choices[0]).unwrap();
            assert!(g.run.is_none());
        }
    }
}
