//! Suspended plays. A resolving operation or event stays in the public
//! play area through all choices and any resulting run.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};

pub fn play(g: &mut Game, slot: usize, id: CardId) -> Result<(), &'static str> {
    let c = card(id);
    let name = c.id.as_str();
    match name {
        "seamless_launch"
        | "predictive_planogram"
        | "wildcat_strike"
        | "overclock"
        | "tread_lightly"
        | "jailbreak" => {}
        "public_trail" | "retribution" | "mutual_favor" => {}
        _ => return Err("Unsupported card effect"),
    }
    let cost = c.cost.ok_or("Unknown cost")?;
    let i = g.side as usize;
    if g.credits[i] < cost {
        return Err("Cannot pay event cost");
    }
    g.credits[i] -= cost;
    g.clicks[i] -= 1;
    if g.side.is_corp() {
        g.deal.corp.hand.remove(slot);
    } else {
        g.deal.runner.hand.remove(slot);
    }
    g.resolving = Some(id);
    g.phase = Phase::Effect;
    match name {
        "wildcat_strike" => g.side = Side::Corp,
        "seamless_launch" | "retribution" | "mutual_favor" => {
            let mut targets = vec![];
            options(g, &mut targets);
            if targets.is_empty() {
                if name == "mutual_favor" {
                    shuffle_stack(g);
                }
                finish(g)
            }
        }
        "public_trail" if g.credits[1] < 8 => {
            g.tags += 1;
            finish(g)
        }
        "public_trail" => g.side = Side::Runner,
        _ => {}
    }
    Ok(())
}

pub fn finish(g: &mut Game) {
    if let Some(id) = g.resolving.take() {
        if card(id).side.is_corp() {
            g.archive(id, true)
        } else {
            g.discard[1].push(id)
        }
    }
    g.side = g.active;
    g.phase = Phase::Response;
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    let name = card(g.resolving.unwrap()).id.as_str();
    match name {
        "mutual_favor" => {
            if g.revealed.is_some() {
                out.extend([true, false].map(|answer| Action {
                    kind: "choice",
                    answer: Some(answer),
                    ..Action::default()
                }));
                return;
            }
            for (i, &id) in g.deal.runner.deck.iter().enumerate() {
                if card(id).subtypes.iter().any(|s| s == "icebreaker") {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        stack_slot: Some(i),
                        ..Action::default()
                    });
                }
            }
            out.sort_by_key(|a| a.id);
            if !out.is_empty() {
                out.push(Action {
                    kind: "choice",
                    mode: Some("decline"),
                    ..Action::default()
                });
            }
        }
        "retribution" => {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if matches!(card(p.id).kind, Kind::Hardware | Kind::Program) {
                    out.push(Action {
                        kind: "select",
                        purpose: Some("trash"),
                        id: Some(p.id),
                        rig: Some(i),
                        ..Action::default()
                    });
                }
            }
        }
        "public_trail" => {
            let choice = Action {
                kind: "choice",
                purpose: Some("mode"),
                ..Action::default()
            };
            out.push(Action {
                mode: Some("take-tag"),
                ..choice
            });
            out.push(Action {
                mode: Some("pay"),
                credit_cost: Some(8),
                ..choice
            });
        }
        "seamless_launch" => {
            let pick = Action {
                kind: "select",
                purpose: Some("advance"),
                ..Action::default()
            };
            for s in g.servers.iter() {
                for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                    for (i, p) in row.iter().enumerate() {
                        if p.serial != g.serial {
                            out.push(Action {
                                id: Some(p.id),
                                site: Some((s.id, ice, i)),
                                ..pick
                            });
                        }
                    }
                }
            }
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if p.installed != g.serial {
                    out.push(Action {
                        id: Some(p.id),
                        rig: Some(i),
                        ..pick
                    });
                }
            }
        }
        "predictive_planogram" | "wildcat_strike" => {
            for mode in ["gain", "draw", "gain-draw", "draw-gain"] {
                if mode.contains('-') && (name == "wildcat_strike" || g.tags == 0) {
                    break;
                }
                out.push(Action {
                    kind: "choice",
                    mode: Some(mode),
                    purpose: Some("mode"),
                    ..Action::default()
                });
            }
        }
        _ => {
            for server in g.servers.iter() {
                if name != "jailbreak" || matches!(server.id, "hq" | "rd") {
                    out.push(Action {
                        kind: "choice",
                        mode: Some(server.id),
                        purpose: Some("run"),
                        ..Action::default()
                    });
                }
            }
        }
    }
}

fn shuffle_stack(g: &mut Game) {
    if let Some(s) = &mut g.samples {
        s.extend((2..=g.deal.runner.deck.len()).rev())
    }
    g.deal.shuffle(false);
}

pub fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let name = card(g.resolving.ok_or("Missing event")?).id.as_str();
    match name {
        "mutual_favor" => {
            if let Some(id) = g.revealed.take() {
                let hand = g.deal.runner.hand.len();
                g.deal.runner.hand.push(id);
                if a.answer == Some(true) {
                    // The event already spent the click. Installation can
                    // itself pause for a program replacement prompt.
                    g.clicks[1] += 1;
                    let price = crate::rig::price(g, id);
                    crate::rig::install(
                        g,
                        Action {
                            kind: "play",
                            hand: Some(hand),
                            credit_cost: Some(price),
                            id: Some(id),
                            ..Action::default()
                        },
                    )?;
                    if g.phase == Phase::Program {
                        return Ok(());
                    }
                }
            } else {
                let selected = a.stack_slot.map(|i| g.deal.runner.deck.remove(i));
                shuffle_stack(g);
                if let Some(id) = selected {
                    if g.success && g.credits[1] >= crate::rig::price(g, id) {
                        g.revealed = Some(id);
                        return Ok(());
                    }
                    g.deal.runner.hand.push(id);
                }
            }
        }
        "retribution" => {
            let index = a.rig.ok_or("Missing trash target")?;
            g.discard[1].push(g.rig.pieces.remove(index).id);
            if g.rig.memory() > g.rig.max_memory() {
                return Err("Unsupported memory overflow");
            }
        }
        "public_trail" => {
            if a.mode == Some("pay") {
                g.credits[1] -= 8;
            } else {
                g.tags += 1;
            }
        }
        "seamless_launch" => {
            let counters = if let Some(i) = a.rig {
                &mut g
                    .rig
                    .pieces
                    .get_mut(i)
                    .ok_or("Missing grip target")?
                    .advancement
            } else {
                &mut g
                    .servers
                    .get_mut(a.site.ok_or("Missing destination")?)
                    .ok_or("Invalid server")?
                    .advancement
            };
            *counters = counters.checked_add(2).ok_or("Advancement overflow")?;
        }
        "predictive_planogram" | "wildcat_strike" => {
            let corp = name == "predictive_planogram";
            for effect in a.mode.ok_or("Missing mode")?.split('-') {
                match effect {
                    "draw" => {
                        if g.deal.draw(corp, if corp { 3 } else { 4 }).is_err() {
                            g.phase = Phase::Finished;
                            g.winner = Some(Side::Runner);
                            g.reason = Some("exhaustion");
                            return Ok(());
                        }
                    }
                    "gain" if corp => g.credits[0] += 3,
                    "gain" => g.credits[1] += 6,
                    _ => return Err("Invalid reward"),
                }
            }
        }
        _ => {
            return crate::run::initiate(
                g,
                Action {
                    kind: "run",
                    server: a.mode,
                    ..Action::default()
                },
            );
        }
    }
    finish(g);
    Ok(())
}
