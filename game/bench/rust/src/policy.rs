//! Manual-window batched policy transport. The simulator only accepts complete
//! batches of menu indices. Keep game IDs and winners in the driver header.
use super::Workload;
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use trace7_sim::{
    catalog::Deck,
    game::{Action, Game},
    tensor::{ACTION, Encoder, RunHistory, UNRESOLVED_CURRENT, registrations},
};

struct Slot {
    deal: usize,
    game: Game,
    steps: u32,
    passes: u32,
    previous: [Option<[i16; ACTION]>; 2],
    history: Option<RunHistory>,
    menu: Vec<Action>,
    actions: Vec<[i16; ACTION]>,
    words: Vec<i16>,
    answer: usize,
    failure: Option<Failure>,
}

enum Failure {
    Apply(&'static str),
    Observe(String),
}

impl Failure {
    // Called only after a validated answer. A new slot cannot retire
    // before its first observation. Malformed frames always stay fatal.
    fn after_answer(&self, provisional: bool, current_links: bool) -> Option<&'static str> {
        match self {
            Self::Apply(reason) => Some(reason),
            Self::Observe(reason)
                if provisional && current_links && reason == UNRESOLVED_CURRENT =>
            {
                Some(UNRESOLVED_CURRENT)
            }
            Self::Observe(_) => None,
        }
    }
}

// Only a checked, in-menu answer can reach Apply. An internal rejection
// remains a rules defect even when an audited learner can replay the deal.
fn can_retire(provisional: bool, replay_rejections: bool, reason: &str) -> bool {
    provisional
        && (replay_rejections
            || reason.starts_with("Unsupported ")
            || reason.starts_with("Unimplemented "))
}

const MAGIC: u32 = 0x37545003;
const LISTS_FLAG: u32 = 0x10000;
const BOARD_START: usize = 4 + 48;
// Manual policy steps include all forced passes and Archives accesses.
// Match tensor.ts and native_audit.py. Never infer a winner at the cap.
const POLICY_LIMIT: u32 = 24_000;
// Store whole little-endian words while assembling each frame. This
// lets Vec append a row directly without zero-filling it before the copy.
fn push(out: &mut Vec<[u8; 2]>, words: &[u32]) {
    for w in words {
        let [a, b, c, d] = w.to_le_bytes();
        out.extend([[a, b], [c, d]]);
    }
}

fn append_row(buf: &mut Vec<[u8; 2]>, slot: &Slot) {
    push(buf, &[slot.deal as u32, slot.words.len() as u32]);
    buf.extend(slot.words.iter().map(|w| w.to_le_bytes()));
}

// The first complete row primes the peer's per-deal cache. Validate
// against the actual full encoding every time, including that first row.
fn append_cached_row(
    buf: &mut Vec<[u8; 2]>,
    deal: usize,
    first: bool,
    words: &[i16],
    lists: &[[i16; 32]],
) -> Result<(), String> {
    let end = BOARD_START + lists.len() * 32;
    if words.get(BOARD_START..end) != Some(lists.as_flattened()) || words.get(end + 1) != Some(&3)
    // first non-registration row: Corp identity
    {
        return Err(format!(
            "Policy registration prefix mismatch on deal {deal}"
        ));
    }
    // The row count describes the reconstructed tensor. Only the outer
    // frame length accounts for the omitted physical bytes.
    push(buf, &[deal as u32, words.len() as u32]);
    if first {
        buf.extend(words.iter().map(|w| w.to_le_bytes()));
    } else {
        buf.extend(words[..BOARD_START].iter().map(|w| w.to_le_bytes()));
        buf.extend(words[end..].iter().map(|w| w.to_le_bytes()));
    }
    Ok(())
}

type Shard = Vec<Option<Slot>>;
struct Worker {
    request: SyncSender<Shard>,
    result: Receiver<Shard>,
}

pub(super) struct Session<'a> {
    spec: &'a Workload,
    pairs: &'a [[Deck; 2]],
    lists: Vec<Vec<[i16; 32]>>,
    provisional: bool,
    cache_lists: bool,
    pub(super) menu_pools: Option<Vec<trace7_sim::menu_pool::Pool>>,
}

fn threads(setting: Option<&str>, width: usize) -> Result<usize, String> {
    match setting.unwrap_or("1").parse::<usize>() {
        Ok(n @ 1..=64) => Ok(n.min(width)),
        _ => Err("TRACE7_POLICY_THREADS must be between 1 and 64".into()),
    }
}

pub(super) fn stream(
    spec: &Workload,
    pairs: &[[Deck; 2]],
    provisional: bool,
    input: impl Read,
    output: impl Write,
) -> Result<(), String> {
    let setting = std::env::var_os("TRACE7_POLICY_THREADS");
    let count = threads(
        setting.as_ref().map(|s| s.to_str().unwrap_or("")),
        spec.parallel.min(spec.games),
    )?;
    let mut session = Session::new(spec, pairs, provisional);
    // This source is also included by the in-process bridge. The optional
    // stream format belongs only to the executable's shadow-policy mode.
    session.cache_lists = option_env!("CARGO_BIN_NAME") == Some("trace7-sim")
        && provisional
        && spec.replay_seeds.is_none()
        && std::env::var_os("TRACE7_WIRE_LISTS").as_deref() == Some(std::ffi::OsStr::new("1"));
    session.run(count, input, output)
}

impl<'a> Session<'a> {
    pub(super) fn new(spec: &'a Workload, pairs: &'a [[Deck; 2]], provisional: bool) -> Self {
        Self {
            spec,
            pairs,
            lists: pairs.iter().map(registrations).collect(),
            provisional,
            cache_lists: false,
            menu_pools: None,
        }
    }

    pub(super) fn run(
        &self,
        count: usize,
        input: impl Read,
        output: impl Write,
    ) -> Result<(), String> {
        thread::scope(|scope| {
            let mut workers = Vec::new();
            // One shard stays on the caller. Each other worker owns one
            // contiguous shard during a tick and returns the same allocation.
            // There is at most one job in flight per worker. Dropping the
            // senders on any I/O or rules error also releases idle workers.
            for _ in 1..count {
                let (request, jobs) = sync_channel::<Shard>(1);
                let (send, result) = sync_channel(1);
                thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        let mut encoder = Encoder::default();
                        while let Ok(mut shard) = jobs.recv() {
                            self.tick(&mut shard, &mut encoder);
                            if send.send(shard).is_err() {
                                break;
                            }
                        }
                    })
                    .map_err(|e| e.to_string())?;
                workers.push(Worker { request, result });
            }
            self.drive(&workers, input, output)
        })
    }

    fn drive(
        &self,
        workers: &[Worker],
        mut input: impl Read,
        mut output: impl Write,
    ) -> Result<(), String> {
        let spec = self.spec;
        let replay_rejections = std::env::var_os("TRACE7_REPLAY_REJECTIONS").as_deref()
            == Some(std::ffi::OsStr::new("1"));
        let width = spec.parallel.min(spec.games);
        let count = workers.len() + 1;
        let magic = MAGIC
            + LISTS_FLAG * u32::from(self.cache_lists)
            + 4 * (u32::from(spec.live_ice)
                + u32::from(spec.subroutines)
                + u32::from(spec.captions)
                + u32::from(spec.run_history)
                + u32::from(spec.corp_text)
                // Compact 8 branches from 6 and skips the Corp text profile.
                + 2 * u32::from(spec.access_links)
                + u32::from(spec.current_links)
                + u32::from(spec.structured_runs)
                // Compact 11 branches directly from 9, without structured runs.
                + 2 * u32::from(spec.linked_choices))
            + 2 * u32::from(self.provisional)
            + u32::from(spec.forced_passes);
        let terminal = if spec.forced_passes { 4 } else { 3 };
        let mut shards: Vec<Shard> = (0..count)
            .map(|i| {
                let len = width / count + usize::from(i < width % count);
                (0..len).map(|_| None).collect()
            })
            .collect();
        let mut encoder = Encoder::default();
        let mut done = Vec::new();
        let mut buf = Vec::new();
        let mut next = 0;
        loop {
            // Only the coordinator assigns deal numbers, including when
            // slots in different shards become vacant in the same batch.
            for slot in shards.iter_mut().flatten() {
                if next == spec.games {
                    break;
                }
                if slot.is_none() {
                    let [corp, runner] = &self.pairs[next % self.pairs.len()];
                    // The slot and wire ID are local to this stream. Only
                    // the referee's chance sequence uses the archived seed.
                    let mut game = match &spec.replay_seeds {
                        Some(seeds) => Game::new(&seeds[next], corp, runner)?,
                        None => Game::new(&format!("{}/{}", spec.seed, next), corp, runner)?,
                    };
                    if let Some(pools) = &self.menu_pools {
                        game.menu_pool = Some(pools[next]);
                    }
                    if spec.structured_runs {
                        game.track_public_runs();
                    }
                    *slot = Some(Slot {
                        deal: next,
                        game,
                        steps: 0,
                        passes: 0,
                        previous: [None; 2],
                        history: spec.run_history.then(RunHistory::default),
                        menu: Vec::new(),
                        actions: Vec::new(),
                        words: Vec::new(),
                        answer: 0,
                        failure: None,
                    });
                    next += 1;
                }
            }
            // Before the final refill a vacancy fixes the position of
            // the next deal. Afterwards only the relative order matters.
            // Drop holes once, so short frames neither scan dead games
            // nor dispatch workers whose entire shard has finished.
            if next == spec.games && !done.is_empty() {
                for shard in &mut shards {
                    shard.retain(Option::is_some);
                }
                shards.retain(|shard| !shard.is_empty());
            }
            let n: usize = shards.iter().map(Vec::len).sum();
            buf.clear();
            push(
                &mut buf,
                &[magic, 0, n as u32, done.len() as u32 / terminal],
            );
            push(&mut buf, &done);
            done.clear();
            for row in shards.iter_mut().flatten().flatten() {
                // New slots have no pending observation. Continuing slots
                // were projected in parallel immediately after their move.
                if let Some(Failure::Observe(error)) = row.failure.take() {
                    return Err(error);
                }
                if row.words.is_empty() {
                    self.observe(row, &mut encoder)?;
                }
                if self.cache_lists {
                    append_cached_row(
                        &mut buf,
                        row.deal,
                        row.steps == 0,
                        &row.words,
                        &self.lists[row.deal % self.lists.len()],
                    )?;
                } else {
                    append_row(&mut buf, row);
                }
            }
            let buf = buf.as_flattened_mut();
            let len = u32::try_from(buf.len() - 16).map_err(|_| "Policy frame too large")?;
            buf[4..8].copy_from_slice(&len.to_le_bytes());
            output
                .write_all(buf)
                .and_then(|_| output.flush())
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Ok(());
            }
            input
                .read_exact(&mut buf[..4 * n])
                .map_err(|e| e.to_string())?;
            // Validate the whole reply before any game advances.
            for (row, word) in shards
                .iter_mut()
                .flatten()
                .flatten()
                .zip(buf[..4 * n].chunks_exact(4))
            {
                let i = u32::from_le_bytes(word.try_into().unwrap()) as usize;
                if i >= row.menu.len() {
                    return Err("Invalid policy index".into());
                }
                row.answer = i;
            }
            if n < width && n <= count {
                // One long game can outlive the rest by thousands of prompts.
                // Avoid waking the entire pool for a sparse final batch.
                for shard in &mut shards {
                    self.tick(shard, &mut encoder);
                }
            } else {
                for (worker, shard) in workers.iter().zip(&mut shards[1..]) {
                    worker
                        .request
                        .send(std::mem::take(shard))
                        .map_err(|_| "Policy worker stopped")?;
                }
                self.tick(&mut shards[0], &mut encoder);
                for (worker, shard) in workers.iter().zip(&mut shards[1..]) {
                    *shard = worker.result.recv().map_err(|_| "Policy worker stopped")?;
                }
            }
            // Commit errors and terminals in wire order, not finish order.
            // All action errors precede observation errors on the next frame.
            for slot in shards.iter_mut().flatten() {
                let Some(s) = slot else { continue };
                let outcome =
                    if let Some(reason) = s.failure.as_ref().and_then(|failure| {
                        failure.after_answer(self.provisional, spec.current_links)
                    }) {
                        if !can_retire(self.provisional, replay_rejections, reason) {
                            return Err(format!("deal {} step {}: {reason}", s.deal, s.steps));
                        }
                        // Retire both seats for full replay in TypeScript.
                        let kind = if can_retire(true, false, reason) {
                            "replay"
                        } else {
                            "rules rejection"
                        };
                        eprintln!("shadow {kind} deal {} step {}: {reason}", s.deal, s.steps);
                        2
                    } else if let Some(side) = s.game.winner {
                        side as u32
                    } else {
                        continue;
                    };
                done.extend([s.deal as u32, outcome, s.steps]);
                if spec.forced_passes {
                    done.push(s.passes);
                }
                *slot = None;
            }
        }
    }

    fn tick(&self, shard: &mut Shard, encoder: &mut Encoder) {
        for s in shard.iter_mut().flatten() {
            s.previous[s.game.side as usize] = Some(s.actions[s.answer]);
            if let Err(reason) = s.advance(s.answer, self.spec.forced_passes) {
                s.failure = Some(Failure::Apply(reason));
            } else if s.game.winner.is_none()
                && let Err(e) = self.observe(s, encoder)
            {
                s.failure = Some(Failure::Observe(e));
            }
        }
    }

    fn observe(&self, row: &mut Slot, encoder: &mut Encoder) -> Result<(), String> {
        let g = &row.game;
        if row.steps >= POLICY_LIMIT {
            return Err(format!("Incomplete policy game {}", row.deal));
        }
        if row.menu.is_empty() {
            g.actions(&mut row.menu);
        }
        if row.menu.is_empty() {
            return Err("Empty policy menu".into());
        }
        row.words.clear();
        encoder.encode(
            g,
            &self.lists[row.deal % self.lists.len()],
            &row.menu,
            row.previous[g.side as usize],
            &mut row.words,
        );
        if self.spec.subroutines {
            encoder.with_subroutines(g, &row.menu, &mut row.words, self.spec.captions)?;
        } else if self.spec.live_ice {
            encoder.enrich(g, &row.menu, &mut row.words)?;
        }
        // History belongs to the deal, never the worker's shared encoder.
        // Slot::advance can skip passes without entering this path.
        if self.spec.corp_text {
            encoder.corp_text(g, &row.menu, &mut row.words)?;
        }
        if let Some(history) = &mut row.history {
            encoder.observe_history(history, g, &mut row.words)?;
        }
        if self.spec.access_links {
            encoder.access_links(g, &row.menu, &mut row.words)?;
        }
        if self.spec.current_links
            && let Err(reason) =
                encoder.policy_links(g, &row.menu, &mut row.words, self.spec.linked_choices)
        {
            if reason == UNRESOLVED_CURRENT && row.steps > 0 && self.provisional {
                return Err(reason.into());
            }
            return Err(format!("deal {} step {}: {reason}", row.deal, row.steps));
        }
        trace7_sim::catalog::policy_prints(&mut row.words);
        // Keep the compact 8 action for this seat's history, except for
        // compact 11's final choice ordinal. Never copy current pointers.
        std::mem::swap(&mut row.actions, &mut encoder.choices);
        Ok(())
    }
}

impl Slot {
    fn advance(&mut self, i: usize, bypass: bool) -> Result<(), &'static str> {
        // Count every attempted choice, even on a retired slot.
        self.steps += 1;
        self.game.apply(self.menu[i])?;
        self.menu.clear();
        // Only an unconditional Continue can bypass the network.
        while bypass && self.game.winner.is_none() && self.steps < POLICY_LIMIT {
            self.game.actions(&mut self.menu);
            if self.menu.len() != 1 || self.menu[0].kind != "continue" {
                break;
            }
            self.steps += 1;
            self.passes += 1;
            self.game.apply(self.menu[0])?;
            self.menu.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_mismatch_is_rejected_even_before_the_cache_is_primed() {
        let mut lists = [[0; 32]; 2];
        lists[0][1] = 1;
        lists[1][1] = 2;
        let mut words = vec![0; BOARD_START];
        words.extend(lists.as_flattened());
        words.extend([0, 3]);
        for first in [true, false] {
            for index in [BOARD_START, BOARD_START + 32 + 4, words.len() - 1] {
                let mut wrong = words.clone();
                wrong[index] += 1;
                let mut out = vec![];
                assert!(append_cached_row(&mut out, 7, first, &wrong, &lists).is_err());
                assert!(out.is_empty());
            }
        }
    }

    #[test]
    fn cached_row_omits_only_the_two_lists_and_keeps_full_length_and_current_state() {
        use trace7_sim::catalog::{Registration, Side};
        let decks: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
        let pair = [
            ("starter-corp", Side::Corp),
            ("starter-runner", Side::Runner),
        ]
        .map(|(name, side)| {
            serde_json::from_value::<Registration>(decks[name].clone())
                .unwrap()
                .expand(side)
                .unwrap()
        });
        let lists = registrations(&pair);
        let mut encoder = Encoder::default();
        let mut game = Game::new("wire-lists", &pair[0], &pair[1]).unwrap();
        let mut prefix = vec![];
        for first in [true, false] {
            let mut menu = vec![];
            game.actions(&mut menu);
            let mut words = vec![];
            encoder.encode(&game, &lists, &menu, None, &mut words);
            let mut row = vec![];
            append_cached_row(&mut row, 9, first, &words, &lists).unwrap();
            let bytes = row.as_flattened();
            assert_eq!(bytes[..4], 9_u32.to_le_bytes());
            assert_eq!(bytes[4..8], (words.len() as u32).to_le_bytes());
            let (header, board) = bytes[8..].split_at(BOARD_START * 2);
            let expected: Vec<_> = words.iter().flat_map(|v| v.to_le_bytes()).collect();
            if first {
                assert_eq!(bytes[8..], expected);
                prefix.extend_from_slice(&board[..lists.len() * 64]);
                game.apply(menu[0]).unwrap();
            } else {
                assert_eq!([header, prefix.as_slice(), board].concat(), expected);
            }
        }
    }

    #[test]
    fn only_an_unrepresented_current_address_can_retire_an_audited_observation() {
        let missing = Failure::Observe(UNRESOLVED_CURRENT.into());
        assert_eq!(missing.after_answer(true, true), Some(UNRESOLVED_CURRENT));
        assert_eq!(missing.after_answer(false, true), None);
        assert_eq!(missing.after_answer(true, false), None);
        assert_eq!(
            Failure::Observe("Invalid current link frame".into()).after_answer(true, true),
            None
        );
    }

    #[test]
    fn in_menu_rejection_needs_an_explicit_shadow_replay() {
        for opt_in in [false, true] {
            assert!(!can_retire(false, opt_in, "Invalid contribution"));
            assert!(!can_retire(false, opt_in, "Unsupported effect"));
            assert!(can_retire(true, opt_in, "Unsupported effect"));
            assert!(can_retire(true, opt_in, "Unimplemented effect"));
            assert_eq!(can_retire(true, opt_in, "Invalid contribution"), opt_in);
        }
    }

    #[test]
    fn thread_setting_defaults_to_serial_and_is_bounded_by_active_lanes() {
        assert_eq!(threads(None, 3).unwrap(), 1);
        assert_eq!(threads(Some("4"), 3).unwrap(), 3);
        for n in ["", "-1", "0", "65", "auto"] {
            assert!(threads(Some(n), 3).is_err());
        }
    }
}
