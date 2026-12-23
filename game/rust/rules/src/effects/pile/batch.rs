//! Capture the printed identities before the first card moves. Selections
//! are paid together. Only removal from the rig can still be prevented.
use crate::{Game, Result, Side::Runner, Source, Uid, definition, effects::Task};
use trace7_cards::{
    batches::{Outcome, Target},
    selection::batch::Movement,
};

pub(super) fn commit(g: &mut Game, source: Uid, movement: Movement) -> Result<()> {
    let source = Source::from(g.piece(source).ok_or("Missing selection source")?);
    let selected = std::mem::take(&mut g.selected);
    let zone = match movement {
        Movement::TrashInstalled => &g.rig,
        Movement::TrashGrip(_) | Movement::BottomGrip => &g.runner.hand,
    };
    let mut targets = Vec::with_capacity(selected.len());
    for &uid in &selected {
        let p = zone
            .iter()
            .find(|p| p.uid == uid && movement.accepts(p.id.card().kind))
            .ok_or("Card is no longer eligible")?;
        targets.push(Target {
            uid,
            id: p.id,
            faceup: p.faceup,
            installed_copy: g
                .rig
                .iter()
                .any(|q| q.faceup && q.id == p.id && q.uid != uid),
        });
    }
    match movement {
        Movement::TrashInstalled => {
            g.queue.push(Task::AfterRigTrash { source, targets });
            for uid in selected {
                if g.rig.iter().any(|p| p.uid == uid) {
                    g.trash_by(Runner, uid)?;
                }
            }
        }
        Movement::TrashGrip(_) => {
            // Bind the reward before moving the cards. Any trash reactions
            // pushed during the simultaneous movement resolve above it.
            reward(g, source, selected.len(), &targets)?;
            if !selected.is_empty() {
                let pieces = selected
                    .into_iter()
                    .map(|uid| g.take(uid))
                    .collect::<Result<Vec<_>>>()?;
                g.trash_grip_batch(pieces)?;
            }
        }
        Movement::BottomGrip => {
            for uid in selected {
                let p = g.take(uid)?;
                g.place_from_hand(p, true);
            }
            reward(g, source, targets.len(), &targets)?;
        }
    }
    Ok(())
}

pub(in crate::effects) fn after_rig_trash(
    g: &mut Game,
    source: Source,
    mut targets: Vec<Target>,
) -> Result<()> {
    let selected = targets.len();
    targets.retain(|p| !g.rig.iter().any(|q| q.uid == p.uid));
    reward(g, source, selected, &targets)
}

fn reward(g: &mut Game, source: Source, selected: usize, targets: &[Target]) -> Result<()> {
    let then = definition(source.print)
        .and_then(|d| d.after_runner_batch)
        .ok_or("Missing selection continuation")?;
    if let Some(effect) = then(Outcome {
        selected,
        moved: targets.len(),
        targets,
    })? {
        g.effects(Runner, source.uid, &[effect])?;
    }
    Ok(())
}
