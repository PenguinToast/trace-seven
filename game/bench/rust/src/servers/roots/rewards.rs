//! Corp score ordering for power counters. A steal uses the same physical
//! listeners and charge effects in the joint steal window instead.
use super::*;

/// Use the engine's installed order (ice then root on each server).
/// Blanking the root does not blank the protecting ice.
pub(crate) fn listeners(g: &Game) -> impl Iterator<Item = (Site, &Installed)> {
    g.servers.iter().flat_map(move |s| {
        let ice = s.ice.iter().enumerate().filter_map(move |(i, p)| {
            let site = (s.id, true, i);
            (p.rezzed
                && card(p.id).id == "lamplighter"
                && !crate::rig::hosts::attached(g, site, "hush"))
            .then_some((site, p))
        });
        let blank = crate::rig::fire::blank(g, s.id);
        let root = s
            .root
            .iter()
            .enumerate()
            .filter_map(move |(i, p)| (p.rezzed && !blank).then_some(((s.id, false, i), p)));
        ice.chain(root)
    })
}

pub(crate) fn lamplighter(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if crate::identity::corp(g) == "ob_superheavy_logistics_extract_export_excel"
        && g.identity.corp_used != Some(g.serial)
    {
        return Err("Unsupported Ob after Lamplighter");
    }
    trash_installed(g, site);
    Ok(())
}

pub(super) fn collect(g: &mut Game, server: &str) -> Result<(), &'static str> {
    if !g.servers.power_triggers.is_empty() {
        return Err("Unsupported nested agenda power triggers");
    }
    let first = g.servers.agenda_turn != Some(g.serial);
    g.servers.power_triggers = listeners(g)
        .filter(|(site, p)| match card(p.id).id.as_str() {
            "perfect_recall" | "lamplighter" => site.0 == server,
            "the_red_room" => first,
            _ => false,
        })
        .map(|(_, p)| p.instance)
        .collect();
    Ok(())
}

pub(super) fn charge(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let p = g.servers.get_mut(site).ok_or("Missing power source")?;
    let instance = p.instance;
    if !site.1 {
        p.power = p.power.checked_add(1).ok_or("Too many power counters")?;
    }
    g.servers.power_triggers.retain(|&n| n != instance);
    if site.1 {
        return lamplighter(g, site);
    }
    Ok(())
}

fn pending(g: &Game) -> impl Iterator<Item = (Site, &Installed)> {
    listeners(g).filter(|(_, p)| g.servers.power_triggers.contains(&p.instance))
}

// Always ask about separate copies in manual timing, even when the UI could
// present them as interchangeable. The last remaining trigger is automatic.
fn offer(g: &mut Game, id: CardId, agenda: Option<bool>) -> Result<bool, &'static str> {
    let (first, more) = {
        let mut live = pending(g);
        (live.next().map(|(site, _)| site), live.next().is_some())
    };
    let Some(site) = first else {
        g.servers.power_triggers.clear();
        return Ok(false);
    };
    if agenda.is_none() && !more {
        charge(g, site)?;
        g.servers.power_triggers.clear();
        return Ok(false);
    }
    Prompt {
        id,
        site: None,
        resume: g.phase,
        step: Step::PowerOrder(agenda),
        first: None,
    }
    .open(g);
    Ok(true)
}

pub(crate) fn order(
    g: &mut Game,
    id: CardId,
    score_effect: Option<bool>,
) -> Result<bool, &'static str> {
    if g.servers.power_triggers.is_empty() {
        return Ok(false);
    }
    offer(g, id, score_effect)
}

pub(super) fn choices(g: &Game, p: Prompt, agenda: Option<bool>, out: &mut Vec<Action>) {
    let option = Action {
        kind: "choice",
        purpose: Some("order"),
        trigger: Some("score"),
        ..Default::default()
    };
    if agenda.is_some() {
        out.push(Action {
            id: Some(p.id),
            corp_score: Some(g.scored[0].len() - 1),
            ..option
        });
    }
    out.extend(pending(g).map(|(site, piece)| Action {
        id: Some(piece.id),
        site: Some(site),
        ..option
    }));
}

// An intrinsic score ability may itself pause for a menu. Revisit the
// remaining roots only after it finishes.
pub(crate) fn resume(g: &mut Game) -> Result<(), &'static str> {
    let id = *g.scored[0]
        .last()
        .ok_or("Missing agenda after power trigger")?;
    if offer(g, id, None)? {
        return Ok(());
    }
    crate::identity::after_score(g)
}

pub(super) fn resolve(
    g: &mut Game,
    p: Prompt,
    agenda: Option<bool>,
    a: Action,
) -> Result<(), &'static str> {
    p.restore(g);
    if let Some(site) = a.site {
        charge(g, site)?;
        if offer(g, p.id, agenda)? {
            return Ok(());
        }
    }
    match agenda {
        None => crate::identity::after_score(g),
        Some(effect) => crate::corp::resolve_scored(g, p.id, effect),
    }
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

    #[test]
    fn tao_swap_moves_the_matched_lamplighter_without_matching_its_replacement() {
        let mut g = test_game(Side::Runner, &[], 4, 9);
        g.identities[1] = id("tao_salonga_telepresence_magician").unwrap();
        g.servers.sites[0].ice.push(root(1, "lamplighter", true));
        g.servers.sites[2].ice.push(root(2, "lamplighter", true));
        g.servers.sites[2]
            .root
            .push(root(3, "perfect_recall", true));
        g.archive(id("offworld_office").unwrap(), true);
        let mut run = Run::default();
        run.server = "archives";
        g.run = Some(run);
        crate::run::begin_access(&mut g).unwrap();
        choose(&mut g, |a| a.access == Some("steal"));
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
            assert!(branch.run.is_none());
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
            assert!(branch.servers.power_triggers.is_empty());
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
