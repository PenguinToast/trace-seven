//! Restore facts about the turns before a puzzle opens. Like the TypeScript
//! openingFlags pass, infer minimum counts from more specific facts. Never
//! resolve the actions again or grant their on-play effects.
use super::position::UNSUPPORTED;
use crate::{Game, Result, Side, corp::history::Repeat};
use std::collections::BTreeMap;

pub(super) fn restore(g: &mut Game, flags: &BTreeMap<String, u16>) -> Result<()> {
    let count = |name: &str| usize::from(flags.get(name).copied().unwrap_or_default());
    for (key, &n) in flags {
        if n == 0 {
            continue;
        }
        if n > 99 && key != "actions" {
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
            if g.active == Side::Corp
                && let Some(history) = g.repeats.as_mut()
            {
                let action = match action {
                    "credit" => Repeat::Credit,
                    "draw" => Repeat::Draw,
                    "install" => Repeat::Install,
                    "operation" => Repeat::Play,
                    "advance" => Repeat::Advance,
                    "trash-resource" => Repeat::Trash,
                    "purge" => Repeat::Purge,
                    "expend" => Repeat::Expend,
                    _ => return Err(UNSUPPORTED),
                };
                history.extend(std::iter::repeat_n(action, value));
            }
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
            "double" => g.played_double = serial,
            "agendaOpCredit" => g.agenda_op_credit = true,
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
    g.runner_state.installed_virus |= count("installedVirus") > 0;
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
