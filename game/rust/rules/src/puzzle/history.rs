//! Seed the same turn facts the game records in play. Named occurrences
//! establish minimum totals. No historical action is executed, and no
//! occurrence is attributed to a card the author did not specify.
use super::position::UNSUPPORTED;
use crate::{Game, Result, Side, corp::history::Repeat};
use std::collections::BTreeMap;

mod abilities;
pub(super) use abilities::AbilityUse;

/// Aggregate counts include every named ability. The twelve basic action
/// groups and the unnamed remainder can each account for another 99 uses.
pub fn valid_history_count(key: &str, value: u16, named: usize) -> bool {
    if named > 512 {
        return false;
    }
    let limit = match key {
        "actions" => 99 * (13 + named),
        "resourceActions" => 99 * (1 + named),
        "distinct" => 99 + named,
        _ => 99,
    };
    usize::from(value) <= limit
}

pub(super) fn restore(
    g: &mut Game,
    flags: &BTreeMap<String, u16>,
    uses: &[AbilityUse],
) -> Result<()> {
    let resources = abilities::restore(g, uses)?;
    for p in &g.rig {
        if p.installed == g.serial {
            match p.id.card().kind {
                crate::Kind::Program => {
                    g.runner_state.this_turn.installed_program = Some(g.serial);
                    g.runner_state.this_turn.installed_virus |= p.id.card().has_subtype("virus");
                }
                crate::Kind::Hardware => {
                    g.runner_state.this_turn.installed_hardware = Some(g.serial)
                }
                _ => {}
            }
        }
    }
    let count = |name: &str| usize::from(flags.get(name).copied().unwrap_or_default());
    for (key, &n) in flags {
        if n == 0 {
            continue;
        }
        if !valid_history_count(key, n, uses.len()) {
            return Err(UNSUPPORTED);
        }
        let value = usize::from(n);
        let serial = Some(g.serial);
        if let Some((prefix, site)) = key.split_once(':') {
            let named = |visits: &mut crate::run::Visits, minimum: usize| {
                let known = visits
                    .servers()
                    .iter()
                    .filter(|s| s.as_str() == site)
                    .count();
                for _ in known..minimum {
                    visits.push(site.into());
                }
            };
            match prefix {
                "mark" if crate::run::central(site) => {
                    if g.runner_state.this_turn.mark.replace(site.into()).is_some() {
                        return Err(UNSUPPORTED);
                    }
                    continue;
                }
                "rootInstall" => {
                    g.this_turn.installed_roots.push(site.to_owned());
                    continue;
                }
                "ran" => {
                    named(&mut g.this_turn.ran, value);
                    continue;
                }
                "success" => {
                    named(&mut g.this_turn.successful, value);
                    named(&mut g.this_turn.ran, value);
                    continue;
                }
                "lastSuccess" => {
                    named(&mut g.last_runner.successful, value);
                    continue;
                }
                "breach" => {
                    g.this_turn
                        .breached
                        .extend(std::iter::repeat_n(site.to_owned(), value));
                    continue;
                }
                _ => {}
            }
        }
        if let Some(action) = key.strip_prefix("action:") {
            g.this_turn.acted = true;
            let action = match action {
                "credit" => Repeat::Credit,
                "draw" => Repeat::Draw,
                "install" => Repeat::Install,
                "event" | "operation" => Repeat::Play,
                "run" => Repeat::Run,
                "remove-tag" => Repeat::RemoveTag,
                "advance" => Repeat::Advance,
                "trash-resource" => Repeat::Trash,
                "purge" => Repeat::Purge,
                "expend" => Repeat::Expend,
                _ => return Err(UNSUPPORTED),
            };
            g.this_turn
                .repeats
                .get_or_insert_default()
                .extend(std::iter::repeat_n(action, value));
        }
        match key.as_str() {
            "runs" | "success" | "lastSuccess" => {}
            "action:run" => g.runner_state.this_turn.basic_run = true,
            "lastSteal" => g.last_runner.stole = true,
            "lastTrash" => g.last_runner.trashed_corp = true,
            "steal" => g.this_turn.stole = true,
            "score" => g.this_turn.scored = true,
            "scoredPoints" => {
                g.this_turn.scored_points = n as i16;
                g.this_turn.scored = true;
            }
            "runnerTrash" => g.this_turn.trashed_corp = true,
            "firstInstalledCorpTrash" => {
                g.this_turn.trashed_corp = true;
                g.runner_state.this_turn.trashed_installed_corp = serial;
            }
            "firstStackOrGripTrash" => {
                g.runner_state.this_turn.first_trash = Some((g.serial, Vec::new()))
            }
            "accessed" | "accessTrash" => {
                g.accessed_turn = serial;
                if key == "accessTrash" {
                    g.runner_state.access_trash = serial;
                    g.this_turn.trashed_corp = true;
                }
            }
            "trashedEvents" => g.runner_state.this_turn.event_trashed = true,
            "tagged" => g.this_turn.received_tag = true,
            "removedTags" | "action:remove-tag" => g.this_turn.removed_tag = true,
            "purges" | "action:purge" => g.this_turn.purged = true,
            "install:program" | "installedVirus" => {
                g.runner_state.this_turn.installed_program = serial
            }
            "install:hardware" => g.runner_state.this_turn.installed_hardware = serial,
            "played:event" | "action:event" => g.runner_state.this_turn.event_played = true,
            "playedRunEvent" => {
                g.runner_state.this_turn.played_run = serial;
                g.runner_state.this_turn.event_played = true;
            }
            "played:operation" | "action:operation" => g.this_turn.operation_played = true,
            "iceRezzed" => g.runner_state.this_turn.rezzed_ice.include_prior(true),
            "revealed" => g.this_turn.corp_revealed = serial,
            "encounters" => {}
            "breakOuter" => g.runner_state.this_turn.broke_outermost(g.serial),
            "brokeWeakIce" => g.runner_state.this_turn.weak_break = serial,
            "double" => g.this_turn.played_double = serial,
            "agendaOpCredit" => g.this_turn.agenda_op_credit = true,
            "resourceActions" => {
                // The total in a saved puzzle already includes named copies.
                g.this_turn
                    .repeats
                    .get_or_insert_default()
                    .extend(std::iter::repeat_n(
                        Repeat::Resource,
                        value.saturating_sub(resources),
                    ));
                g.this_turn.acted = true;
                g.runner_state.this_turn.resource_action = serial;
            }
            "hardwareUsesInRun" => g.runner_state.this_turn.hardware_during_run = serial,
            "spendInstalled" => g.runner_state.this_turn.installed_spend = true,
            "firstFactionTrash" => g.runner_state.this_turn.first_faction_trash = serial,
            "companion" => g.runner_state.this_turn.companion = serial,
            "gainedRunClick" => g.runner_state.this_turn.run_clicks = Some((g.serial, n as u8)),
            "action:draw" if g.active == Side::Runner => {
                g.runner_state.this_turn.basic_draws = n as u8;
                g.runner_state.this_turn.drew = serial;
                g.runner_state.this_turn.draw_turn = serial;
            }
            "acted"
            | "action:credit"
            | "action:draw"
            | "action:install"
            | "action:advance"
            | "action:trash-resource"
            | "action:expend"
            | "actions"
            | "distinct" => g.this_turn.acted = true,
            _ => return Err(UNSUPPORTED),
        }
    }
    // Grouped totals include named activations. A missing total is inferred
    // from the known entries, as in the editor. Only the remainder is opaque.
    let total = match count("actions") {
        0 => count("acted"),
        n => n,
    };
    if total != 0 || count("distinct") != 0 {
        let actions = g.this_turn.repeats.get_or_insert_default();
        let known = actions
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len();
        let remaining = total.saturating_sub(actions.len());
        let distinct = count("distinct").saturating_sub(known);
        if distinct > remaining {
            return Err(UNSUPPORTED);
        }
        if remaining > 0 {
            actions.push(Repeat::Unspecified {
                actions: remaining as u16,
                distinct: distinct.max(1) as u16,
            });
        }
    }
    g.runner_state.this_turn.installed_virus |= count("installedVirus") > 0;
    g.runner_state.this_turn.encounter_count = count("encounters")
        .max(count("breakOuter"))
        .max(count("brokeWeakIce")) as u16;
    g.this_turn.successful.ensure_total(count("success"));
    g.this_turn.ran.ensure_total(
        count("runs")
            .max(count("action:run"))
            .max(g.this_turn.successful.len()),
    );
    g.last_runner.ensure_successes(count("lastSuccess"));
    if let Some(mark) = &g.runner_state.this_turn.mark {
        g.runner_state.this_turn.mark_success = g.this_turn.successful.servers().contains(mark);
        g.runner_state.this_turn.mark_run_ended = g.this_turn.ran.servers().contains(mark);
    }
    Ok(())
}
