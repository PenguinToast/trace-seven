//! Reveal and install from HQ on the first tag removal by either player.
//! Keep the exact copy in HQ through server and replacement choices.
use super::*;
use crate::game::WindowTiming;
use crate::{
    reactions::{self, RemoveTag, Source, Window, triggers},
    servers,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Resume {
    Payout,
    Oracle(usize),
    Runner,
    B1001(WindowTiming),
    Liability(crate::approach::payment::Liability),
    EndLine,
    Nihilo,
    WitchHunt,
    Operation(crate::effects::operations::TagEffect),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Offer {
    pub(crate) resume: Resume,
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
    let run_caller = match resume {
        Resume::B1001(_) | Resume::Liability(_) => true,
        Resume::Runner => crate::rig::untag::run_phase(g).is_some(),
        _ => false,
    };
    if (g.run.is_some() && !run_caller) || g.identity.synapse.is_some() {
        return Err("Unsupported Synapse nested or mid-run install");
    }
    g.identity.synapse = Some(Offer { resume, slot: None });
    Ok(())
}

impl Offer {
    pub(crate) fn run_phase(self) -> &'static str {
        self.resume.run_phase()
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
            return servers::synapse_install(
                g,
                Action {
                    hand: Some(i),
                    id: Some(id),
                    ..a
                },
            );
        }
        if a.mode == Some("decline") {
            g.identity.synapse = None;
            return self.resume.finish(g);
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
}

impl Resume {
    pub(crate) fn run_phase(self) -> &'static str {
        match self {
            Self::B1001(timing) => timing.run_phase(),
            Self::Liability(cost) => cost.run_phase(),
            _ => self.phase().name(),
        }
    }

    pub(crate) fn phase(self) -> Phase {
        match self {
            Self::B1001(timing) => timing.resume,
            Self::Liability(cost) => cost.phase(),
            _ => Phase::Response,
        }
    }

    pub(crate) fn finish(self, g: &mut Game) -> Result<(), &'static str> {
        reactions::resume(g)?;
        match self {
            Resume::Oracle(slot) => crate::corp::recover_oracle(g, slot),
            Resume::Payout => {
                g.credits[0] += 2;
                g.phase = Phase::Response;
                Ok(())
            }
            // The removal window restores the paid ability (and any
            // resulting hardware use) once both sides have resolved.
            Resume::Runner => Ok(()),
            Resume::B1001(timing) => {
                g.phase = timing.resume;
                crate::rig::Stop::paid(g, timing)
            }
            Resume::Liability(cost) => cost.finish(g),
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
    fn blanked_first_removal_spends_the_trigger_but_preserves_the_click_ability() {
        let mut g = test_game(Side::Corp, &["spin_doctor"], 3, 10);
        g.identities[0] = id(SYNAPSE).unwrap();
        g.tags = 2;
        g.resolving = Some(id("direct_access").unwrap());
        let mut menu = vec![];
        abilities(&g, &mut menu);
        assert!(menu.is_empty());
        g.tags -= 1;
        assert!(!removed(&mut g, Resume::Payout).unwrap());
        assert!(g.identity.synapse.is_none());

        g.resolving = None;
        pick(&mut g, |a| a.kind == "ability" && a.id == id(SYNAPSE).ok());
        assert_eq!((g.tags, g.credits[0]), (0, 12));
        assert!(g.identity.synapse.is_none());
        g.serial += 1;
        assert!(removed(&mut g, Resume::Payout).unwrap());
        assert!(g.identity.synapse.is_some());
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
    fn oracle_stays_scored_until_shelter_and_its_trash_reactions_finish() {
        let mut g = test_game(Side::Corp, &["spin_doctor"], 3, 5);
        g.identities[0] = id(SYNAPSE).unwrap();
        g.tags = 1;
        let oracle = id("oracle_thinktank").unwrap();
        g.scored[1].push(oracle);
        g.points[1] = 1;
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.deck = vec![hedge; 3];
        crate::rig::place(&mut g, id("lago_paranoa_shelter").unwrap(), 0, None).unwrap();
        g.deal.runner.hand.clear();
        g.deal.runner.deck = vec![id("strike_fund").unwrap(), id("sure_gamble").unwrap()];
        let before = g.deal.chance.counter();
        pick(&mut g, |a| a.runner_score == Some(0));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("new"));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert!(reactions::current(&g, "install"));
        assert!(g.identity.synapse.is_none());
        assert_eq!(g.deal.chance.counter(), before);
        assert_eq!(g.scored[1], [oracle]);
        for accepted in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(accepted));
            if accepted {
                assert_eq!(branch.phase, Phase::Damage);
                assert_eq!(branch.deal.chance.counter(), before);
                assert_eq!(branch.scored[1], [oracle]);
                pick(&mut branch, |a| a.answer == Some(true));
            }
            assert_eq!(branch.deal.runner.hand.len(), usize::from(accepted));
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert!(branch.scored[1].is_empty());
            assert_eq!((branch.points[1], branch.tags), (0, 0));
            assert_eq!(branch.deal.chance.counter(), before + 3);
            assert_eq!(branch.deal.corp.deck.len(), 4);
            assert!(branch.deal.corp.deck.contains(&oracle));
        }
    }

    #[test]
    fn runner_removal_orders_then_suspends_for_the_corp_install_and_shelter() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.identities[0] = id(SYNAPSE).unwrap();
        g.deal.corp.hand = vec![id("spin_doctor").unwrap()];
        g.deal.runner.deck = ["buzzsaw", "cleaver", "sure_gamble", "overclock"]
            .map(|name| id(name).unwrap())
            .into();
        for name in [
            "the_back",
            "amanuensis",
            "valentina_ferreira_carvalho",
            "lago_paranoa_shelter",
            "flip_switch",
        ] {
            crate::rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        g.rig.pieces[1].power = Some(1);
        g.tags = 1;
        pick(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        pick(&mut g, |a| a.ability_mode == Some("remove-tag"));
        let credits = g.credits[1];
        for accept in [true, false] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                a.purpose == Some("order") && a.rig == Some(1)
            });
            assert_eq!(crate::rig::focus_id(&branch), id("amanuensis").ok());
            assert_eq!(branch.credits[1], credits);
            pick(&mut branch, |a| a.answer == Some(accept));
            assert_eq!(branch.credits[1], credits + 1);
            assert_eq!((branch.phase, branch.side), (Phase::Identity, Side::Corp));
            assert_eq!(
                crate::tensor::run_phase(&branch, branch.run.as_ref().unwrap()),
                "initiation"
            );
            // An accepted Amanuensis counts immediately. Flip Switch itself
            // counts only after all removal listeners have finished.
            assert_eq!(branch.rig.pieces[0].power, accept.then_some(1));
            pick(&mut branch, |a| a.hand == Some(0));
            pick(&mut branch, |a| a.server == Some("new"));
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::RigChoice, Side::Runner)
            );
            assert_eq!(
                crate::rig::focus_id(&branch),
                id("lago_paranoa_shelter").ok()
            );
            assert_eq!(
                crate::rig::focus_source(&branch),
                Some(crate::tensor::focus::Source::Rig(3))
            );
            assert_eq!(branch.rig.pieces[0].power, accept.then_some(1));
            pick(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.deal.runner.hand.len(), if accept { 3 } else { 1 });
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert!(!reactions::resolving(&branch, "removeTag"));
            assert!(branch.servers.get(("remote1", false, 0)).unwrap().seen);
        }
    }

    #[test]
    fn valentina_removal_keeps_the_success_window_through_both_sides_installs() {
        let mut g = test_game(
            Side::Runner,
            &["transfer_of_wealth", "valentina_ferreira_carvalho"],
            4,
            5,
        );
        g.identities = [
            id(SYNAPSE).unwrap(),
            id("sebastiao_souza_pessoa_activist_organizer").unwrap(),
        ];
        g.points[1] = 3;
        g.credits[0] = 2;
        g.deal.corp.hand = vec![id("daily_quest").unwrap(), id("hedge_fund").unwrap()];
        let shelter = id("lago_paranoa_shelter").unwrap();
        crate::rig::place(&mut g, shelter, 0, None).unwrap();
        let phase = |g: &Game| crate::tensor::run_phase(g, g.run.as_ref().unwrap());
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!((phase(&g), g.tags), ("success", 1));
        pick(&mut g, |a| a.first_option == Some(false));
        // Valentina has paid once. Transfer of Wealth still owes 4 credits.
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 0));
        assert_eq!((phase(&g), g.credits), ("success", [0, 6]));
        for install in [false, true] {
            let mut branch = g.clone();
            if install {
                pick(&mut branch, |a| a.hand == Some(0));
                assert_eq!(phase(&branch), "success");
                pick(&mut branch, |a| a.server == Some("new"));
                assert!(branch.servers.get(("remote1", false, 0)).unwrap().seen);
                assert_eq!(crate::rig::focus_id(&branch), Some(shelter));
                assert_eq!((phase(&branch), branch.credits[1]), ("success", 6));
                pick(&mut branch, |a| a.answer == Some(false));
            } else {
                pick(&mut branch, |a| a.mode == Some("decline"));
            }
            assert_eq!((branch.phase, branch.side), (Phase::Access, Side::Runner));
            assert_eq!((phase(&branch), branch.credits[1]), ("breach", 10));
            assert!(crate::rig::install_phase(&branch).is_none());
            assert!(!reactions::resolving(&branch, "removeTag"));
            pick(&mut branch, |a| a.access == Some("leave"));
            assert!(branch.run.is_none());
            assert_eq!(branch.discard[1], [id("transfer_of_wealth").unwrap()]);
        }
    }

    #[test]
    fn runner_removal_can_replace_an_encountered_ice_without_encountering_its_replacement() {
        let mut g = test_game(Side::Corp, &["tithe", "palisade"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        crate::rig::place(&mut g, id("no_free_lunch").unwrap(), 0, None).unwrap();
        run(&mut g);
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.kind == "rez");
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Runner));
        pick(&mut g, |a| a.ability_mode == Some("remove-tag"));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        assert_eq!(g.phase, Phase::Replace);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        let site = ("hq", true, 0);
        pick(&mut g, |a| a.site == Some(site));
        assert_eq!(g.servers.get(site).unwrap().id, id("palisade").unwrap());
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "movement"
        );
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        assert_eq!(g.discard[0], [id("tithe").unwrap()]);
    }

    #[test]
    fn prevented_paid_stop_returns_priority_to_corp_even_after_a_tag_removal_install() {
        for install in [false, true] {
            let mut g = test_game(Side::Corp, &["b_1001", "spin_doctor"], 3, 10);
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
            pick(&mut g, |a| a.kind == "rez");
            if !install {
                g.deal.corp.hand.clear();
            }
            run(&mut g);
            g.resolving = Some(id("shred").unwrap());
            assert!(g.passed && g.side == Side::Corp);
            let stop = |a: &Action| a.kind == "ability" && a.id == id("b_1001").ok();
            pick(&mut g, stop);
            if install {
                pick(&mut g, |a| a.hand == Some(0));
                pick(&mut g, |a| a.server == Some("new"));
            }
            assert_eq!((g.phase, g.tags), (Phase::RigChoice, 1));
            pick(&mut g, |a| a.answer == Some(false));
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Corp));
            assert!(!g.passed && g.run.as_ref().unwrap().shred_used);
            // No intervening Runner pass. The second attempt is unopposed.
            pick(&mut g, stop);
            assert!(g.run.is_none() && g.tags == 0);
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
