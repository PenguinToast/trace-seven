//! Seat projection. Build a public document from the authorized point of
//! view. The private position and executable choices are never serialized.
mod abilities;
mod actions;
mod behavior;
mod cards;
mod corp;
mod encounter;
mod funding;
mod message;
mod pending;
mod prevention;
mod run_fee;
#[cfg(test)]
mod tests;
use crate::{Action, Game, Kind, Phase, Piece, PrintId, Side, Uid, card, definition, run, runner};
pub use abilities::{ability_mode, ability_terms};
pub use actions::{action, archive_terms};
use cards::{Board, Zone};
use message::{Message, msg, nested, number, printed, server};
use serde_json::{Value, json};
use trace7_cards::{Effect, Modifier};

/// An activation paid by trashing its source has no focus until
/// the selected server becomes a live run with a public source.
fn route_focus(g: &Game, source: Uid) -> Option<&Piece> {
    g.piece(source)
        .filter(|_| !g.runner.discard.iter().any(|q| q.uid == source))
}

/// The compact playback format omits standard captions and keeps custom
/// wording. Keep in sync with the public outcome names in outcomes.ts.
pub fn win_label(condition: &str) -> Option<&'static str> {
    Some(match condition {
        "points" => "Agenda points",
        "jobComplete" => "Job complete",
        "bonusSecured" => "Bonus secured",
        "lockdown" => "Lockdown",
        "flatline" => "Flatline",
        "exhaustion" => "R&D exhausted",
        "concession" => "Concession",
        "puzzleSolved" => "Puzzle solved",
        "turnEnded" => "Turn ended",
        "wrongGoal" => "Different win condition",
        "missionComplete" => "Mission complete",
        "missionBreach" => "Mission failed",
        "missionDeadline" => "Mission failed · Six o’clock",
        _ => return None,
    })
}

/// The caller signs action keys and supplies view-specific transcript rows.
pub fn view(g: &Game, seat: Side, menu: &[Action]) -> Value {
    let b = Board { g, seat };
    let mut v = json!({
        "side":seat.name(),"turn":g.turn,"active":g.active.name(),"decision":g.side.name(),
        "phase":g.phase_name(),"actions":[],"log":[],
        "holding":false,"manualWindows":g.manual_windows[seat as usize],"manualFunding":g.manual_funding[seat as usize],"stops":{}
    });
    if let Some(progress) = g.objective.as_ref().and_then(|o| o.progress(seat)) {
        v["puzzleCount"] = progress.into();
    }
    if let Some(raid) = g.heist_view(seat == Side::Runner) {
        v["heist"] = raid;
    }
    if let Some(mission) = g.mission_view() {
        v["mission"] = mission;
    }
    if !g.runner_state.marked_ice.is_empty()
        || g.secret_server.is_some()
        || g.run.as_ref().is_some_and(|r| !r.card_types.is_empty())
    {
        let mut choices = Vec::new();
        for p in g.rig.iter().filter(|p| p.faceup) {
            if let Some(&(_, Some(uid))) = g
                .runner_state
                .marked_ice
                .iter()
                .find(|(source, _)| *source == p.uid)
                && let Some(ice) = g.servers.iter().flat_map(|s| &s.ice).find(|q| q.uid == uid)
            {
                let effect = definition(p.id).and_then(|d| {
                    d.abilities.iter().find_map(|a| match a.requirement {
                        Some(trace7_cards::ability::Requirement::MarkedIce(label)) => Some(label),
                        _ => None,
                    })
                });
                let label = match effect {
                    Some(_)
                        if g.break_limits(p.uid).total == 0
                            && g.run.as_ref().and_then(|r| r.ice) == Some(uid) =>
                    {
                        nested(
                            "Still linked. {0} can’t break subroutines right now.",
                            printed(p.id),
                        )
                    }
                    Some(label) => msg(label),
                    None => msg("Bypass"),
                };
                choices.push(json!({"source":g.handle(p),"id":p.id,"card":g.handle(ice),
                    "effect":label.text,"effectMessage":label.fields}));
            }
        }
        if let Some(run) = &g.run {
            for &(source, kind) in &run.card_types {
                let Some(p) = g
                    .servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .find(|p| p.uid == source && p.rezzed)
                else {
                    continue;
                };
                let Some(trace7_cards::orders::Rule::CardType { effect }) =
                    definition(p.id).and_then(|d| d.order_rule)
                else {
                    continue;
                };
                let value = match kind {
                    Kind::Event | Kind::Program | Kind::Hardware | Kind::Resource => {
                        msg(kind.name())
                    }
                    _ => msg(&format!("{kind:?}")),
                };
                choices.push(json!({"source":g.handle(p),"id":p.id,
                    "effect":effect,"effectMessage":msg(effect).fields,
                    "value":value.text,"valueMessage":value.fields}));
            }
        }
        if seat == Side::Corp
            && let Some(central) = g.secret_server
            && let Some(trace7_cards::orders::Rule::SecretCentral { hint, .. }) =
                definition(g.corp.identity.id).and_then(|d| d.order_rule)
        {
            let p = &g.corp.identity;
            choices.push(json!({"source":g.handle(p), "id":p.id,
                "server":central.id(), "effect":hint, "effectMessage":msg(hint).fields}));
        }
        if !choices.is_empty() {
            v["choices"] = choices.into();
        }
    }
    if !g.archives_revealed.is_empty() {
        v["archivesRevealed"] = g
            .archives_revealed
            .iter()
            .map(|&(id, handle)| json!({"id":id,"uid":g.public_handle(handle)}))
            .collect();
    }
    if g.phase == Phase::Discard {
        v["phase"] = "choice".into();
    }
    if seat == Side::Runner && g.runner_state.review_programs {
        v["reviewPrograms"] = true.into();
    }
    if let Some(window) = g.window()
        && !run::combined_movement(g)
    {
        v["window"] = window.into();
    }
    v["corp"] = b.player(Side::Corp);
    v["runner"] = b.player(Side::Runner);
    v["rig"] = Value::Array(
        g.rig
            .iter()
            .filter(|p| p.host.is_none())
            .map(|p| b.face(p, Zone::Installed))
            .collect(),
    );
    v["servers"] = Value::Array(
        g.servers
            .iter()
            .map(|s| {
                let mut site = json!({"id":s.id,"marked":g.runner_state.mark.as_deref()==Some(&s.id),"label":server(&s.id).text});
                if let Some(r) = &g.run {
                    for (server, print) in &r.lingering {
                        if server == &s.id {
                            if let Some(entries) = site["persistentUpgrades"].as_array_mut() {
                                entries.push(print.name().into());
                            } else {
                                site["persistentUpgrades"] = json!([print.name()]);
                            }
                        }
                    }
                }
                site["root"] = b.pile(&s.root, Zone::Installed);
                site["ice"] = b.pile(&s.ice, Zone::Installed);
                site
            })
            .collect(),
    );
    if seat == g.active {
        if seat == Side::Runner && g.heist.is_none() {
            v["centralRuns"] = Value::Array(
                ["hq", "rd", "archives"]
                    .iter()
                    .filter(|k| g.successful.servers().iter().any(|s| s == **k))
                    .map(|k| (*k).into())
                    .collect(),
            );
            if !g.successful.is_empty() {
                v["successfulRun"] = true.into();
            }
        } else if seat == Side::Corp && g.successful_last_turn {
            v["lastSuccessfulRun"] = true.into();
        }
    }
    if let Some(run) = &g.run {
        b.run(&mut v, run);
    } else if let Some(runner::Pending::Route { source, .. }) = g.runner_pending.as_ref()
        && let Some(p) = route_focus(g, *source)
        && p.faceup
    {
        v["runSource"] = json!({"id":p.id.name(),"uid":g.handle(p)});
    }
    if let Some(batch) = &g.prevention {
        v["incomingDamage"] = prevention::incoming(g, seat, batch);
    }
    pending::reaction(g, seat, &mut v);
    if g.winner.is_none() {
        let turns = g.kept_turns(seat);
        if !turns.is_empty() {
            v["turnPasses"] = json!(turns);
        }
        pending::start_intent(g, seat, &mut v);
    }
    if let Some(winner) = g.winner {
        v["winner"] = winner.name().into();
        if let Some(reason) = &g.reason {
            let label = win_label(reason).unwrap_or(reason);
            v["reason"] = label.into();
            v["winCondition"] = reason.as_str().into();
        }
    } else if seat == g.side {
        if let Some(pending) = &g.funding {
            funding::prompt(g, pending, &mut v);
        } else if let Some(batch) = &g.prevention {
            prevention::prompt(&b, batch, &mut v);
        } else {
            b.decision(&mut v);
        }
        v["actions"] = Value::Array(menu.iter().map(|a| action(g, a)).collect());
    }
    v
}

fn limit(g: &Game, owner: Side) -> usize {
    g.hand_limit(owner)
}
