//! Multi-card choices retain the original zone order until the player has
//! committed the selection. Action rows never carry private deck offsets.
use super::*;
use crate::encounter::row;
use crate::servers::{Site, roots};

const TYPES: [&str; 4] = ["event", "hardware", "program", "resource"];
const CLEARANCE: [&str; 4] = [GAIN, "draw-2-cards", "gain-1-click", "install-a-non-agenda"];

/// Validate and resolve from the same instruction map. An encounter-only
/// prompt cannot be silently dropped or use a nonexistent run as its parent.
enum UnleashRow {
    Immediate(row::Arrow),
    Packet(row::Packet),
    Trash(row::Trash),
    #[cfg(feature = "catalog-probe")]
    Bounce,
    Advance,
    DrawTwo,
    Semak,
}

impl UnleashRow {
    fn printed(name: &str, index: u8) -> Option<Self> {
        if let Some(arrow) = row::Arrow::printed(name, index) {
            return Some(Self::Immediate(arrow));
        }
        if let Some(packet) = row::Packet::outside_run(name, index) {
            return Some(Self::Packet(packet));
        }
        match row::Prompt::printed(name, index) {
            #[cfg(feature = "catalog-probe")]
            Some(row::Prompt::Bounce) => Some(Self::Bounce),
            Some(row::Prompt::Advance) => Some(Self::Advance),
            Some(row::Prompt::Trash(target)) => Some(Self::Trash(target)),
            Some(row::Prompt::Draw(row::Draw::Optional(2))) => Some(Self::DrawTwo),
            None if (name, index) == ("semak_samun", 0) => Some(Self::Semak),
            _ => None,
        }
    }
}

pub(super) fn supported(name: &str) -> bool {
    matches!(
        name,
        "red_level_clearance"
            | "game_over"
            | "scapegoat"
            | "simulation_reset"
            | "extract"
            | "mutually_assured_destruction"
            | "realloc"
            | "touch_ups"
            | "big_deal"
            | "complete_image"
            | "secure_and_protect"
            | "unleash"
    )
}

pub(super) fn play(g: &mut Game, name: &str) -> Result<(), &'static str> {
    if matches!(name, "extract" | "realloc" | "red_level_clearance")
        && card(g.identities[0]).id == "the_zwicky_group_invisible_hands"
    {
        return Err("Unsupported Zwicky operation payout");
    }
    match name {
        "scapegoat" => g.side = Side::Runner,
        "extract" => g.credits[0] += 6,
        "unleash" => return remove_tags(g, 1, TagEffect::Unleash),
        "red_level_clearance" => g.modes_left = 2,
        _ => {}
    }
    after_cost(g, name)
}

pub(super) fn after_cost(g: &mut Game, name: &str) -> Result<(), &'static str> {
    let mut actions = Vec::new();
    options(g, name, &mut actions);
    if actions.is_empty() {
        // Both operations still shuffle R&D when the first pick has no targets.
        if matches!(name, "simulation_reset" | "secure_and_protect") {
            shuffle(g);
        }
        finish(g);
    }
    Ok(())
}

fn sites(g: &Game) -> impl Iterator<Item = (Site, &servers::Installed)> {
    g.servers.iter().flat_map(|s| {
        [(true, &s.ice), (false, &s.root)]
            .into_iter()
            .flat_map(move |(ice, row)| {
                row.iter()
                    .enumerate()
                    .map(move |(i, p)| ((s.id, ice, i), p))
            })
    })
}

fn candidate(g: &Game, i: usize) -> bool {
    let id = g.rig.pieces[i].id;
    !g.effect.selected.contains(&i)
        && !crate::rig::programs::matches(id, "icebreaker")
        && TYPES
            .iter()
            .zip(CARD_TYPES)
            .any(|(&t, k)| Some(t) == g.effect.mode && k == card(id).kind)
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    let pick = Action {
        kind: "select",
        ..Default::default()
    };
    let ask = Action {
        kind: "choice",
        ..Default::default()
    };
    match name {
        "complete_image" => {
            for id in 1..=crate::catalog::count() as CardId {
                let named = match g.menu_pool {
                    Some(pool) => pool.nameable(id),
                    None => !card(id).side.is_corp() && card(id).kind != Kind::Identity,
                };
                if named {
                    out.push(Action {
                        id: Some(id),
                        name_only: true,
                        ..ask
                    })
                }
            }
        }
        "secure_and_protect" => {
            if g.effect.recovered.is_some() {
                for s in g.servers.iter().take(3) {
                    out.push(Action {
                        server: Some(s.id),
                        credit_cost: Some((s.ice.len() as i16 - 3).max(0)),
                        purpose: Some("install"),
                        ..ask
                    })
                }
            } else {
                for (i, &id) in g.deal.corp.deck.iter().enumerate() {
                    if card(id).kind == Kind::Ice {
                        out.push(Action {
                            id: Some(id),
                            stack_slot: Some(i),
                            ..pick
                        })
                    }
                }
                out.sort_by_key(crate::menu::search_key);
                if !out.is_empty() {
                    out.push(choice("decline", None));
                }
            }
        }
        "simulation_reset" => {
            let recycle = g.effect.mode.is_some();
            let pile = if recycle {
                &g.discard[0]
            } else {
                &g.deal.corp.hand
            };
            for (i, &id) in pile.iter().enumerate() {
                if !g.effect.selected.contains(&i) {
                    out.push(Action {
                        id: Some(id),
                        hand: (!recycle).then_some(i),
                        archives: recycle.then_some(i),
                        purpose: Some(if recycle { "recycle" } else { "trash" }),
                        ..pick
                    });
                }
            }
            if !recycle && !out.is_empty() {
                out.push(choice("decline", Some("trash")));
            }
        }
        "red_level_clearance" if g.effect.mode.is_none() => {
            out.extend(
                CLEARANCE
                    .into_iter()
                    .filter(|&m| Some(m) != g.effect.first_mode)
                    .map(|m| choice(m, Some("mode"))),
            );
        }
        "red_level_clearance" => {
            if let Some(i) = g.effect.hand {
                let start = out.len();
                servers::quotes(
                    g,
                    Action {
                        id: Some(g.deal.corp.hand[i]),
                        purpose: Some("install"),
                        ..ask
                    },
                    out,
                );
                // The pending card is the focus. Destinations only quote
                // the server and cost, without another card selection.
                for option in &mut out[start..] {
                    option.id = None;
                }
            } else {
                for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                    if card(id).kind != Kind::Agenda && servers::can_install(g, id) {
                        out.push(Action {
                            id: Some(id),
                            hand: Some(i),
                            purpose: Some("install"),
                            credit_cost: (card(id).kind != Kind::Ice).then_some(0),
                            ..pick
                        });
                    }
                }
            }
        }
        "game_over" if g.effect.mode.is_none() => {
            out.extend(TYPES.map(|t| choice(t, None)));
            // An identity is a legal name but never installed in the rig.
            if g.menu_pool.is_some() {
                out.push(choice("identity", None));
            }
        }
        "scapegoat" if g.effect.mode.is_none() => out.extend(text_pair()),
        "scapegoat" | "game_over" => {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if name == "scapegoat" || candidate(g, i) {
                    out.push(Action {
                        id: Some(p.id),
                        rig: Some(i),
                        ..pick
                    })
                }
            }
            if name == "game_over" && !out.is_empty() {
                out.push(choice("decline", None));
            }
        }
        "big_deal" if g.effect.site.is_some() => out.extend([true, false].map(|b| Action {
            answer: Some(b),
            ..ask
        })),
        "touch_ups" if g.effect.mode == Some("type") => {
            out.extend(type_choices(operation_types(g)));
        }
        "touch_ups" if g.effect.mode.is_some() => {
            let kind = operation_types(g)[g.effect.hand.unwrap()];
            for (i, &id) in g.deal.runner.hand.iter().enumerate() {
                if !g.effect.selected.contains(&i) && card(id).kind == kind {
                    out.push(Action {
                        id: Some(id),
                        stack_slot: Some(i),
                        ..ask
                    });
                }
            }
            if !out.is_empty() {
                out.push(choice("decline", None));
            }
        }
        "unleash" if g.effect.unleash_trash.is_some() => {
            g.effect.unleash_trash.unwrap().options(g, out);
        }
        #[cfg(feature = "catalog-probe")]
        "unleash" if g.effect.mode == Some("bounce") => row::bounce_options(g, out),
        "unleash" if g.effect.mode == Some("advance") => {
            row::Advance::Optional.options(g, out);
        }
        "unleash" if g.effect.mode == Some("semak") => {
            out.extend(["end", "damage"].map(|mode| choice(mode, Some("mode"))));
        }
        "unleash" if g.effect.mode == Some("draw") => {
            out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                purpose: Some("draw"),
                ..ask
            }));
        }
        "unleash" if g.effect.site.is_some() => {
            let p = g.servers.get(g.effect.site.unwrap()).unwrap();
            for i in 0..card(p.id).printed.rows {
                out.push(Action {
                    contribution: Some(i16::from(i)),
                    purpose: Some("fireSub"),
                    ..ask
                })
            }
            out.push(choice("decline", Some("fireSub")));
        }
        _ => {
            for (site, p) in sites(g) {
                if g.effect.sites.contains(&site) {
                    continue;
                }
                let purpose = match name {
                    "realloc" if site.1 && p.rezzed => Some("derez"),
                    "extract" => Some("trash"),
                    "mutually_assured_destruction" if p.rezzed => Some("trash"),
                    "big_deal" => Some("advance"),
                    "touch_ups" if servers::advanceable(p) => Some("advance"),
                    "unleash" if site.1 && !p.rezzed => None,
                    _ => continue,
                };
                out.push(Action {
                    site: Some(site),
                    id: Some(p.id),
                    purpose,
                    ..pick
                });
            }
            if name == "big_deal" {
                out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
                    id: Some(p.id),
                    purpose: Some("advance"),
                    rig: Some(i),
                    ..pick
                }));
            }
            if !out.is_empty() && matches!(name, "extract" | "mutually_assured_destruction") {
                out.push(choice("decline", Some("trash")));
            }
        }
    }
}

fn collect(g: &mut Game, name: &str) -> bool {
    let mut actions = Vec::new();
    options(g, name, &mut actions);
    !actions.is_empty()
}

fn reset(g: &mut Game, a: Action) -> Result<bool, &'static str> {
    if g.effect.mode.is_none() {
        if let Some(i) = a.hand {
            g.effect.selected.push(i);
            if g.effect.selected.len() < 5.min(g.deal.corp.hand.len()) {
                return Ok(true);
            }
        }
        if g.effect.selected.is_empty() {
            // The recycle step still shuffles R&D with zero targets.
            shuffle(g);
            return Ok(false);
        }
        let slots = std::mem::take(&mut g.effect.selected);
        g.modes_left = slots.len();
        crate::reactions::hq::trash(g, &slots, false, |g| {
            g.effect.mode = Some("recycle");
            Ok(())
        })?;
        return Ok(true);
    }
    g.effect.selected.push(a.archives.unwrap());
    if g.effect.selected.len() != g.modes_left {
        return Ok(true);
    }
    let mut slots = std::mem::take(&mut g.effect.selected);
    for &i in &slots {
        g.deal.corp.deck.insert(0, g.discard[0][i]);
    }
    slots.sort_unstable();
    for i in slots.into_iter().rev() {
        g.discard[0].remove(i);
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
    }
    shuffle(g);
    Ok(!draw_corp(g, g.modes_left))
}

// Realloc gains and derezzes each selected ice in turn. The second
// payment waits until Saci reactions to the previous ice have resolved.
fn realloc(g: &mut Game) -> Result<(), &'static str> {
    let Some(site) = g.effect.sites.pop() else {
        finish(g);
        return Ok(());
    };
    let ice = g.servers.get_mut(site).ok_or("Derez target disappeared")?;
    g.credits[0] += card(ice.id).cost.unwrap_or(0);
    ice.derez();
    ice.seen = true;
    crate::rig::hosts::after_derez(g, site, realloc)
}

fn targets(g: &mut Game, name: &str, a: Action) -> Result<bool, &'static str> {
    if let Some(site) = a.site {
        g.effect.sites.push(site);
        if (name == "mutually_assured_destruction"
            || (name == "realloc" && g.effect.sites.len() < 2))
            && collect(g, name)
        {
            return Ok(true);
        }
    }
    let mut chosen = std::mem::take(&mut g.effect.sites);
    if chosen.is_empty() {
        return Ok(false);
    }
    if name == "realloc" {
        chosen.reverse();
        g.effect.sites = chosen;
        realloc(g)?;
        return Ok(true);
    }
    if roots::active(g, None, "storgotic_resonator") {
        return Err("Unsupported simultaneous Corp trash effects");
    }
    if name == "extract" {
        // The operation stays in play until any Ob search, installation
        // and rez have completed. Only then pay its three credits.
        roots::turn::trash(g, chosen[0], roots::turn::AfterTrash::Extract)?;
        return Ok(g.phase == Phase::Identity);
    }
    if card(g.identities[0]).id.starts_with("ob_") {
        return Err("Unsupported simultaneous Corp trash effects");
    }
    let count = chosen.len();
    while !chosen.is_empty() {
        let site = chosen.remove(0);
        let p = g.servers.get(site).ok_or("Missing Corp trash target")?;
        if p.rezzed
            && matches!(
                card(p.id).id.as_str(),
                "vaporframe_fabricator" | "nanoetching_matrix" | "calvin_b4l3y"
            )
        {
            return Err("Unsupported simultaneous asset trash effect");
        }
        roots::trash_installed(g, site);
        for (s, ice, i) in &mut chosen {
            if (*s, *ice) == (site.0, site.1) && *i > site.2 {
                *i -= 1;
            }
        }
    }
    let interrupted = crate::identity::take_tags(g, count as u8)?;
    Ok(interrupted)
}

pub(super) fn clearance(g: &mut Game) {
    g.effect.mode = None;
    g.effect.hand = None;
    g.modes_left -= 1;
    if g.modes_left == 0 {
        finish(g);
    } else {
        g.phase = Phase::Effect;
    }
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    let mut rows = vec![];
    options(g, name, &mut rows);
    if !rows.contains(&a) {
        return Err("Invalid operation selection");
    }
    match name {
        "red_level_clearance" => {
            if let Some(i) = g.effect.hand {
                return servers::operation_install(
                    g,
                    Action {
                        hand: Some(i),
                        id: Some(g.deal.corp.hand[i]),
                        ..a
                    },
                );
            }
            if let Some(i) = a.hand {
                g.effect.hand = Some(i);
                return Ok(());
            }
            g.effect.first_mode = a.mode;
            match a.mode.unwrap() {
                GAIN => g.credits[0] += 2,
                "draw-2-cards" => {
                    if !draw_corp(g, 2) {
                        return Ok(());
                    }
                }
                "gain-1-click" => g.clicks[0] += 1,
                _ => {
                    g.effect.mode = Some("install");
                    if collect(g, name) {
                        return Ok(());
                    }
                }
            }
            clearance(g);
            return Ok(());
        }
        "simulation_reset" => {
            if reset(g, a)? {
                return Ok(());
            }
        }
        "complete_image" => {
            if g.run.is_some() {
                return Err("Unsupported Complete Image during a run");
            }
            let named = a.id.ok_or("Missing Complete Image name")?;
            let start = g.discard[1].len();
            if crate::encounter::take(
                g,
                1,
                false,
                Side::Corp,
                crate::encounter::Resume::CompleteImage(named),
            )? || g.discard[1].get(start) == Some(&named)
            {
                return Ok(());
            }
        }
        "secure_and_protect" => {
            if let Some(id) = g.effect.recovered {
                return servers::operation_install(g, Action { id: Some(id), ..a });
            }
            g.effect.recovered = a.stack_slot.map(|i| g.deal.corp.deck.remove(i));
            shuffle(g);
            if g.effect.recovered.is_some() {
                crate::identity::reveal(g);
                return Ok(());
            }
        }
        "extract" | "mutually_assured_destruction" | "realloc" => {
            if targets(g, name, a)? {
                return Ok(());
            }
        }
        "big_deal" if a.answer.is_some() => {
            if a.answer == Some(true) {
                // The whole score window owns the operation until both seats
                // have finished. A terminal win interrupts that continuation.
                return crate::corp::score(g, g.effect.site.unwrap());
            }
        }
        "big_deal" | "touch_ups" if g.effect.mode.is_none() => {
            if let Some(site) = a.site {
                let p = g
                    .servers
                    .get_mut(site)
                    .ok_or("Missing advancement target")?;
                p.advancement = p
                    .advancement
                    .checked_add(if name == "big_deal" { 4 } else { 2 })
                    .ok_or("Advancement overflow")?;
                if name == "touch_ups" {
                    g.effect.mode = Some("type");
                    return Ok(());
                }
                let p = g.servers.get(site).unwrap();
                if card(p.id).kind == Kind::Agenda
                    && p.advancement >= servers::requirement(g, p.id).unwrap_or(u8::MAX)
                    && g.servers.score_lock_turn != Some(g.serial)
                    && !g.servers.teia_no_score(site, g.serial)
                    && !(p.serial == g.serial
                        && (p.extra.mitosis || card(p.id).id == "vulnerability_audit"))
                {
                    g.effect.site = Some(site);
                    return Ok(());
                }
            } else {
                g.rig.pieces[a.rig.unwrap()].advancement += 4;
            }
        }
        "touch_ups" => {
            if let Some(k) = a.runner_type {
                reveal_grip(g);
                g.effect.mode = Some("grip");
                g.effect.hand = Some(k as usize);
                if collect(g, name) {
                    return Ok(());
                }
            } else {
                if let Some(i) = a.stack_slot {
                    g.effect.selected.push(i);
                    if g.effect.selected.len() < 2 && collect(g, name) {
                        return Ok(());
                    }
                }
                let mut slots = std::mem::take(&mut g.effect.selected);
                if !slots.is_empty() {
                    for &i in &slots {
                        g.deal.runner.deck.insert(0, g.deal.runner.hand[i]);
                    }
                    slots.sort_unstable();
                    for i in slots.into_iter().rev() {
                        g.deal.runner.hand.remove(i);
                    }
                    shuffle_stack(g);
                }
            }
        }
        "game_over" => {
            g.side = Side::Runner;
            if g.effect.mode.is_none() {
                g.effect.mode = a.mode;
            }
            if let Some(i) = a.rig {
                g.credits[1] -= 3;
                g.effect.selected.push(i);
            }
            if a.mode != Some("decline") && g.credits[1] >= 3 && collect(g, name) {
                return Ok(());
            }
            let targets: Vec<_> = (0..g.rig.pieces.len())
                .filter(|&i| candidate(g, i))
                .collect();
            return roots::utility::effect_trash(g, &targets, publicity);
        }
        "scapegoat" => {
            if a.first_option == Some(true) {
                g.bad_pub = g.bad_pub.saturating_sub(2);
            } else if let Some(i) = a.rig {
                use crate::rig::hosts::{Destination, return_from_effect};
                return return_from_effect(g, i, Destination::Stack, |g| {
                    shuffle_stack(g);
                    finish(g);
                    Ok(())
                });
            } else if !g.rig.pieces.is_empty() {
                g.side = Side::Corp;
                g.effect.mode = Some("shuffle");
                return Ok(());
            }
        }
        "unleash" => {
            if g.run.is_some() {
                return Err("Unsupported Unleash during a run");
            }
            #[cfg(feature = "catalog-probe")]
            if g.effect.mode == Some("bounce") {
                return row::standalone_bounce(g, a, |g| {
                    finish(g);
                    Ok(())
                });
            }
            if let Some(target) = g.effect.unleash_trash.take() {
                match target.answer(a)? {
                    row::TrashAction::End => {}
                    row::TrashAction::Choose(next) => {
                        g.effect.unleash_trash = Some(next);
                        return Ok(());
                    }
                    row::TrashAction::Target(slot) => {
                        return target.standalone(g, slot, |g| {
                            finish(g);
                            Ok(())
                        });
                    }
                }
            } else if g.effect.mode == Some("advance") {
                row::Advance::Optional.resolve(g, a)?;
            } else if g.effect.mode == Some("semak") {
                // Choosing to end a nonexistent run is legal and does nothing.
                if a.mode == Some("damage")
                    && crate::encounter::pay_net_damage(g, 3, crate::encounter::Resume::Operation)?
                {
                    return Ok(());
                }
            } else if g.effect.mode == Some("draw") {
                if a.answer == Some(true) && !draw_corp(g, 2) {
                    return Ok(());
                }
            } else if let Some(site) = a.site {
                let id = g.servers.get(site).unwrap().id;
                let c = card(id);
                // Only supported printed instructions may fire outside a run.
                if c.unique
                    || c.printed.rows == 0
                    || (0..c.printed.rows).any(|i| UnleashRow::printed(&c.id, i).is_none())
                {
                    return Err("Unsupported Unleash rez or subroutine");
                }
                return rez::start(g, site, 0, rez::Then::Subroutine);
            }
            if let Some(row) = a.contribution {
                let site = g.effect.site.ok_or("Missing Unleash target")?;
                let p = g.servers.get(site).ok_or("Missing Unleash ice")?;
                let index = u8::try_from(row).map_err(|_| "Invalid Unleash subroutine")?;
                match UnleashRow::printed(&card(p.id).id, index)
                    .ok_or("Unsupported Unleash subroutine")?
                {
                    UnleashRow::Immediate(arrow) => {
                        // Only the end-run request is inert outside a run.
                        arrow.fire(g);
                    }
                    UnleashRow::Packet(packet) => {
                        if packet.fire(g, crate::encounter::Resume::Operation)? {
                            return Ok(());
                        }
                    }
                    UnleashRow::Trash(target) => {
                        // With no eligible target, an automatic end-run request
                        // also does nothing. Never synthesize an encounter.
                        if target.targets(g).next().is_some() {
                            g.effect.unleash_trash = Some(target);
                            g.side = target.side();
                            return Ok(());
                        }
                    }
                    #[cfg(feature = "catalog-probe")]
                    UnleashRow::Bounce => {
                        if !g.rig.pieces.is_empty() {
                            g.effect.mode = Some("bounce");
                            return Ok(());
                        }
                    }
                    UnleashRow::Advance => {
                        g.effect.mode = Some("advance");
                        return Ok(());
                    }
                    UnleashRow::Semak => {
                        g.side = Side::Runner;
                        g.effect.mode = Some("semak");
                        return Ok(());
                    }
                    UnleashRow::DrawTwo => {
                        g.effect.mode = Some("draw");
                        return Ok(());
                    }
                }
            }
        }
        _ => return Err("Unsupported operation selection"),
    }
    finish(g);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn choose(g: &mut Game, accepts: impl Fn(&Action) -> bool) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(menu.into_iter().find(accepts).unwrap()).unwrap();
    }

    #[test]
    fn extract_waits_for_ob_before_paying_and_discarding_the_operation() {
        let mut g = test_game(Side::Corp, &["the_holo_man", "extract"], 3, 10);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        choose(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        g.servers.sites[3].root[0].rezzed = true;
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        choose(&mut g, |a| a.kind == "play");
        let before = g.credits[0];
        choose(&mut g, |a| a.kind == "select");
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(g.credits[0], before);
        assert_eq!(g.discard[0], [id("the_holo_man").unwrap()]);
        for accept in [false, true] {
            let mut b = g.clone();
            b.deal.corp.deck.clear();
            choose(&mut b, |a| a.answer == Some(accept));
            assert_eq!(b.phase, Phase::Response);
            assert_eq!(b.credits[0], before + 3);
            assert_eq!(b.identity.corp_used == Some(b.serial), accept);
            assert_eq!(
                b.discard[0],
                [id("the_holo_man").unwrap(), id("extract").unwrap()]
            );
        }
    }

    #[test]
    fn extract_trashing_a_facedown_card_leaves_ob_available() {
        let mut g = test_game(Side::Corp, &["superdeep_borehole", "extract"], 3, 10);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        choose(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        choose(&mut g, |a| a.kind == "play");
        let before = g.credits[0];
        choose(&mut g, |a| a.kind == "select");
        assert_eq!(g.phase, Phase::Response);
        assert!(g.identity.ob.is_none());
        assert_eq!(g.credits[0], before + 3);
        assert_eq!(
            g.discard[0],
            [id("superdeep_borehole").unwrap(), id("extract").unwrap()]
        );
    }

    #[test]
    fn unleash_rezzes_for_free_and_only_fires_the_chosen_row_outside_a_run() {
        for (ice, row, loss) in [
            ("virtual_service_agent", None, 0),
            ("virtual_service_agent", Some(0), 1),
            ("whitespace", Some(0), 3),
            ("whitespace", Some(1), 0),
        ] {
            let mut g = test_game(Side::Corp, &[ice, "unleash"], 3, 0);
            g.tags = 1;
            g.credits[1] = 4;
            choose(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
            for _ in 0..2 {
                choose(&mut g, |a| a.kind == "continue");
            }
            choose(&mut g, |a| a.kind == "play");
            choose(&mut g, |a| a.kind == "select");
            assert_eq!(crate::effects::focus(&g)["id"], ice);
            assert!(g.servers.sites[0].ice[0].rezzed);
            assert_eq!((g.tags, g.credits), (0, [0, 4]));
            choose(&mut g, |a| {
                a.purpose == Some("fireSub") && a.contribution == row
            });
            assert_eq!(g.credits, [0, 4 - loss]);
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.discard[0], [id("unleash").unwrap()]);
        }
    }

    fn unleashed(ice: &str) -> Game {
        let mut g = test_game(Side::Corp, &[ice, "unleash"], 3, 0);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.tags = 1;
        g.deal.runner.hand = vec![id("strike_fund").unwrap()];
        choose(&mut g, |a| a.kind == "play" && a.server == Some("rd"));
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        choose(&mut g, |a| a.kind == "play");
        choose(&mut g, |a| a.kind == "select");
        assert_eq!(crate::effects::focus(&g)["id"], ice);
        g
    }

    #[test]
    fn unleash_syailendra_can_advance_itself_another_ice_or_neither() {
        let mut g = unleashed("syailendra");
        let source = ("rd", true, 0);
        let mut other = g.servers.get(source).unwrap().clone();
        other.rezzed = false;
        other.instance = 2;
        other.id = id("pharos").unwrap();
        g.servers.sites[0].ice.push(other.clone());
        other.instance = 3;
        other.id = id("palisade").unwrap();
        g.servers.sites[0].ice.push(other);
        let mut loss = g.clone();
        loss.credits[1] = 3;
        choose(&mut loss, |a| a.contribution == Some(1));
        assert_eq!((loss.phase, loss.credits[1]), (Phase::Response, 1));
        let mut net = g.clone();
        choose(&mut net, |a| a.contribution == Some(2));
        assert_eq!(net.phase, Phase::Damage);
        choose(&mut net, |a| a.answer == Some(false));
        assert_eq!(net.discard[1], [id("strike_fund").unwrap()]);
        assert_eq!(net.phase, Phase::Response);

        choose(&mut g, |a| a.contribution == Some(0));
        assert_eq!(crate::effects::focus(&g)["id"], "syailendra");
        assert_eq!(g.resolving, id("unleash").ok());
        let mut targets = Vec::new();
        g.actions(&mut targets);
        assert!(targets.iter().all(|a| a.purpose == Some("advance")));
        let hq = ("hq", true, 0);
        assert_eq!(
            targets.iter().map(|a| a.site).collect::<Vec<_>>(),
            [Some(hq), Some(source), None]
        );
        assert_eq!(targets[2].mode, Some("decline"));
        for a in targets {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            for site in [hq, source] {
                assert_eq!(
                    branch.servers.get(site).unwrap().advancement,
                    u8::from(a.site == Some(site))
                );
            }
            assert!(branch.run.is_none() && branch.resolving.is_none());
            assert_eq!(branch.credits, g.credits);
            assert_eq!(branch.discard[0], [id("unleash").unwrap()]);
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
        }
    }

    #[test]
    fn unleashed_anvil_returns_to_corp_after_the_runner_chooses_what_to_trash() {
        let mut g = unleashed("anvil");
        let mut runner = test_game(Side::Runner, &["marjanah"], 4, 10);
        choose(&mut runner, |a| a.kind == "play");
        g.rig = runner.rig;
        choose(&mut g, |a| a.contribution == Some(1));
        assert_eq!((g.phase, g.side), (Phase::Effect, Side::Runner));
        assert_eq!(crate::effects::focus(&g)["id"], "anvil");
        choose(&mut g, |a| a.rig == Some(0) && a.purpose == Some("trash"));
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        assert_eq!(g.discard[1], [id("marjanah").unwrap()]);
        assert_eq!(g.discard[0], [id("unleash").unwrap()]);
        assert!(g.run.is_none());
    }

    #[test]
    fn unleash_waits_for_memory_before_discarding_the_operation() {
        let mut g = unleashed("anvil");
        for name in ["dzmz_optimizer", "stargate", "leech", "stargate"] {
            crate::rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        choose(&mut g, |a| a.contribution == Some(1));
        choose(&mut g, |a| a.rig == Some(0));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert_eq!(g.resolving, id("unleash").ok());
        assert!(g.discard[0].is_empty());
        choose(&mut g, |a| a.rig == Some(1));
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        assert!(g.run.is_none() && g.resolving.is_none());
        assert_eq!(g.discard[0], [id("unleash").unwrap()]);
        assert_eq!(
            g.discard[1],
            [id("dzmz_optimizer").unwrap(), id("leech").unwrap()]
        );
    }

    #[test]
    fn unleashed_ballista_waits_for_a_program_without_starting_a_run() {
        let mut g = unleashed("ballista");
        let mut runner = test_game(Side::Runner, &["t400_memory_diamond", "marjanah"], 4, 10);
        choose(&mut runner, |a| a.id == id("t400_memory_diamond").ok());
        for _ in 0..2 {
            choose(&mut runner, |a| a.kind == "continue");
        }
        let mut empty = g.clone();
        empty.rig = runner.rig.clone();
        choose(&mut empty, |a| a.contribution == Some(0));
        assert_eq!(empty.phase, Phase::Response);
        assert_eq!(empty.rig.pieces.len(), 1);

        choose(&mut runner, |a| a.id == id("marjanah").ok());
        g.rig = runner.rig;
        choose(&mut g, |a| a.contribution == Some(0));
        let mut end = g.clone();
        choose(&mut end, |a| a.mode == Some("end"));
        assert_eq!((end.phase, end.side), (Phase::Response, Side::Corp));
        assert_eq!(end.rig.pieces.len(), 2);

        choose(&mut g, |a| a.mode == Some("trash"));
        assert!(g.run.is_none());
        assert_eq!(g.resolving, id("unleash").ok());
        assert_eq!(crate::effects::focus(&g)["id"], "ballista");
        let mut targets = Vec::new();
        g.actions(&mut targets);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].rig, Some(1));
        g.apply(targets[0]).unwrap();
        assert_eq!(g.discard[1], [id("marjanah").unwrap()]);
        assert_eq!(g.discard[0], [id("unleash").unwrap()]);
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
    }

    #[test]
    fn unleash_pharos_preserves_both_ends_and_waits_only_for_the_tag_reaction() {
        let g = unleashed("pharos");
        let mut rows = Vec::new();
        g.actions(&mut rows);
        assert!(rows.iter().all(|a| a.purpose == Some("fireSub")));
        assert_eq!(
            rows.iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(0), Some(1), Some(2), None]
        );
        for a in rows {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            if a.contribution == Some(0) {
                assert_eq!((branch.phase, branch.tags), (Phase::Identity, 1));
                assert_eq!(branch.resolving, id("unleash").ok());
                choose(&mut branch, |a| a.mode == Some("gain"));
                assert_eq!(branch.credits[0], 2);
            } else {
                assert_eq!((branch.tags, branch.credits[0]), (0, 0));
            }
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert!(branch.run.is_none());
            assert_eq!(branch.discard[0], [id("unleash").unwrap()]);
        }
    }

    #[test]
    fn unleash_tithe_damage_resumes_the_operation_after_strike_fund() {
        let mut g = unleashed("tithe");
        let before = g.credits[1];
        choose(&mut g, |a| a.contribution == Some(0));
        assert_eq!((g.phase, g.side), (Phase::Damage, Side::Runner));
        assert_eq!(g.resolving, id("unleash").ok());
        choose(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.credits[1], before + 2);
        assert_eq!(g.discard[1], [id("strike_fund").unwrap()]);
        assert_eq!(g.discard[0], [id("unleash").unwrap()]);
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        assert!(g.run.is_none());
    }

    #[test]
    fn unleash_skips_only_the_run_followup_after_diviner_or_karuna_damage() {
        for (ice, index, damage) in [("diviner", 0, 1), ("karuna", 0, 2), ("karuna", 1, 2)] {
            let mut g = unleashed(ice);
            // Lose Strike Fund exactly once, regardless of damage order.
            if damage == 2 {
                g.deal.runner.hand.push(id("sure_gamble").unwrap());
            }
            let before = g.credits[1];
            choose(&mut g, |a| a.contribution == Some(index));
            assert_eq!((g.phase, g.side), (Phase::Damage, Side::Runner));
            assert_eq!(g.resolving, id("unleash").ok());
            assert_eq!(g.discard[1].len(), damage);
            choose(&mut g, |a| a.answer == Some(true));
            assert_eq!(g.credits[1], before + 2);
            assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
            assert_eq!(g.discard[0], [id("unleash").unwrap()]);
            assert!(g.run.is_none() && g.resolving.is_none());
        }
    }

    #[test]
    fn unleashed_karuna_may_be_declined_or_flatline_before_any_jack_out() {
        let mut g = unleashed("karuna");
        let mut decline = g.clone();
        choose(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!(decline.phase, Phase::Response);
        assert_eq!(decline.deal.runner.hand, [id("strike_fund").unwrap()]);
        choose(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.winner, Some(Side::Corp));
        assert!(g.run.is_none());
    }

    #[test]
    fn unleash_semak_offers_an_ineffective_end_or_runner_paid_damage() {
        let mut g = test_game(Side::Corp, &["semak_samun", "unleash"], 3, 0);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        g.tags = 1;
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
        choose(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        for _ in 0..2 {
            choose(&mut g, |a| a.kind == "continue");
        }
        choose(&mut g, |a| a.kind == "play");
        choose(&mut g, |a| a.kind == "select");
        choose(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.side, Side::Runner);
        assert!(g.run.is_none());
        let mut end = g.clone();
        choose(&mut end, |a| a.mode == Some("end"));
        assert_eq!(end.deal.runner.hand.len(), 3);
        assert_eq!((end.phase, end.side), (Phase::Response, Side::Corp));
        choose(&mut g, |a| a.mode == Some("damage"));
        assert_eq!(g.discard[1].len(), 3);
        assert_eq!(g.servers.clone_power, 0);
        assert_eq!(g.discard[0], [id("unleash").unwrap()]);
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
    }

    #[test]
    fn unleash_tsarevna_resolves_each_text_without_an_encounter() {
        for row in 0..3 {
            let mut g = test_game(Side::Corp, &["unsmiling_tsarevna", "unleash"], 3, 0);
            g.tags = 1;
            g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
            choose(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
            for _ in 0..2 {
                choose(&mut g, |a| a.kind == "continue");
            }
            choose(&mut g, |a| a.kind == "play");
            choose(&mut g, |a| a.kind == "select");
            assert_eq!(
                crate::effects::focus_source(&g),
                Some(crate::tensor::focus::Source::Site(("hq", true, 0)))
            );
            choose(&mut g, |a| a.contribution == Some(row));
            if row == 2 {
                choose(&mut g, |a| {
                    a.answer == Some(true) && a.purpose == Some("draw")
                });
            }
            assert_eq!(g.tags, u8::from(row == 0));
            assert_eq!(g.deal.corp.hand.len(), if row == 2 { 2 } else { 0 });
            assert_eq!(g.deal.runner.hand.len(), if row == 1 { 1 } else { 3 });
            assert_eq!(g.phase, Phase::Response);
        }
    }

    #[test]
    fn complete_image_repeats_only_after_the_named_cards_damage_reaction_finishes() {
        let mut g = test_game(Side::Corp, &["complete_image"], 3, 20);
        g.points[1] = 3;
        g.success = true;
        g.deal.runner.hand = vec![id("strike_fund").unwrap(); 2];
        choose(&mut g, |a| a.kind == "play");
        let before = g.credits[1];
        for (guess, accept) in [("strike_fund", true), ("carnivore", false)] {
            choose(&mut g, |a| a.id == id(guess).ok());
            assert_eq!((g.phase, g.side), (Phase::Damage, Side::Runner));
            assert_eq!(g.resolving, id("complete_image").ok());
            assert_eq!(g.clicks[0], 2);
            choose(&mut g, |a| a.answer == Some(accept));
            assert_eq!(g.credits[1], before + 2);
            assert_eq!(g.side, Side::Corp);
            if accept {
                assert_eq!(g.phase, Phase::Effect);
                assert!(g.discard[0].is_empty());
            }
        }
        assert_eq!((g.phase, g.clicks[0]), (Phase::End, 0));
        assert_eq!(g.discard[0], [id("complete_image").unwrap()]);
        assert_eq!(g.discard[1].len(), 2);
    }
}
