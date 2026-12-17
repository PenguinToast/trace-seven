//! Manual ordering for each copy that gains power from a score or steal.
//! Match before moving the scored card. Resolve against the remaining live
//! instances so neither changes of slot nor new installs add extra triggers.
use super::*;

// In manual timing even an ability that currently has no targets can be
// ordered. Preserve the original score effect eligibility across that menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Agenda {
    None,
    Score(bool),
    Steal,
}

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

pub(super) fn collect(
    g: &mut Game,
    server: &str,
    score: bool,
    phat: bool,
) -> Result<(), &'static str> {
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
    if score || g.servers.power_triggers.is_empty() {
        return Ok(());
    }
    let identity = crate::identity::corp(g);
    if identity == "thule_subsea_safety_below"
        || identity == "poetri_luxury_brands_all_the_rage" && !g.deal.corp.hand.is_empty()
        || identity == "epiphany_analytica_nations_undivided"
            && g.identity.corp_used != Some(g.serial)
    {
        return Err("Unsupported agenda power ordering with an additional trigger");
    }
    // Keep the active source identities, then derive menu order from live
    // server order. The final power spend may itself suspend for damage.
    if phat {
        let instance = {
            let mut copies = sources(g).filter(|(_, p)| card(p.id).id == "phat_gioan_baotixita");
            let (_, p) = copies.next().ok_or("Missing Phat")?;
            if copies.next().is_some() {
                return Err("Unsupported simultaneous Phat triggers");
            }
            p.instance
        };
        g.servers.power_triggers.push(instance);
    }
    Ok(())
}

fn charge(g: &mut Game, site: Site) -> Result<(), &'static str> {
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

fn spend(g: &mut Game, site: Site, id: CardId) -> Result<bool, &'static str> {
    let p = g.servers.get(site).ok_or("Missing agenda trigger")?;
    if card(p.id).id != "phat_gioan_baotixita" {
        return Ok(false);
    }
    let instance = p.instance;
    g.servers.power_triggers.retain(|&n| n != instance);
    super::phat(g, Some(id), 0)?;
    Ok(true)
}

// Always ask about separate copies in manual timing, even when the UI could
// present them as interchangeable. The last remaining trigger is automatic.
fn offer(g: &mut Game, id: CardId, agenda: Agenda) -> Result<bool, &'static str> {
    let (first, more) = {
        let mut live = pending(g);
        (live.next().map(|(site, _)| site), live.next().is_some())
    };
    let Some(site) = first else {
        g.servers.power_triggers.clear();
        return Ok(false);
    };
    if agenda == Agenda::None && !more {
        if spend(g, site, id)? {
            return Ok(true);
        }
        charge(g, site)?;
        g.servers.power_triggers.clear();
        return Ok(false);
    }
    if g.phase == Phase::Access {
        // The accessed copy has left the server and is now in the Runner's
        // score area. Never reuse its old slot for the next hidden card.
        g.run
            .as_mut()
            .ok_or("Missing stolen agenda breach")?
            .stolen_focus = Some(id);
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
    let steal = g.phase == Phase::Access;
    let name = card(id).id.as_str();
    let agenda = if steal {
        g.servers.agenda_turn = Some(g.serial);
        if matches!(
            name,
            "send_a_message"
                | "the_basalt_spire"
                | "tomorrows_headline"
                | "oracle_thinktank"
                | "sting"
                | "fujii_asset_retrieval"
                | "witch_hunt"
                | "next_big_thing"
        ) {
            Agenda::Steal
        } else {
            Agenda::None
        }
    } else {
        score_effect.map_or(Agenda::None, Agenda::Score)
    };
    offer(g, id, agenda)
}

pub(super) fn choices(g: &Game, p: Prompt, agenda: Agenda, out: &mut Vec<Action>) {
    let steal = p.resume == Phase::Access;
    let option = Action {
        kind: "choice",
        purpose: Some("order"),
        trigger: Some(if steal { "steal" } else { "score" }),
        ..Default::default()
    };
    if agenda != Agenda::None {
        out.push(Action {
            id: Some(p.id),
            corp_score: (!steal).then(|| g.scored[0].len() - 1),
            runner_score: steal.then(|| g.scored[1].len() - 1),
            ..option
        });
    }
    out.extend(pending(g).map(|(site, piece)| Action {
        id: Some(piece.id),
        site: Some(site),
        ..option
    }));
}

fn done(g: &mut Game, steal: bool) -> Result<(), &'static str> {
    if steal {
        g.phase = Phase::Access;
        g.side = Side::Runner;
        crate::run::next(g)
    } else {
        crate::identity::after_score(g)
    }
}

// An intrinsic ability may itself pause for a menu. The existing score and
// access continuations revisit the remaining roots only after it finishes.
pub(crate) fn resume(g: &mut Game, side: Side) -> Result<(), &'static str> {
    let id = *g.scored[side as usize]
        .last()
        .ok_or("Missing agenda after power trigger")?;
    if side == Side::Runner {
        g.phase = Phase::Access;
        g.side = Side::Runner;
    }
    if offer(g, id, Agenda::None)? {
        return Ok(());
    }
    done(g, side == Side::Runner)
}

pub(super) fn resolve(
    g: &mut Game,
    p: Prompt,
    agenda: Agenda,
    a: Action,
) -> Result<(), &'static str> {
    let steal = p.resume == Phase::Access;
    p.restore(g);
    if steal {
        g.side = Side::Runner;
    }
    if let Some(site) = a.site {
        if spend(g, site, p.id)? {
            return Ok(());
        }
        charge(g, site)?;
        if offer(g, p.id, agenda)? {
            return Ok(());
        }
    }
    match agenda {
        Agenda::None => done(g, steal),
        Agenda::Steal => crate::run::after_steal(g, p.id),
        Agenda::Score(effect) => crate::corp::resolve_scored(g, p.id, effect),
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
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::RootChoice));
        assert_eq!(g.servers.prompt.unwrap().focus(&g), Value::Null);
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
