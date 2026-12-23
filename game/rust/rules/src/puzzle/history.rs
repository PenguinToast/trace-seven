//! Restore facts about the turns before a puzzle opens. Like the TypeScript
//! openingFlags pass, infer minimum counts from more specific facts. Never
//! resolve the actions again or grant their on-play effects.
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
                    g.runner_state.installed_program = Some(g.serial);
                    g.runner_state.installed_virus |= p.id.card().has_subtype("virus");
                }
                crate::Kind::Hardware => g.runner_state.installed_hardware = Some(g.serial),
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
                    if g.runner_state.mark.replace(site.into()).is_some() {
                        return Err(UNSUPPORTED);
                    }
                    continue;
                }
                "rootInstall" => {
                    g.installed_roots.push(site.to_owned());
                    continue;
                }
                "ran" => {
                    named(&mut g.ran, value);
                    continue;
                }
                "success" => {
                    named(&mut g.successful, value);
                    named(&mut g.ran, value);
                    continue;
                }
                "lastSuccess" => {
                    named(&mut g.successful_servers_last_turn, value);
                    continue;
                }
                "breach" => {
                    g.breached
                        .extend(std::iter::repeat_n(site.to_owned(), value));
                    continue;
                }
                _ => {}
            }
        }
        if let Some(action) = key.strip_prefix("action:") {
            g.acted = true;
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
            g.repeats
                .get_or_insert_default()
                .extend(std::iter::repeat_n(action, value));
        }
        match key.as_str() {
            "runs" | "success" | "action:run" | "lastSuccess" => {}
            "lastSteal" => {
                g.stolen_last_turn = true;
                g.interference_last_turn = true;
            }
            "lastTrash" => g.interference_last_turn = true,
            "steal" => g.stolen_this_turn = true,
            "score" => g.scored_this_turn = true,
            "scoredPoints" => g.scored_points = n as i16,
            "runnerTrash" => g.trashed_corp_this_turn = true,
            "firstInstalledCorpTrash" => {
                g.trashed_corp_this_turn = true;
                g.runner_state.trashed_installed_corp = serial;
            }
            "firstStackOrGripTrash" => g.runner_state.first_trash = Some((g.serial, Vec::new())),
            "accessed" | "accessTrash" => {
                g.accessed_turn = serial;
                g.trashed_corp_this_turn |= key == "accessTrash";
            }
            "trashedEvents" => g.runner_state.event_trashed = true,
            "tagged" => g.received_tag = true,
            "removedTags" | "action:remove-tag" => g.removed_tag = true,
            "purges" | "action:purge" => g.purged = true,
            "install:program" | "installedVirus" => g.runner_state.installed_program = serial,
            "install:hardware" => g.runner_state.installed_hardware = serial,
            "played:event" | "action:event" => g.runner_state.event_played = true,
            "playedRunEvent" => {
                g.runner_state.played_run = serial;
                g.runner_state.event_played = true;
            }
            "played:operation" | "action:operation" => g.operation_played = true,
            "iceRezzed" => g.runner_state.ice_rezzed = true,
            "revealed" => g.corp_revealed = serial,
            "encounters" => {}
            "breakOuter" => g.runner_state.broke_outer = serial,
            "brokeWeakIce" => g.runner_state.weak_break = serial,
            "double" => g.played_double = serial,
            "agendaOpCredit" => g.agenda_op_credit = true,
            "resourceActions" => {
                // The total in a saved puzzle already includes named copies.
                g.repeats
                    .get_or_insert_default()
                    .extend(std::iter::repeat_n(
                        Repeat::Resource,
                        value.saturating_sub(resources),
                    ));
                g.acted = true;
                g.runner_state.resource_action = serial;
            }
            "hardwareUsesInRun" => g.runner_state.hardware_during_run = serial,
            "spendInstalled" => g.runner_state.installed_spend = true,
            "firstFactionTrash" => g.runner_state.first_faction_trash = serial,
            "companion" => g.runner_state.companion = serial,
            "gainedRunClick" => g.runner_state.run_clicks = Some((g.serial, n as u8)),
            "action:draw" if g.active == Side::Runner => {
                g.runner_state.basic_draws = n as u8;
                g.runner_state.drew = serial;
                g.runner_state.draw_turn = serial;
            }
            "acted"
            | "action:credit"
            | "action:draw"
            | "action:install"
            | "action:advance"
            | "action:trash-resource"
            | "action:expend"
            | "actions"
            | "distinct" => g.acted = true,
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
        let actions = g.repeats.get_or_insert_default();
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
    g.runner_state.installed_virus |= count("installedVirus") > 0;
    g.runner_state.encounter_count = count("encounters")
        .max(count("breakOuter"))
        .max(count("brokeWeakIce")) as u16;
    g.successful.ensure_total(count("success"));
    g.ran.ensure_total(
        count("runs")
            .max(count("action:run"))
            .max(g.successful.len()),
    );
    g.successful_servers_last_turn
        .ensure_total(count("lastSuccess"));
    g.successful_last_turn = !g.successful_servers_last_turn.is_empty();
    g.ran_last_turn = g.successful_last_turn;
    if let Some(mark) = &g.runner_state.mark {
        g.runner_state.mark_success = g.successful.servers().contains(mark);
        g.runner_state.mark_run_ended = g.ran.servers().contains(mark);
    }
    Ok(())
}
