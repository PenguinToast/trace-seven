//! E807. Fuse E790 scatter and E627 planning in bounded CPU scratch space.
//! rustc --edition 2024 --crate-type cdylib -O --out-dir .neural/compact-e807 bench/rust/compact_stream.rs

mod row_scatter;
mod union_pack;

use std::{ffi::c_void, ptr, slice};

type Descriptor = [usize; 2];
const LIMIT: usize = 1 << 30;
const LENGTH: usize = 16;

/// All counts exclude padding sentinels. Pointers are borrowed from the
/// returned allocation, stay read-only, and expire together at free.
#[repr(C)]
#[derive(Default)]
pub struct View {
    blocks: usize,
    pieces: usize,
    moves: usize,
    options: usize,
    edges: usize,
    board: *const [i16; 32],   // zero, pieces, first row of each observation
    actions: *const [i16; 36], // zero, moves
    states: *const [i16; 48],  // size, trailing zero
    info: *const [i64; 6],     // size
    indices: *const [i64; LENGTH], // blocks
    shapes: *const [i64; 3],   // blocks
    representatives: *const [i32; 2], // zero, pieces
    menus: *const [i32; 4],    // zero, options
    links: *const [i32; 3],    // zero, edges
    prior: *const i32,         // size
    back: *const i32,          // zero, moves
    offsets: *const [i32; 3],  // zero, blocks
}

#[derive(Debug, Default, PartialEq)]
struct Tables {
    board: Vec<[i16; 32]>,
    actions: Vec<[i16; 36]>,
    states: Vec<[i16; 48]>,
    info: Vec<[i64; 6]>,
    indices: Vec<[i64; LENGTH]>,
    shapes: Vec<[i64; 3]>,
    representatives: Vec<[i32; 2]>,
    menus: Vec<[i32; 4]>,
    links: Vec<[i32; 3]>,
    prior: Vec<i32>,
    back: Vec<i32>,
    offsets: Vec<[i32; 3]>,
}

impl Tables {
    fn view(&self) -> View {
        View {
            blocks: self.indices.len(),
            pieces: self.representatives.len() - 1,
            moves: self.actions.len() - 1,
            options: self.menus.len() - 1,
            edges: self.links.len() - 1,
            board: self.board.as_ptr(),
            actions: self.actions.as_ptr(),
            states: self.states.as_ptr(),
            info: self.info.as_ptr(),
            indices: self.indices.as_ptr(),
            shapes: self.shapes.as_ptr(),
            representatives: self.representatives.as_ptr(),
            menus: self.menus.as_ptr(),
            links: self.links.as_ptr(),
            prior: self.prior.as_ptr(),
            back: self.back.as_ptr(),
            offsets: self.offsets.as_ptr(),
        }
    }

    // A chunk contains at most 256 complete 16-step blocks. It may span
    // several seats. All scratch slices passed to E627 are initialized.
    // SAFETY: descriptors must point to live immutable i16 arrays.
    unsafe fn pack(&mut self, rows: &[Descriptor], lengths: &[usize], blocks: usize) -> Option<()> {
        let n = rows.len();
        let (mut b, mut a) = (1, 1);
        for &[address, words] in rows {
            let src = address as *const i16;
            if src.is_null() || !src.is_aligned() || words < 52 {
                return None;
            }
            let (nb, na) = unsafe { (*src, *src.add(1)) };
            if nb <= 0 || na <= 0 || words != 52 + 33 * nb as usize + 36 * na as usize {
                return None;
            }
            b += nb as usize;
            a += na as usize;
        }
        self.board.resize(b, [0; 32]);
        self.actions.resize(a, [0; 36]);
        self.states.resize(n + 1, [0; 48]);
        self.info.resize(n, [0; 6]);
        self.indices.resize(blocks, [0; LENGTH]);
        self.shapes.resize(blocks, [0; 3]);
        let result = unsafe {
            row_scatter::trace7_row_scatter_v1(
                rows.as_ptr(),
                n,
                lengths.as_ptr(),
                lengths.len(),
                self.board.as_mut_ptr(),
                b,
                self.actions.as_mut_ptr(),
                a,
                self.states.as_mut_ptr(),
                self.info.as_mut_ptr(),
                self.indices.as_mut_ptr(),
                self.shapes.as_mut_ptr(),
                blocks,
            )
        };
        if result != 1 {
            return None;
        }
        self.representatives.resize(b, [0; 2]);
        self.menus.resize(a, [0; 4]);
        self.links.resize(2 * b, [0; 3]);
        self.prior.resize(n, 0);
        self.back.resize(a, 0);
        self.offsets.resize(blocks + 1, [0; 3]);
        let result = unsafe {
            union_pack::trace7_encoder_pack_v1(
                self.board.as_ptr(),
                b,
                self.actions.as_ptr(),
                a,
                self.info.as_ptr(),
                n,
                self.indices.as_ptr(),
                blocks,
                self.representatives.as_mut_ptr(),
                self.menus.as_mut_ptr(),
                self.links.as_mut_ptr(),
                self.prior.as_mut_ptr(),
                self.back.as_mut_ptr(),
                self.offsets.as_mut_ptr(),
            )
        };
        (result == 1).then_some(())
    }

    fn append(
        &mut self,
        chunk: &Tables,
        firsts: &mut Vec<[i16; 32]>,
        total: usize,
        continues: bool,
    ) {
        let n = chunk.info.len();
        let step = self.info.len();
        let moves = self.actions.len() - 1;
        let base = *self.offsets.last().unwrap();
        let [p, a, e] = chunk.offsets.last().unwrap().map(|x| x as usize);
        for &[row, mask] in &chunk.representatives[..p] {
            self.representatives.push([self.board.len() as i32, mask]);
            self.board.push(chunk.board[row as usize]);
        }
        // Only absolute addresses move. Group-local endpoints, duplicate
        // slots, prior choices and the ordered one-hop inboxes stay intact.
        self.menus.extend(
            chunk.menus[..a]
                .iter()
                .map(|&[row, mask, src, dst]| [row + moves as i32, mask, src, dst]),
        );
        self.links.extend_from_slice(&chunk.links[..e]);
        self.offsets.extend(
            chunk.offsets[1..]
                .iter()
                .map(|row| std::array::from_fn(|i| row[i] + base[i])),
        );
        self.actions.extend_from_slice(&chunk.actions[1..]);
        self.back.extend_from_slice(&chunk.back[1..]);
        self.prior.extend_from_slice(&chunk.prior);
        self.states.extend_from_slice(&chunk.states[..n]);
        self.shapes.extend_from_slice(&chunk.shapes);
        self.indices.extend(
            chunk
                .indices
                .iter()
                .map(|block| block.map(|i| i + step as i64)),
        );
        for (i, mut meta) in chunk.info.iter().copied().enumerate() {
            firsts.push(chunk.board[meta[0] as usize]);
            meta[2] += moves as i64;
            // A split through a long history is not a terminal state.
            let terminal = meta[5] == n as i64 && !(continues && i + 1 == n);
            meta[5] = if terminal { total } else { step + i + 1 } as i64;
            self.info.push(meta);
        }
    }
}

// SAFETY: descriptors must remain valid and immutable for the whole call.
unsafe fn build(rows: &[Descriptor], lengths: &[usize], width: usize) -> Option<Tables> {
    let total = rows.len();
    if !(1..=256).contains(&width)
        || lengths.iter().any(|&n| n == 0 || n > total)
        || lengths.iter().sum::<usize>() != total
    {
        return None;
    }
    let mut out = Tables {
        board: vec![[0; 32]],
        actions: vec![[0; 36]],
        back: vec![0],
        representatives: vec![[0; 2]],
        menus: vec![[0; 4]],
        links: vec![[0; 3]],
        offsets: vec![[0; 3]],
        ..Tables::default()
    };
    let mut scratch = Tables::default();
    let mut firsts = Vec::with_capacity(total);
    let mut parts = Vec::with_capacity(width);
    let mut seats = lengths.iter();
    let (mut at, mut remaining, mut dense) = (0, 0, 1);
    while at < total {
        parts.clear();
        let (mut end, mut blocks) = (at, 0);
        while blocks < width && end < total {
            if remaining == 0 {
                remaining = *seats.next()?;
            }
            let count = remaining.min((width - blocks) * LENGTH);
            parts.push(count);
            remaining -= count;
            end += count;
            blocks += count.div_ceil(LENGTH);
        }
        unsafe { scratch.pack(&rows[at..end], &parts, blocks)? };
        dense += scratch.board.len() - 1;
        if dense >= LIMIT || out.actions.len() + scratch.actions.len() - 1 >= LIMIT {
            return None;
        }
        out.append(&scratch, &mut firsts, total, remaining > 0);
        at = end;
    }
    out.states.push([0; 48]);
    // Match compact_resident.stage exactly, preserving all original widths.
    for (i, meta) in out.info.iter_mut().enumerate() {
        meta[0] = (out.board.len() + i) as i64;
    }
    out.board.extend_from_slice(&firsts);
    Some(out)
}

/// Return a non-null owner on success, null on invalid input. Copy all
/// required data before releasing the owner with trace7_compact_free_v1.
///
/// # Safety
/// Supply disjoint aligned buffers for size descriptors (address, word count),
/// seats lengths, and one writable View. Each descriptor must address an
/// immutable aligned i16 array of that extent for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_compact_stream_v1(
    rows: *const Descriptor,
    size: usize,
    lengths: *const usize,
    seats: usize,
    chunk_blocks: usize,
    view: *mut View,
) -> *mut c_void {
    if view.is_null() || !view.is_aligned() {
        return ptr::null_mut();
    }
    unsafe { view.write(View::default()) };
    if usize::BITS < 64
        || size >= LIMIT
        || seats == 0
        || seats > size
        || rows.is_null()
        || !rows.is_aligned()
        || lengths.is_null()
        || !lengths.is_aligned()
    {
        return ptr::null_mut();
    }
    let result = unsafe {
        build(
            slice::from_raw_parts(rows, size),
            slice::from_raw_parts(lengths, seats),
            chunk_blocks,
        )
    };
    let Some(tables) = result else {
        return ptr::null_mut();
    };
    let owner = Box::new(tables);
    unsafe { view.write(owner.view()) };
    Box::into_raw(owner).cast()
}

/// # Safety
/// The handle must be null or an unreleased owner from this same library.
/// End all access to its View before calling. Release each owner exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_compact_free_v1(handle: *mut c_void) {
    if !handle.is_null() {
        unsafe { drop(Box::from_raw(handle.cast::<Tables>())) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(i: usize) -> Vec<i16> {
        let (b, a) = (5 + i % 2, 1 + i % 4);
        let mut x = vec![0; 52 + 33 * b + 36 * a];
        x[..3].copy_from_slice(&[b as i16, a as i16, (a - 1) as i16]);
        x[4] = i as i16;
        for j in 0..b {
            let piece = &mut x[52 + 32 * j..][..32];
            piece[1] = 11;
            if j == 0 {
                piece[6] = (i % 5) as i16;
            } else if j == 1 || j == 2 {
                // Identical copies with two outgoing channels. The second
                // sender sometimes changes its receiver's ordered inbox.
                piece[20] = 4;
                if j == 1 || i % 3 != 0 {
                    piece[21] = 1;
                }
            } else if j == 4 && i % 4 != 0 {
                piece[1] = 22;
            }
        }
        for j in 0..a {
            let action = &mut x[52 + 32 * b + 36 * j..][..36];
            action[1..4].copy_from_slice(&[5, 2 + (j % 2) as i16, 4]);
        }
        x[52 + 32 * b + 36 * a..].fill(-1);
        x
    }

    fn descriptors(rows: &[Vec<i16>]) -> Vec<Descriptor> {
        rows.iter()
            .map(|r| [r.as_ptr() as usize, r.len()])
            .collect()
    }

    #[test]
    fn whole_rollout_and_streaming_match_through_seat_and_block_boundaries() {
        let lengths: [usize; 6] = [1, 15, 16, 17, 35, 32];
        let n = lengths.iter().sum();
        let blocks = lengths.iter().map(|v| v.div_ceil(LENGTH)).sum();
        let mut input: Vec<_> = (0..n).map(row).collect();
        let rows = descriptors(&input);
        // Independent full E790 + E627 run, then E804 gather by source ID.
        let mut dense = Tables::default();
        unsafe { dense.pack(&rows, &lengths, blocks) }.unwrap();
        let [p, a, e] = dense.offsets[blocks].map(|x| x as usize);
        let mut packed = vec![[0; 32]];
        dense.representatives.truncate(p);
        for r in &mut dense.representatives {
            packed.push(dense.board[r[0] as usize]);
            r[0] = packed.len() as i32 - 1;
        }
        for meta in &mut dense.info {
            packed.push(dense.board[meta[0] as usize]);
            meta[0] = packed.len() as i64 - 1;
        }
        dense.board = packed;
        dense.representatives.insert(0, [0; 2]);
        dense.menus.truncate(a);
        dense.menus.insert(0, [0; 4]);
        dense.links.truncate(e);
        dense.links.insert(0, [0; 3]);
        assert!(e > 0 && p < n * 5);
        assert_eq!(dense.info[47][5], 48);
        assert_eq!(dense.info[48][5], n as i64);
        // The unobserved label tail must have no effect on any returned data.
        for x in &mut input {
            let b = x[0] as usize;
            let first = x.len() - b;
            x[first..].fill(32767);
        }
        for width in [1, 2, 3, 4, 5, 32, 256] {
            let got = unsafe { build(&descriptors(&input), &lengths, width) }.unwrap();
            assert_eq!(got, dense, "chunk width {width}");
        }
    }

    #[test]
    fn owner_outlives_the_descriptors_and_supplies_sentinels() {
        let mut view = View::default();
        let handle = {
            let input = [row(1), row(2)];
            let rows = descriptors(&input);
            unsafe { trace7_compact_stream_v1(rows.as_ptr(), 2, [1, 1].as_ptr(), 2, 1, &mut view) }
        };
        assert!(!handle.is_null());
        assert_eq!((view.moves, view.blocks), (5, 2));
        unsafe {
            assert_eq!(*view.states.add(2), [0; 48]);
            assert_eq!((*view.states.add(1))[0], 2);
            assert_eq!((*view.info.add(1))[0] as usize, view.pieces + 2);
            assert_eq!(*view.indices.add(1), [1; 16]);
            assert_eq!(*view.board, [0; 32]);
            assert_eq!(*view.actions, [0; 36]);
            assert_eq!(*view.menus, [0; 4]);
            assert_eq!(*view.representatives, [0; 2]);
            assert_eq!(*view.links, [0; 3]);
            assert_eq!(*view.offsets, [0; 3]);
            assert_eq!(*view.back, 0);
            trace7_compact_free_v1(handle);
            trace7_compact_free_v1(ptr::null_mut());
        }
    }

    #[test]
    fn invalid_second_chunk_publishes_nothing() {
        let rejects = |second: Vec<i16>, lengths: &[usize], width| {
            let input = [row(0), second];
            let rows = descriptors(&input);
            let mut view = View {
                blocks: 7,
                ..View::default()
            };
            let handle = unsafe {
                trace7_compact_stream_v1(
                    rows.as_ptr(),
                    2,
                    lengths.as_ptr(),
                    lengths.len(),
                    width,
                    &mut view,
                )
            };
            assert!(handle.is_null() && view.board.is_null() && view.blocks == 0);
        };
        rejects(row(1), &[0, 2], 1);
        rejects(row(1), &[1], 1);
        rejects(row(1), &[1, 1], 0);
        rejects(row(1), &[1, 1], 257);
        let mut short = row(1);
        short.pop();
        rejects(short, &[1, 1], 1);
        for (word, value) in [(2, 2), (53, 22), (52 + 20, 7), (52 + 32 * 6 + 3, -1)] {
            let mut x = row(1);
            x[word] = value;
            rejects(x, &[1, 1], 1);
        }
    }
}
