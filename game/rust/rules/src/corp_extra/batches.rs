//! Commit a complete selection atomically. The card's continuation sees
//! only direct results, before the next payment or selection is offered.
use super::*;
use crate::effects::Task;
use trace7_cards::batches::{Outcome, Plan, Target};

pub(super) fn plan(g: &Game, source: Uid, op: Group) -> Plan {
    g.piece(source)
        .and_then(|p| definition(p.id))
        .map_or(Plan::DEFAULT, |d| d.batch_plan(op))
}

fn finish(
    g: &mut Game,
    source: Uid,
    op: Group,
    selected: usize,
    affected: &[Target],
    depth: usize,
) -> Result<()> {
    let Some(after) = plan(g, source, op).after else {
        return Ok(());
    };
    if let Some(next) = after(Outcome {
        selected,
        moved: affected.len(),
        targets: affected,
    })? {
        g.effects(Corp, source, &[next])?;
        // The queue is a stack. The reaction to each mutation resolves
        // before its follow-up, even across a save in a nested question.
        g.queue.defer_last(depth);
    }
    Ok(())
}

pub(super) fn commit(g: &mut Game, source: Uid, op: Group) -> Result<()> {
    let group = std::mem::take(&mut g.selected);
    let selected = group.len();
    let mut affected = group
        .iter()
        .map(|&uid| {
            let card = g.piece(uid).ok_or("Missing selected card")?;
            Ok(Target {
                uid,
                id: card.id,
                faceup: card.faceup,
                installed_copy: g.installed().any(|p| p.uid != uid && p.id == card.id),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let depth = g.queue.len();
    match op {
        Group::TrashHq { .. } => {
            g.trash_hq_group(group, crate::state::HqTrash::Private)?;
            affected.retain(|t| !g.corp.hand.iter().any(|p| p.uid == t.uid));
        }
        Group::TrashRezzed { .. } => {
            g.trash_corp_group(Corp, group, false)?;
            affected.retain(|t| !g.installed().any(|p| p.uid == t.uid));
        }
        Group::RevealHq { .. } => {
            if !affected.is_empty() {
                let ids = affected.iter().map(|p| p.id).collect();
                g.reveal_group(Corp, ids, Some(crate::Location::Hand), false);
                g.first_corp_reveal();
            }
        }
        Group::RevealFacedownAndShuffle(_) | Group::RecycleArchives(_) => {
            if matches!(op, Group::RevealFacedownAndShuffle(_)) && !affected.is_empty() {
                if affected.iter().any(|p| p.faceup) {
                    return Err("Expected a facedown card in Archives");
                }
                let ids = affected.iter().map(|p| p.id).collect();
                g.reveal_group(Corp, ids, Some(crate::Location::Discard), false);
                g.first_corp_reveal();
            }
            for uid in group {
                let card = g.take(uid)?;
                g.return_for_shuffle(card);
            }
            g.shuffle_batch(Corp, crate::ShuffleBatch::Discard(selected));
        }
        Group::Derez => {
            affected.reverse();
            return derez_next(g, source, selected, affected, vec![]);
        }
        _ => return Err("Unsupported batch mutation"),
    }
    finish(g, source, op, selected, &affected, depth)
}

/// Each derez has its own reaction window. Count a target only if it
/// was still present and rezzed when its turn arrived.
pub(crate) fn derez_next(
    g: &mut Game,
    source: Uid,
    selected: usize,
    mut remaining: Vec<Target>,
    mut applied: Vec<Target>,
) -> Result<()> {
    while let Some(target) = remaining.pop() {
        if !g
            .corp_targets()
            .any(|p| p.uid == target.uid && p.rezzed && !p.fixed_installation())
        {
            continue;
        }
        applied.push(target);
        g.queue.push(Task::DerezBatch {
            source,
            selected,
            remaining,
            applied,
        });
        return g.derez(target.uid);
    }
    finish(g, source, Group::Derez, selected, &applied, g.queue.len())
}
