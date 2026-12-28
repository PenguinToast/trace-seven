use crate::{Game, Piece, Side};

pub fn turn_limits(g: &Game, p: &Piece, viewer: Side) -> Option<Vec<(&'static str, bool)>> {
    let rows: Vec<_> = visible(g, p, viewer).collect();
    (!rows.is_empty()).then_some(rows)
}

// The board needs labels and usage. A policy needs just the usage bits.
pub(super) fn visible<'a>(
    g: &'a Game,
    p: &'a Piece,
    viewer: Side,
) -> impl Iterator<Item = (&'static str, bool)> + 'a {
    use trace7_cards::limits::Usage;
    let limits = g.ability_text(p).map_or(&[][..], |d| d.turn_limits);
    limits.iter().filter_map(move |limit| {
        if !limit.visible(p.id.card().side, g.active) {
            return None;
        }
        let used = match limit.usage {
            Usage::BrokenOuter => g.runner_state.broke_outer == Some(g.serial),
            Usage::Encounter => g.runner_state.encounter_count > 0,
            Usage::ServerAssignment => g.assigned_server(p.uid)?.1,
            Usage::System => crate::heist::systems::spent(g, p.id),
            Usage::CorpReveal => g.corp_revealed_this_turn(),
            // A late install must not disclose a privately accepted look.
            Usage::HardwareDuringRun => {
                if viewer != Side::Runner && p.installed == g.serial && p.used != Some(g.serial) {
                    return None;
                }
                g.runner_state.hardware_during_run == Some(g.serial)
            }
            Usage::FirstAgenda => g.stolen_this_turn || g.scored_this_turn,
            Usage::Companion => g.runner_state.companion == Some(g.serial),
            Usage::InstalledSource | Usage::FirstAdvancement => {
                if !g.installed().any(|q| q.uid == p.uid) {
                    return None;
                }
                match limit.usage {
                    Usage::FirstAdvancement => p.first_advanced == Some(g.serial),
                    _ => p.used == Some(g.serial),
                }
            }
            Usage::TagRemoved => g.removed_tag,
            Usage::AgendaOpCredit => g.agenda_op_credit,
            Usage::AgendaCounter if p.agenda == 0 && p.used != Some(g.serial) => return None,
            Usage::Source | Usage::AgendaCounter => p.used == Some(g.serial),
            Usage::RootInstall => g.servers.iter().any(|s| {
                g.installed_roots.contains(&s.id) && s.root.iter().any(|q| q.uid == p.uid)
            }),
            Usage::Tag => g.received_tag,
            Usage::CoreDamage => g.runner_state.first_core == Some(g.serial),
            Usage::FactionTrash => {
                if g.runner.identity.id.card().faction.starts_with("neutral") {
                    return None;
                }
                g.runner_state.first_faction_trash == Some(g.serial)
            }
            Usage::Purge => g.purged,
            Usage::StealOrTrash => g.stolen_this_turn || g.trashed_corp_this_turn,
            Usage::Equipped => g.runner_state.equipped.contains(&p.uid),
            Usage::SuccessfulMark => g.runner_state.mark_success,
            Usage::SuccessfulAfterSubroutine => g.success_after_subroutine(p),
            Usage::AccessTrash => {
                g.runner_state.access_trash == Some(g.serial) || p.used == Some(g.serial)
            }
            Usage::InstalledVirus => g.runner_state.installed_virus,
            Usage::MarkRunEnded => g.runner_state.mark_run_ended,
            Usage::InstalledSpend => g.runner_state.installed_spend,
            Usage::SuccessfulRun => !g.successful.is_empty(),
            Usage::SuccessfulServer(site) => g.successful.servers().iter().any(|s| s == site),
            Usage::SuccessfulCentral => g
                .successful
                .servers()
                .iter()
                .any(|s| crate::run::central(s)),
            Usage::RunStarted => !g.ran.is_empty(),
            Usage::RootInstalled => !g.installed_roots.is_empty(),
            Usage::ResourceAction => g.runner_state.resource_action == Some(g.serial),
            Usage::OperationOnReverse if p.face == 0 => return None,
            Usage::OperationOnReverse => g.operation_played,
            Usage::DoubleOperation => g.played_double == Some(g.serial),
            Usage::Run(server) => g.ran.servers().iter().any(|s| s == server),
            Usage::Breach(server) => g.breached.iter().any(|s| s == server),
            Usage::ProgramInstall => g.runner_state.installed_program == Some(g.serial),
            Usage::HardwareInstall => g.runner_state.installed_hardware == Some(g.serial),
            Usage::FirstWeakBreak => g.runner_state.weak_break == Some(g.serial),
            Usage::GripOrStackTrash => g
                .runner_state
                .first_trash
                .as_ref()
                .is_some_and(|(turn, _)| *turn == g.serial),
            Usage::ClickGainedDuringRun => g.run_click_gains() > 0,
            Usage::RunnerDraw => g.runner_state.draw_turn == Some(g.serial),
            Usage::RunEventPlayed => g.runner_state.played_run == Some(g.serial),
            Usage::Success(server) => g.successful.servers().iter().any(|s| s == server),
            Usage::EventPlayed => g.runner_state.event_played,
            Usage::EventTrashed => g.runner_state.event_trashed,
            Usage::CorpCardTrashedByRunner => g.trashed_corp_this_turn,
            Usage::InstalledCorpCardTrashedByRunner => {
                g.runner_state.trashed_installed_corp == Some(g.serial)
            }
            Usage::BasicDraw => g.runner_state.drew == Some(g.serial),
        };
        Some((limit.label, used))
    })
}
