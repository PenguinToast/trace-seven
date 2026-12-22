//! Project Yagi-Uda. The Corp chooses both copies before either is moved.
//! The Runner's decision follows any installation reactions.
use super::agendas;
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase, WindowTiming};
use crate::servers::{self, Installed, Site, roots};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Choice {
    Return,
    Replace(Site),
    Jack(WindowTiming),
}

pub(crate) enum Next {
    Choose(Choice),
    Done,
}

/// A swap ends the encounter, but the replacement is passed only after both
/// players have passed priority. Its slot may change in the meantime.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Replacement {
    instance: u32,
}

impl Replacement {
    pub(crate) fn pass(self, g: &mut Game) -> Result<(), &'static str> {
        let r = g.run.as_ref().ok_or("Missing Yagi-Uda movement")?;
        let Some(slot) = r.position.checked_sub(1) else {
            return Ok(());
        };
        let site = (r.server, true, slot);
        if let Some(p) = g.servers.get(site).filter(|p| p.instance == self.instance) {
            if p.rezzed {
                return Err("Unsupported Yagi-Uda replacement rezzed before passing");
            }
            let r = g.run.as_mut().unwrap();
            r.approached_ice = Some(self.instance);
            crate::encounter::pass::begin(g, site)?;
        }
        Ok(())
    }
}

pub(crate) fn score(g: &mut Game, advancement: u8) {
    if advancement > 3 {
        agendas::load_counters(g, advancement - 3);
    }
}

fn eligible(g: &Game, site: Site, id: CardId) -> bool {
    let c = card(id);
    if site.1 != (c.kind == Kind::Ice) || !servers::teia_eligible(id, site.0) {
        return false;
    }
    if site.1 {
        return true;
    }
    let Some(s) = g.servers.iter().find(|s| s.id == site.0) else {
        return false;
    };
    s.root.iter().enumerate().all(|(i, p)| {
        i == site.2
            || match c.kind {
                Kind::Asset | Kind::Agenda => {
                    !matches!(card(p.id).kind, Kind::Asset | Kind::Agenda)
                }
                _ => {
                    !servers::has_subtype(c, "region")
                        || !servers::has_subtype(card(p.id), "region")
                }
            }
    })
}

fn outgoing(g: &Game) -> impl Iterator<Item = (Site, CardId)> + '_ {
    roots::installed(g).filter(|&(site, _)| {
        g.run
            .as_ref()
            .is_some_and(|r| !r.ended && !r.standalone && r.server == site.0)
            && g.deal.corp.hand.iter().any(|&id| eligible(g, site, id))
    })
}

pub(crate) fn available(g: &Game) -> bool {
    g.run.is_some() && outgoing(g).next().is_some()
}

impl Choice {
    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
        match self {
            Self::Return => out.extend(outgoing(g).map(|(site, id)| Action {
                kind: "select",
                site: Some(site),
                id: Some(id),
                ..Default::default()
            })),
            Self::Replace(site) => {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    if eligible(g, site, id) {
                        out.push(Action {
                            kind: "select",
                            hand: Some(i),
                            id: Some(id),
                            ..Default::default()
                        });
                    }
                }
            }
            Self::Jack(_) => out.extend([true, false].map(|answer| Action {
                kind: "choice",
                purpose: Some("jackOut"),
                answer: Some(answer),
                ..Default::default()
            })),
        }
    }

    pub(crate) fn resolve(
        self,
        g: &mut Game,
        a: Action,
        timing: WindowTiming,
    ) -> Result<Next, &'static str> {
        match self {
            Self::Return => Ok(Next::Choose(Self::Replace(
                a.site.ok_or("Missing Yagi-Uda target")?,
            ))),
            Self::Replace(site) => {
                swap(g, site, a.hand.ok_or("Missing Yagi-Uda replacement")?)?;
                Ok(Next::Choose(Self::Jack(timing)))
            }
            Self::Jack(_) => {
                g.run.as_ref().ok_or("Missing Yagi-Uda run")?;
                if a.answer == Some(true) {
                    crate::run::finish(g);
                } else {
                    g.side = Side::Corp;
                }
                Ok(Next::Done)
            }
        }
    }
}

fn swap(g: &mut Game, site: Site, hand: usize) -> Result<(), &'static str> {
    let id = g.deal.corp.hand[hand];
    let r = g.run.as_ref().ok_or("Missing run for Yagi-Uda")?;
    let current = r.encounter.as_ref().is_some_and(|e| e.site == site);
    if current && (r.access_encounter.is_some() || r.redirected) {
        return Err("Unsupported Yagi-Uda in forced or redirected encounter");
    }
    if !current && r.encounter.is_some() {
        let old = g.servers.get(site).ok_or("Missing Yagi-Uda slot")?;
        if (site.1 && old.rezzed && card(old.id).id == "rime")
            || crate::rig::hosts::attached(g, site, "monkeywrench")
        {
            return Err("Unsupported Yagi-Uda change to active encounter");
        }
    }
    let seen = r.seen_hq(hand, id);
    if current {
        crate::encounter::swap_out(g)?;
    }
    if site.1 {
        crate::rig::hosts::edit_ice(g, site.0, &[site.2], Some(site.2));
    }
    g.servers.installed_count += 1;
    g.servers.hq_install_turn = Some(g.serial);
    let faceup_agenda = crate::reactions::triggers(id).printed_faceup;
    let incoming = Installed {
        instance: g.servers.installed_count,
        faceup_agenda,
        id,
        rezzed: false,
        advancement: 0,
        credit: 0,
        power: 0,
        extra: Default::default(),
        serial: g.serial,
        seen: seen || faceup_agenda,
    };
    let old = std::mem::replace(
        g.servers.get_mut(site).ok_or("Missing Yagi-Uda target")?,
        incoming,
    );
    let r = g.run.as_mut().unwrap();
    if g.phase == Phase::ApproachIce && r.approached_ice == Some(old.instance) {
        r.approached_ice = Some(g.servers.installed_count);
    } else if g.phase == Phase::EncounterIce && r.approached_ice == Some(old.instance) {
        // Konjin can suspend this route while a different installation
        // owns the encounter. Its replacement still owes the original pass.
        r.replacement_ice = Some(Replacement {
            instance: g.servers.installed_count,
        });
    } else if let Some(p) = &mut r.replacement_ice
        && p.instance == old.instance
    {
        p.instance = g.servers.installed_count;
    }
    r.leave_hq(&[hand]);
    g.deal.corp.hand.remove(hand);
    g.deal.corp.hand.push(old.id);
    g.bad_pub += old.returned_bad_pub(g, site.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::servers::Server;

    const YAGI: &str = "project_yagi_uda";

    fn options(g: &Game) -> Vec<Action> {
        let mut out = Vec::new();
        g.actions(&mut out);
        out
    }

    fn select(g: &mut Game, choose: impl Fn(&Action) -> bool) {
        let menu = options(g);
        let a = menu
            .iter()
            .find(|a| choose(a))
            .unwrap_or_else(|| panic!("Expected option in {menu:?}"));
        g.apply(*a).unwrap();
    }

    fn installed(id_name: &str, instance: u32) -> Installed {
        Installed {
            id: id(id_name).unwrap(),
            instance,
            faceup_agenda: false,
            rezzed: true,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        }
    }

    fn scored(advancement: u8) -> Game {
        let mut g = crate::menu::test_game(Side::Corp, &[YAGI], 3, 10);
        select(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        g.servers.sites[3].root[0].advancement = advancement;
        select(&mut g, |a| a.kind == "score");
        assert_eq!(g.scored[0], [id(YAGI).unwrap()]);
        assert!(!options(&g).iter().any(|a| a.corp_score.is_some()));
        g.serial += 1;
        g.phase = Phase::Action;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.clicks[1] = 4;
        g.servers.installed_count = 3;
        g
    }

    fn run(g: &mut Game, server: &str) {
        select(g, |a| a.kind == "run" && a.server == Some(server));
        select(g, |a| a.kind == "continue");
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Corp));
    }

    #[test]
    fn yagi_needs_excess_and_a_legal_replacement_on_the_attacked_server() {
        for advancement in [3, 4] {
            let mut g = scored(advancement);
            g.servers.sites[0].ice.push(installed("palisade", 2));
            g.servers.sites[1]
                .root
                .push(installed("mahkota_langit_grid", 3));
            g.deal.corp.hand = ["hedge_fund", "anoetic_void"]
                .map(|name| id(name).unwrap())
                .to_vec();
            run(&mut g, "hq");
            assert!(!options(&g).iter().any(|a| a.corp_score.is_some()));
            g.deal.corp.hand.push(id("tithe").unwrap());
            assert_eq!(
                options(&g).iter().any(|a| a.corp_score.is_some()),
                advancement == 4
            );
        }
    }

    #[test]
    fn yagi_swaps_twice_in_one_approach_with_distinct_instances_and_no_install_fee() {
        let mut g = scored(5);
        g.servers.sites[0].ice.push(installed("palisade", 2));
        g.deal.corp.hand = vec![id("tithe").unwrap()];
        g.credits[0] = 0;
        run(&mut g, "hq");
        select(&mut g, |a| a.kind == "continue");
        select(&mut g, |a| a.kind == "continue");
        for (index, name) in ["tithe", "palisade"].into_iter().enumerate() {
            select(&mut g, |a| a.corp_score == Some(0));
            assert_eq!(
                g.servers.prompt.unwrap().focus(&g)["counters"]["agenda"],
                1 - index
            );
            select(&mut g, |a| a.site == Some(("hq", true, 0)));
            select(&mut g, |a| a.hand == Some(0));
            let p = &g.servers.sites[0].ice[0];
            assert_eq!(p.id, id(name).unwrap());
            assert!(!p.rezzed && !p.seen);
            assert_eq!(p.instance, 4 + index as u32);
            let r = g.run.as_ref().unwrap();
            assert_eq!((r.position, r.approached_ice), (1, Some(p.instance)));
            assert_eq!(g.side, Side::Runner);
            let mut jack = g.clone();
            select(&mut jack, |a| a.answer == Some(true));
            assert!(jack.run.is_none());
            select(&mut g, |a| a.answer == Some(false));
            assert_eq!(
                (g.phase, g.side, g.passed),
                (Phase::ApproachIce, Side::Corp, false)
            );
        }
        assert_eq!(g.credits[0], 0);
        assert!(!options(&g).iter().any(|a| a.corp_score.is_some()));
    }

    #[test]
    fn yagi_ends_the_encounter_but_passes_its_replacement_only_after_priority() {
        let mut g = scored(5);
        g.servers.sites[0].ice.push(installed("palisade", 2));
        g.deal.corp.hand = vec![id("tithe").unwrap()];
        run(&mut g, "hq");
        for _ in 0..4 {
            select(&mut g, |a| a.kind == "continue");
        }
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Corp));
        select(&mut g, |a| a.corp_score == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        select(&mut g, |a| a.hand == Some(0));
        let r = g.run.as_ref().unwrap();
        assert!(r.encounter.is_none());
        assert_eq!(r.passed_ice, 0);
        assert_eq!(crate::tensor::run_phase(&g, r), "encounter-ice");
        select(&mut g, |a| a.answer == Some(false));
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Corp));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "movement"
        );
        let mut repeated = g.clone();
        select(&mut repeated, |a| a.corp_score == Some(0));
        select(&mut repeated, |a| a.site == Some(("hq", true, 0)));
        let swap_back = options(&repeated)[0];
        assert_eq!(swap_back.id, id("palisade").ok());
        repeated.apply(swap_back).unwrap();
        // Returning the same physical card never restores a visible link
        // to it before this paid window closes.
        let replacement = repeated.servers.sites[0].ice[0].instance;
        let r = repeated.run.as_ref().unwrap();
        assert_ne!(r.approached_ice, Some(replacement));
        assert_eq!(crate::tensor::run_phase(&repeated, r), "movement");
        select(&mut repeated, |a| a.answer == Some(false));
        for _ in 0..2 {
            select(&mut repeated, |a| a.kind == "continue");
        }
        let r = repeated.run.as_ref().unwrap();
        assert_eq!(r.passed_ice, 1);
        assert_eq!(r.approached_ice, Some(replacement));
        select(&mut g, |a| a.kind == "continue");
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
        select(&mut g, |a| a.kind == "continue");
        let r = g.run.as_ref().unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(r.passed_ice, 1);
        assert!(r.replacement_ice.is_none());
        // The Corp sees the incoming Tithe's strength and subroutines.
        // Neither is visible to the Runner.
        let visible = g.servers.projection(&g, Some(Side::Corp));
        assert_eq!(visible[0]["ice"][0]["strength"], 1);
        assert_eq!(
            visible[0]["ice"][0]["subs"],
            serde_json::json!([[0, 0], [0, 0]])
        );
        let hidden = g.servers.projection(&g, Some(Side::Runner));
        assert!(hidden[0]["ice"][0].get("subs").is_none());
        assert_eq!(r.approached_ice, Some(g.servers.sites[0].ice[0].instance));
    }

    #[test]
    fn yagi_returns_to_konjin_after_swapping_the_forced_target() {
        let mut g = scored(4);
        g.servers.sites[0].ice = vec![installed("flyswatter", 2), installed("konjin", 3)];
        g.deal.corp.hand = vec![id("palisade").unwrap()];
        run(&mut g, "hq");
        let pass = |g: &mut Game| select(g, |a| a.kind == "continue");
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g);
        select(&mut g, |a| a.corp_score == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        select(&mut g, |a| a.hand == Some(0));

        let run = g.run.as_ref().unwrap();
        assert_eq!(crate::tensor::run_phase(&g, run), "encounter-ice");
        assert_eq!(crate::tensor::current_ice(&g), None);
        assert!(run.encounter.is_none() && run.replacement_ice.is_none());
        assert_eq!(g.deal.corp.hand, [id("flyswatter").unwrap()]);
        assert!(g.servers.projection(&g, Some(Side::Runner))[0]["ice"][0]["id"].is_null());
        let mut jack = g.clone();
        select(&mut jack, |a| a.answer == Some(true));
        assert!(jack.run.is_none());

        select(&mut g, |a| a.answer == Some(false));
        for side in [Side::Corp, Side::Runner] {
            assert_eq!((g.phase, g.side), (Phase::EncounterIce, side));
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                "movement"
            );
            assert_eq!(crate::tensor::current_ice(&g), None);
            pass(&mut g);
        }
        let run = g.run.as_ref().unwrap();
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Runner));
        assert_eq!(crate::tensor::current_ice(&g), Some(("hq", true, 1)));
        assert_eq!(run.encounter.as_ref().unwrap().instance, 3);
        assert_eq!((run.position, run.passed_ice), (2, 0));
        pass(&mut g);
        pass(&mut g);
        let run = g.run.as_ref().unwrap();
        assert_eq!((g.phase, run.passed_ice), (Phase::Movement, 1));
        assert_eq!(run.approached_ice, Some(3));
    }

    fn forced_target(name: &str) -> Game {
        let mut g = scored(4);
        g.servers.sites[0].ice.push(installed("konjin", 2));
        g.servers.sites[1].ice.push(installed(name, 3));
        g.deal.corp.hand = vec![id("flyswatter").unwrap()];
        g.credits[1] = 10;
        crate::rig::place(&mut g, id("unity").unwrap(), 0, None).unwrap();
        run(&mut g, "hq");
        for _ in 0..3 {
            select(&mut g, |a| a.kind == "continue");
        }
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        g
    }

    #[test]
    fn yagi_swap_hides_forced_rows_on_the_prompt_without_cancelling_damage() {
        let mut g = forced_target("karuna");
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
        select(&mut g, |a| a.kind == "continue");
        select(&mut g, |a| a.corp_score == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        select(&mut g, |a| a.hand == Some(0));
        select(&mut g, |a| a.answer == Some(false));
        for _ in 0..2 {
            select(&mut g, |a| a.kind == "continue");
        }

        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(g.run.as_ref().unwrap().encounter.as_ref().unwrap().fired, 1);
        let mut board = g.servers.projection(&g, Some(Side::Runner));
        crate::encounter::projection(&g, &mut board);
        assert_eq!(
            board[1]["ice"][0]["subs"],
            serde_json::json!([[0, 0], [0, 0]])
        );
        assert_eq!(crate::encounter::focus(&g), board[1]["ice"][0]);

        let mut leave = g.clone();
        select(&mut leave, |a| a.answer == Some(true));
        assert!(leave.run.is_none() && leave.winner.is_none());
        select(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.winner, Some(Side::Corp));
        assert_eq!(g.reason, Some("flatline"));
    }

    #[test]
    fn yagi_swaps_the_route_while_konjin_still_owns_a_forced_encounter() {
        let mut g = forced_target("flyswatter");
        select(&mut g, |a| a.dynamic == Some("auto-pump-and-break"));
        assert_eq!(crate::encounter::displayed(&g).unwrap().broken, 1);
        select(&mut g, |a| a.kind == "continue");
        select(&mut g, |a| a.corp_score == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        select(&mut g, |a| a.hand == Some(0));

        // The inner break is still effective but neither copy displays it.
        let r = g.run.as_ref().unwrap();
        let inner = r.encounter.as_ref().unwrap();
        assert_eq!((inner.instance, inner.broken), (3, 1));
        assert_eq!(crate::tensor::current_ice(&g), None);
        assert!(crate::encounter::displayed(&g).is_none());
        for side in [Side::Corp, Side::Runner] {
            let mut board = g.servers.projection(&g, Some(side));
            crate::encounter::projection(&g, &mut board);
            assert_eq!(board[1]["ice"][0]["subs"], serde_json::json!([[0, 0]]));
        }
        let mut jack = g.clone();
        select(&mut jack, |a| a.answer == Some(true));
        assert!(jack.run.is_none());

        select(&mut g, |a| a.answer == Some(false));
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Corp));
        for _ in 0..2 {
            select(&mut g, |a| a.kind == "continue");
        }
        let r = g.run.as_ref().unwrap();
        assert_eq!((g.phase, r.passed_ice), (Phase::Movement, 1));
        assert!(r.encounter.is_none() && r.replacement_ice.is_none());
        assert_eq!(r.approached_ice, Some(g.servers.sites[0].ice[0].instance));
        assert_eq!(crate::tensor::current_ice(&g), Some(("hq", true, 0)));
    }

    #[test]
    fn swap_orders_the_identity_and_grid_before_returning_to_jack_out() {
        for grid_first in [true, false] {
            let mut g = scored(4);
            g.identities[0] = id("a_teia_ip_recovery").unwrap();
            g.servers.sites.push(Server {
                id: "remote2",
                root: vec![
                    installed("tranquility_home_grid", 2),
                    installed("nico_campaign", 3),
                ],
                ice: Vec::new(),
            });
            g.servers.sites.push(Server {
                id: "remote1",
                root: vec![installed("la_costa_grid", 4)],
                ice: Vec::new(),
            });
            g.servers.installed_count = 4;
            g.deal.corp.hand = vec![id("greenmail").unwrap()];
            run(&mut g, "remote2");
            select(&mut g, |a| a.corp_score == Some(0));
            select(&mut g, |a| a.site == Some(("remote2", false, 1)));
            select(&mut g, |a| a.hand == Some(0));
            let order = options(&g);
            assert_eq!(order.len(), 2);
            assert!(order.iter().all(|a| a.trigger == Some("install")));
            let grid = id("tranquility_home_grid").unwrap();
            select(&mut g, |a| (a.id == Some(grid)) == grid_first);
            for resolve_grid in [grid_first, !grid_first] {
                assert_eq!(crate::reactions::swap_phase(&g), Some("initiation"));
                if resolve_grid {
                    select(&mut g, |a| a.first_option == Some(true));
                } else {
                    assert_eq!(g.phase, Phase::Teia);
                    // The returned copy can be installed by the identity.
                    select(&mut g, |a| a.hand == Some(0));
                    assert_eq!(g.phase, Phase::Replace);
                    select(&mut g, |a| a.mode == Some("decline"));
                }
            }
            assert_eq!(crate::reactions::swap_phase(&g), None);
            assert_eq!(g.side, Side::Runner);
            assert!(options(&g).iter().all(|a| a.purpose == Some("jackOut")));
            select(&mut g, |a| a.answer == Some(false));
            assert_eq!(g.phase, Phase::Initiation);
            assert!(g.deal.corp.hand.is_empty());
            assert_eq!(g.servers.sites[4].root.len(), 2);
        }
    }

    #[test]
    fn yagi_install_preserves_the_timing_of_the_paid_window_after_an_ice_trash() {
        for vacated in [false, true] {
            let mut g = scored(4);
            g.servers.sites.push(Server {
                id: "remote2",
                root: vec![
                    installed("tranquility_home_grid", 2),
                    installed("nico_campaign", 3),
                ],
                ice: vec![installed("palisade", 4)],
            });
            g.servers.installed_count = 4;
            g.deal.corp.hand = vec![id("greenmail").unwrap()];
            run(&mut g, "remote2");
            for _ in 0..4 {
                select(&mut g, |a| a.kind == "continue");
            }
            assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Corp));
            if vacated {
                let site = ("remote2", true, 0);
                crate::encounter::outer_install(&mut g, site.0, &[site.2]);
                g.run.as_mut().unwrap().vacated = true;
                crate::servers::roots::trash_installed(&mut g, site);
            }
            let expected = if vacated { "movement" } else { "encounter-ice" };
            let visible = |g: &Game| crate::tensor::run_phase(g, g.run.as_ref().unwrap());
            assert_eq!(visible(&g), expected);
            select(&mut g, |a| a.corp_score == Some(0));
            select(&mut g, |a| a.site == Some(("remote2", false, 1)));
            select(&mut g, |a| a.hand == Some(0));
            assert_eq!(
                g.servers.prompt.unwrap().id,
                id("tranquility_home_grid").unwrap()
            );
            assert_eq!(visible(&g), expected);
            select(&mut g, |a| a.first_option == Some(true));
            assert_eq!(visible(&g), expected);
            select(&mut g, |a| a.answer == Some(false));
            assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Corp));
            assert_eq!(visible(&g), expected);
        }
    }

    #[test]
    fn yagi_root_never_overwrites_a_neighbor_and_waits_for_the_retained_grid() {
        let mut g = scored(4);
        g.servers.sites.push(Server {
            id: "remote2",
            root: vec![
                installed("tranquility_home_grid", 2),
                installed("nico_campaign", 3),
            ],
            ice: Vec::new(),
        });
        g.deal.corp.hand = ["greenmail", "la_costa_grid", "hedge_fund"]
            .map(|name| id(name).unwrap())
            .to_vec();
        run(&mut g, "remote2");
        select(&mut g, |a| a.corp_score == Some(0));
        select(&mut g, |a| a.site == Some(("remote2", false, 1)));
        assert_eq!(options(&g).len(), 1);
        select(&mut g, |a| a.hand == Some(0));
        assert_eq!(
            g.servers.prompt.unwrap().id,
            id("tranquility_home_grid").unwrap()
        );
        let before = g.credits[0];
        select(&mut g, |a| a.first_option == Some(true));
        assert_eq!(g.credits[0], before + 2);
        assert!(options(&g).iter().all(|a| a.purpose == Some("jackOut")));
        select(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.deal.corp.hand.last(), Some(&id("nico_campaign").unwrap()));
        assert_eq!(g.servers.sites[3].root[1].id, id("greenmail").unwrap());
    }
}
