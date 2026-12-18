//! Reveal and install from HQ on the first tag removal by either player.
//! Keep the exact copy in HQ through server and replacement choices.
use super::*;
use crate::{
    reactions::{self, RemoveTag, Source, Window, triggers},
    servers,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Resume {
    Payout,
    Oracle(usize),
    Runner,
    B1001(Phase),
    Liability(u32),
    EndLine,
    Nihilo,
    WitchHunt,
    Operation(crate::effects::operations::TagEffect),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Offer {
    resume: Resume,
    pub(crate) slot: Option<usize>,
}

pub(crate) fn first(g: &mut Game) -> bool {
    triggers(g.identities[0]).on_remove_tag == Some(RemoveTag::Synapse) && first_corp(g, SYNAPSE)
}

fn candidates(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.deal
        .corp
        .hand
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(i, id)| {
            servers::can_install(g, id).then_some(Action {
                kind: "select",
                id: Some(id),
                hand: Some(i),
                credit_cost: Some(0),
                purpose: Some("install"),
                ..Action::default()
            })
        })
}

/// Corp removals are never Runner removals, including a Corp ability
/// used on a Runner turn. Match the identity even with no legal target.
pub(crate) fn removed(g: &mut Game, resume: Resume) -> Result<bool, &'static str> {
    crate::rig::tags::refresh_capacitor(g, true);
    if !first(g) {
        return Ok(false);
    }
    let mut window = Window::nested(g, "removeTag", Phase::Identity, |_| Ok(()));
    let ask = candidates(g).next().is_some();
    if ask {
        prepare(g, resume)?;
    }
    window.push(Source::identity(g, Side::Corp), "removeTag", |g, _| {
        if g.identity.synapse.is_some() {
            Ok(())
        } else {
            reactions::resume(g)
        }
    });
    window.start(g)?;
    Ok(ask)
}

pub(crate) fn collect(g: &mut Game, window: &mut Window) {
    if first(g) {
        window.push(Source::identity(g, Side::Corp), "removeTag", |g, _| {
            if candidates(g).next().is_none() {
                return reactions::resume(g);
            }
            prepare(g, Resume::Runner)?;
            g.phase = Phase::Identity;
            Ok(())
        });
    }
}

fn prepare(g: &mut Game, resume: Resume) -> Result<(), &'static str> {
    if (g.run.is_some() && !matches!(resume, Resume::B1001(_) | Resume::Liability(_)))
        || g.identity.synapse.is_some()
    {
        return Err("Unsupported Synapse nested or mid-run install");
    }
    g.identity.synapse = Some(Offer { resume, slot: None });
    Ok(())
}

impl Offer {
    pub(crate) fn run_phase(self) -> &'static str {
        match self.resume {
            Resume::B1001(phase) => phase.name(),
            Resume::Liability(_) => "approach-ice",
            _ => unreachable!("Synapse offer outside a run"),
        }
    }

    pub(super) fn choices(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            purpose: Some("install"),
            ..Default::default()
        };
        if let Some(i) = self.slot {
            let start = out.len();
            servers::quotes(
                g,
                Action {
                    id: Some(g.deal.corp.hand[i]),
                    ..choice
                },
                out,
            );
            for a in &mut out[start..] {
                a.id = None;
                a.credit_cost = Some(0);
            }
        } else {
            out.extend(candidates(g));
            out.push(Action {
                mode: Some("decline"),
                ..choice
            });
        }
    }
    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        if let Some(i) = self.slot {
            let id = g.deal.corp.hand[i];
            servers::install(
                g,
                Action {
                    hand: Some(i),
                    id: Some(id),
                    ..a
                },
            )?;
            return self.after_install(g);
        }
        if a.mode == Some("decline") {
            return self.finish(g);
        }
        if !candidates(g).any(|x| x == a) {
            return Err("Missing Synapse HQ card");
        }
        g.identity.synapse = Some(Self {
            slot: a.hand,
            ..self
        });
        Ok(())
    }
    pub(crate) fn after_install(self, g: &mut Game) -> Result<(), &'static str> {
        if g.phase == Phase::Replace {
            return Ok(());
        }
        if g.phase == Phase::RootChoice {
            return Err("Unsupported nested Synapse installation trigger");
        }
        self.finish(g)
    }
    fn finish(self, g: &mut Game) -> Result<(), &'static str> {
        g.identity.synapse = None;
        reactions::resume(g)?;
        match self.resume {
            Resume::Oracle(slot) => crate::corp::recover_oracle(g, slot),
            Resume::Payout => {
                g.credits[0] += 2;
                g.phase = Phase::Response;
                Ok(())
            }
            Resume::Runner => Ok(()),
            Resume::B1001(phase) => {
                g.phase = phase;
                g.side = Side::Runner;
                g.passed = false;
                crate::rig::Stop::Window(phase, Side::Runner).attempt(g)
            }
            Resume::Liability(instance) => {
                g.phase = Phase::ApproachIce;
                g.side = Side::Corp;
                g.passed = false;
                // Installation can replace the ice whose cost was paid, or
                // shift it inward. Only that physical copy can finish rezzing.
                let run = g.run.as_ref().ok_or("Missing Synapse rez run")?;
                let site = (run.server, true, run.position.saturating_sub(1));
                if !run.vacated {
                    let p = g
                        .servers
                        .get_mut(site)
                        .filter(|p| p.instance == instance)
                        .ok_or("Missing Synapse rez target")?;
                    p.rezzed = true;
                    crate::servers::after_ice_rez(g, site)?;
                }
                Ok(())
            }
            Resume::Operation(effect) => effect.resume(g),
            Resume::WitchHunt => g.after_witch_removal(),
            Resume::Nihilo => {
                g.bad_pub = g.bad_pub.saturating_sub(1);
                g.phase = Phase::Start;
                crate::reactions::resume(g)
            }
            Resume::EndLine => {
                g.phase = Phase::Effect;
                crate::effects::operations::meat(g, 4)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    fn pick(g: &mut Game, predicate: impl Fn(&Action) -> bool) {
        let mut actions = vec![];
        g.actions(&mut actions);
        let a = actions.iter().find(|a| predicate(a)).unwrap();
        g.apply(*a).unwrap();
    }

    fn run(g: &mut Game) {
        g.identities[0] = id(SYNAPSE).unwrap();
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.tags = 2;
        pick(g, |a| a.kind == "run" && a.server == Some("hq"));
        pick(g, |a| a.kind == "continue");
    }

    #[test]
    fn witch_hunt_finishes_corp_tag_removal_before_a_single_connection_offer() {
        for tags in [0, 3] {
            let mut g = test_game(Side::Corp, &["spin_doctor"], 0, 10);
            g.identities = [
                id(SYNAPSE).unwrap(),
                id("sebastiao_souza_pessoa_activist_organizer").unwrap(),
            ];
            g.tags = tags;
            g.scored[0].push(id("witch_hunt").unwrap());
            g.servers.witches.push(0);
            let friend = id("friend_of_a_friend").unwrap();
            g.deal.runner.hand = vec![friend, friend];
            let mut runner = test_game(Side::Runner, &["valentina_ferreira_carvalho"], 4, 10);
            pick(&mut runner, |a| a.kind == "play");
            g.rig = runner.rig;
            g.credits[1] = 1;
            pick(&mut g, |a| a.kind == "end-turn");
            if tags > 0 {
                assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 0));
                pick(&mut g, |a| a.hand == Some(0));
                pick(&mut g, |a| a.server == Some("new"));
                assert!(g.deal.corp.hand.is_empty());
            }
            assert_eq!(
                (g.phase, g.side, g.tags),
                (Phase::RigChoice, Side::Runner, 3)
            );
            assert_eq!(g.credits[1], 1); // Valentina only pays on a Runner removal.
            let mut declined = g.clone();
            pick(&mut declined, |a| a.mode == Some("decline"));
            assert_eq!((declined.phase, declined.side), (Phase::End, Side::Corp));
            pick(&mut g, |a| a.hand == Some(1));
            assert_eq!((g.phase, g.side, g.tags), (Phase::End, Side::Corp, 3));
            assert_eq!(g.credits[1], 0);
            assert_eq!(g.deal.runner.hand, [friend]);
            assert_eq!(g.rig.pieces[1].id, friend);
        }
    }

    #[test]
    fn removing_a_tag_for_b1001_installs_before_the_run_ends() {
        let mut g = test_game(Side::Corp, &["b_1001", "spin_doctor"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        pick(&mut g, |a| a.kind == "rez");
        run(&mut g);
        pick(&mut g, |a| a.kind == "ability" && a.id == id("b_1001").ok());
        assert_eq!((g.phase, g.tags), (Phase::Identity, 1));
        let run = g.run.as_ref().unwrap();
        assert_eq!(crate::tensor::run_phase(&g, run), "initiation");
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("new"));
        assert!(g.run.is_none());
        assert!(g.servers.get(("remote2", false, 0)).unwrap().seen);
        assert!(!first(&mut g));
    }

    #[test]
    fn piranhas_pays_before_synapse_and_only_rezzes_if_it_survived() {
        let mut g = test_game(Side::Corp, &["piranhas", "palisade"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        run(&mut g);
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        let site = ("hq", true, 0);
        pick(&mut g, |a| a.kind == "rez");
        pick(&mut g, |a| a.first_option == Some(false));
        assert_eq!((g.phase, g.tags, g.credits[0]), (Phase::Identity, 1, 5));
        assert!(!g.servers.get(site).unwrap().rezzed);
        let mut declined = g.clone();
        pick(&mut declined, |a| a.mode == Some("decline"));
        assert!(declined.servers.get(site).unwrap().rezzed);
        assert_eq!(
            (declined.phase, declined.credits[0]),
            (Phase::ApproachIce, 5)
        );
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        assert_eq!(g.phase, Phase::Replace);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "approach-ice"
        );
        pick(&mut g, |a| a.site == Some(site));
        assert_eq!((g.phase, g.credits[0]), (Phase::ApproachIce, 5));
        assert_eq!(g.servers.get(site).unwrap().id, id("palisade").unwrap());
        assert!(!g.servers.get(site).unwrap().rezzed);
        assert!(crate::approach::vacant(&g));
    }
}
