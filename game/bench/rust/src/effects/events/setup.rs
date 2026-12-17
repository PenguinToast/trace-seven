//! Event installs have different source zones. Private stack choices use
//! deterministic print ordering, revealed cards use public other offsets.
use super::*;

fn hardware_or_program(id: CardId) -> bool {
    matches!(card(id).kind, Kind::Hardware | Kind::Program)
}

pub(super) fn begin(g: &mut Game, name: &str) -> Result<(), &'static str> {
    if name == "spark_of_inspiration" {
        let n = g
            .deal
            .runner
            .deck
            .iter()
            .position(|&id| card(id).kind == Kind::Program)
            .map_or(g.deal.runner.deck.len(), |i| i + 1);
        g.effect.revealed = g.deal.runner.deck.drain(..n).collect();
        if n == 0 {
            finish(g);
            return Ok(());
        }
    }
    let mut rows = vec![];
    options(g, name, &mut rows);
    if rows.is_empty() {
        if name == "beta_build" {
            shuffle_stack(g);
        }
        completed(g, name);
    }
    Ok(())
}

fn discount(g: &Game, name: &str, id: CardId) -> i16 {
    match name {
        "beta_build" => rig::price(g, id).max(0),
        "spark_of_inspiration" => 10,
        "rejig" => g.effect.credits,
        _ => 0,
    }
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    if name == "rejig" && g.effect.mode.is_none() {
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if hardware_or_program(p.id) {
                out.push(Action {
                    kind: "select",
                    id: Some(p.id),
                    rig: Some(i),
                    ..Default::default()
                });
            }
        }
        return;
    }
    let beta = name == "beta_build";
    let spark = name == "spark_of_inspiration";
    let zone = if beta {
        &g.deal.runner.deck
    } else if spark {
        &g.effect.revealed
    } else {
        &g.deal.runner.hand
    };
    let offset = if spark {
        crate::run::other_cards(g, Side::Runner).count() - zone.len()
    } else {
        0
    };
    for (i, &id) in zone.iter().enumerate() {
        if !hardware_or_program(id)
            || ((beta || spark) && card(id).kind != Kind::Program)
            || (beta && rig::programs::matches(id, "virus"))
        {
            continue;
        }
        let d = discount(g, name, id);
        if rig::can_install_discount(g, id, d) {
            out.push(Action {
                kind: "select",
                purpose: Some("install"),
                id: Some(id),
                stack_slot: beta.then_some(i),
                other: spark.then_some(offset + i),
                hand: (!spark && !beta).then_some(i),
                credit_cost: Some((rig::price(g, id) - d).max(0)),
                ..Default::default()
            });
        }
    }
    if beta {
        out.sort_by_key(|a| a.id);
    }
    if name != "rejig" && !out.is_empty() {
        out.push(choice("decline", Some("install")));
    }
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    let mut rows = vec![];
    options(g, name, &mut rows);
    if !rows.contains(&a) {
        return Err("Invalid event install choice");
    }
    if let Some(i) = a.rig {
        g.effect.credits = card(g.rig.pieces[i].id).cost.unwrap_or(0);
        rig::hosts::return_to_grip(g, i)?;
        g.effect.mode = Some("reinstall");
        return begin(g, name);
    }
    let chosen = if let Some(i) = a.stack_slot {
        Some(g.deal.runner.deck.remove(i))
    } else if a.other.is_some() {
        g.effect.revealed.pop()
    } else {
        a.hand.map(|i| g.deal.runner.hand.remove(i))
    };
    if name == "beta_build" {
        shuffle_stack(g);
    }
    if let Some(id) = chosen {
        if name == "beta_build" && (rig::hosts::required(id) || card(id).id == "nanuq") {
            return Err("Unsupported hosted or removed Beta Build return");
        }
        return rig::install_from_effect(g, id, discount(g, name, id));
    }
    completed(g, name);
    Ok(())
}

pub(crate) fn completed(g: &mut Game, name: &str) {
    if matches!(name, "beta_build" | "window_of_opportunity") {
        g.effect.mode = Some("run");
        g.phase = Phase::Effect;
    } else {
        if name == "spark_of_inspiration" {
            for id in g.effect.revealed.drain(..) {
                g.deal.runner.deck.insert(0, id);
            }
            shuffle_stack(g);
        }
        finish(g);
    }
}
