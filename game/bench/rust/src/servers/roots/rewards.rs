//! Active installed listeners. Callers filter by the registry for each event.
use super::*;
use crate::reactions::{self, Window};

/// Use the engine's installed order (ice then root on each server).
/// Blanking the root does not blank the protecting ice.
pub(crate) fn listeners(g: &Game) -> impl Iterator<Item = (Site, &Installed)> {
    g.servers.iter().flat_map(move |s| {
        let ice = s.ice.iter().enumerate().filter_map(move |(i, p)| {
            let site = (s.id, true, i);
            (p.active_text() && !crate::rig::hosts::attached(g, site, "hush")).then_some((site, p))
        });
        let blank = crate::rig::fire::blank(g, s.id);
        let root =
            s.root.iter().enumerate().filter_map(move |(i, p)| {
                (!blank && p.active_text()).then_some(((s.id, false, i), p))
            });
        ice.chain(root)
    })
}

pub(crate) fn charge(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let p = g.servers.get_mut(site).ok_or("Missing power source")?;
    p.power = p.power.checked_add(1).ok_or("Too many power counters")?;
    Ok(())
}

// A matched copy may have moved (Tao). Match trash listeners at its
// current server, independently of the original score or steal server.
pub(crate) fn lamplighter(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let (old, yakov) = trash_for_ob(g, site);
    let mut window = Window::new("trash", Phase::Trigger, reactions::resume);
    if old.rezzed && crate::identity::ob::available(g) {
        window.push(
            Source::identity(g, Side::Corp),
            "trash",
            crate::identity::ob::lamplighter,
        );
    }
    if let Some((_, Some(source))) = yakov {
        window.push(Source::installed(g, source)?, "trash", |g, _| {
            g.credits[0] += 2;
            reactions::resume(g)
        });
    }
    window.start(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, run::Run, servers::Server};

    fn root(instance: u32, name: &str, rezzed: bool) -> Installed {
        Installed {
            id: id(name).unwrap(),
            instance,
            rezzed,
            seen: rezzed,
            serial: 0,
            faceup_agenda: false,
            advancement: 0,
            power: 0,
            credit: 0,
            extra: Default::default(),
        }
    }

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = vec![];
        g.actions(&mut actions);
        actions
    }

    fn choose(g: &mut Game, condition: impl Fn(&Action) -> bool) {
        let actions = menu(g);
        let action = actions
            .iter()
            .find(|a| condition(a))
            .unwrap_or_else(|| panic!("{:?} {actions:?}", g.phase));
        g.apply(*action).unwrap();
    }

    #[test]
    fn public_agendas_only_listen_from_their_printed_zones() {
        let mut g = test_game(Side::Runner, &["sure_gamble"], 4, 9);
        g.identities[0] = id(crate::identity::BANGUN).unwrap();
        for (i, name) in [
            "divested_trust",
            "salvo_testing",
            "sacrifice_zone_expansion",
        ]
        .into_iter()
        .enumerate()
        {
            let mut agenda = root(i as u32 + 1, name, false);
            agenda.faceup_agenda = true;
            agenda.seen = true;
            g.servers.sites.push(Server {
                id: ["remote1", "remote2", "remote3"][i],
                root: vec![agenda],
                ice: vec![],
            });
        }
        assert_eq!(
            listeners(&g).map(|(_, p)| p.id).collect::<Vec<_>>(),
            [id("sacrifice_zone_expansion").unwrap()]
        );
        let stolen = id("superconducting_hub").unwrap();
        g.archive(stolen, true);
        let mut run = Run::default();
        run.server = "archives";
        g.run = Some(run);
        crate::run::begin_access(&mut g).unwrap();
        choose(&mut g, |a| a.access == Some("steal"));
        assert_eq!(g.scored[1], [stolen]);
        assert!(g.run.is_none());
        assert!(g.servers.sites[3].root[0].faceup());
    }

    #[test]
    fn a_power_counter_and_phat_spend_can_resolve_in_either_order() {
        let mut g = test_game(Side::Runner, &["sure_gamble", "carmen"], 4, 9);
        g.servers.sites[1].root.push(root(1, "the_red_room", true));
        g.servers.sites.push(Server {
            id: "remote1",
            root: vec![root(2, "phat_gioan_baotixita", true)],
            ice: vec![],
        });
        g.servers.sites[3].root[0].power = 1;
        g.archive(id("superconducting_hub").unwrap(), true);
        let mut run = Run::default();
        run.server = "archives";
        g.run = Some(run);
        crate::run::begin_access(&mut g).unwrap();
        choose(&mut g, |a| a.access == Some("steal"));
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for (i, a) in order.into_iter().enumerate() {
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!(b.servers.sites[1].root[0].power, u8::from(i == 0));
            choose(&mut b, |a| a.contribution == Some(1));
            assert_eq!(b.servers.sites[1].root[0].power, 1);
            assert_eq!(b.servers.sites[3].root[0].power, 0);
            assert!(b.run.is_none());
            assert_eq!(b.discard[1].len(), 2);
        }
    }

    #[test]
    fn vera_waits_for_grip_reactions_before_resuming_the_other_steal_listeners() {
        let mut g = test_game(Side::Runner, &["sure_gamble"; 5], 4, 9);
        g.deal.runner.hand[1] = id("strike_fund").unwrap();
        g.servers.sites[1].root.push(root(1, "the_red_room", true));
        let mut phat = root(2, "phat_gioan_baotixita", true);
        phat.power = 1;
        g.servers.sites.push(Server {
            id: "remote1",
            root: vec![phat],
            ice: vec![],
        });
        g.servers.sites.push(Server {
            id: "remote2",
            root: vec![root(3, "vera_ivanovna_shuyskaya", true)],
            ice: vec![],
        });
        let agenda = id("fujii_asset_retrieval").unwrap();
        g.archive(agenda, true);
        let mut run = Run::default();
        run.server = "archives";
        g.run = Some(run);
        crate::run::begin_access(&mut g).unwrap();
        choose(&mut g, |a| a.access == Some("steal"));
        let order = menu(&g);
        assert_eq!(order.len(), 4);
        assert_eq!(order[0].runner_score, Some(0));
        assert_eq!(order[1].site, Some(("rd", false, 0)));
        assert_eq!(order[2].site, Some(("remote1", false, 0)));
        assert_eq!(order[3].site, Some(("remote2", false, 0)));
        g.apply(order[3]).unwrap();
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.id.is_none() && a.answer.is_some())
        );
        choose(&mut g, |a| a.answer == Some(true));
        choose(&mut g, |a| a.stack_slot == Some(1));
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Damage));
        assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(agenda));
        choose(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.credits[1], 11);
        assert_eq!(menu(&g), order[..3]);
        g.apply(order[1]).unwrap();
        g.apply(order[0]).unwrap();
        assert_eq!(g.deal.runner.hand.len(), 2);
        choose(&mut g, |a| a.contribution == Some(1));
        assert!(g.run.is_none() && g.winner.is_none());
        assert_eq!(g.discard[1].len(), 5);
        assert_eq!(g.servers.sites[1].root[0].power, 1);
        assert_eq!(g.servers.sites[3].root[0].power, 0);
    }

    fn steal_after_accessing_recall(g: &mut Game) {
        g.archive(id("offworld_office").unwrap(), true);
        let mut run = Run::default();
        run.server = "archives";
        run.roots.push(0);
        g.run = Some(run);
        crate::run::begin_access(g).unwrap();
        choose(g, |a| a.site == Some(("archives", false, 0)));
        choose(g, |a| a.access == Some("leave"));
        choose(g, |a| a.access == Some("steal"));
    }

    fn finish_lamplighter_access(g: &mut Game) {
        let run = g.run.as_ref().unwrap();
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Access));
        assert_eq!((run.index, run.total), (3, 3));
        assert_eq!(run.focused(g), id("lamplighter").ok());
        assert_eq!(menu(g).len(), 1);
        choose(g, |a| a.access == Some("leave"));
        assert!(g.run.is_none());
    }

    #[test]
    fn tao_swap_moves_the_matched_lamplighter_without_matching_its_replacement() {
        let mut g = test_game(Side::Runner, &[], 4, 9);
        g.identities[1] = id("tao_salonga_telepresence_magician").unwrap();
        g.servers.sites[0].ice.push(root(1, "lamplighter", true));
        g.servers.sites[2].ice.push(root(2, "lamplighter", true));
        g.servers.sites[2]
            .root
            .push(root(3, "perfect_recall", true));
        steal_after_accessing_recall(&mut g);
        choose(&mut g, |a| a.site == Some(("archives", true, 0)));
        choose(&mut g, |a| a.site == Some(("hq", true, 0)));
        let order = menu(&g);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].site, Some(("hq", true, 0)));
        assert_eq!(order[1].site, Some(("archives", false, 0)));
        for a in order {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            finish_lamplighter_access(&mut branch);
            assert!(branch.servers.sites[0].ice.is_empty());
            assert_eq!(branch.servers.sites[2].ice[0].instance, 1);
            assert_eq!(branch.servers.sites[2].root[0].power, 1);
        }
    }

    #[test]
    fn both_live_copies_order_on_steal_then_resume_the_same_archives_breach() {
        let mut g = test_game(Side::Runner, &[], 4, 9);
        g.servers.sites[2].root = vec![
            root(1, "perfect_recall", true),
            root(2, "perfect_recall", true),
            root(3, "perfect_recall", false),
        ];
        g.servers.sites[0]
            .root
            .push(root(4, "perfect_recall", true));
        let agenda = id("superconducting_hub").unwrap();
        g.archive(id("hedge_fund").unwrap(), true);
        g.archive(agenda, true);
        let mut run = Run::default();
        run.server = "archives";
        run.roots.push(1);
        g.run = Some(run);
        crate::run::begin_access(&mut g).unwrap();
        choose(&mut g, |a| a.archives == Some(1));
        choose(&mut g, |a| a.access == Some("steal"));
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Trigger));
        assert!(crate::reactions::ordering(&g) && g.servers.prompt.is_none());
        assert_eq!(g.run.as_ref().unwrap().visible_access(&g), Some(agenda));
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for (i, a) in order.into_iter().enumerate() {
            assert_eq!(
                (a.site, a.purpose, a.trigger),
                (Some(("archives", false, i)), Some("order"), Some("steal"))
            );
            assert_eq!(g.servers.sites[2].root[i].power, 0);
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(
                (branch.side, branch.phase),
                (Side::Runner, Phase::SelectAccess)
            );
            assert_eq!(
                branch.servers.sites[2]
                    .root
                    .iter()
                    .map(|p| p.power)
                    .collect::<Vec<_>>(),
                [1, 1, 0]
            );
            assert_eq!(branch.servers.sites[0].root[0].power, 0);
            assert_eq!(branch.run.as_ref().unwrap().visible_access(&branch), None);
            assert_eq!(menu(&branch)[0].site, Some(("archives", false, 1)));
            assert_eq!(menu(&branch)[1].archives, Some(0));
        }
    }

    #[test]
    fn lamplighter_waits_for_ob_and_yakov_then_resumes_only_the_original_score_matches() {
        let mut g = test_game(Side::Corp, &[], 3, 8);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let recall = id("perfect_recall").unwrap();
        g.deal.corp.deck = vec![recall, id("hedge_fund").unwrap()];
        let mut agenda = root(1, "superconducting_hub", false);
        agenda.advancement = 3;
        g.servers.sites.push(Server {
            id: "remote1",
            ice: vec![root(2, "lamplighter", true), root(3, "lamplighter", true)],
            root: vec![agenda, root(4, YAKOV, true)],
        });
        g.servers.installed_count = 4;
        g.phase = Phase::Response;
        choose(&mut g, |a| a.kind == "score");
        choose(&mut g, |a| a.site == Some(("remote1", true, 0)));
        assert_eq!(g.discard[0], [id("lamplighter").unwrap()]);
        let trash = menu(&g);
        assert_eq!(trash.len(), 2);
        assert_eq!(trash[0].id, Some(g.identities[0]));
        assert_eq!(trash[1].site, Some(("remote1", false, 0)));
        for (i, a) in trash.into_iter().enumerate() {
            assert_eq!(a.trigger, Some("trash"));
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!(b.credits[0], 8 + 2 * i as i16);
            choose(&mut b, |a| a.answer == Some(true));
            choose(&mut b, |a| a.stack_slot == Some(0));
            choose(&mut b, |a| a.server == Some("remote1"));
            assert_eq!(b.phase, Phase::Replace);
            let mut replace = b.clone();
            choose(&mut replace, |a| a.site == Some(("remote1", false, 0)));
            // Removing Yákov before his turn invalidates only his pending
            // payout. The replacement itself is an installation trash.
            assert_eq!(replace.credits[0], 8 + 2 * i as i16);
            assert!(menu(&replace).iter().all(|a| a.trigger == Some("score")));
            choose(&mut b, |a| a.mode == Some("decline"));
            assert_eq!(b.credits[0], 10);
            assert_eq!(b.servers.sites[3].root[1].id, recall);
            // Recall's own rez gave it one power. It missed this score.
            assert_eq!(b.servers.sites[3].root[1].power, 1);
            let remaining = menu(&b);
            assert_eq!(remaining.len(), 2);
            assert!(remaining.iter().all(|a| a.trigger == Some("score")));
            assert_eq!(remaining[1].site, Some(("remote1", true, 0)));
            b.apply(remaining[1]).unwrap();
            // Spending Ob on the first copy leaves Yákov automatic.
            assert_eq!(b.credits[0], 12);
            assert!(b.servers.sites[3].ice.is_empty());
            assert_eq!(b.phase, Phase::Agenda);
            choose(&mut b, |a| a.answer == Some(false));
            assert_eq!(b.phase, Phase::Response);
            assert!(!reactions::resolving(&b, "score") && !reactions::resolving(&b, "trash"));
        }
    }

    #[test]
    fn lamplighter_on_steal_preserves_the_breach_during_ob_and_returns_to_recall() {
        let mut g = test_game(Side::Runner, &[], 4, 9);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.servers.sites[2].ice.push(root(1, "lamplighter", true));
        g.servers.sites[2]
            .root
            .push(root(2, "perfect_recall", true));
        let agenda = id("offworld_office").unwrap();
        steal_after_accessing_recall(&mut g);
        choose(&mut g, |a| a.site == Some(("archives", true, 0)));
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(crate::identity::run_phase(&g), "breach");
        assert_eq!(g.run.as_ref().unwrap().stolen_focus, Some(agenda));
        assert_eq!(g.servers.sites[2].root[0].power, 0);
        choose(&mut g, |a| a.answer == Some(false));
        assert_ne!(g.identity.corp_used, Some(g.serial));
        assert_eq!(g.servers.sites[2].root[0].power, 1);
        assert!(!reactions::resolving(&g, "steal") && !reactions::resolving(&g, "trash"));
        finish_lamplighter_access(&mut g);
    }

    #[test]
    fn lamplighter_trashes_in_order_and_leaves_unrezzed_and_unrelated_ice_installed() {
        let mut g = test_game(Side::Corp, &[], 3, 8);
        let mut agenda = root(1, "superconducting_hub", false);
        agenda.advancement = 3;
        g.servers.sites[0].ice.push(root(2, "lamplighter", true));
        g.servers.sites.push(Server {
            id: "remote1",
            ice: vec![root(3, "lamplighter", true), root(4, "lamplighter", false)],
            root: vec![agenda, root(5, "perfect_recall", true)],
        });
        g.phase = Phase::Response;
        choose(&mut g, |a| a.kind == "score");
        let order = menu(&g);
        assert_eq!(order.len(), 3);
        assert_eq!(order[0].corp_score, Some(0));
        assert_eq!(order[1].site, Some(("remote1", true, 0)));
        assert_eq!(order[2].site, Some(("remote1", false, 0)));
        for agenda_first in [false, true] {
            let mut b = g.clone();
            if !agenda_first {
                b.apply(order[1]).unwrap();
            }
            b.apply(order[0]).unwrap();
            choose(&mut b, |a| a.answer == Some(false));
            if agenda_first {
                b.apply(order[1]).unwrap();
            }
            assert_eq!(b.phase, Phase::Response);
            assert_eq!(b.servers.sites[3].ice.len(), 1);
            assert_eq!(b.servers.sites[3].ice[0].instance, 4);
            assert_eq!(b.servers.sites[0].ice.len(), 1);
            assert_eq!(b.servers.sites[3].root[0].power, 1);
            assert_eq!(b.discard[0], [id("lamplighter").unwrap()]);
        }
    }

    #[test]
    fn score_moves_root_indices_and_resumes_remaining_copies_after_optional_draw() {
        let mut g = test_game(Side::Corp, &[], 3, 8);
        let mut agenda = root(1, "superconducting_hub", false);
        agenda.advancement = 3;
        g.servers.sites.push(Server {
            id: "remote1",
            ice: vec![],
            root: vec![
                agenda,
                root(2, "perfect_recall", true),
                root(3, "perfect_recall", true),
            ],
        });
        g.phase = Phase::Response;
        choose(&mut g, |a| a.kind == "score");
        let order = menu(&g);
        assert_eq!(order.len(), 3);
        assert!(order.iter().all(|a| a.trigger == Some("score")));
        assert_eq!(order[0].corp_score, Some(0));
        assert_eq!(order[1].site, Some(("remote1", false, 0)));
        assert_eq!(order[2].site, Some(("remote1", false, 1)));
        for agenda_first in [false, true] {
            let mut branch = g.clone();
            if !agenda_first {
                branch.apply(order[2]).unwrap();
                assert_eq!(branch.servers.sites[3].root[1].power, 1);
                assert_eq!(menu(&branch).len(), 2);
            }
            branch.apply(order[0]).unwrap();
            assert_eq!(branch.phase, Phase::Agenda);
            choose(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.deal.corp.hand.len(), 2);
            if agenda_first {
                assert!(branch.servers.sites[3].root.iter().all(|p| p.power == 0));
                assert_eq!(menu(&branch).len(), 2);
                choose(&mut branch, |a| a.site == Some(("remote1", false, 1)));
            }
            assert_eq!(branch.phase, Phase::Response);
            assert!(branch.servers.sites[3].root.iter().all(|p| p.power == 1));
            assert!(!crate::reactions::resolving(&branch, "score"));
        }
    }

    #[test]
    fn protected_titles_still_access_each_copy_and_do_not_lock_unrelated_cards() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        let office = id("offworld_office").unwrap();
        let mine = id("regolith_mining_license").unwrap();
        let hub = id("superconducting_hub").unwrap();
        g.deal.corp.deck = vec![office, mine, office, hub];
        let mut run = Run::default();
        run.server = "rd";
        run.central = 4;
        run.protected.extend([office, mine]);
        g.run = Some(run);
        crate::run::begin_access(&mut g).unwrap();
        for copy in [office, mine, office] {
            assert_eq!(g.run.as_ref().unwrap().visible_access(&g), Some(copy));
            assert_eq!(menu(&g).len(), 1);
            choose(&mut g, |a| a.access == Some("leave"));
        }
        choose(&mut g, |a| a.access == Some("steal"));
        assert_eq!(g.scored[1], [hub]);
        assert_eq!(g.deal.corp.deck, [office, mine, office]);
        assert!(g.run.is_none());
    }
}
