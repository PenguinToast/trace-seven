//! E790. Scatter independent credited observations into dense CPU Resident tables.
//! rustc --edition 2024 --crate-type cdylib -O --out-dir .neural/row-e790 bench/rust/row_scatter.rs

use std::{ptr, slice};

const STATE: usize = 48;
const HEADER: usize = 4 + STATE;
const BOARD: usize = 32;
const ACTION: usize = 36;
const LENGTH: usize = 16;
const LIMIT: usize = 1 << 30;

/// Return 1 on success. Discard all outputs on any other status.
///
/// # Safety
/// The caller supplies immutable aligned descriptors (address, word count)
/// for `size` live i16 arrays, immutable lengths for `seats` histories,
/// and writable aligned, disjoint output buffers. Capacities include the
/// leading board/action zeros, trailing state zero and all padded indices.
/// No address escapes this call. No output is read before initialization.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_row_scatter_v1(
    rows: *const [usize; 2],
    size: usize,
    lengths: *const usize,
    seats: usize,
    board: *mut [i16; BOARD],
    pieces: usize,
    actions: *mut [i16; ACTION],
    moves: usize,
    states: *mut [i16; STATE],
    info: *mut [i64; 6],
    indices: *mut [i64; LENGTH],
    shapes: *mut [i64; 3],
    blocks: usize,
) -> i32 {
    if usize::BITS < 64
        || seats == 0
        || seats > blocks
        || blocks > size
        || pieces <= size
        || moves <= size
        || pieces >= LIMIT
        || moves >= LIMIT
        || rows.is_null()
        || lengths.is_null()
        || board.is_null()
        || actions.is_null()
        || states.is_null()
        || info.is_null()
        || indices.is_null()
        || shapes.is_null()
    {
        return 0;
    }
    let rows = unsafe { slice::from_raw_parts(rows, size) };
    let lengths = unsafe { slice::from_raw_parts(lengths, seats) };
    unsafe {
        board.write([0; BOARD]);
        actions.write([0; ACTION]);
        states.add(size).write([0; STATE]);
    }
    let (mut b, mut a, mut step, mut block) = (1, 1, 0, 0);
    for &length in lengths {
        if length == 0 || length > size - step {
            return 0;
        }
        let end = step + length;
        while step < end {
            if block >= blocks {
                return 0;
            }
            let stop = end.min(step + LENGTH);
            let live = stop - step;
            let mut ids = [(stop - 1) as i64; LENGTH];
            let (mut max_b, mut max_a) = (0, 0);
            for id in &mut ids[..live] {
                let [address, words] = rows[step];
                let src = address as *const i16;
                if src.is_null() || !src.is_aligned() || words < HEADER {
                    return 0;
                }
                let (nb, na, choice) = unsafe { (*src, *src.add(1), *src.add(2)) };
                if nb < 1 || choice < 0 || choice >= na {
                    return 0;
                }
                let (nb, na) = (nb as usize, na as usize);
                let split = HEADER + nb * BOARD;
                if words != split + na * ACTION + nb || b + nb > pieces || a + na > moves {
                    return 0;
                }
                // Exclude the belief-label tail. Never deduplicate identical inputs.
                let next = if step + 1 == end { size } else { step + 1 };
                unsafe {
                    ptr::copy_nonoverlapping(src.add(4), states.add(step).cast(), STATE);
                    ptr::copy_nonoverlapping(src.add(HEADER), board.add(b).cast(), nb * BOARD);
                    ptr::copy_nonoverlapping(src.add(split), actions.add(a).cast(), na * ACTION);
                    info.add(step).write([
                        b as i64,
                        nb as i64,
                        a as i64,
                        na as i64,
                        choice as i64,
                        next as i64,
                    ]);
                }
                max_b = max_b.max(nb);
                max_a = max_a.max(na);
                *id = step as i64;
                step += 1;
                b += nb;
                a += na;
            }
            unsafe {
                indices.add(block).write(ids);
                shapes
                    .add(block)
                    .write([max_b as i64, max_a as i64, live as i64]);
            }
            block += 1;
        }
    }
    i32::from((b, a, step, block) == (pieces, moves, size, blocks))
}
