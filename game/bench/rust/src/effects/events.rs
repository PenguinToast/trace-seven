//! Run events use the same success trigger queue, access path, and
//! end-of-run cleanup as basic runs. Choices here own the event only.
use super::*;
use crate::rig;

const INSTALL: &str = "install-at-a-1-credit-discount";
const DRAW: &str = "draw-2-cards";
const TAG: &str = "remove-1-tag";
const TRASH: &str = "get-4-credits-for-trashing";

pub(super) fn supported(name: &str) -> bool {
    matches!(
        name,
        "lie_low"
            | "chrysopoeian_skimming"
            | "the_price"
            | "rigging_up"
            | "maintenance_access"
            | "privileged_access"
            | "joy_ride"
            | "illumination"
            | "khusyuk"
            | "chastushka"
            | "s_dobrado"
            | "concerto"
            | "katorga_breakout"
            | "bahia_bands"
            | "raindrops_cut_stone"
            | "running_hot"
            | "finality"
            | "in_the_groove"
    )
}

pub(super) fn choice_event(g: &Game, name: &str) -> bool {
    matches!(
        name,
        "lie_low"
            | "chrysopoeian_skimming"
            | "the_price"
            | "rigging_up"
            | "privileged_access"
            | "in_the_groove"
            | "running_hot"
            | "finality"
            | "chastushka"
    ) || (g.run.is_some()
        && matches!(
            name,
            "bahia_bands" | "katorga_breakout" | "illumination" | "pinhole_threading"
        ))
}

fn auto_run(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    crate::run::initiate(
        g,
        Action {
            kind: "run",
            server: Some(server),
            ..Default::default()
        },
    )
}

pub(super) fn play(g: &mut Game, name: &str) -> Result<(), &'static str> {
    match name {
        "in_the_groove" => {
            g.delayed.groove = g.resolving;
            finish(g)
        }
        "running_hot" | "finality" => {
            if card(g.identities[1]).id == "esa_afontov_eco_insurrectionist"
                && !g.deal.runner.hand.is_empty()
            {
                if g.hand_limit(Side::Runner) == 0 {
                    return Err("Unsupported core damage at zero hand size");
                }
                g.core += 1;
                crate::encounter::runner_damage(g, 1)?;
                if !g.delayed.esa {
                    g.delayed.esa = true;
                    g.effect.mode = Some("esa");
                    return Ok(());
                }
            } else {
                crate::encounter::runner_core_damage(g, 1)?;
            }
            if g.winner.is_some() {
                return Ok(());
            }
            return after_cost(g, name);
        }
        "maintenance_access" | "privileged_access" => return auto_run(g, "archives"),
        "joy_ride" | "khusyuk" | "illumination" => return auto_run(g, "rd"),
        "chastushka" => return auto_run(g, "hq"),
        "concerto" => {
            if !g.deal.runner.deck.is_empty() {
                let id = g.deal.runner.deck.remove(0);
                g.deal.runner.hand.push(id);
                g.effect.credits = card(id).cost.unwrap_or(0);
            }
        }
        "chrysopoeian_skimming" => {
            if g.deal
                .corp
                .hand
                .iter()
                .any(|&id| card(id).kind == Kind::Agenda)
            {
                g.side = Side::Corp
            } else {
                finish(g)
            }
        }
        "the_price" => {
            g.effect.heap_start = g.discard[1].len();
            let n = g.deal.runner.deck.len().min(4);
            for (k, id) in g.deal.runner.deck.drain(..n).enumerate() {
                g.discard[1].push(id);
                if matches!(card(id).id.as_str(), "steelskin_scarring" | "strike_fund") {
                    g.effect.trash_triggers |= 1 << k;
                }
            }
            price_next(g)
        }
        "rigging_up" => install_or_finish(g, name),
        _ => {}
    }
    Ok(())
}

// Only the copies just milled by The Price can trigger or be installed.
// Multiple copies with the same print are distinct, orderable sources.
fn price_next(g: &mut Game) {
    let mask = g.effect.trash_triggers;
    g.effect.trash_choice =
        (mask.count_ones() == 1).then(|| g.effect.heap_start + mask.trailing_zeros() as usize);
    if mask == 0 {
        install_or_finish(g, "the_price")
    }
}

fn install_or_finish(g: &mut Game, name: &str) {
    let mut targets = vec![];
    installs(g, name, &mut targets);
    if targets.is_empty() {
        finish(g)
    }
}

fn discount(name: &str) -> i16 {
    match name {
        "privileged_access" => 2,
        "bahia_bands" | "illumination" => 1,
        _ => 3,
    }
}

fn installs(g: &Game, name: &str, out: &mut Vec<Action>) {
    let heap = matches!(name, "the_price" | "privileged_access");
    let source = if heap {
        &g.discard[1]
    } else {
        &g.deal.runner.hand
    };
    let discount = discount(name);
    for (i, &id) in source.iter().enumerate().skip(g.effect.heap_start) {
        let kind = card(id).kind;
        if (name == "rigging_up" && !matches!(kind, Kind::Hardware | Kind::Program))
            || (name == "privileged_access" && kind != Kind::Resource)
            || !rig::can_install_discount(g, id, discount)
        {
            continue;
        }
        out.push(Action {
            kind: "select",
            purpose: Some("install"),
            id: Some(id),
            heap: heap.then_some(i),
            hand: (!heap).then_some(i),
            credit_cost: Some((rig::price(g, id) - discount).max(0)),
            ..Default::default()
        });
    }
    if (heap || name == "illumination") && !out.is_empty() {
        out.push(choice("decline", Some("install")))
    }
}

fn install(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    let id = if let Some(i) = a.heap {
        g.discard[1].remove(i)
    } else if let Some(i) = a.hand {
        g.deal.runner.hand.remove(i)
    } else {
        return Err("Missing Runner install target");
    };
    if name == "rigging_up"
        && matches!(
            card(id).id.as_str(),
            "hyperbaric"
                | "hippocampic_mechanocytes"
                | "dr_nuka_vrolyck"
                | "coalescence"
                | "devadatta_drone"
                | "malandragem"
                | "endurance"
                | "nga"
                | "poison_vial"
                | "propeller"
                | "revolver"
        )
    {
        return Err("Unsupported Rigging Up charge prompt");
    }
    rig::install_from_effect(g, id, discount(name))
}

pub(crate) fn success_prompt(g: &mut Game) -> Result<(), &'static str> {
    let name = card(g.resolving.ok_or("Missing run event")?).id.as_str();
    if name == "katorga_breakout" && g.discard[1].is_empty() {
        return Ok(());
    }
    if name == "illumination" {
        if g.run.as_ref().unwrap().credits > 0 {
            return Err("Unsupported Illumination run credit install");
        }
        let mut targets = vec![];
        installs(g, name, &mut targets);
        if targets.is_empty() {
            return Ok(());
        }
        g.modes_left = 3;
    } else {
        g.modes_left = 2;
    }
    g.phase = Phase::Effect;
    Ok(())
}

fn resume(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::Trigger;
    rig::resume_triggers(g)
}

pub(crate) fn before_breach(g: &mut Game) -> Result<bool, &'static str> {
    match g.resolving.map(|id| card(id).id.as_str()) {
        Some("chastushka") => {
            sabotage(g, "chastushka", 4)?;
            return Ok(true);
        }
        Some("khusyuk") => return Err("Unsupported Khusyuk set-aside access"),
        Some("privileged_access") if g.run.as_ref().unwrap().server == "archives" => {
            if crate::rig::tags::privileged(g)? {
                return Ok(true);
            }
            if crate::identity::take_tag(g)? {
                return Err("Unsupported Reality Plus reaction to Privileged Access");
            }
            if g.points.iter().any(|&n| n >= 3) {
                return Err("Unsupported Privileged Access mode order");
            }
            if g.run.as_ref().unwrap().credits > 0 {
                return Err("Unsupported Privileged Access run credit install");
            }
            g.effect.mode = Some("resource");
            g.phase = Phase::Effect;
            let mut targets = vec![];
            installs(g, "privileged_access", &mut targets);
            if targets.is_empty() {
                crate::run::finish(g)
            }
            return Ok(true);
        }
        _ => {}
    }
    Ok(false)
}

pub(super) fn options(g: &Game, name: &str, out: &mut Vec<Action>) {
    match name {
        "pinhole_threading" => crate::run::pinhole_targets(g, out),
        "in_the_groove" => {
            out.extend(["gain-1-credit", "draw-1-card"].map(|m| choice(m, Some("mode"))))
        }
        "running_hot" | "finality" if g.effect.mode == Some("esa") => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Default::default()
            }));
        }
        "chastushka" | "running_hot" | "finality" => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if !g.effect.selected.contains(&i) {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        hand: Some(i),
                        purpose: Some("trash"),
                        ..Default::default()
                    });
                }
            }
            if g.effect.selected.len() + g.deal.corp.deck.len() >= g.modes_left {
                out.push(choice("decline", Some("trash")))
            }
        }
        "lie_low" if g.effect.mode.is_some() => out.extend((0..=g.tags.min(2)).map(|n| Action {
            kind: "choice",
            contribution: Some(i16::from(n)),
            ..Default::default()
        })),
        "lie_low" => out.extend(["draw", "remove-tags"].map(|m| choice(m, Some("mode")))),
        "chrysopoeian_skimming" => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if card(id).kind == Kind::Agenda {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        hand: Some(i),
                        ..Default::default()
                    })
                }
            }
            out.push(choice("decline", None))
        }
        "the_price" if g.effect.trash_choice.is_some() => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Default::default()
            }));
        }
        "the_price" if g.effect.trash_triggers != 0 => {
            for k in 0..4 {
                if g.effect.trash_triggers & (1 << k) != 0 {
                    let i = g.effect.heap_start + k;
                    out.push(Action {
                        kind: "choice",
                        id: Some(g.discard[1][i]),
                        heap: Some(i),
                        trigger: Some("trash"),
                        purpose: Some("order"),
                        ..Default::default()
                    })
                }
            }
        }
        "bahia_bands" if g.effect.mode.is_none() => {
            for m in [DRAW, INSTALL, TAG, TRASH] {
                if Some(m) != g.effect.first_mode {
                    out.push(choice(m, Some("mode")))
                }
            }
        }
        "katorga_breakout" => {
            for (i, &id) in g.discard[1].iter().enumerate() {
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    heap: Some(i),
                    purpose: Some("recover"),
                    ..Default::default()
                })
            }
        }
        _ => installs(g, name, out),
    }
}

fn bahia(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.effect.mode == Some(INSTALL) {
        install(g, "bahia_bands", a)?;
        if g.winner.is_some() {
            return Ok(());
        }
        g.effect.mode = None;
    } else {
        let mode = a.mode.ok_or("Missing Bahia Bands mode")?;
        g.effect.first_mode = Some(mode);
        match mode {
            DRAW => {
                g.deal.draw(false, 2)?;
            }
            INSTALL => {
                if g.run.as_ref().unwrap().credits > 0 {
                    return Err("Unsupported Bahia Bands install using run credits");
                }
                let mut targets = vec![];
                installs(g, "bahia_bands", &mut targets);
                if !targets.is_empty() {
                    g.effect.mode = Some(INSTALL);
                    return Ok(());
                }
            }
            TAG if g.tags > 0 => {
                g.tags -= 1;
                crate::rig::tags::removed(g);
            }
            TAG => {}
            TRASH => return Err("Unsupported Bahia Bands restricted trash credits"),
            _ => return Err("Invalid Bahia Bands mode"),
        }
    }
    g.modes_left -= 1;
    if g.modes_left == 0 {
        return resume(g);
    }
    Ok(())
}

fn after_cost(g: &mut Game, name: &str) -> Result<(), &'static str> {
    g.side = Side::Runner;
    g.effect = Pending::default();
    match name {
        "finality" => return auto_run(g, "rd"),
        "chastushka" => crate::run::finish(g),
        "running_hot" => {
            g.clicks[1] += 3;
            finish(g)
        }
        _ => return Err("Missing sabotage continuation"),
    }
    Ok(())
}

fn sabotage(g: &mut Game, name: &str, n: usize) -> Result<(), &'static str> {
    g.effect.mode = Some("sabotage");
    g.modes_left = n;
    if g.deal.corp.hand.is_empty() {
        return trash_sabotage(g, name);
    }
    g.side = Side::Corp;
    g.phase = Phase::Effect;
    Ok(())
}

fn trash_sabotage(g: &mut Game, name: &str) -> Result<(), &'static str> {
    let mut picked = std::mem::take(&mut g.effect.selected);
    for &i in &picked {
        g.archive(g.deal.corp.hand[i], false);
    }
    let n = g.deal.corp.deck.len().min(g.modes_left - picked.len());
    if !picked.is_empty() && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones" {
        g.servers.clone_power = g.servers.clone_power.saturating_add(1);
    }
    picked.sort_unstable();
    for i in picked.into_iter().rev() {
        g.deal.corp.hand.remove(i);
    }
    for _ in 0..n {
        let id = g.deal.corp.deck.remove(0);
        g.archive(id, false);
    }
    after_cost(g, name)
}

pub(super) fn resolve(g: &mut Game, name: &str, a: Action) -> Result<(), &'static str> {
    match name {
        "pinhole_threading" => return crate::run::pinhole_select(g, a),
        "in_the_groove" => {
            if a.mode == Some("draw-1-card") {
                g.deal.draw(false, 1)?;
            } else {
                g.credits[1] += 1
            }
        }
        "running_hot" | "finality" if g.effect.mode == Some("esa") => {
            if a.answer == Some(true) {
                g.deal.draw(false, 1)?;
                return sabotage(g, name, 2);
            }
            return after_cost(g, name);
        }
        "chastushka" | "running_hot" | "finality" => {
            if let Some(i) = a.hand {
                g.effect.selected.push(i);
                if g.effect.selected.len() < g.modes_left.min(g.deal.corp.hand.len()) {
                    return Ok(());
                }
            }
            return trash_sabotage(g, name);
        }
        "lie_low" => {
            if let Some(n) = a.contribution {
                g.tags -= n as u8;
                if n > 0 {
                    crate::rig::tags::removed(g);
                }
            } else if a.mode == Some("draw") {
                g.deal.draw(false, 4)?;
            } else if g.tags > 0 {
                g.effect.mode = a.mode;
                return Ok(());
            }
        }
        "chrysopoeian_skimming" if a.hand.is_some() => {
            g.clicks[1] += 1;
            g.deal.draw(false, 1)?;
        }
        "the_price" if g.effect.trash_triggers != 0 => {
            let Some(i) = g.effect.trash_choice else {
                g.effect.trash_choice = Some(a.heap.ok_or("Missing trash trigger")?);
                return Ok(());
            };
            if a.answer == Some(true) {
                if card(g.discard[1][i]).id == "strike_fund" {
                    g.credits[1] += 2
                } else {
                    g.deal.draw(false, 2)?;
                }
            }
            g.effect.trash_triggers &= !(1 << (i - g.effect.heap_start));
            price_next(g);
            return Ok(());
        }
        "katorga_breakout" => {
            let i = a.heap.ok_or("Missing heap recovery target")?;
            g.deal.runner.hand.push(g.discard[1].remove(i));
            return resume(g);
        }
        "bahia_bands" => return bahia(g, a),
        "illumination" => {
            if a.mode == Some("decline") {
                return resume(g);
            }
            install(g, name, a)?;
            if g.winner.is_some() {
                return Ok(());
            }
            g.modes_left -= 1;
            if g.modes_left == 0 {
                return resume(g);
            }
            let mut targets = vec![];
            installs(g, name, &mut targets);
            if targets.is_empty() {
                return resume(g);
            }
            return Ok(());
        }
        "privileged_access" if a.mode == Some("decline") => {
            crate::run::finish(g);
            return Ok(());
        }
        "the_price" | "rigging_up" | "privileged_access" if a.mode != Some("decline") => {
            return install(g, name, a);
        }
        _ => {}
    }
    finish(g);
    Ok(())
}
