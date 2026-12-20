//! A run ends once. Both players match against that run before the
//! active player's first decision. The dispatcher holds unselected sources
//! while another run or an off-run breach temporarily replaces g.run.
use super::*;
use crate::reactions::{self, RunEnd, Source, Window, triggers};

type Result<T = ()> = std::result::Result<T, &'static str>;

/// Snapshot order is creation order across cards. Delayed sources need
/// not still be active, and their current public path can disappear.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Deferred {
    Temporary(CardId, RigTarget),
    ReturnCopy(CardId, Option<usize>),
}

pub(crate) fn begin(g: &mut Game) -> Result {
    use RunEnd::*;
    let run = g.run.as_ref().ok_or("Missing ending run")?;
    let mut window = Window::new("runEnd", Phase::Trigger, crate::run::complete_end);
    let source = g.rig.run_source.take();
    let first_mark =
        g.identity.mark == Some(run.server) && g.rig.mark_ended.replace(g.serial) != Some(g.serial);
    g.side = Side::Runner;
    if crate::identity::zahya(g) {
        window.push(Source::identity(g, Side::Runner), "runEnd", resolve);
    }
    // Active sources precede the event and delayed snapshots. A Boomerang
    // still in the rig and the active Arissana identity have no delayed mark.
    for (slot, p) in g.rig.active(g.serial) {
        let Some(rule) = triggers(p.id).on_run_end else {
            continue;
        };
        let matches = match rule {
            Mayfly => run.trash_at_run_end.contains(&p.target()),
            InfoBounty => first_mark,
            Virtuoso => run.virtuoso == Some(p.instance),
            Amelia => matches!(run.server, "hq" | "rd") && run.index >= 3,
            Conduit => run.successful && run.server == "rd",
            Hannah => source == Some(slot),
            Boomerang => false,
            _ => return Err("Unknown installed run-end source"),
        };
        if matches {
            window.push(Source::rig(g, slot)?, "runEnd", resolve);
        }
    }
    if let Some(id) = g.resolving
        && let Some(rule) = triggers(id).on_run_end
    {
        let matches = match rule {
            Aircheck | TrickShot => {
                !g.effect.again
                    && (rule == TrickShot || run.successful)
                    && g.servers.iter().any(|s| s.id.starts_with("remote"))
            }
            Backup => !g.effect.again && !run.successful,
            // The availability of derez targets and other optional choices
            // matters at resolution, never when building the manual order.
            BetaBuild | Bravado | Charm | Kompromat | Raindrops | WindowOfOpportunity => true,
            _ => return Err("Unknown run-end event"),
        };
        if matches {
            window.push(Source::event(g)?, "runEnd", resolve);
        }
    }
    for &deferred in &run.deferred {
        let source = match deferred {
            Deferred::Temporary(id, _) if triggers(id).on_run_end == Some(Arissana) => {
                Source::retained(id)
            }
            Deferred::ReturnCopy(id, slot) if triggers(id).on_run_end == Some(Boomerang) => {
                if !run.successful {
                    continue;
                }
                Source::delayed_heap(id, slot)
            }
            _ => return Err("Invalid deferred run-end source"),
        };
        window.push(source, "runEnd", resolve);
    }
    // Match the attacked server at run end. An agenda can be stolen
    // even when Flagship prevented the declaration of success.
    if run.stolen {
        for (site, root) in crate::servers::roots::sources(g) {
            if site.0 == run.server && triggers(root.id).on_run_end == Some(Amaze) {
                window.push(Source::installed(g, site)?, "runEnd", resolve);
            }
        }
        for (server, source) in reactions::persistent_sources(run, "runEnd") {
            // register_run_end verifies the persistent run-end predicate.
            if server == run.server {
                window.push(source, "runEnd", resolve);
            }
        }
    }
    window.start(g)
}

fn resolve(g: &mut Game, a: Action) -> Result {
    use RunEnd::*;
    let id = a.id.ok_or("Missing run-end source")?;
    let rule = triggers(id).on_run_end.ok_or("Missing run-end listener")?;
    let run = g.run.as_ref().ok_or("Missing parent run")?;
    let slot = || a.rig.ok_or("Missing installed run-end source");
    match rule {
        Zahya => {
            crate::identity::ask_zahya(g);
            return Ok(());
        }
        Arissana => {
            // Once per turn. The delayed source survives even if the
            // original installation no longer exists when it fires.
            let target = run
                .deferred
                .iter()
                .find_map(|d| match d {
                    Deferred::Temporary(_, target) => Some(*target),
                    Deferred::ReturnCopy(..) => None,
                })
                .ok_or("Missing temporary install")?;
            if let Some(slot) = target.slot(g) {
                trash_source(g, slot);
            }
        }
        Boomerang => {
            if nested::return_copy(g, id) {
                return Ok(());
            }
        }
        Amaze => {
            g.side = Side::Runner;
            if crate::identity::end_tags(g, 2)? {
                return Ok(());
            }
            g.run.as_mut().unwrap().ending_tags = false;
        }
        Virtuoso => {
            g.run.as_mut().unwrap().virtuoso = None;
            return crate::run::follow_up_hq(g);
        }
        InfoBounty => {
            if run.breached_target {
                g.credits[RUNNER] += 2;
            }
        }
        Amelia => *g.rig.pieces[slot()?].power.get_or_insert(0) += 1,
        Hannah => {
            if !run.successful && !run.no_success && g.servers.iter().any(|s| s.id == run.server) {
                if crate::identity::end_tags(g, 1)? {
                    return Ok(());
                }
                g.run.as_mut().unwrap().ending_tags = false;
            }
        }
        Mayfly => trash_source(g, slot()?),
        Conduit => {
            g.rig.conduit_at_end = Some(slot()?);
            g.phase = Phase::RigChoice;
            return Ok(());
        }
        Charm => {
            if crate::servers::roots::installed(g)
                .any(|(site, _)| crate::run::trash::charm_target(g, site))
            {
                g.phase = Phase::Effect;
                return Ok(());
            }
        }
        WindowOfOpportunity => {
            if window::end(g) {
                return Ok(());
            }
        }
        BetaBuild => {
            // An installation that left play cannot pass its mark to a
            // new copy in the same slot. The event itself still fires.
            if let Some(i) = g.effect.installed.take().and_then(|target| target.slot(g))
                && let Some(id) = hosts::uninstall(g, i)
            {
                g.deal.runner.deck.insert(0, id);
            }
        }
        Aircheck | TrickShot => {
            if crate::effects::offer_second(g) {
                return Ok(());
            }
        }
        Kompromat => {
            if run.successful && crate::effects::kompromat(g) {
                return Ok(());
            }
        }
        Backup => {
            if g.servers.iter().any(|s| s.id == run.server) {
                crate::effects::offer_retry(g);
                return Ok(());
            }
        }
        Raindrops => {
            let count = usize::from(g.effect.power);
            if draw::interrupt(g, count, draw::Resume::Raindrops)? {
                return Ok(());
            }
            g.deal.draw(false, count)?;
            g.credits[RUNNER] += 3;
        }
        Bravado => g.credits[RUNNER] += 6 + run.bravado.len() as i16,
    }
    reactions::resume(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    #[test]
    fn beta_build_detaches_only_its_own_program_and_honors_removal() {
        fn choose(g: &mut Game, wanted: impl Fn(&Action) -> bool) {
            let mut menu = vec![];
            g.actions(&mut menu);
            let a = menu.into_iter().find(wanted).unwrap();
            g.apply(a).unwrap();
        }
        let event = id("beta_build").unwrap();
        let site = ("rd", true, 0);
        for name in ["hush", "nanuq"] {
            let target = id(name).unwrap();
            let mut g = crate::menu::test_game(Side::Corp, &["sleipnir"], 3, 10);
            choose(&mut g, |a| a.kind == "play" && a.server == Some("rd"));
            g.servers.get_mut(site).unwrap().rezzed = true;
            g.side = Side::Runner;
            g.active = Side::Runner;
            g.phase = Phase::Action;
            g.clicks[RUNNER] = 4;
            g.deal.runner.hand = vec![event];
            g.deal.runner.deck = vec![target];
            choose(&mut g, |a| a.kind == "play");
            choose(&mut g, |a| a.stack_slot == Some(0));
            if name == "hush" {
                choose(&mut g, |a| a.site == Some(site));
                assert!(hosts::suppressed(&g, site));
            }
            choose(&mut g, |a| a.mode == Some("rd"));
            let mut gone = g.clone();
            trash_source(&mut gone, 0);
            // A fresh copy in the vacated slot has no Beta Build mark.
            place(&mut gone, target, 0, (name == "hush").then_some(site)).unwrap();
            crate::run::finish(&mut gone);
            assert!(gone.run.is_none());
            assert_eq!(gone.rig.pieces.len(), 1);
            assert!(gone.deal.runner.deck.is_empty());

            crate::run::finish(&mut g);
            assert!(g.run.is_none());
            assert!(g.rig.pieces.is_empty());
            assert!(!hosts::suppressed(&g, site));
            assert_eq!(g.discard[RUNNER], [event]);
            assert!(g.rig.trashed_program.is_none());
            if name == "hush" {
                assert_eq!(g.deal.runner.deck, [target]);
            } else {
                assert!(g.deal.runner.deck.is_empty());
                assert_eq!(g.servers.removed, [target]);
            }
        }
    }

    #[test]
    fn deferred_arissana_outlives_mayfly_but_the_reverse_order_cancels_its_trigger() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 10);
        let arissana = id("arissana_rocha_nahu_street_artist").unwrap();
        let mayfly = id("mayfly").unwrap();
        let event = id("bravado").unwrap();
        g.identities[1] = arissana;
        place(&mut g, mayfly, 0, None).unwrap();
        let target = g.rig.pieces[0].target();
        g.resolving = Some(event);
        let r = g.run.get_or_insert_default();
        r.server = "hq";
        r.trash_at_run_end.push(target);
        r.deferred.push(Deferred::Temporary(arissana, target));
        crate::run::finish(&mut g);
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(
            menu.iter().map(|a| a.id.unwrap()).collect::<Vec<_>>(),
            [mayfly, event, arissana]
        );
        let mut ability_first = g.clone();
        ability_first.apply(menu[0]).unwrap();
        // The delayed identity snapshot remains in the queue even when
        // its temporary program has already trashed itself.
        let mut remaining = Vec::new();
        ability_first.actions(&mut remaining);
        assert_eq!(
            remaining.iter().map(|a| a.id.unwrap()).collect::<Vec<_>>(),
            [event, arissana]
        );
        ability_first.apply(remaining[1]).unwrap();
        // If the identity resolves first, the installed source is gone,
        // so Bravado resolves automatically with no second order choice.
        g.apply(menu[2]).unwrap();
        for branch in [g, ability_first] {
            assert_eq!(branch.discard[RUNNER], [mayfly, event]);
            assert_eq!(branch.credits[RUNNER], 16);
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn backup_plan_suspends_mayfly_without_matching_it_again_on_the_retry() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 10);
        let mayfly = id("mayfly").unwrap();
        let event = id("always_have_a_backup_plan").unwrap();
        g.identities[1] = id(crate::identity::ZAHYA).unwrap();
        place(&mut g, mayfly, 0, None).unwrap();
        g.resolving = Some(event);
        let r = g.run.get_or_insert_default();
        r.server = "hq";
        r.trash_at_run_end.push(g.rig.pieces[0].target());
        crate::run::finish(&mut g);
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(
            menu.iter().map(|a| a.id.unwrap()).collect::<Vec<_>>(),
            [mayfly, event]
        );
        g.apply(menu[1]).unwrap();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.answer == Some(true)).unwrap())
            .unwrap();

        // The second run accesses HQ without breaking anything. Zahya
        // alone fires. Only the parent run can trash the waiting Mayfly.
        let child = g.run.as_mut().unwrap();
        child.successful = true;
        child.index = 1;
        crate::run::finish(&mut g);
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(g.rig.pieces.len(), 1);
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.answer == Some(true)).unwrap())
            .unwrap();
        assert!(g.run.is_none() && g.rig.pieces.is_empty());
        assert_eq!(g.discard[RUNNER], [mayfly, event]);
    }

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
            use crate::tensor::focus::Source as Focus;
            let mut moved = g.clone();
            assert!(matches!(focus_source(&moved), Some(Focus::Heap(1))));
            remove_heap(&mut moved, 0);
            assert!(matches!(focus_source(&moved), Some(Focus::Heap(0))));
            remove_heap(&mut moved, 0);
            moved.discard[1].push(tool);
            assert!(focus_source(&moved).is_none());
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
