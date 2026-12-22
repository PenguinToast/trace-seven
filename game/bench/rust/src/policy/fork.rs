//! Short, separately audited Runner continuations. The ordinary policy
//! protocol never accepts a cutoff as a completed training game.
use super::{
    Encoder, Failure, POLICY_LIMIT, Session, Shard, Slot, Workload, append_row, can_retire, push,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use trace7_sim::catalog::{Deck, Side};

const MAGIC: u32 = 0x37544601;
const BOOTSTRAP: u32 = 2;
const RETIRED: u32 = 3;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prefix {
    deal: usize,
    // Digest through the origin observation, before the two actions diverge.
    opening: String,
    choices: Vec<usize>,
}

struct Branch {
    horizon: i32,
    hash: Sha256,
}

fn prefixes(source: impl Read, games: usize) -> Result<Vec<Prefix>, String> {
    let list: Vec<Prefix> = serde_json::from_reader(source).map_err(|e| e.to_string())?;
    if !(1..=65536).contains(&list.len())
        || list.windows(2).any(|p| p[0].deal >= p[1].deal)
        || list.iter().any(|p| {
            p.deal >= games || p.choices.is_empty() || p.choices.len() > POLICY_LIMIT as usize
        })
    {
        return Err("Expected ordered, nonempty fork prefixes within the workload".into());
    }
    Ok(list)
}

// Same public main-menu predicate as the independent fork_stop.ts referee.
fn runner_main(w: &[i16]) -> bool {
    w[1] > 1 && w[4] == 1 && w[5] == 1 && w[7] == 2 && w[8] == 0 && w[18] > 0 && w[28] == 0
}

// Reuse the wire encoder for both local replay and transmitted observations.
// Hash the byte count and raw row. The wire header uses a count of i16 words.
fn observe(slot: &Slot, hash: &mut Sha256, buffer: &mut Vec<[u8; 2]>) {
    let offset = buffer.len() + 4;
    append_row(buffer, slot);
    let bytes = buffer[offset..].as_flattened();
    hash.update((bytes.len() as u32).to_le_bytes());
    hash.update(bytes);
}

fn answer(slot: &mut Slot, hash: &mut Sha256, choice: usize) -> Result<(), String> {
    if choice >= slot.menu.len() {
        return Err(format!(
            "Invalid fork choice at deal {} step {}",
            slot.deal, slot.steps
        ));
    }
    slot.answer = choice;
    hash.update((choice as u32).to_le_bytes());
    Ok(())
}

// Only a validated alternative or later answer can retire. The prefix
// through the opening observation remains strict even in recovery mode.
fn retirement(
    failure: &Failure,
    enabled: bool,
    current_links: bool,
    steps: u32,
) -> Option<&'static str> {
    if !enabled || !(1..POLICY_LIMIT).contains(&steps) {
        return None;
    }
    failure
        .after_answer(true, current_links)
        .filter(|reason| can_retire(true, true, reason))
}

fn advance(
    session: &Session<'_>,
    shard: &mut Shard,
    encoder: &mut Encoder,
    retire: bool,
) -> Result<(), String> {
    session.tick(shard, encoder);
    for slot in shard.iter().flatten() {
        if let Some(failure) = &slot.failure {
            if let Some(reason) =
                retirement(failure, retire, session.spec.current_links, slot.steps)
            {
                eprintln!(
                    "fork replay deal {} step {}: {reason}",
                    slot.deal, slot.steps
                );
                continue;
            }
            let reason = match failure {
                Failure::Apply(reason) => *reason,
                Failure::Observe(reason) => reason.as_str(),
            };
            return Err(format!(
                "Fork deal {} step {}: {reason}",
                slot.deal, slot.steps
            ));
        }
    }
    Ok(())
}

fn replay(
    session: &Session<'_>,
    prefix: Prefix,
    encoder: &mut Encoder,
    scratch: &mut Vec<[u8; 2]>,
    retire: bool,
) -> Result<(Slot, Branch), String> {
    let mut shard = vec![Some(session.start_slot(prefix.deal)?)];
    session.observe(shard[0].as_mut().unwrap(), encoder)?;
    let mut hash = Sha256::new();
    let mut horizon = 0;
    for (index, &choice) in prefix.choices.iter().enumerate() {
        let slot = shard[0].as_mut().unwrap();
        if slot.game.winner.is_some() {
            return Err(format!("Fork prefix past terminal on deal {}", prefix.deal));
        }
        scratch.clear();
        observe(slot, &mut hash, scratch);
        let root = index + 1 == prefix.choices.len();
        if root {
            if slot.game.side != Side::Runner
                || !runner_main(&slot.words)
                || format!("{:x}", hash.clone().finalize()) != prefix.opening
            {
                return Err(format!("Wrong Runner fork origin on deal {}", prefix.deal));
            }
            horizon = i32::from(slot.words[6]) + 2;
        }
        answer(slot, &mut hash, choice)?;
        advance(session, &mut shard, encoder, retire && root)?;
    }
    Ok((shard.pop().unwrap().unwrap(), Branch { horizon, hash }))
}

pub(crate) fn stream(
    spec: &Workload,
    pairs: &[[Deck; 2]],
    source: impl Read,
    mut input: impl Read,
    mut output: impl Write,
) -> Result<(), String> {
    if !spec.forced_passes || spec.seed.is_empty() || spec.replay_seeds.is_some() {
        return Err("Expected seeded policy workload with forced passes".into());
    }
    let retire =
        std::env::var_os("TRACE7_FORK_RETIRE").as_deref() == Some(std::ffi::OsStr::new("1"));
    let session = Session::new(spec, pairs, true);
    let list = prefixes(source, spec.games)?;
    let mut shard = Vec::with_capacity(list.len());
    let mut branches = Vec::with_capacity(list.len());
    let mut encoder = Encoder::default();
    let mut rows = Vec::new();
    // Every supplied opening must replay before any inference is requested.
    for prefix in list {
        let (slot, branch) = replay(&session, prefix, &mut encoder, &mut rows, retire)?;
        shard.push(Some(slot));
        branches.push(branch);
    }

    let mut header = Vec::new();
    let mut replies = vec![0u8; 4 * shard.len()];
    let mut active = shard.len();
    while active > 0 {
        rows.clear();
        header.clear();
        push(&mut header, &[MAGIC, 0, 0, 0]);
        let mut count = 0u32;
        let mut finishes = 0u32;
        for (cell, branch) in shard.iter_mut().zip(&mut branches) {
            let Some(slot) = cell else { continue };
            let outcome = if slot.failure.is_some() {
                // advance already classified this failure. Bind only the
                // attempted action, never a partial observation or a result.
                RETIRED
            } else if let Some(side) = slot.game.winner {
                side as u32
            } else {
                observe(slot, &mut branch.hash, &mut rows);
                count += 1;
                if slot.game.side != Side::Runner
                    || i32::from(slot.words[6]) < branch.horizon
                    || !runner_main(&slot.words)
                {
                    continue;
                }
                // This last observation is evaluated but never answered.
                BOOTSTRAP
            };
            push(
                &mut header,
                &[slot.deal as u32, outcome, slot.steps, slot.passes],
            );
            let digest = branch.hash.finalize_reset();
            header.extend_from_slice(digest.as_chunks::<2>().0);
            finishes += 1;
            *cell = None;
        }
        let bytes = header.as_flattened_mut();
        let size =
            u32::try_from(bytes.len() - 16 + rows.len() * 2).map_err(|_| "Fork frame too large")?;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        bytes[8..12].copy_from_slice(&count.to_le_bytes());
        bytes[12..16].copy_from_slice(&finishes.to_le_bytes());
        output
            .write_all(bytes)
            .and_then(|_| output.write_all(rows.as_flattened()))
            .and_then(|_| output.flush())
            .map_err(|e| e.to_string())?;
        active -= finishes as usize;
        if active == 0 {
            break;
        }
        let pending = &mut replies[..4 * active];
        input.read_exact(pending).map_err(|e| e.to_string())?;
        let mut choices = pending.chunks_exact(4);
        for (cell, branch) in shard.iter_mut().zip(&mut branches) {
            if let Some(slot) = cell {
                let choice = u32::from_le_bytes(choices.next().unwrap().try_into().unwrap());
                answer(slot, &mut branch.hash, choice as usize)?;
            }
        }
        advance(&session, &mut shard, &mut encoder, retire)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_recovery_after_a_valid_alternative_can_retire() {
        let apply = Failure::Apply("Invalid contribution");
        let link = Failure::Observe(super::super::UNRESOLVED_CURRENT.into());
        let malformed = Failure::Observe("Invalid current link frame".into());
        assert_eq!(
            retirement(&apply, true, false, 1),
            Some("Invalid contribution")
        );
        assert!(retirement(&link, true, true, 10).is_some());
        assert!(retirement(&link, true, false, 10).is_none());
        assert!(retirement(&malformed, true, true, 10).is_none());
        for failure in [&apply, &link] {
            assert!(retirement(failure, false, true, 10).is_none());
            assert!(retirement(failure, true, true, 0).is_none());
            assert!(retirement(failure, true, true, POLICY_LIMIT).is_none());
        }
    }

    #[test]
    fn sparse_prefixes_cannot_reorder_repeat_or_escape_original_deals() {
        let parse = |ids: &[usize]| {
            let items: Vec<_> = ids
                .iter()
                .map(|id| {
                    serde_json::json!({
                        "deal": id, "choices": [1, 0], "opening": "checked during replay"
                    })
                })
                .collect();
            prefixes(serde_json::to_vec(&items).unwrap().as_slice(), 8)
        };
        assert!(parse(&[1, 5, 7]).is_ok());
        for ids in [&[][..], &[1, 1], &[5, 1], &[1, 8]] {
            assert!(parse(ids).is_err());
        }
    }

    #[test]
    fn bootstrap_requires_voluntary_runner_main_without_an_intervening_prompt() {
        let mut words = [0; 52];
        words[1] = 2;
        words[4] = 1;
        words[5] = 1;
        words[7] = 2;
        words[18] = 1;
        assert!(runner_main(&words));
        for (index, value) in [(1, 1), (4, 0), (5, 0), (7, 1), (8, 3), (18, 0), (28, 1)] {
            let mut changed = words;
            changed[index] = value;
            assert!(!runner_main(&changed));
        }
    }
}
