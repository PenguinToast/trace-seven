//! CPU layout for E602 source unions. No simulator linkage.
//! rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural/union-e604 bench/rust/union_pack.rs

use std::{collections::HashMap, slice};

type Board = [i16; 32];
type Action = [i16; 36];
type Info = [i64; 6];
type Block = [i64; 16];
type Entry = [i32; 3];

// The split layout retains the inputs needed to project representatives
// directly. Pieces and options each have their own one-based slot space.
struct Encoder<'a> {
    pieces: &'a mut [[i32; 2]],
    options: &'a mut [[i32; 4]],
    edges: &'a mut [[i32; 3]],
    prior: &'a mut [i32],
    back: &'a mut [i32],
    used: [usize; 3],
}

enum Layout<'a, 'b> {
    Mixed(&'a mut [Entry]),
    Split(&'a mut Encoder<'b>),
}

// The first copy identifies the feature vector for source and target lookups.
// Further copies need distinct softmax slots. Walk their chain in observation
// order, rewinding on the next step. No output depends on hash iteration.
#[derive(Default)]
struct Copies {
    first: usize,
    last: usize,
    mask: i32,
}

fn emit<const N: usize, const BITMAP: usize>(
    copies: &mut Copies,
    entry: [i32; N],
    next: &mut Vec<usize>,
    out: &mut [[i32; N]],
) -> Option<usize> {
    let last = if copies.mask == entry[BITMAP] {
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
        out[last - 1][BITMAP] |= entry[BITMAP];
        copies.last = last;
    }
    copies.mask = entry[BITMAP];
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
    option_next: Vec<usize>,
}

impl Group {
    fn fill(
        &mut self,
        board: &[Board],
        actions: &[Action],
        info: &[Info],
        steps: &[i64],
        mut layout: Layout<'_, '_>,
    ) -> Option<usize> {
        self.messages.clear();
        self.pieces.clear();
        self.options.clear();
        self.next.clear();
        self.option_next.clear();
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
            let previous = self.next.len();
            let mut prior = 0;
            for (i, mut row) in rows.iter().copied().enumerate() {
                if row[0] < 0 || !(1..32).contains(&row[1]) {
                    return None;
                }
                row[20..22].fill(0);
                let copies = self.pieces.entry((row, self.inbox[i])).or_default();
                let id = match &mut layout {
                    Layout::Mixed(out) => {
                        emit::<3, 2>(copies, [t as i32, i as i32, mask], &mut self.next, out)?
                    }
                    Layout::Split(e) => {
                        let id = emit::<2, 1>(
                            copies,
                            [b as i32 + i as i32, mask],
                            &mut self.next,
                            &mut e.pieces[e.used[0]..],
                        )?;
                        // Reuse the consumed signatures for actual copy slots.
                        self.inbox[i] = copies.last;
                        if row[1] == 22 {
                            if prior != 0 {
                                return None;
                            }
                            prior = id as i32;
                        }
                        id
                    }
                };
                self.address.push(id);
            }
            if let Layout::Split(e) = &mut layout {
                e.prior[step as usize] = prior;
                // Only the first occurrence of a receiver contributes its
                // ordered inbox. Senders use their pre-message projection.
                for (i, row) in rows.iter().enumerate() {
                    for (channel, &target) in row[20..22].iter().enumerate() {
                        if target != 0 {
                            let dst = self.inbox[target as usize - 1];
                            if dst > previous {
                                e.edges[e.used[2]] =
                                    [channel as i32, self.inbox[i] as i32, dst as i32];
                                e.used[2] += 1;
                            }
                        }
                    }
                }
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
                match &mut layout {
                    Layout::Mixed(out) => {
                        emit::<3, 2>(copies, [t as i32, -1 - i as i32, mask], &mut self.next, out)?;
                    }
                    Layout::Split(e) => {
                        let row = a as usize + i;
                        emit::<4, 1>(
                            copies,
                            [row as i32, mask, src as i32, dst as i32],
                            &mut self.option_next,
                            &mut e.options[e.used[1]..],
                        )?;
                        e.back[row] = copies.last as i32;
                    }
                }
            }
        }
        if let Layout::Split(e) = layout {
            e.used[0] += self.next.len();
            e.used[1] += self.option_next.len();
        }
        Some(self.next.len())
    }
}

fn validate(board: &[Board], actions: &[Action], info: &[Info], indices: &[Block]) -> Option<()> {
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
    (expected == info.len() as i64).then_some(())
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
    validate(board, actions, info, indices)?;
    let mut group = Group::default();
    let mut used = 0;
    offsets[0] = 0;
    for (i, steps) in indices.as_flattened().chunks_exact(size).enumerate() {
        used += group.fill(board, actions, info, steps, Layout::Mixed(&mut out[used..]))?;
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

fn encode(
    board: &[Board],
    actions: &[Action],
    info: &[Info],
    indices: &[Block],
    mut encoder: Encoder<'_>,
    offsets: &mut [[i32; 3]],
) -> Option<()> {
    validate(board, actions, info, indices)?;
    encoder.back[0] = 0;
    offsets[0] = [0; 3];
    let mut group = Group::default();
    for (i, steps) in indices.iter().enumerate() {
        group.fill(board, actions, info, steps, Layout::Split(&mut encoder))?;
        offsets[i + 1] = encoder.used.map(|n| n as i32);
    }
    Some(())
}

/// Return 1 on success, -1 on invalid input. Discard outputs on failure.
/// Each 16-step block has local one-based piece and option slots (0 is null).
/// The absolute row IDs include the Resident sentinel at index zero.
///
/// # Safety
/// All buffers must be disjoint, aligned and initialized. Inputs follow
/// trace7_union_pack_v1. Supply the following contiguous i32 outputs:
/// pieces[rows,2] = board row and visibility mask, options[moves,4] =
/// action row, mask, source and destination, edges[2*rows,3] = channel,
/// sender and receiver, prior[steps] = prior piece, back[moves] = option,
/// offsets[blocks+1,3] = cumulative piece, option and edge counts.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_encoder_pack_v1(
    board: *const Board,
    rows: usize,
    actions: *const Action,
    moves: usize,
    info: *const Info,
    steps: usize,
    indices: *const Block,
    blocks: usize,
    pieces: *mut [i32; 2],
    options: *mut [i32; 4],
    edges: *mut [i32; 3],
    prior: *mut i32,
    back: *mut i32,
    offsets: *mut [i32; 3],
) -> i64 {
    if blocks == 0
        || blocks > steps
        || steps >= rows
        || steps >= moves
        || rows > i32::MAX as usize / 2
        || moves > i32::MAX as usize
        || rows.max(moves) > isize::MAX as usize / size_of::<Block>()
        || board.is_null()
        || actions.is_null()
        || info.is_null()
        || indices.is_null()
        || pieces.is_null()
        || options.is_null()
        || edges.is_null()
        || prior.is_null()
        || back.is_null()
        || offsets.is_null()
    {
        return -1;
    }
    let result = unsafe {
        encode(
            slice::from_raw_parts(board, rows),
            slice::from_raw_parts(actions, moves),
            slice::from_raw_parts(info, steps),
            slice::from_raw_parts(indices, blocks),
            Encoder {
                pieces: slice::from_raw_parts_mut(pieces, rows),
                options: slice::from_raw_parts_mut(options, moves),
                edges: slice::from_raw_parts_mut(edges, rows * 2),
                prior: slice::from_raw_parts_mut(prior, steps),
                back: slice::from_raw_parts_mut(back, moves),
                used: [0; 3],
            },
            slice::from_raw_parts_mut(offsets, blocks + 1),
        )
    };
    if result.is_some() { 1 } else { -1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_preserves_copies_and_sends_once_per_distinct_inbox() {
        // Two indistinguishable senders feed the same receiver. First the
        // menu loses a duplicate, then the receiver loses its second edge.
        let mut board = [[0; 32]; 13];
        for start in [1, 4, 8] {
            board[start][1] = 11;
            board[start][20] = 3;
            board[start + 1][1] = 11;
            board[start + 1][21] = if start == 8 { 0 } else { 3 };
            board[start + 2][1] = 13;
        }
        board[7][1] = 22;
        board[11][1] = 22;
        board[12][1] = 11;
        let mut actions = [[0; 36]; 6];
        for row in &mut actions[1..5] {
            row[1..4].copy_from_slice(&[4, 1, 3]);
        }
        actions[1][2] = 2;
        actions[5][1] = 4;
        let info = [
            [1, 3, 1, 2, 0, 1],
            [4, 4, 3, 1, 0, 2],
            [8, 4, 4, 1, 0, 3],
            [12, 1, 5, 1, 0, 4],
        ];
        let mut blocks = [[2; 16], [3; 16]];
        blocks[0][..2].copy_from_slice(&[0, 1]);
        let mut pieces = [[0; 2]; 13];
        let mut options = [[0; 4]; 6];
        let mut edges = [[0; 3]; 26];
        let mut prior = [-1; 4];
        let mut back = [-1; 6];
        let mut offsets = [[-1; 3]; 3];
        let mut pack = |rows: &[Board]| unsafe {
            trace7_encoder_pack_v1(
                rows.as_ptr(),
                rows.len(),
                actions.as_ptr(),
                actions.len(),
                info.as_ptr(),
                info.len(),
                blocks.as_ptr(),
                blocks.len(),
                pieces.as_mut_ptr(),
                options.as_mut_ptr(),
                edges.as_mut_ptr(),
                prior.as_mut_ptr(),
                back.as_mut_ptr(),
                offsets.as_mut_ptr(),
            )
        };
        board[4][1] = 22;
        assert_eq!(pack(&board), -1);
        board[4][1] = 11;
        assert_eq!(pack(&board), 1);
        assert_eq!(offsets, [[0, 0, 0], [5, 3, 3], [6, 4, 3]]);
        assert_eq!(prior, [0, 4, 4, 0]);
        assert_eq!(back, [0, 1, 2, 1, 3, 1]);
        assert_eq!(edges[..3], [[0, 1, 3], [1, 2, 3], [0, 1, 5]]);
        assert_eq!(
            pieces[..6],
            [
                [1, 65535],
                [2, 65535],
                [3, 3],
                [7, 65534],
                [10, 65532],
                [12, 65535]
            ]
        );
        assert_eq!(
            options[..4],
            [
                [1, 3, 1, 3],
                [2, 1, 1, 3],
                [4, 65532, 1, 5],
                [5, 65535, 0, 0]
            ]
        );
    }
}
