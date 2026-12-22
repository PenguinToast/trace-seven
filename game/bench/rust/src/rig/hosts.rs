//! ICE hosts are addresses on the board. Runner cards stay in the rig in
//! installation order, even when their public face belongs under a host.
use super::{Action, CardId, Game, RUNNER, Side, card};
use crate::servers::Site;
use serde_json::{Value, json};

pub(crate) fn required(id: CardId) -> bool {
    matches!(
        card(id).id.as_str(),
        "botulus"
            | "chisel"
            | "chromatophores"
            | "flux_capacitor"
            | "hush"
            | "living_mural"
            | "monkeywrench"
            | "physarum_entangler"
            | "pichacao"
            | "saci"
            | "slap_vandal"
            | "stowaway"
            | "tranquilizer"
    )
}

pub(super) fn options(g: &Game, previous: Option<Site>, out: &mut Vec<Action>) {
    for s in g.servers.iter() {
        for (i, p) in s.ice.iter().enumerate() {
            let site = (s.id, true, i);
            if Some(site) != previous {
                out.push(Action {
                    kind: "select",
                    site: Some(site),
                    id: p.rezzed.then_some(p.id),
                    purpose: previous.is_none().then_some("hostOnIce"),
                    ..Action::default()
                });
            }
        }
    }
}

pub(super) fn target(g: &Game, previous: Option<Site>, a: Action) -> Result<Site, &'static str> {
    let mut menu = Vec::new();
    options(g, previous, &mut menu);
    if g.side != Side::Runner || !menu.contains(&a) {
        return Err("Invalid ice host");
    }
    Ok(a.site.unwrap())
}

// Hush removes text on the host. It cannot suppress another card's
// listener on this target or the host's own printed subroutines.
pub(crate) fn suppressed(g: &Game, site: Site) -> bool {
    attached(g, site, "hush")
}

pub(crate) fn attached(g: &Game, site: Site, name: &str) -> bool {
    g.rig.pieces.iter().enumerate().any(|(i, p)| {
        // Hush is visibly hosted before its installation reaction resolves.
        // Other install triggers can still be selected ahead of suppression.
        p.host == Some(site)
            && card(p.id).id == name
            && !(name == "hush" && super::install::pending(g, i))
    })
}

/// A Hush changes text only when its own installation resolves. Other
/// copies on this exact ice may already be suppressing it.
fn sole_hush(g: &Game, slot: usize) -> Option<Site> {
    let host = g.rig.pieces[slot].host?;
    if super::install::pending(g, slot)
        || g.rig.pieces.iter().enumerate().any(|(i, p)| {
            i != slot
                && p.host == Some(host)
                && card(p.id).id == "hush"
                && !super::install::pending(g, i)
        })
    {
        return None;
    }
    Some(host)
}

pub(super) fn hush(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if let Some(site) = sole_hush(g, slot) {
        crate::encounter::suppression_changed(g, site, true)?;
    }
    Ok(())
}

/// Moving a program must update the old host and the new one. Either
/// host can affect the current ice even during a different encounter.
pub(super) fn rehost(g: &mut Game, i: usize, site: Site) -> Result<(), &'static str> {
    if g.rig.pieces[i].host == Some(site) {
        return Ok(());
    }
    let name = card(g.rig.pieces[i].id).id.as_str();
    if matches!(name, "monkeywrench" | "chisel" | "hush") && crate::encounter::nested(g) {
        return Err("Unsupported movement of hosted modifier in a nested encounter");
    }
    if name == "hush" {
        if let Some(old) = sole_hush(g, i) {
            crate::encounter::suppression_changed(g, old, false)?;
        }
        g.rig.pieces[i].host = Some(site);
        return hush(g, i);
    }
    remove_modifier(g, i);
    g.rig.pieces[i].host = Some(site);
    apply_modifier(g, i);
    Ok(())
}

/// Keep unrelated run boosts and reductions when a hosted program changes
/// during an encounter. The source of a counter need not be the program.
pub(super) fn remove_modifier(g: &mut Game, i: usize) {
    if let Some(e) = g.run.as_mut().and_then(|r| r.encounter.as_mut()) {
        e.each_layer_mut(|e| e.bonus -= contribution(&g.rig.pieces[i], e.site));
    }
}

pub(super) fn apply_modifier(g: &mut Game, i: usize) {
    if let Some(e) = g.run.as_mut().and_then(|r| r.encounter.as_mut()) {
        e.each_layer_mut(|e| e.bonus += contribution(&g.rig.pieces[i], e.site));
    }
}

pub(crate) fn add_virus(g: &mut Game, i: usize, n: u16) {
    remove_modifier(g, i);
    *g.rig.pieces[i].virus.get_or_insert(0) += n;
    apply_modifier(g, i);
}

/// Every detach, including a return to grip or a memory trash, runs this
/// before removing the piece. Restoring the host preserves fired printed
/// rows so the suspended instruction can resume without firing them again.
pub(super) fn leaving(g: &mut Game, slot: usize) {
    if g.run.as_ref().is_some_and(|r| r.encounter.is_some())
        && card(g.rig.pieces[slot].id).id == "hush"
        && let Some(site) = sole_hush(g, slot)
        && let Err(reason) = crate::encounter::suppression_changed(g, site, false)
    {
        g.run.as_mut().unwrap().interrupt = Some(reason);
    }
}

/// Derez is a separate occurrence per ice. Saci's fixed payout still
/// admits manual order when multiple copies are hosted on that ice.
pub(crate) fn after_derez(
    g: &mut Game,
    site: Site,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let window = crate::reactions::Window::nested(g, "derez", super::Phase::Trigger, finish);
    derez_listeners(g, site, window)
}

pub(crate) fn after_derez_on(
    g: &mut Game,
    site: Site,
    next: Site,
    finish: fn(&mut Game, Site) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let window =
        crate::reactions::Window::nested_on(g, "derez", super::Phase::Trigger, next, finish)?;
    derez_listeners(g, site, window)
}

fn derez_listeners(
    g: &mut Game,
    site: Site,
    mut window: crate::reactions::Window,
) -> Result<(), &'static str> {
    use crate::reactions::{self, Source};
    if site.1
        && let Some(run) = &mut g.run
    {
        run.derezzed_ice = true;
    }
    for (i, p) in g.rig.active(g.serial) {
        if p.host == Some(site) && card(p.id).id == "saci" {
            window.push(Source::rig(g, i)?, "derez", |g, _| {
                g.credits[RUNNER] += 3;
                reactions::resume(g)
            });
        }
    }
    window.start(g)
}

pub(crate) fn purge(g: &mut Game) -> Result<(), &'static str> {
    purge_then(g, |_| Ok(()))
}

pub(crate) fn purge_then(
    g: &mut Game,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    use crate::reactions::{Purge, Source, Window, triggers};

    // Strength is cached through movement. Restore just the contributions
    // from the purged counters, preserving other encounter and run modifiers.
    let suppressed = g
        .run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .is_some_and(|e| attached(g, e.site, "hush"));
    if let Some(e) = g.run.as_mut().and_then(|r| r.encounter.as_mut()) {
        if let Some(p) = g.servers.get(e.site)
            && card(p.id).id == "sandstone"
            && !suppressed
        {
            e.adjust_ice_bonus(i16::from(p.extra.virus.unwrap_or(0)));
        }
        for i in 0..g.rig.pieces.len() {
            if card(g.rig.pieces[i].id).id == "chisel" {
                remove_modifier(g, i);
            }
        }
    }
    g.rig.purge();
    for p in g.servers.sites.iter_mut().flat_map(|s| &mut s.ice) {
        if let Some(n) = &mut p.extra.virus {
            *n = 0;
        }
    }
    // Counters disappear before the listeners are offered, even if no
    // counters were present. Installation order includes hosted programs.
    let mut w = Window::nested(g, "purge", super::Phase::Trigger, finish);
    if g.rig.last_purge.replace(g.serial) != Some(g.serial) {
        for (i, &id) in g.scored[0].iter().enumerate() {
            if triggers(id).on_purge == Some(Purge::Cyberdex) {
                w.push(Source::corp_score(g, i)?, "purge", |g, _| {
                    crate::corp::income(g, 4);
                    if g.phase == super::Phase::Agenda {
                        return Ok(());
                    }
                    crate::reactions::resume(g)
                });
            }
        }
    }
    for (i, p) in g.rig.active(g.serial) {
        let handler: crate::reactions::Handler = match triggers(p.id).on_purge {
            None => continue,
            Some(Purge::Physarum) => |g, a| {
                super::trash_source(g, a.rig.ok_or("Missing Physarum source")?);
                crate::reactions::resume(g)
            },
            Some(Purge::Heliamphora) => |g, _| super::breach_tools::purge_heliamphora(g),
            Some(Purge::Cyberdex) => return Err("Unexpected purge agenda in rig"),
        };
        w.push(Source::rig(g, i)?, "purge", handler);
    }
    w.start(g)
}

pub(crate) enum Destination {
    Grip,
    Stack,
}

/// Uninstall before asking the Runner to free memory. The effect's next
/// instruction (including a shuffle) waits for the entire memory trash.
pub(crate) fn return_from_effect(
    g: &mut Game,
    i: usize,
    zone: Destination,
    resume: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    return_card(g, i, zone)?;
    if usize::from(g.core) > g.rig.hand_limit(g.serial) {
        return Err("Unsupported Runner hand limit change on return");
    }
    super::trash::after_removals(g, resume)
}

/// The encounter caller enforces memory before firing another subroutine.
pub(crate) fn return_to_grip(g: &mut Game, i: usize) -> Result<(), &'static str> {
    return_card(g, i, Destination::Grip)
}

/// Returning a program to grip does not satisfy Simulchip's trash condition.
/// remove_source releases uninstalled cards to their owners' discard piles
/// in hosting order, without counting them as installed trash.
fn return_card(g: &mut Game, i: usize, zone: Destination) -> Result<(), &'static str> {
    let p = &g.rig.pieces[i];
    if (p.host.is_some() && !required(p.id))
        // remove_source detaches an installed child from its parent and
        // recursively trashes only the returning card's own children.
        || g.rig.nested.children(i).any(|c| g.rig.pieces[c].host.is_some())
    {
        return Err("Unsupported hosted cards on return");
    }
    if let Some(id) = uninstall(g, i) {
        match zone {
            Destination::Grip => g.deal.runner.hand.push(id),
            Destination::Stack => g.deal.runner.deck.insert(0, id),
        }
    }
    Ok(())
}

/// A return to grip or stack detaches the installed copy without trashing
/// it. Nanuq replaces either destination with removal from the game.
pub(super) fn uninstall(g: &mut Game, i: usize) -> Option<CardId> {
    let id = super::remove_source(g, i);
    if card(id).id == "nanuq" {
        g.servers.removed.push(id);
        None
    } else {
        Some(id)
    }
}

/// A single trashBatch can remove ice on several servers. Visit hosts
/// in target order, then children in rig order, all before attachments.
pub(crate) fn lose_programs<'a>(g: &mut Game, hosts: impl Iterator<Item = (&'a str, usize)>) {
    let mut slots = Vec::new();
    for (server, slot) in hosts {
        slots.extend(
            g.rig
                .pieces
                .iter()
                .enumerate()
                .filter_map(|(i, p)| (p.host == Some((server, true, slot))).then_some(i)),
        );
    }
    if !slots.is_empty() {
        // All direct programs leave before their attachments. The removed
        // ice's modifiers expire with it. Preserve the Runner's own costs.
        let own = g.rig.trashed_own;
        super::trash_trees(g, &mut slots);
        g.rig.trashed_own = own;
    }
}

/// Apply all changes to a server in its old coordinates. Deleting a slot in
/// front of a host cannot transfer any programs onto the neighboring ice.
pub(crate) fn edit_ice(g: &mut Game, server: &str, removed: &[usize], insert: Option<usize>) {
    lose_programs(g, removed.iter().map(|&slot| (server, slot)));
    for piece in &mut g.rig.pieces {
        if let Some((name, _, k)) = &mut piece.host
            && *name == server
        {
            *k -= removed.iter().filter(|&&j| j < *k).count();
            if insert.is_some_and(|j| j <= *k) {
                *k += 1;
            }
        }
    }
}

fn contribution(p: &super::Installed, site: Site) -> i16 {
    let Some(host) = p.host.filter(|host| host.0 == site.0) else {
        return 0;
    };
    match card(p.id).id.as_str() {
        "monkeywrench" if host == site => -2,
        "monkeywrench" => -1,
        "chisel" if host == site => -(p.virus.unwrap_or(0) as i16),
        _ => 0,
    }
}

pub(crate) fn modifier(g: &Game, site: Site) -> i16 {
    g.rig.pieces.iter().map(|p| contribution(p, site)).sum()
}

/// Reconstruct the public path, preserving relative installation order
/// independently on each host and among unhosted rig pieces.
pub(crate) fn path(g: &Game, i: usize) -> String {
    if let Some(host) = g.rig.nested.parent(i) {
        let position = g.rig.nested.children(host).position(|j| j == i).unwrap();
        return format!("{}.hosted.{position}", path(g, host));
    }
    let host = g.rig.pieces[i].host;
    let k = g.rig.pieces[..i]
        .iter()
        .enumerate()
        .filter(|(j, p)| p.host == host && g.rig.nested.parent(*j).is_none())
        .count();
    if let Some((server, _, n)) = host {
        format!("{server}.ice.{n}.hosted.{k}")
    } else {
        format!("rig.{k}")
    }
}

pub(crate) fn projection(g: &Game, servers: &mut Value, rig: &mut Value) {
    g.rig.nested.project_rig(g, rig);
    if g.rig.pending_host().is_none() && !g.rig.pieces.iter().any(|p| p.host.is_some()) {
        rig.as_array_mut().unwrap().retain(|row| !row.is_null());
        return;
    }
    for (s, server) in g.servers.iter().enumerate() {
        for i in 0..server.ice.len() {
            let site = (server.id, true, i);
            let face = &mut servers[s]["ice"][i];
            project_ice(g, site, face, rig);
        }
    }
    rig.as_array_mut().unwrap().retain(|row| !row.is_null());
}

pub(crate) fn project_ice(g: &Game, site: Site, face: &mut Value, rig: &mut Value) {
    if let Some(strength) = face["strength"].as_i64() {
        face["strength"] = json!(strength + i64::from(modifier(g, site)));
    }
    attach(g, site, face, rig);
}

pub(crate) fn attach(g: &Game, site: Site, face: &mut Value, rig: &mut Value) {
    let mut children = Vec::new();
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if p.host == Some(site) {
            if card(p.id).strength.is_some() {
                rig[i]["strength"] = json!(crate::breakers::strength(g, i));
            }
            g.rig.nested.project_children(i, rig);
            children.push(rig[i].take());
        }
    }
    if let Some((id, host)) = g.rig.pending_host()
        && host == site
    {
        children.push(json!({"id":card(id).id}));
    }
    if !children.is_empty() {
        face["hosted"] = Value::Array(children);
    }
}

pub(crate) fn encounter(g: &mut Game, site: Site) {
    let offset = modifier(g, site);
    let e = g.run.as_mut().unwrap().encounter.as_mut().unwrap();
    e.bonus += offset;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::game::Phase;
    use crate::servers::Installed;

    fn ice(name: &str, instance: u32) -> Installed {
        Installed {
            instance,
            id: id(name).unwrap(),
            rezzed: true,
            advancement: 0,
            power: 0,
            credit: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
            faceup_agenda: false,
        }
    }

    fn pick(g: &mut Game, select: impl Fn(&Action) -> bool) {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        g.apply(actions.into_iter().find(select).unwrap()).unwrap();
    }

    fn pass(g: &mut Game, n: usize) {
        for _ in 0..n {
            pick(g, |a| a.kind == "continue");
        }
    }

    #[test]
    fn f2p_returns_cafe_and_trashes_uninstalled_equipment_in_host_order() {
        let mut g = crate::menu::test_game(
            Side::Runner,
            &["paules_cafe", "fermenter", "dzmz_optimizer"],
            4,
            10,
        );
        g.servers.sites[0].ice.push(ice("f2p", 1));
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pass(&mut g, 2);
        for hand in [1, 0] {
            pick(&mut g, |a| a.ability_mode == Some("host"));
            pick(&mut g, |a| a.hand == Some(hand));
            pass(&mut g, 2);
        }
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g, 6);
        pick(&mut g, |a| a.kind == "select" && a.rig == Some(0));
        assert_eq!((g.phase, g.tags), (Phase::Movement, 1));
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.deal.runner.hand, [id("paules_cafe").unwrap()]);
        assert_eq!(
            g.discard[RUNNER],
            ["dzmz_optimizer", "fermenter"].map(|name| id(name).unwrap())
        );
        assert_eq!((g.rig.trashed_program, g.rig.trashed_own), (None, None));
    }

    #[test]
    fn suppression_changes_only_on_the_first_and_last_active_copy_during_an_encounter() {
        let site = ("hq", true, 0);
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 10);
        g.points[0] = 4;
        g.servers.sites[0].ice.push(ice("boto", 1));
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g, 4);
        let e = g.run.as_mut().unwrap().encounter.as_mut().unwrap();
        e.reduction = 1;
        e.broken = 2;
        let state = |g: &Game| {
            let e = g.run.as_ref().unwrap().encounter.as_ref().unwrap();
            (crate::encounter::strength(e), e.broken)
        };
        assert_eq!(state(&g), (5, 2));
        for _ in 0..2 {
            crate::rig::place(&mut g, id("hush").unwrap(), 0, Some(site)).unwrap();
            assert_eq!(state(&g), (3, 2));
        }
        crate::rig::remove_source(&mut g, 0);
        assert_eq!(state(&g), (3, 2));
        crate::rig::remove_source(&mut g, 0);
        assert_eq!(state(&g), (5, 2));
    }

    #[test]
    fn program_replacement_restores_only_departing_ice_modifiers() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 20);
        g.servers.sites[0]
            .ice
            .extend([ice("tithe", 1), ice("ansel_1_0", 2)]);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g, 4);
        let strength = |g: &Game| {
            crate::encounter::strength(g.run.as_ref().unwrap().encounter.as_ref().unwrap())
        };
        let base = strength(&g);
        for (name, index) in [("monkeywrench", 0), ("botulus", 0), ("monkeywrench", 1)] {
            crate::rig::place(&mut g, id(name).unwrap(), 0, Some(("hq", true, index))).unwrap();
        }
        assert_eq!(strength(&g), base - 3);
        crate::rig::trash_programs(&mut g, &mut vec![2, 1]);
        assert_eq!(strength(&g), base - 1);
        crate::rig::trash_programs(&mut g, &mut vec![0]);
        assert_eq!(strength(&g), base);
    }

    #[test]
    fn rime_modifies_other_ice_only_while_its_text_is_active() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 4, 10);
        let server = &mut g.servers.sites[0];
        server.ice.push(ice("rime", 1));
        server.ice.push(ice("palisade", 2));
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g, 4);
        let strength = |g: &Game| {
            let e = g.run.as_ref().unwrap().encounter.as_ref().unwrap();
            let server = &g.servers.sites[0];
            let current = crate::encounter::strength(e);
            assert_eq!(e.site, ("hq", true, 1));
            assert_eq!(current, server.ice_strength(g, 1, server.rime_bonus(g)));
            current
        };
        let before = strength(&g);
        for _ in 0..2 {
            crate::rig::place(&mut g, id("hush").unwrap(), 0, Some(("hq", true, 0))).unwrap();
            assert_eq!(strength(&g), before - 1);
        }
        crate::rig::remove_source(&mut g, 0);
        assert_eq!(strength(&g), before - 1);
        rehost(&mut g, 0, ("hq", true, 1)).unwrap();
        assert_eq!(strength(&g), before);
        rehost(&mut g, 0, ("hq", true, 0)).unwrap();
        assert_eq!(strength(&g), before - 1);
        crate::rig::remove_source(&mut g, 0);
        assert_eq!(strength(&g), before);
    }

    #[test]
    fn moving_hush_restores_echo_and_disables_only_akhets_static_effects() {
        let mut g = crate::menu::test_game(Side::Runner, &["hush"], 4, 10);
        let mut echo = ice("echo", 1);
        echo.power = 2;
        let mut akhet = ice("akhet", 2);
        akhet.advancement = 3;
        let base = card(akhet.id).strength.unwrap();
        g.servers.sites[0].ice.push(echo);
        g.servers.sites[1].ice.push(akhet);
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g, 2);
        assert_eq!(g.servers.sites[1].ice_strength(&g, 0, 0), base + 3);
        assert!(crate::servers::roots::echo_listeners(&g).next().is_none());
        let mut through = g.clone();
        pick(&mut through, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut through, 4);
        assert_eq!(through.phase, Phase::EncounterIce);
        assert_eq!(
            through
                .run
                .as_ref()
                .unwrap()
                .encounter
                .as_ref()
                .unwrap()
                .count,
            0
        );
        pass(&mut through, 2);
        assert_eq!(through.phase, Phase::Movement);

        pick(&mut g, |a| a.kind == "ability" && a.id == id("hush").ok());
        pick(&mut g, |a| a.site == Some(("rd", true, 0)));
        pass(&mut g, 2);
        assert_eq!(
            crate::servers::roots::echo_listeners(&g).next(),
            Some(("hq", true, 0))
        );
        assert_eq!(g.servers.sites[0].ice[0].power, 2);
        assert_eq!(g.servers.sites[1].ice_strength(&g, 0, 0), base);
        let mut restored = g.clone();
        pick(&mut restored, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut restored, 4);
        assert_eq!(
            restored
                .run
                .as_ref()
                .unwrap()
                .encounter
                .as_ref()
                .unwrap()
                .count,
            2
        );
        pick(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        pass(&mut g, 4);
        let e = g.run.as_ref().unwrap().encounter.as_ref().unwrap();
        assert_eq!((e.count, e.printed_limit), (2, Some(2)));
        let balance = g.credits[0];
        pass(&mut g, 2);
        assert_eq!(g.credits[0], balance + 1);
        pick(&mut g, |a| a.site == Some(("rd", true, 0)));
        assert_eq!(g.servers.sites[1].ice[0].advancement, 4);
        assert!(g.run.is_none());
    }

    #[test]
    fn hush_blocks_only_its_ezam_swap_and_follows_the_host_when_swapped() {
        let hq = ("hq", true, 0);
        let rd = ("rd", true, 0);
        let mut g = crate::menu::test_game(Side::Runner, &["hush"], 4, 10);
        g.servers.sites[0].ice.push(ice("ezam", 1));
        g.servers.sites[1].ice.push(ice("ezam", 2));
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.site == Some(hq));
        pass(&mut g, 2);

        let mut run = g.clone();
        pick(&mut run, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut run, 4);
        let e = run.run.as_ref().unwrap().encounter.as_ref().unwrap();
        assert_eq!((e.count, e.printed_limit), (2, Some(2)));

        g.side = Side::Corp;
        g.active = Side::Corp;
        g.clicks[0] = 3;
        let swaps = |g: &Game| {
            let mut out = Vec::new();
            g.actions(&mut out);
            out.retain(|a| a.kind == "ability" && a.id == id("ezam").ok());
            out
        };
        let options = swaps(&g);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].site, Some(rd));
        let blocked = Action {
            site: Some(hq),
            ..options[0]
        };
        assert!(crate::servers::roots::activate(&mut g, blocked).is_err());
        g.apply(options[0]).unwrap();
        pick(&mut g, |a| a.site == Some(hq));
        assert_eq!(g.clicks[0], 2);
        assert!(attached(&g, rd, "hush"));
        pass(&mut g, 2);
        assert_eq!(swaps(&g), [blocked]);
    }

    #[test]
    fn hush_skips_waves_search_but_keeps_its_printed_harmonic_income() {
        for active in [false, true] {
            let mut g = crate::menu::test_game(Side::Runner, &["hush"], 4, 10);
            let site = ("hq", true, 0);
            let mut wave = ice("wave", 1);
            wave.rezzed = active;
            g.servers.sites[0].ice.push(wave);
            g.servers.sites[1].ice.push(ice("wave", 2));
            let mut hidden = ice("wave", 3);
            hidden.rezzed = false;
            g.servers.sites[2].ice.push(hidden);
            let approach = |g: &mut Game| {
                pick(g, |a| a.kind == "run" && a.server == Some("hq"));
                pass(g, 3);
                if !active {
                    pick(g, |a| a.kind == "rez" && a.site == Some(site));
                }
            };
            if !active {
                let mut plain = g.clone();
                approach(&mut plain);
                assert_eq!(plain.phase, Phase::IceRez);
            }
            pick(&mut g, |a| a.kind == "play");
            pick(&mut g, |a| a.site == Some(site));
            pass(&mut g, 2);
            approach(&mut g);
            assert_eq!(g.phase, Phase::ApproachIce);
            let balance = g.credits[0];
            pass(&mut g, if active { 1 } else { 2 });
            assert_eq!(g.phase, Phase::EncounterIce);
            pass(&mut g, 2);
            assert_eq!(g.phase, Phase::Movement);
            assert_eq!(g.credits[0], balance + 2);
        }
    }

    #[test]
    fn hush_skips_klevetnik_resource_prompt_but_preserves_end_the_run() {
        let mut g = crate::menu::test_game(Side::Runner, &["daily_casts", "hush"], 4, 10);
        let site = ("hq", true, 0);
        g.credits[0] = 20;
        g.servers.sites[0].ice.push(ice("klevetnik", 1));
        g.servers.sites[0].ice[0].rezzed = false;
        pick(&mut g, |a| {
            a.kind == "play" && a.id == id("daily_casts").ok()
        });
        pass(&mut g, 2);
        let mut plain = g.clone();
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.site == Some(site));
        pass(&mut g, 2);
        for state in [&mut g, &mut plain] {
            pick(state, |a| a.kind == "run" && a.server == Some("hq"));
            pass(state, 3);
            pick(state, |a| a.kind == "rez" && a.site == Some(site));
        }
        assert_eq!(plain.phase, Phase::IceRez);
        assert_eq!(g.phase, Phase::ApproachIce);
        pass(&mut g, 4);
        assert!(g.run.is_none());
    }
}
