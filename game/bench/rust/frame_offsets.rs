//! Index an uncompressed shadow-policy response without repacking observations.
//! Compile separately with rustc --edition 2024 -O --crate-type cdylib.
//! The caller checks stream magic, active deals, refill order and trace lengths.

use std::slice;

const MAX_BYTES: usize = 1 << 29;
const MAX_GAMES: usize = 16_384; // Signed 16-bit recurrent slots.
const BOARD: usize = 32;
const ACTION: usize = 36;
const HEAD: usize = 4 + 48;
const END: usize = 16; // deal, outcome (including retirement), steps, forced passes
const MIN_ROW: usize = 8 + 2 * (HEAD + BOARD + 1 + ACTION);
type Entry = [i32; 8];

fn number(data: &[u8]) -> usize {
    u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize
}

// Negative counts and indices fail their unsigned upper bounds.
fn word(data: &[u8], i: usize) -> usize {
    u16::from_le_bytes([data[2 * i], data[2 * i + 1]]) as usize
}

/// Same routing guard as actor_guard.rs, restricted to the real board.
/// Zero links emit to their own slot and count toward its peak writers.
fn guard(board: &[u8], counts: &mut [[u16; 2]]) -> Option<(i32, i32)> {
    counts.fill([0; 2]);
    let (mut peak, mut sends) = (1, 0);
    for piece in board.chunks_exact(2 * BOARD) {
        if !(1..32).contains(&word(piece, 1)) {
            return None;
        }
        for channel in 0..2 {
            let address = word(piece, 20 + channel);
            if address != 0 {
                let target = address - 1;
                let writers = &mut counts.get_mut(target)?[channel];
                *writers += 1;
                sends += 1;
                let null = word(board, target * BOARD + 20 + channel) == 0;
                peak = peak.max(i32::from(*writers) + i32::from(null));
            }
        }
    }
    Some((peak, sends))
}

fn decode(body: &[u8], n: usize, done: usize, games: usize) -> Option<Vec<Entry>> {
    let mut seen = vec![false; games];
    let mut claim = |deal| {
        let used = seen.get_mut(deal)?;
        (!std::mem::replace(used, true)).then_some(())
    };
    let mut offset = done * END;
    for end in body.get(..offset)?.chunks_exact(END) {
        claim(number(end))?;
        let steps = number(&end[8..]);
        if number(&end[4..]) > 2 || !(1..=24_000).contains(&steps) || number(&end[12..]) >= steps {
            return None;
        }
    }
    let mut rows = Vec::with_capacity(n);
    let mut counts = Vec::with_capacity(192);
    for _ in 0..n {
        let header = body.get(offset..offset + 8)?;
        offset += 8;
        let deal = number(header);
        claim(deal)?;
        let count = number(&header[4..]);
        if count < HEAD || count > (body.len() - offset) / 2 {
            return None;
        }
        let row = &body[offset..offset + 2 * count];
        let b = word(row, 0);
        let a = word(row, 1);
        let seat = word(row, 4);
        if !(1..=32767).contains(&b)
            || !(1..=32767).contains(&a)
            || count != HEAD + b * (BOARD + 1) + a * ACTION
            || word(row, 2) != 0xffff
            || word(row, 3) != 0
            || seat > 1
            || !row[2 * (count - b)..].iter().all(|&v| v == 0xff)
        {
            return None;
        }
        let split = 2 * (HEAD + b * BOARD);
        counts.resize(b, [0; 2]);
        let (peak, sends) = guard(&row[2 * HEAD..split], &mut counts)?;
        for action in row[split..2 * (count - b)].chunks_exact(2 * ACTION) {
            if !(1..128).contains(&word(action, 1)) || word(action, 2) > b || word(action, 3) > b {
                return None;
            }
        }
        rows.push([
            deal as i32,
            seat as i32,
            (offset / 2) as i32,
            b as i32,
            a as i32,
            count as i32,
            peak,
            sends,
        ]);
        offset += 2 * count;
    }
    (offset == body.len()).then_some(rows)
}

/// The body follows the 16-byte header and includes the forced-pass terminal
/// records. Each output row contains deal, seat, offset, board count, menu
/// count, length, peak writers and sends. Offset and length are in i16 words
/// relative to the body. The offset addresses the board count, so the visible
/// state begins at +4, board at +52 and menu at +52 + board_count * 32.
/// Returns n on success or -1 without modifying the output on any error.
/// Model vocabulary bounds and game history checks remain caller-owned.
///
/// # Safety
/// Provide disjoint buffers for the duration of this call. The body must
/// contain `bytes` immutable readable bytes. The output must be aligned and
/// writable for `capacity` rows of eight i32s. It may be null if n is zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn frame_offsets_v1(
    body: *const u8,
    bytes: usize,
    n: u32,
    done: u32,
    games: u32,
    out: *mut i32,
    capacity: u32,
) -> i32 {
    if body.is_null()
        || bytes > MAX_BYTES
        || !(1..=MAX_GAMES).contains(&(games as usize))
        || n > games
        || done > games - n
        || n + done == 0
        || n > capacity
        || (n > 0 && (out.is_null() || !out.is_aligned()))
        || bytes < done as usize * END + n as usize * MIN_ROW
    {
        return -1;
    }
    let data = unsafe { slice::from_raw_parts(body, bytes) };
    let Some(rows) = decode(data, n as usize, done as usize, games as usize) else {
        return -1;
    };
    if n != 0 {
        unsafe {
            out.cast::<Entry>()
                .copy_from_nonoverlapping(rows.as_ptr(), rows.len())
        };
    }
    n as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn append_row(body: &mut Vec<u8>, deal: u32, seat: i16, links: &[[i16; 2]], actions: usize) {
        let board = links.len();
        let mut row = vec![0i16; HEAD + 33 * board + 36 * actions];
        row[..5].copy_from_slice(&[board as i16, actions as i16, -1, 0, seat]);
        for (i, target) in links.iter().enumerate() {
            let start = HEAD + i * BOARD;
            row[start + 1] = 3;
            row[start + 20..start + 22].copy_from_slice(target);
        }
        let menu = HEAD + board * BOARD;
        for i in 0..actions {
            row[menu + i * ACTION + 1] = 1;
        }
        row[menu + actions * ACTION..].fill(-1);
        body.extend(deal.to_le_bytes());
        body.extend((row.len() as u32).to_le_bytes());
        body.extend(row.iter().flat_map(|v| v.to_le_bytes()));
    }

    fn fixture() -> Vec<u8> {
        let mut body: Vec<_> = [1u32, 2, 3, 1]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        append_row(&mut body, 0, 1, &[[3, 1], [3, 0], [0, 1]], 2);
        append_row(&mut body, 2, 0, &[[0, 0]], 1);
        body
    }

    fn run(body: &[u8], out: &mut [Entry]) -> i32 {
        unsafe {
            frame_offsets_v1(
                body.as_ptr(),
                body.len(),
                2,
                1,
                3,
                out.as_mut_ptr().cast(),
                out.len() as u32,
            )
        }
    }

    #[test]
    fn retirement_and_odd_length_rows_preserve_local_links_and_offsets() {
        let body = fixture();
        let mut out = [[-1; 8]; 3];
        assert_eq!(run(&body, &mut out), 2);
        assert_eq!(out[0], [0, 1, 12, 3, 2, 223, 3, 4]);
        assert_eq!(out[1], [2, 0, 239, 1, 1, 121, 1, 0]);
        assert_eq!(out[2], [-1; 8]);
        assert_eq!(body, fixture());
        // An all-terminal response needs no output allocation.
        assert_eq!(
            unsafe { frame_offsets_v1(body.as_ptr(), 16, 0, 1, 3, std::ptr::null_mut(), 0) },
            0
        );
    }

    #[test]
    fn failure_never_publishes_an_earlier_good_row() {
        let body = fixture();
        let mut out = [[-1; 8]; 2];
        assert_eq!(run(&body, &mut out[..1]), -1);
        for end in 0..body.len() {
            assert_eq!(run(&body[..end], &mut out), -1);
        }
        let mut padded = body.clone();
        padded.extend([0, 0]);
        assert_eq!(run(&padded, &mut out), -1);
        for (slot, malformed) in [
            (2, 3),
            (4, 0),
            (6, 3), // outcome, steps, passes
            (235, 0),
            (235, 1),
            (235, 3),
            (237, 122), // duplicate, retired, out of range, length
            (239, -1),
            (240, 0),
            (241, 1),
            (242, 1),
            (243, 2), // compact header
            (239 + 52 + 20, 2),
            (239 + 52 + 21, -1), // link outside the smaller board
            (239 + 52 + 32 + 2, 2),
            (359, 0), // menu pointer, privileged label
        ] {
            let mut bad = body.clone();
            bad[2 * slot..2 * slot + 2].copy_from_slice(&i16::to_le_bytes(malformed));
            assert_eq!(run(&bad, &mut out), -1, "word {slot} = {malformed}");
        }
        assert_eq!(out, [[-1; 8]; 2]);
    }
}
