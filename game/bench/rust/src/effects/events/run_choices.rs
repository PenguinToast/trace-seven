//! Choices on successful runs. Keep indices of public set-aside cards separate
//! from private, sorted search results and from the remaining R&D deck.
use super::*;

pub(super) fn second_options(g: &Game, out: &mut Vec<Action>) {
    if g.effect.mode == Some("remote-confirm") {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        }));
    } else {
        out.extend(second_targets(g).map(|s| choice(s, Some("run"))));
    }
}
pub(super) fn second(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut actions = vec![];
    second_options(g, &mut actions);
    if !actions.contains(&a) {
        return Err("Invalid second run choice");
    }
    if let Some(yes) = a.answer {
        if yes {
            g.effect.mode = Some("remote-run");
        } else {
            g.effect.mode = None;
            crate::run::finish(g);
        }
        Ok(())
    } else {
        let server = a.mode.ok_or("Missing remote server")?;
        g.effect.mode = None;
        // Keep the ended run and any pending reactions until the Runner
        // actually accepts the second initiation cost.
        if crate::identity::run_cost(g, server) > 0 {
            g.effect.event_toll = Some(EventToll::Second(server));
            return Ok(());
        }
        crate::run::second_run(g, server)
    }
}

pub(super) fn costs(g: &Game, out: &mut Vec<Action>) {
    if !g.effect.aside.is_empty() {
        let offset = crate::run::other_cards(g, Side::Corp).count() - g.effect.aside.len();
        for (i, &id) in g.effect.aside.iter().enumerate() {
            out.push(Action {
                kind: "select",
                id: Some(id),
                corp_other: Some(offset + i),
                ..Default::default()
            });
        }
        return;
    }
    let mut values: Vec<_> = g
        .rig
        .pieces
        .iter()
        .filter_map(|p| card(p.id).cost)
        .filter(|&c| c > 0)
        .collect();
    values.sort_unstable();
    values.dedup();
    out.extend(values.into_iter().map(|n| Action {
        kind: "choice",
        contribution: Some(n),
        purpose: Some("mode"),
        ..Default::default()
    }));
    out.push(choice("unmatched", Some("mode")));
}

pub(super) fn aside(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut rows = vec![];
    costs(g, &mut rows);
    let i = rows
        .iter()
        .position(|q| *q == a)
        .ok_or("Invalid Khusyuk choice")?;
    if let Some(n) = a.contribution {
        let count = g
            .rig
            .pieces
            .iter()
            .filter(|p| card(p.id).cost == Some(n))
            .count()
            .min(6)
            .min(g.deal.corp.deck.len());
        if count > 0 {
            g.effect.aside = g.deal.corp.deck.drain(..count).collect();
            return Ok(());
        }
    } else if a.corp_other.is_some() {
        let r = g.run.as_mut().unwrap();
        r.slot = Some(i);
        r.index = 1;
        r.total = 0;
        r.root = false;
        g.effect.aside_access = true;
        g.identity.accessed = true;
        g.phase = Phase::Access;
        return crate::run::breach_cards::on_access(g, g.effect.aside[i]);
    }
    crate::run::finish(g);
    Ok(())
}

pub(crate) fn finish_aside(g: &mut Game) {
    g.effect.aside_access = false;
    if !g.effect.aside.is_empty() {
        for id in g.effect.aside.drain(..) {
            g.deal.corp.deck.insert(0, id);
        }
        operations::shuffle(g);
    }
    crate::run::finish(g);
}

const GAIN: &str = "gain-4-credits";
const SEARCH: &str = "install-a-program-from-the-stack";
const POWER: &str = "charge-an-installed-card";

pub(super) fn modes(g: &Game, out: &mut Vec<Action>) {
    if g.effect.mode == Some(SEARCH) {
        for (i, &id) in g.deal.runner.deck.iter().enumerate() {
            if card(id).kind == Kind::Program && rig::can_install(g, id) {
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    stack_slot: Some(i),
                    credit_cost: Some(rig::price(g, id)),
                    purpose: Some("install"),
                    ..Default::default()
                });
            }
        }
        out.sort_by_key(|a| a.id);
        // A private search always offers "Shuffle only". Skipping this
        // decision would reveal that the stack had no affordable program.
        out.push(choice("decline", Some("install")));
    } else if g.effect.mode == Some(POWER) {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if p.power.unwrap_or(0) > 0 {
                out.push(Action {
                    kind: "select",
                    id: Some(p.id),
                    rig: Some(i),
                    ..Default::default()
                });
            }
        }
    } else {
        for (i, m) in [GAIN, SEARCH, POWER].iter().enumerate() {
            if g.effect.depth_modes & (1 << i) == 0 {
                out.push(choice(m, Some("mode")));
            }
        }
    }
}

pub(super) fn depths(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut rows = vec![];
    modes(g, &mut rows);
    if !rows.contains(&a) {
        return Err("Invalid Into the Depths choice");
    }
    match g.effect.mode {
        Some(POWER) => {
            let i = a.rig.unwrap();
            let piece = &mut g.rig.pieces[i];
            let power = piece.power.as_mut().unwrap();
            *power = power.checked_add(1).ok_or("Power overflow")?;
            if card(piece.id).id == "environmental_testing" && *power >= 4 && !rig::muted(g, i) {
                rig::trash_source(g, i);
                g.credits[1] += 9;
            }
        }
        Some(SEARCH) => {
            let id = a.stack_slot.map(|i| g.deal.runner.deck.remove(i));
            shuffle_stack(g);
            if let Some(id) = id {
                return rig::install_from_effect(g, id, 0);
            }
        }
        _ => {
            let mode = a.mode.unwrap();
            let i = [GAIN, SEARCH, POWER]
                .iter()
                .position(|&m| m == mode)
                .unwrap();
            g.effect.depth_modes |= 1 << i;
            if mode == GAIN {
                g.credits[1] += 4;
            } else {
                g.effect.mode = Some(mode);
                rows.clear();
                modes(g, &mut rows);
                if !rows.is_empty() {
                    return Ok(());
                }
            }
        }
    }
    after_run_mode(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    #[test]
    fn depths_does_not_skip_a_private_search_with_no_eligible_program() {
        let mut g = crate::menu::test_game(Side::Runner, &[], 2, 0);
        g.deal.runner.deck = vec![id("gauss").unwrap(), id("joy_ride").unwrap()];
        g.resolving = id("into_the_depths").ok();
        g.phase = Phase::Effect;
        g.modes_left = 2;
        g.samples = Some(vec![]);
        depths(&mut g, choice(SEARCH, Some("mode"))).unwrap();
        let mut out = vec![];
        modes(&g, &mut out);
        assert_eq!(out, [choice("decline", Some("install"))]);
        assert_eq!(g.modes_left, 2);
        assert!(g.samples.as_ref().unwrap().is_empty());
        depths(&mut g, out[0]).unwrap();
        assert_eq!(g.samples.unwrap(), [2]);
        assert_eq!(g.modes_left, 1);
        assert_eq!(g.effect.mode, None);
    }
}
