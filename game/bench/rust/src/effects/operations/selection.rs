//! Multi-card choices retain the original zone order until the player has
//! committed the selection. Action rows never carry private deck offsets.
use super::*;
use crate::reactions::Finish;
use crate::servers::{Site, roots};

const GAME_OVER_TYPES: [(&str, Kind); 5] = [
    ("event", Kind::Event),
    ("hardware", Kind::Hardware),
    ("program", Kind::Program),
    ("resource", Kind::Resource),
    ("identity", Kind::Identity),
];
const CLEARANCE: [&str; 4] = [GAIN, "draw-2-cards", "gain-1-click", "install-a-non-agenda"];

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
        "complete_image" if g.nameable.is_none() => {
            return Err("Unsupported Complete Image format");
        }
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
        if name == "simulation_reset" {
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
        && GAME_OVER_TYPES
            .iter()
            .any(|&(t, k)| Some(t) == g.effect.mode && k == card(id).kind)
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
        "complete_image" => out.extend(g.nameable.unwrap_or_default().iter().map(|&id| Action {
            id: Some(id),
            named_print: true,
            ..ask
        })),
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
                out.sort_by_key(|a| a.id);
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
            out.extend(GAME_OVER_TYPES.map(|(t, _)| choice(t, None)))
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
        "touch_ups" if g.effect.mode == Some("type") => crate::menu::name_card_type(out),
        "touch_ups" if g.effect.mode.is_some() => {
            for (i, &id) in g.deal.runner.hand.iter().enumerate() {
                if !g.effect.selected.contains(&i) && Some(card(id).kind) == g.effect.named_type {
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
        crate::reactions::hq::trash(g, &slots, false, Finish::SimulationReset)?;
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

pub(crate) fn on_simulation_reset(g: &mut Game) -> Result<(), &'static str> {
    g.effect.mode = Some("recycle");
    Ok(())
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
        for site in chosen {
            let ice = g.servers.get_mut(site).ok_or("Derez target disappeared")?;
            ice.derez();
            ice.seen = true;
            g.credits[0] += card(ice.id).cost.unwrap_or(0);
        }
        return Ok(false);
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
    let interrupted = crate::identity::take_tag(g)?;
    g.tags += count as u8 - 1;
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
                if card(g.identities[0]).id == "hyoubu_institute_absolute_clarity" {
                    return Err("Unsupported Hyoubu search reveal");
                }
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
            if let Some(k) = a.named_type {
                g.effect.mode = Some("grip");
                g.effect.named_type = Some(k);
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
            if targets.len() > 1 {
                return Err("Unsupported simultaneous Game Over trash");
            }
            if let Some(&i) = targets.first() {
                roots::corp_trash(g, i)?;
            }
            if g.rig.memory() > g.rig.max_memory() {
                return Err("Unsupported memory overflow after Game Over");
            }
            if crate::identity::editorial::available(g)
                || card(g.identities[0]).id == "the_zwicky_group_invisible_hands"
            {
                return Err("Unsupported Game Over bad publicity reaction");
            }
            g.bad_pub += 1;
        }
        "scapegoat" => {
            if a.first_option == Some(true) {
                g.bad_pub = g.bad_pub.saturating_sub(2);
            } else if let Some(i) = a.rig {
                if card(g.rig.pieces[i].id).id == "nanuq" {
                    return Err("Unsupported Nanuq Scapegoat");
                }
                crate::rig::hosts::return_to_grip(g, i)?;
                g.deal
                    .runner
                    .deck
                    .insert(0, g.deal.runner.hand.pop().unwrap());
                shuffle_stack(g);
            } else if !g.rig.pieces.is_empty() {
                g.side = Side::Corp;
                g.effect.mode = Some("shuffle");
                return Ok(());
            }
        }
        "unleash" => {
            use crate::encounter::zato::Arrow;
            if g.effect.mode == Some("semak") {
                // Choosing to end a nonexistent run is legal and does nothing.
                if a.mode == Some("damage")
                    && crate::encounter::semak_cost(g, crate::encounter::Resume::Operation)?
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
                // Standalone fixed text only. Unique ice can move the target
                // by retiring an earlier copy on the same server during rez.
                if g.run.is_some()
                    || c.unique
                    || c.printed.rows == 0
                    || (!matches!(c.id.as_str(), "unsmiling_tsarevna" | "semak_samun")
                        && (0..c.printed.rows).any(|i| Arrow::printed(&c.id, i).is_none()))
                {
                    return Err("Unsupported Unleash rez or subroutine");
                }
                return rez::start(g, site, 0, rez::Then::Subroutine);
            }
            if let Some(row) = a.contribution {
                let site = g.effect.site.ok_or("Missing Unleash target")?;
                let p = g.servers.get(site).ok_or("Missing Unleash ice")?;
                if card(p.id).id == "semak_samun" {
                    if crate::encounter::can_pay_semak(g) {
                        g.side = Side::Runner;
                        g.effect.mode = Some("semak");
                    } else {
                        finish(g);
                    }
                    return Ok(());
                }
                if card(p.id).id == "unsmiling_tsarevna" {
                    match row {
                        0 => {
                            if !crate::identity::take_tag(g)? {
                                finish(g);
                            }
                            return Ok(());
                        }
                        1 => return damage(g, 2, false),
                        2 => {
                            g.effect.mode = Some("draw");
                            return Ok(());
                        }
                        _ => return Err("Invalid Unleash subroutine"),
                    }
                }
                // An end-the-run instruction has no effect outside a run.
                Arrow::printed(&card(p.id).id, row as u8)
                    .ok_or("Unsupported Unleash subroutine")?
                    .fire(g);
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
    fn game_over_can_name_identity_but_only_trashes_installed_cards() {
        let mut g = test_game(Side::Corp, &["game_over"], 3, 10);
        g.rig.stole = true;
        let identity = g.identities[1];
        choose(&mut g, |a| a.kind == "play");
        choose(&mut g, |a| a.mode == Some("identity"));
        assert_eq!(g.identities[1], identity);
        assert!(g.discard[1].is_empty());
        assert_eq!(g.bad_pub, 1);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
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
        let mut short = g.clone();
        short.deal.runner.hand.pop();
        choose(&mut short, |a| a.contribution == Some(0));
        assert_eq!(short.deal.runner.hand.len(), 2);
        assert_eq!((short.phase, short.side), (Phase::Response, Side::Corp));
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
        g.nameable = crate::catalog::nameable("open", "open");
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.points[1] = 3;
        g.success = true;
        g.deal.runner.hand = vec![id("strike_fund").unwrap(); 2];
        choose(&mut g, |a| a.kind == "play");
        // Naming the Corp's own identity is allowed and refers to a title.
        let mut names = Vec::new();
        g.actions(&mut names);
        let same = names
            .iter()
            .find(|a| a.id == Some(g.identities[0]))
            .unwrap();
        assert_eq!(same.identity_slot(&g), None);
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
