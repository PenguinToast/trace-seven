//! Commit a complete selection atomically. The card's continuation sees
//! only direct results, before the next payment or selection is offered.
use super::*;
use crate::effects::Task;
use trace7_cards::batches::{Outcome, Plan, Target};

/// Selection fixes the copies and their printed properties. The payout
/// depends on which direct trashes actually settled after interrupts.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct RezzedTrash {
    source: Uid,
    max: Option<u8>,
    limit: usize,
    targets: Vec<Target>,
}

impl RezzedTrash {
    pub(crate) fn ids(&self) -> impl Iterator<Item = Uid> + '_ {
        self.targets.iter().map(|t| t.uid)
    }

    pub(crate) fn finish(mut self, g: &mut Game, moved: &[Uid], depth: usize) -> Result<()> {
        let selected = self.targets.len();
        self.targets.retain(|t| moved.contains(&t.uid));
        finish(
            g,
            self.source,
            Group::TrashRezzed { max: self.max },
            selected,
            &self.targets,
            depth,
            self.limit,
        )
    }
}

pub(super) fn plan(g: &Game, source: Uid, op: Group) -> Plan {
    g.piece(source)
        .and_then(|p| definition(g.ability_print(p)))
        .map_or(Plan::DEFAULT, |d| d.batch_plan(op))
}

impl Game {
    /// The requested instruction can belong to a copied agenda. The
    /// physical source remains the focus, even when the ability is copied.
    pub fn batch_terms(&self, op: Group) -> trace7_cards::batches::Terms {
        let source = self
            .prompt
            .and_then(|q| self.piece(q.source))
            .map(|p| self.ability_print(p));
        op.terms(source)
    }
}

fn finish(
    g: &mut Game,
    source: Uid,
    op: Group,
    selected: usize,
    affected: &[Target],
    depth: usize,
    limit: usize,
) -> Result<()> {
    let steps = (plan(g, source, op).after)(
        Outcome {
            selected,
            moved: affected.len(),
            targets: affected,
        },
        limit,
    )?;
    if !steps.is_empty() {
        let start = g.queue.len();
        g.effects(Corp, source, &steps)?;
        // The queue is a stack. Reactions finish first, then every
        // continuation runs in the exact order specified by the card.
        g.queue.defer_effects(depth, g.queue.len() - start);
    }
    Ok(())
}

/// Stage the selected cards as a suffix of the inspected R&D prefix.
/// The exposed prefix remains available for reordering. No copy leaves
/// its zone until the card has instructed us to finish the movement.
fn partition(g: &mut Game, limit: usize, selected: &[Uid]) -> Result<()> {
    let keep = limit
        .checked_sub(selected.len())
        .ok_or("Invalid R&D selection")?;
    let prefix = g.corp.deck.get_mut(..limit).ok_or("Missing R&D cards")?;
    for (offset, uid) in selected.iter().enumerate() {
        let unsorted = &mut prefix[..limit - offset];
        let i = unsorted
            .iter()
            .position(|p| p.uid == *uid)
            .ok_or("Missing R&D copy")?;
        unsorted[i..].rotate_left(1);
    }
    prefix[keep..].reverse();
    Ok(())
}

/// HQ movements always prepend in selection order. The printed
/// instruction determines whether the shuffle discloses the count.
pub(super) fn shuffle_hand(g: &mut Game, selected: Vec<Uid>, announce_count: bool) -> Result<()> {
    let count = selected.len();
    for uid in selected {
        let p = g.take(uid)?;
        g.return_for_shuffle(p);
    }
    if announce_count {
        g.shuffle_batch(Corp, crate::ShuffleBatch::Hand(count))
    } else {
        g.shuffle(Corp)
    }
    Ok(())
}

pub(super) fn commit(g: &mut Game, source: Uid, op: Group, limit: usize) -> Result<()> {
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
        Group::TrashRezzed { max } => {
            return g.trash_rezzed_group(RezzedTrash {
                source,
                max,
                limit,
                targets: affected,
            });
        }
        Group::RevealHq { .. } => {
            if !affected.is_empty() {
                let ids = affected.iter().map(|p| p.id).collect();
                g.reveal_group(Corp, ids, Some(crate::Location::Hand), false);
            }
        }
        Group::RevealFacedownAndShuffle(_) | Group::RecycleArchives(_) => {
            if matches!(op, Group::RevealFacedownAndShuffle(_)) && !affected.is_empty() {
                if affected.iter().any(|p| p.faceup) {
                    return Err("Expected a facedown card in Archives");
                }
                let ids = affected.iter().map(|p| p.id).collect();
                g.reveal_group(Corp, ids, Some(crate::Location::Discard), false);
            }
            for uid in group {
                let card = g.take(uid)?;
                g.return_for_shuffle(card);
            }
            g.shuffle_batch(Corp, crate::ShuffleBatch::Discard(selected));
        }
        Group::SelectRezzed { .. } | Group::SelectRig(_) => {}
        Group::BottomHq => {
            for uid in group {
                let p = g.take(uid)?;
                g.place_in_deck(p, true);
            }
        }
        Group::ShuffleHand { announce_count, .. } => shuffle_hand(g, group, announce_count)?,
        Group::RecycleAgendas(_) => {
            if !group.is_empty() {
                let from = if group
                    .iter()
                    .all(|uid| g.corp.hand.iter().any(|p| p.uid == *uid))
                {
                    Some(crate::Location::Hand)
                } else if group
                    .iter()
                    .all(|uid| g.corp.discard.iter().any(|p| p.uid == *uid))
                {
                    Some(crate::Location::Discard)
                } else {
                    None
                };
                let revealed = affected.iter().map(|p| p.id).collect();
                g.reveal_group(Corp, revealed, from, true);
            }
            if let Some(credits) = plan(g, source, op).reveal_credits {
                let gain = credits(Outcome {
                    selected,
                    moved: affected.len(),
                    targets: &affected,
                })?;
                g.card_gain(source, Corp, gain)?;
            }
            for uid in group {
                let p = g.take(uid)?;
                g.return_for_shuffle(p);
            }
            g.shuffle(Corp);
        }
        Group::TakeFromRd(_) => {
            for uid in group {
                let p = g.take(uid)?;
                g.give_to_hand(p, crate::Location::Deck);
            }
        }
        Group::PartitionRd(_) => partition(g, limit, &group)?,
        Group::StageFacedown(_) => {
            if !g.staged_archives.is_empty() {
                return Err("Archives selection already in progress");
            }
            for p in &mut g.corp.discard {
                if group.contains(&p.uid) {
                    p.faceup = false;
                    p.runner_seen = false;
                    p.rezzed = false;
                }
            }
            g.staged_archives = group;
        }
        Group::ShuffleStaged(_) | Group::TopStaged => {
            for uid in group {
                let index = g
                    .staged_archives
                    .iter()
                    .position(|&x| x == uid)
                    .ok_or("Not a selected Archives card")?;
                g.staged_archives.remove(index);
                let p = g.take(uid)?;
                g.return_for_shuffle(p);
            }
            if matches!(op, Group::ShuffleStaged(_)) {
                g.shuffle(Corp);
            }
        }
        Group::Derez => {
            affected.reverse();
            return derez_next(g, source, selected, affected, vec![]);
        }
        _ => return Err("Unsupported batch mutation"),
    }
    finish(g, source, op, selected, &affected, depth, limit)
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
    finish(
        g,
        source,
        Group::Derez,
        selected,
        &applied,
        g.queue.len(),
        selected,
    )
}
