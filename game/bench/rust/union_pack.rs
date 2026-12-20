//! CPU layout for E602 source unions. No simulator linkage.
//! rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural/union-e604 bench/rust/union_pack.rs

use std::{collections::HashMap, slice};

type Board = [i16; 32];
type Action = [i16; 36];
type Info = [i64; 6];
type Block = [i64; 16];
type Entry = [i32; 3];

// The first copy identifies the feature vector for source and target lookups.
// Further copies need distinct softmax slots. Walk their chain in observation
// order, rewinding on the next step. No output depends on hash iteration.
#[derive(Default)]
struct Copies {
    first: usize,
    last: usize,
    mask: i32,
}

fn emit(
    copies: &mut Copies,
    entry: Entry,
    next: &mut Vec<usize>,
    out: &mut [Entry],
) -> Option<usize> {
    let last = if copies.mask == entry[2] {
        next[copies.last - 1]
    } else {
        copies.first
    };
    if last == 0 {
        let slot = next.len() + 1;
        *out.get_mut(slot - 1)? = entry;
        if copies.first == 0 {
            copies.first = slot;
        } else {
            next[copies.last - 1] = slot;
        }
        next.push(0);
        copies.last = slot;
    } else {
        out[last - 1][2] |= entry[2];
        copies.last = last;
    }
    copies.mask = entry[2];
    Some(copies.first)
}

#[derive(Default)]
struct Group {
    // Each inbox is an interned ordered list of (channel, pre-message row).
    messages: HashMap<(usize, usize, Board), usize>,
    pieces: HashMap<(Board, usize), Copies>,
    options: HashMap<(Action, usize, usize), Copies>,
    inbox: Vec<usize>,
    address: Vec<usize>,
    next: Vec<usize>,
}

impl Group {
    fn fill(
        &mut self,
        board: &[Board],
        actions: &[Action],
        info: &[Info],
        steps: &[i64],
        out: &mut [Entry],
    ) -> Option<usize> {
        self.messages.clear();
        self.pieces.clear();
        self.options.clear();
        self.next.clear();
        for (t, &step) in steps.iter().enumerate() {
            // Tail repetitions have the same visible multiset in every copy.
            if t > 0 && steps[t - 1] == step {
                break;
            }
            let end = if steps.last() == Some(&step) {
                steps.len()
            } else {
                t + 1
            };
            let mask = (1_i32 << end) - (1_i32 << t);
            let [b, count, a, moves, ..] = info[step as usize];
            let rows = &board[b as usize..(b + count) as usize];
            self.inbox.clear();
            self.inbox.resize(rows.len(), 0);
            for row in rows {
                if row[20] == 0 && row[21] == 0 {
                    continue;
                }
                let mut sender = *row;
                sender[20..22].fill(0);
                for (channel, &target) in row[20..22].iter().enumerate() {
                    if target != 0 {
                        let dst = self.inbox.get_mut((target as usize).checked_sub(1)?)?;
                        let id = self.messages.len() + 1;
                        *dst = *self.messages.entry((*dst, channel, sender)).or_insert(id);
                    }
                }
            }
            self.address.clear();
            self.address.push(0);
            for (i, mut row) in rows.iter().copied().enumerate() {
                if row[0] < 0 || !(1..32).contains(&row[1]) {
                    return None;
                }
                row[20..22].fill(0);
                let copies = self.pieces.entry((row, self.inbox[i])).or_default();
                let id = emit(copies, [t as i32, i as i32, mask], &mut self.next, out)?;
                self.address.push(id);
            }
            let menu = &actions[a as usize..(a + moves) as usize];
            for (i, mut action) in menu.iter().copied().enumerate() {
                if action[0] < 0 || !(1..128).contains(&action[1]) {
                    return None;
                }
                let src = *self.address.get(action[2] as usize)?;
                let dst = *self.address.get(action[3] as usize)?;
                action[2..4].fill(0);
                let copies = self.options.entry((action, src, dst)).or_default();
                emit(copies, [t as i32, -1 - i as i32, mask], &mut self.next, out)?;
            }
        }
        Some(self.next.len())
    }
}

fn build(
    board: &[Board],
    actions: &[Action],
    info: &[Info],
    indices: &[Block],
    size: usize,
    out: &mut [Entry],
    offsets: &mut [i64],
) -> Option<usize> {
    if board[0] != [0; 32] || actions[0] != [0; 36] {
        return None;
    }
    let (mut b, mut a) = (1, 1);
    for &[start, count, first, moves, ..] in info {
        if start != b
            || first != a
            || !(1..=32767).contains(&count)
            || !(1..=32767).contains(&moves)
        {
            return None;
        }
        b += count;
        a += moves;
    }
    if b != board.len() as i64 || a != actions.len() as i64 {
        return None;
    }
    let mut expected = 0;
    for block in indices {
        let mut padded = false;
        for (i, &step) in block.iter().enumerate() {
            if !padded && step == expected {
                expected += 1;
            } else if i > 0 && step == expected - 1 {
                padded = true;
            } else {
                return None;
            }
        }
    }
    if expected != info.len() as i64 {
        return None;
    }
    let mut group = Group::default();
    let mut used = 0;
    offsets[0] = 0;
    for (i, steps) in indices.as_flattened().chunks_exact(size).enumerate() {
        used += group.fill(board, actions, info, steps, &mut out[used..])?;
        offsets[i + 1] = used as i64;
    }
    Some(used)
}

/// Return the entry count, or -1 on invalid input. Discard outputs on failure.
///
/// # Safety
/// Call with disjoint aligned initialized buffers of the specified lengths.
/// The inputs are immutable. Output capacities are `capacity` triples and
/// `blocks * (16 / size) + 1` offsets. Lengths include any leading dummy row.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_union_pack_v1(
    board: *const Board,
    rows: usize,
    actions: *const Action,
    moves: usize,
    info: *const Info,
    steps: usize,
    indices: *const Block,
    blocks: usize,
    size: usize,
    entries: *mut Entry,
    capacity: usize,
    offsets: *mut i64,
) -> i64 {
    if !matches!(size, 8 | 16)
        || blocks == 0
        || blocks > steps
        || steps >= rows
        || steps >= moves
        || [rows, moves, capacity]
            .into_iter()
            .any(|n| n > i32::MAX as usize || n > isize::MAX as usize / size_of::<Block>())
        || board.is_null()
        || actions.is_null()
        || info.is_null()
        || indices.is_null()
        || entries.is_null()
        || offsets.is_null()
    {
        return -1;
    }
    let result = unsafe {
        build(
            slice::from_raw_parts(board, rows),
            slice::from_raw_parts(actions, moves),
            slice::from_raw_parts(info, steps),
            slice::from_raw_parts(indices, blocks),
            size,
            slice::from_raw_parts_mut(entries, capacity),
            slice::from_raw_parts_mut(offsets, blocks * (16 / size) + 1),
        )
    };
    result.map_or(-1, |n| n as i64)
}
