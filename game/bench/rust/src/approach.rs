//! Manual priority on the way to the next piece of ice.
use crate::catalog::{Side, card};
use crate::game::{Action, Game, Phase};
use crate::servers::{Installed, Site};
use serde_json::Value;

/// Tao and ezaM exchange whole pieces with their hosted programs attached.
pub(crate) fn swap_ice(g: &mut Game, first: Site, second: Site) {
    let a = g.servers.get(first).unwrap().clone();
    let b = g.servers.get(second).unwrap().clone();
    *g.servers.get_mut(first).unwrap() = b;
    *g.servers.get_mut(second).unwrap() = a;
    for p in &mut g.rig.pieces {
        if p.host == Some(first) {
            p.host = Some(second);
        } else if p.host == Some(second) {
            p.host = Some(first);
        }
    }
}

pub(crate) fn on_rez(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if crate::rig::hosts::attached(g, site, "hush") {
        if !crate::rig::hosts::suppressible(g.servers.get(site).ok_or("Missing rezzed ice")?.id) {
            return Err("Unsupported suppression on rez with Hush");
        }
        crate::rig::hosts::saci(g, site);
        return Ok(());
    }
    crate::rig::hosts::saci(g, site);
    let p = g.servers.get_mut(site).ok_or("Missing rezzed ice")?;
    let name = card(p.id).id.as_str();
    match name {
        "envelopment" => p.power = 4,
        "piranhas" if g.phase != Phase::ApproachIce => {
            if crate::identity::editorial::available(g) {
                return Err("Unsupported Editorial Division nested Piranhas rez");
            }
            g.bad_pub += 1;
        }
        "grubber" if !site.0.starts_with("remote") => {
            use crate::identity::editorial::{Resume, available, gain};
            if available(g)
                && (g.phase != Phase::ApproachIce
                    || crate::servers::roots::active(g, None, "working_prototype"))
            {
                return Err("Unsupported Editorial Division nested Grubber rez");
            }
            if gain(g, Resume::Grubber) {
                return Ok(());
            }
        }
        "logjam" => {
            let mut kinds = Vec::new();
            for (&id, &public) in g.discard[0].iter().zip(&g.archives_public) {
                let kind = card(id).kind;
                if public && !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            p.advancement += 1 + kinds.len() as u8;
        }
        _ => {}
    }
    if !g.run.as_ref().is_some_and(|r| r.server == site.0) {
        return Ok(());
    }
    match name {
        "flyswatter" => crate::rig::purge(g),
        "bumi_1_0" if !trojans(g).is_empty() => {
            if g.phase != Phase::ApproachIce
                || crate::servers::roots::active(g, None, "working_prototype")
            {
                return Err("Unsupported nested Bumi rez");
            }
            g.servers.rez_offer = Some(site);
            g.phase = Phase::IceRez;
        }
        "ping" => {
            if g.phase != Phase::ApproachIce && card(g.identities[0]).id == "nbn_reality_plus" {
                return Err("Unsupported nested tag bonus on rez");
            }
            if crate::identity::take_tag(g)? {
                g.servers.rez_offer = Some(site);
            }
        }
        "ablative_barrier"
            if g.points.iter().any(|&x| x >= 3)
                && g.deal.corp.hand.iter().chain(&g.discard[0]).any(|&id| {
                    card(id).kind != crate::catalog::Kind::Agenda
                        && crate::servers::can_install(g, id)
                }) =>
        {
            return Err("Unsupported Ablative Barrier install");
        }
        "klevetnik" if g.rig.has_kind(crate::catalog::Kind::Resource) => {
            return Err("Unsupported Klevetnik resource suppression");
        }
        "unsmiling_tsarevna" => {
            if g.phase != Phase::ApproachIce {
                return Err("Unsupported nested Tsarevna rez");
            }
            g.servers.rez_offer = Some(site);
            g.phase = Phase::IceRez;
        }
        "anemone" | "hafrun" if !g.deal.corp.hand.is_empty() => {
            if g.phase != Phase::ApproachIce {
                return Err("Unsupported nested discard on rez");
            }
            g.servers.rez_offer = Some(site);
            g.phase = Phase::IceRez;
        }
        "hakarl_1_0"
            if g.servers.iter().any(|s| {
                s.root.iter().any(|p| p.rezzed)
                    || s.ice
                        .iter()
                        .enumerate()
                        .any(|(i, p)| p.rezzed && site != (s.id, true, i))
            }) =>
        {
            return Err("Unsupported Hakarl derez lock");
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn rez_focus(g: &Game) -> Value {
    let site = g.servers.rez_offer.unwrap();
    g.servers
        .get(site)
        .unwrap()
        .projection(site.0.starts_with("remote"), Some(Side::Corp))
}

fn trojans(g: &Game) -> Vec<Action> {
    g.rig
        .pieces
        .iter()
        .enumerate()
        .filter(|(_, p)| card(p.id).subtypes.iter().any(|s| s == "trojan"))
        .map(|(i, p)| Action {
            kind: "select",
            id: Some(p.id),
            rig: Some(i),
            purpose: Some("trash"),
            ..Action::default()
        })
        .collect()
}

pub(crate) fn rez_options(g: &Game, out: &mut Vec<Action>) {
    if card(g.servers.get(g.servers.rez_offer.unwrap()).unwrap().id).id == "bumi_1_0" {
        out.extend(trojans(g));
        out.push(Action {
            kind: "choice",
            purpose: Some("trash"),
            mode: Some("decline"),
            ..Action::default()
        });
        return;
    }
    if card(g.servers.get(g.servers.rez_offer.unwrap()).unwrap().id).id == "unsmiling_tsarevna" {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Action::default()
        }));
        return;
    }
    if g.servers.hafrun_choose {
        out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
            kind: "select",
            id: Some(p.id),
            rig: Some(i),
            ..Action::default()
        }));
        return;
    }
    for (hand, &id) in g.deal.corp.hand.iter().enumerate() {
        out.push(Action {
            kind: "select",
            id: Some(id),
            hand: Some(hand),
            purpose: Some("trash"),
            ..Action::default()
        });
    }
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: Some("trash"),
        ..Action::default()
    });
}

pub(crate) fn rez_choice(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = vec![];
    rez_options(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid ice rez choice");
    }
    if card(g.servers.get(g.servers.rez_offer.unwrap()).unwrap().id).id == "bumi_1_0" {
        if let Some(i) = a.rig {
            crate::rig::trash_source(g, i);
        }
    } else if a.answer == Some(true) {
        g.credits[1] += 2;
        g.run.as_mut().unwrap().restricted_ice = g.servers.rez_offer;
    } else if let Some(slot) = a.rig {
        g.run.as_mut().unwrap().no_break.push(slot);
        g.servers.hafrun_choose = false;
    } else if let Some(hand) = a.hand {
        let id = g.deal.corp.hand.remove(hand);
        g.archive(id, false);
        if card(g.identities[0]).id == "au_co_the_gold_standard_in_clones" {
            g.servers.clone_power += 1;
        }
        if card(g.servers.get(g.servers.rez_offer.unwrap()).unwrap().id).id == "hafrun" {
            if !g.rig.pieces.is_empty() {
                g.servers.hafrun_choose = true;
                return Ok(());
            }
        } else {
            if crate::encounter::take(g, 2, false, Side::Corp, crate::encounter::Resume::IceRez)? {
                return Ok(());
            }
        }
    }
    g.servers.rez_offer = None;
    g.phase = Phase::ApproachIce;
    Ok(())
}

pub(crate) fn extra_abilities(g: &Game, s: &crate::servers::Server, out: &mut Vec<Action>) {
    if g.run.as_ref().is_none_or(|r| r.server != s.id) {
        return;
    }
    for (i, p) in s.ice.iter().enumerate() {
        if p.rezzed && card(p.id).id == "event_horizon" {
            out.push(Action {
                kind: "ability",
                site: Some((s.id, true, i)),
                id: Some(p.id),
                ..Action::default()
            });
        }
    }
}

pub(crate) fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = a.site.ok_or("No ice source")?;
    let p = g.servers.get(site).ok_or("Invalid ice source")?;
    if !site.1
        || !p.rezzed
        || card(p.id).id != "event_horizon"
        || a.id != Some(p.id)
        || g.run.as_ref().is_none_or(|r| r.server != site.0)
    {
        return Err("Inactive ice ability");
    }
    if g.run.as_ref().is_some_and(|r| r.encounter.is_some()) {
        return Err("Unsupported Event Horizon while encounter rows remain visible");
    }
    let n = g.servers.sites.iter().position(|s| s.id == site.0).unwrap();
    crate::rig::hosts::edit_ice(g, site.0, &[site.2], None);
    let s = &mut g.servers.sites[n];
    let id = s.ice.remove(site.2).id;
    // An Ob interrupt exposes the new board before the run ends. Only
    // removing ICE strictly inside the current layer shifts its position.
    let r = g.run.as_mut().unwrap();
    if site.2 + 1 < r.position {
        r.position -= 1;
    }
    if n >= 3 && s.ice.is_empty() && s.root.is_empty() {
        g.servers.sites.remove(n);
    }
    g.archive(id, true);
    g.passed = false;
    if crate::identity::ob::pause(g, id) {
        return Ok(());
    }
    g.side = Side::Runner;
    crate::run::finish(g);
    Ok(())
}

/// After initiation, an unprotected server still has a movement window.
pub fn start(g: &mut Game) {
    g.side = Side::Runner;
    g.passed = false;
    g.phase = if g.run.as_ref().unwrap().position == 0 {
        Phase::Movement
    } else {
        Phase::ApproachIce
    };
}

/// The run's position counts the just-passed ice through the jack-out choice.
pub fn inward(g: &mut Game) -> Result<(), &'static str> {
    let run = g.run.as_mut().unwrap();
    run.encounter = None;
    run.position = run.position.saturating_sub(1);
    g.side = Side::Runner;
    g.passed = false;
    g.phase = if run.position == 0 {
        Phase::ApproachServer
    } else {
        Phase::Inward
    };
    if g.phase == Phase::ApproachServer
        && crate::servers::roots::active(g, Some(g.run.as_ref().unwrap().server), "letheia_nisei")
    {
        return Err("Unsupported Letheia Nisei psi");
    }
    Ok(())
}

fn location(g: &Game) -> Option<Site> {
    let run = g.run.as_ref()?;
    Some((run.server, true, run.position.checked_sub(1)?))
}

pub(crate) fn quote(g: &Game, site: Site, p: &Installed) -> Option<Action> {
    if g.side != Side::Corp || p.rezzed || g.run.as_ref()?.server != site.0 {
        return None;
    }
    let approached = g.phase == Phase::ApproachIce && location(g) == Some(site);
    let special = card(p.id).id == "rime"
        && matches!(
            g.phase,
            Phase::Initiation | Phase::ApproachIce | Phase::Inward | Phase::ApproachServer
        );
    if !approached && !special {
        return None;
    }
    let extra = g.resolving.is_some_and(|id| card(id).id == "tread_lightly");
    let fee = crate::servers::ice_fee(g, p.id, if extra { 3 } else { 0 })?;
    Some(Action {
        kind: "rez",
        id: Some(p.id),
        site: Some(site),
        credit_cost: Some(fee),
        ..Action::default()
    })
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side == Side::Runner {
        crate::rig::priority(g, out);
    } else {
        crate::corp::options(g, out);
    }
    out.push(Action {
        kind: "continue",
        ..Action::default()
    });
}

pub fn apply(g: &mut Game, action: Action) -> Result<(), &'static str> {
    if action.kind == "rez" {
        let site = action.site.ok_or("Missing ice target")?;
        if !site.1 || g.servers.get(site).and_then(|p| quote(g, site, p)) != Some(action) {
            return Err("Invalid ice rez quote");
        }
        crate::servers::check_ice_rez(g, action.id.unwrap())?;
        if action.credit_cost.unwrap() > 0 && crate::servers::roots::grid_funds(g, site.0) > 0 {
            return Err("Unsupported Mahkota rez funding");
        }
        g.credits[0] -= action.credit_cost.unwrap();
        if card(action.id.unwrap()).id == "piranhas"
            && crate::identity::editorial::gain(
                g,
                crate::identity::editorial::Resume::Liability(site),
            )
        {
            g.passed = false;
            return Ok(());
        }
        g.servers.get_mut(site).unwrap().rezzed = true;
        crate::servers::after_ice_rez(g, site)?;
        g.passed = false;
        return Ok(());
    }
    if !matches!(g.phase, Phase::ApproachIce | Phase::Inward) || g.run.is_none() {
        return Err("Expected a run approach window");
    }
    if action.kind != "continue" {
        return Err("Invalid approach action");
    }
    if !g.passed {
        g.passed = true;
        g.side = g.side.other();
        return Ok(());
    }
    if g.phase == Phase::ApproachIce {
        let site = location(g).ok_or("Missing ice position")?;
        if g.servers.get(site).ok_or("Missing approached ice")?.rezzed {
            return crate::encounter::start(g, site);
        }
        if crate::rig::hosts::attached(g, site, "pichacao") {
            return Err("Unsupported Pichacao pass prompt");
        }
        g.run.as_mut().unwrap().passed_ice += 1;
        g.side = Side::Runner;
        g.passed = false;
        g.phase = Phase::Movement;
    } else {
        start(g);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::servers::Installed;

    fn installed(name: &str) -> Installed {
        Installed {
            instance: 1,
            faceup_agenda: false,
            id: id(name).unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        }
    }

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn pass(g: &mut Game) {
        g.apply(menu(g).into_iter().find(|a| a.kind == "continue").unwrap())
            .unwrap();
    }

    fn approach(event: bool) -> Game {
        let mut g = crate::menu::test_game(
            Side::Runner,
            &[if event { "tread_lightly" } else { "mayfly" }],
            4,
            20,
        );
        g.credits[0] = 6;
        g.servers.sites[0]
            .root
            .push(installed("manegarm_skunkworks"));
        g.servers.sites[1].ice = vec![installed("whitespace"), installed("palisade")];
        g.servers.sites[2].ice.push(installed("tithe"));
        g.servers.sites[2]
            .root
            .push(installed("manegarm_skunkworks"));
        g.apply(menu(&g).into_iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        if !event {
            pass(&mut g);
            pass(&mut g);
        }
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.server.or(a.mode) == Some("rd"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        pass(&mut g);
        pass(&mut g);
        g
    }

    #[test]
    fn event_horizon_removes_only_inner_distance_before_ob_offer() {
        for (slot, remaining) in [(0, 1), (1, 2)] {
            let mut g = approach(false);
            g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
            let mut ice = installed("event_horizon");
            ice.rezzed = true;
            g.servers.sites[1].ice[slot] = ice;
            pass(&mut g);
            let trash = menu(&g).into_iter().find(|a| a.kind == "ability").unwrap();
            g.apply(trash).unwrap();
            assert!(g.identity.ob.is_some());
            assert_eq!(g.run.as_ref().unwrap().position, remaining);
            let decline = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            g.apply(decline).unwrap();
            assert!(g.run.is_none());
        }
    }

    #[test]
    fn leo_can_trash_only_a_rezzed_bioroid_at_the_attacked_server_to_end_the_run() {
        let mut g = approach(false);
        g.identities[0] = id("leo_construction_labor_solutions").unwrap();
        g.servers.sites[1].ice[1] = installed("bumi_1_0");
        let mut other = installed("bumi_1_0");
        other.rezzed = true;
        g.servers.sites[0].ice.push(other);
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.id == id("bumi_1_0").ok())
            .unwrap();
        g.apply(rez).unwrap();
        let credits = g.credits[0];
        let offer = menu(&g)
            .into_iter()
            .find(|a| a.id == Some(g.identities[0]))
            .unwrap();
        g.apply(offer).unwrap();
        let picks = menu(&g);
        assert_eq!(picks.len(), 1);
        assert_eq!(picks[0].site, Some(("rd", true, 1)));
        g.apply(picks[0]).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.credits[0], credits);
        assert_eq!(g.discard[0].last().copied(), id("bumi_1_0").ok());
        assert_eq!(g.identity.corp_used, Some(g.serial));
    }

    #[test]
    fn approach_and_inward_let_the_runner_pump_but_only_approach_quotes_current_ice() {
        let mut g = approach(false);
        for (n, cost) in [(2, 3), (1, 2)] {
            assert_eq!(
                (g.side, g.phase.window()),
                (Side::Runner, Some("approach-ice"))
            );
            assert_eq!(g.run.as_ref().unwrap().position, n);
            let pump = menu(&g)[0];
            assert_eq!(pump.dynamic, Some("pump"));
            let balance = g.credits[1];
            g.apply(pump).unwrap();
            assert_eq!((g.side, g.credits[1]), (Side::Runner, balance - 1));
            pass(&mut g);
            let options = menu(&g);
            assert_eq!(
                options.iter().map(|a| a.site).collect::<Vec<_>>(),
                [
                    Some(("hq", false, 0)),
                    Some(("rd", true, n - 1)),
                    Some(("archives", false, 0)),
                    None
                ]
            );
            assert_eq!(options[1].credit_cost, Some(cost));
            pass(&mut g);
            assert_eq!(g.phase, Phase::Movement);
            pass(&mut g);
            assert_eq!(menu(&g).len(), 1);
            pass(&mut g);
            assert_eq!(g.phase, Phase::Jack);
            assert_eq!(g.run.as_ref().unwrap().position, n);
            pass(&mut g);
            if n > 1 {
                assert_eq!(
                    (g.phase.name(), g.phase.window()),
                    ("movement", Some("inward"))
                );
                assert_eq!(menu(&g)[0].dynamic, Some("pump"));
                pass(&mut g);
                assert_eq!(menu(&g).len(), 3);
                assert!(menu(&g).iter().all(|a| a.site.is_none_or(|s| !s.1)));
                pass(&mut g);
            }
        }
        assert_eq!(g.phase, Phase::ApproachServer);
        assert_eq!(g.run.as_ref().unwrap().position, 0);
    }

    #[test]
    fn rime_quotes_during_other_ice_on_the_attacked_server_only() {
        let mut g = approach(true);
        g.servers.sites[1].ice[0] = installed("rime");
        g.servers.sites[2].ice[0] = installed("rime");
        pass(&mut g);
        let offers: Vec<_> = menu(&g)
            .into_iter()
            .filter(|a| a.id == Some(id("rime").unwrap()))
            .collect();
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].site, Some(("rd", true, 0)));
        assert_eq!(offers[0].credit_cost, Some(3));
        assert_eq!(g.apply(offers[0]), Err("Unsupported ice rez"));
        assert_eq!(g.credits[0], 6);
        assert!(!g.servers.sites[1].ice[0].rezzed);
    }

    #[test]
    fn ping_resumes_the_corp_rez_window_after_reality_plus() {
        let mut g = approach(false);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.servers.sites[1].ice[1] = installed("ping");
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("rd", true, 1)))
            .unwrap();
        g.apply(rez).unwrap();
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 1));
        let credits = g.credits[0];
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(
            (g.phase, g.side, g.credits[0]),
            (Phase::ApproachIce, Side::Corp, credits + 2)
        );
        pass(&mut g);
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Runner));
        pass(&mut g);
        assert_eq!(g.phase, Phase::EncounterIce);
    }

    #[test]
    fn anemone_hq_cost_is_hidden_and_only_paid_when_accepted() {
        let mut g = approach(false);
        g.servers.sites[1].ice[1] = installed("anemone");
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("rd", true, 1)))
            .unwrap();
        g.apply(rez).unwrap();
        assert_eq!(g.phase, Phase::IceRez);
        let mut declined = g.clone();
        declined.apply(menu(&declined)[1]).unwrap();
        assert_eq!(declined.deal.runner.hand.len(), 2);
        assert_eq!(declined.deal.corp.hand.len(), 1);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Corp));
        assert_eq!(g.archives_public.last(), Some(&false));
        assert!(g.deal.runner.hand.is_empty() && g.deal.corp.hand.is_empty());
        assert!(g.winner.is_none());
    }

    #[test]
    fn prototype_waits_for_the_tag_reward_when_ping_resolves_first() {
        let mut g = approach(false);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.servers.sites[1].ice[1] = installed("ping");
        let mut prototype = installed("working_prototype");
        prototype.rezzed = true;
        prototype.power = 1;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![],
            root: vec![prototype],
        });
        pass(&mut g);
        let rez = menu(&g)
            .into_iter()
            .find(|a| a.site == Some(("rd", true, 1)))
            .unwrap();
        g.apply(rez).unwrap();
        let order = menu(&g);
        assert_eq!((g.tags, order.len(), order[0].trigger), (0, 2, Some("rez")));
        assert_eq!(order[0].id, rez.id);
        for (first, &trigger) in order.iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(trigger).unwrap();
            assert_eq!((branch.phase, branch.tags), (Phase::Identity, 1));
            assert_eq!(branch.servers.sites[3].root[0].power, 1 + first as u8);
            branch.apply(menu(&branch)[0]).unwrap();
            assert_eq!(branch.servers.sites[3].root[0].power, 2);
            assert_eq!(branch.phase, Phase::ApproachIce);
        }
    }

    #[test]
    fn tread_lightly_only_taxes_ice_and_rez_reopens_priority() {
        let mut g = approach(true);
        pass(&mut g);
        let options = menu(&g);
        assert_eq!(
            options.iter().map(|a| a.credit_cost).collect::<Vec<_>>(),
            [Some(2), Some(6), Some(2), None]
        );
        let quote = options[1];
        g.credits[0] = 5;
        assert!(!menu(&g).contains(&quote));
        assert!(g.apply(quote).is_err());
        g.credits[0] = 6;
        g.apply(quote).unwrap();
        assert_eq!((g.side, g.passed, g.credits[0]), (Side::Corp, false, 0));
        assert!(g.servers.sites[1].ice[1].rezzed);
        pass(&mut g);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::ApproachIce));
        pass(&mut g);
        assert_eq!(g.phase, Phase::EncounterIce);
        pass(&mut g);
        pass(&mut g);
        assert!(g.run.is_none());
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.discard[1], [id("tread_lightly").unwrap()]);
    }
}
