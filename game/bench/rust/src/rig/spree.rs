//! The run event stays in the play area while the Runner selects an
//! installed trojan, then an ice on the attacked server.
use super::{Action, Game, Phase, Side, card, hosts, programs};

#[derive(Clone, Copy, Debug)]
pub(super) struct Pending {
    pub(super) resume: Phase,
    trojan: Option<usize>,
}

fn trojans(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.rig.pieces.iter().enumerate().filter_map(|(i, p)| {
        programs::matches(p.id, "trojan").then_some(Action {
            kind: "select",
            rig: Some(i),
            id: Some(p.id),
            ..Action::default()
        })
    })
}

pub(crate) fn ability(g: &Game) -> Option<Action> {
    if g.effect.power == 0 || g.side != Side::Runner || g.phase.window().is_none() {
        return None;
    }
    let id = g.resolving.filter(|&id| card(id).id == "spree")?;
    let server = g.run.as_ref()?.server;
    g.servers.get((server, true, 0))?;
    trojans(g).next()?;
    Some(Action {
        kind: "ability",
        id: Some(id),
        other: Some(crate::run::event_slot(g)),
        ..Action::default()
    })
}

pub(crate) fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if ability(g) != Some(a) {
        return Err("Invalid Spree activation");
    }
    g.rig.spree = Some(Pending {
        resume: g.phase,
        trojan: None,
    });
    g.phase = Phase::RigChoice;
    g.passed = false;
    Ok(())
}

impl Pending {
    pub(super) fn choices(self, g: &Game, out: &mut Vec<Action>) {
        if self.trojan.is_none() {
            out.extend(trojans(g));
            return;
        }
        // Include the current host, even if it is the only ice. Use the
        // ordinary host menu so unrezzed cards never disclose their IDs.
        let server = g.run.as_ref().unwrap().server;
        let mut all = Vec::new();
        hosts::options(g, None, &mut all);
        out.extend(all.into_iter().filter(|a| a.site.unwrap().0 == server));
    }

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let Some(i) = self.trojan else {
            if !trojans(g).any(|option| option == a) || g.effect.power == 0 {
                return Err("Invalid Spree trojan");
            }
            g.effect.power -= 1;
            g.rig.spree = Some(Self {
                trojan: a.rig,
                ..self
            });
            return Ok(());
        };
        let p = &g.rig.pieces[i];
        let id = p.id;
        let previous = p.host;
        let site = hosts::target(g, id, None, a)?;
        if site.0 != g.run.as_ref().unwrap().server {
            return Err("Spree can only move to ice on the attacked server");
        }
        if previous != Some(site) {
            if g.rig.nested.parent(i).is_some() {
                return Err("Unsupported Spree move from a Runner host");
            }
            let name = card(id).id.as_str();
            if matches!(name, "monkeywrench" | "chisel" | "hush") && crate::encounter::nested(g) {
                return Err("Unsupported Spree modifier in a nested encounter");
            }
            let p = &mut g.rig.pieces[i];
            if let Some(e) = g.run.as_mut().unwrap().encounter.as_mut() {
                if name == "hush" && (previous == Some(e.site) || site == e.site) {
                    return Err("Unsupported Spree change to encountered ice text");
                }
                // The live encounter caches the strength bonus on entry.
                e.bonus -= hosts::contribution(p, e.site);
                p.host = Some(site);
                e.bonus += hosts::contribution(p, e.site);
            } else {
                p.host = Some(site);
            }
        }
        g.rig.spree = None;
        g.phase = self.resume;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn menu(g: &Game) -> Vec<Action> {
        let mut out = Vec::new();
        g.actions(&mut out);
        out
    }

    fn choose(g: &mut Game, kind: &str) {
        let a = menu(g).into_iter().find(|a| a.kind == kind).unwrap();
        g.apply(a).unwrap();
    }

    fn start(trojan: &str) -> Game {
        let mut g = crate::menu::test_game(Side::Runner, &[trojan, "spree"], 4, 10);
        for (i, name) in ["palisade", "whitespace"].iter().enumerate() {
            g.servers.sites[i].ice.push(crate::servers::Installed {
                instance: i as u32 + 1,
                id: id(name).unwrap(),
                faceup_agenda: false,
                rezzed: false,
                advancement: 0,
                credit: 0,
                power: 0,
                extra: Default::default(),
                serial: 1,
                seen: false,
            });
        }
        choose(&mut g, "play");
        choose(&mut g, "select"); // Install on HQ.
        choose(&mut g, "continue");
        choose(&mut g, "continue");
        choose(&mut g, "play");
        let rd = menu(&g).into_iter().find(|a| a.mode == Some("rd")).unwrap();
        g.apply(rd).unwrap();
        g
    }

    #[test]
    fn spends_after_selecting_the_program_and_never_peeks_at_unrezzed_hosts() {
        let mut g = start("botulus");
        let cost = (g.credits[1], g.clicks[1]);
        for power in (1..=3).rev() {
            choose(&mut g, "ability");
            assert_eq!(g.effect.power, power);
            choose(&mut g, "select");
            assert_eq!(g.effect.power, power - 1);
            let targets = menu(&g);
            assert_eq!(targets.len(), 1);
            let target = targets[0];
            assert_eq!((target.site, target.id), (Some(("rd", true, 0)), None));
            let mut other = g.clone();
            other.servers.sites[1].ice[0].id = id("tithe").unwrap();
            assert_eq!(targets, menu(&other));
            assert!(
                other
                    .apply(Action {
                        site: Some(("hq", true, 0)),
                        ..target
                    })
                    .is_err()
            );
            g.apply(target).unwrap();
            assert_eq!(g.phase, Phase::Initiation);
            assert_eq!((g.credits[1], g.clicks[1]), cost);
            assert_eq!(g.rig.pieces[0].virus, Some(1));
            assert_eq!(g.rig.pieces[0].host, target.site);
        }
        assert!(ability(&g).is_none());
    }

    #[test]
    fn moving_a_modifier_during_an_encounter_updates_live_strength_and_restores_priority() {
        let mut g = start("monkeywrench");
        let site = ("rd", true, 0);
        g.servers.get_mut(site).unwrap().rezzed = true;
        for _ in 0..4 {
            choose(&mut g, "continue");
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        let strength = |g: &Game| {
            crate::encounter::strength(g.run.as_ref().unwrap().encounter.as_ref().unwrap())
        };
        let before = strength(&g);
        choose(&mut g, "ability");
        choose(&mut g, "select");
        assert_eq!(menu(&g)[0].id, id("whitespace").ok());
        choose(&mut g, "select");
        assert_eq!(
            (g.phase, g.side, g.passed),
            (Phase::EncounterIce, Side::Runner, false)
        );
        assert_eq!(strength(&g), before - 2);
    }
}
