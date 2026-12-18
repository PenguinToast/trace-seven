//! Optional CPU builder for bench/neural/board_layout.py. No simulator linkage.
//! rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural bench/rust/board_pack.rs

use std::{collections::HashMap, slice};

type Row = [i16; 32];

/// Build the block-local inverse, packed source addresses and block boundaries.
/// Returns the number of used source entries (including the dummy), or -1 on
/// invalid inputs. On failure discard all outputs.
///
/// # Safety
/// The caller supplies disjoint, aligned, initialized buffers for this call.
/// Inputs are immutable: `rows` board entries, `steps + 1` step offsets,
/// `blocks + 1` block offsets. Output capacities are `rows` source triples,
/// `rows` inverse entries and `blocks + 1` boundaries.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_board_pack_v1(
    board: *const Row,
    rows: usize,
    first: *const i64,
    steps: usize,
    edges: *const i64,
    blocks: usize,
    sources: *mut [i32; 3],
    inverse: *mut i32,
    bounds: *mut i64,
) -> i64 {
    if blocks == 0
        || blocks > steps
        || steps >= rows
        || rows > i32::MAX as usize
        || rows > isize::MAX as usize / size_of::<Row>()
        || board.is_null()
        || first.is_null()
        || edges.is_null()
        || sources.is_null()
        || inverse.is_null()
        || bounds.is_null()
    {
        return -1;
    }
    let board = unsafe { slice::from_raw_parts(board, rows) };
    let first = unsafe { slice::from_raw_parts(first, steps + 1) };
    let edges = unsafe { slice::from_raw_parts(edges, blocks + 1) };
    let sources = unsafe { slice::from_raw_parts_mut(sources, rows) };
    let inverse = unsafe { slice::from_raw_parts_mut(inverse, rows) };
    let bounds = unsafe { slice::from_raw_parts_mut(bounds, blocks + 1) };
    if first[0] != 1
        || first[steps] != rows as i64
        || first.windows(2).any(|p| p[0] >= p[1])
        || edges[0] != 0
        || edges[blocks] != steps as i64
        || edges.windows(2).any(|p| p[0] >= p[1])
    {
        return -1;
    }
    sources[0] = [0; 3];
    inverse.fill(0);
    bounds[0] = 1;
    let mut used = 1;
    // Keys compare all 32 words. Emit in encounter order, never hash order.
    let mut seen = HashMap::<&Row, i32>::new();
    for (b, edge) in edges.windows(2).enumerate() {
        seen.clear();
        let base = used;
        for step in first[edge[0] as usize..=edge[1] as usize].windows(2) {
            let start = step[0] as usize;
            let pieces = &board[start..step[1] as usize];
            let local = &mut inverse[start..step[1] as usize];
            // Mark both senders and receivers before interning any rows.
            for (i, row) in pieces.iter().enumerate() {
                if row[1] == 0 {
                    return -1;
                }
                for &link in &row[20..22] {
                    if link as usize > pieces.len() {
                        return -1;
                    }
                    if link != 0 {
                        local[i] = -1;
                        local[link as usize - 1] = -1;
                    }
                }
            }
            for (i, row) in pieces.iter().enumerate() {
                let next = (used - base + 1) as i32;
                let id = if local[i] != 0 {
                    next
                } else {
                    *seen.entry(row).or_insert(next)
                };
                local[i] = id;
                if id == next {
                    sources[used] = [(start + i) as i32, 0, 0];
                    used += 1;
                }
            }
            for (i, row) in pieces.iter().enumerate() {
                for (column, &link) in row[20..22].iter().enumerate() {
                    if link != 0 {
                        sources[base + local[i] as usize - 1][column + 1] =
                            local[link as usize - 1];
                    }
                }
            }
        }
        bounds[b + 1] = used as i64;
    }
    used as i64
}
