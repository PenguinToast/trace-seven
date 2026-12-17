//! Isolated CPU experiment. Compile this file directly, without linking the simulator.
//! The Python driver already read the 16-byte header. This accepts its immutable body.

use std::slice;

const STATE: usize = 48;
const BOARD: usize = 32;
const ACTION: usize = 36;
const LIMIT: usize = 1 << 29;
const INVALID: i64 = -1;
const TOO_LARGE: i64 = -2;

fn number(bytes: &[u8]) -> usize {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
}

// Treat indices as unsigned so a negative i16 fails its upper bound.
fn word(bytes: &[u8], i: usize) -> usize {
    u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]) as usize
}

// The real board and legal menu contain no masked rows. Only our padding can
// create a zero zone/kind. Validate pointers against this seat's unpadded rows.
fn visible(payload: &[u8], board: usize, cards: usize) -> bool {
    let (state, data) = payload.split_at(2 * STATE);
    if word(state, 0) > 1 || [3, 4, 24].iter().any(|&j| word(state, j) >= 32) {
        return false;
    }
    let (pieces, moves) = data.split_at(2 * BOARD * board);
    let mut prior = false;
    for p in pieces.chunks_exact(2 * BOARD) {
        let zone = word(p, 1);
        if word(p, 0) > cards
            || !(1..32).contains(&zone)
            || word(p, 20) > board
            || word(p, 21) > board
        {
            return false;
        }
        if zone == 22 {
            if prior || !(1..128).contains(&word(p, 3)) {
                return false;
            }
            prior = true;
        }
    }
    moves.chunks_exact(2 * ACTION).all(|a| {
        word(a, 0) <= cards
            && (1..128).contains(&word(a, 1))
            && word(a, 2) <= board
            && word(a, 3) <= board
    })
}

/// Returns required output bytes, or a negative status. On insufficient
/// capacity only `shape` is written. No byte is staged before full validation.
///
/// # Safety
/// The caller supplies disjoint buffers valid for the duration of the call:
/// `len` readable bytes, `games` initialized u32s, `capacity` writable bytes
/// (null only when zero), and two writable u32s. Inputs must be immutable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn compact_pack(
    src: *const u8,
    len: usize,
    count: u32,
    ended: u32,
    flags: u32,
    ids: *const u32,
    games: u32,
    histories: u32,
    cards: u32,
    dst: *mut u8,
    capacity: usize,
    shape: *mut u32,
) -> i64 {
    let n = count as usize;
    let done = ended as usize;
    let games = games as usize;
    let terminal = if flags & 1 == 1 { 16 } else { 12 };
    if flags > 3
        || len > LIMIT
        || capacity > LIMIT
        || src.is_null()
        || ids.is_null()
        || shape.is_null()
        || (capacity != 0 && dst.is_null())
        || games > 1 << 24
        || n == 0
        || n > games
        || done > games - n
        || cards == 0
        || cards > 32767
        || done * terminal > len
        || n > (len - done * terminal) / (8 + 2 * (52 + 33 + 36))
    {
        return INVALID;
    }
    let data = unsafe { slice::from_raw_parts(src, len) };
    let ids = unsafe { slice::from_raw_parts(ids, games) };
    let mut seen = vec![false; games];
    let (results, mut rows) = data.split_at(done * terminal);
    for t in results.chunks_exact(terminal) {
        let deal = number(t);
        let steps = number(&t[8..]);
        if deal >= games
            || seen[deal]
            || number(&t[4..]) > 1 + (flags >> 1) as usize
            || !(1..=24_000).contains(&steps)
            || (terminal == 16 && number(&t[12..]) >= steps)
        {
            return INVALID;
        }
        seen[deal] = true;
    }
    let mut sources = Vec::with_capacity(n);
    let (mut b, mut a) = (0, 0);
    for _ in 0..n {
        if rows.len() < 8 + 2 * 52 {
            return INVALID;
        }
        let deal = number(rows);
        let words = number(&rows[4..]);
        rows = &rows[8..];
        let pieces = word(rows, 0);
        let moves = word(rows, 1);
        if deal >= games
            || seen[deal]
            || ids[deal] >= histories
            || !(1..=32767).contains(&pieces)
            || !(1..=32767).contains(&moves)
            || words != 52 + 33 * pieces + ACTION * moves
            || words > rows.len() / 2
            || word(rows, 2) != 0xffff
            || word(rows, 3) != 0
        {
            return INVALID;
        }
        seen[deal] = true;
        let (visible_bytes, labels) = rows[8..2 * words].split_at(2 * (words - 4 - pieces));
        if !labels.iter().all(|&v| v == 0xff) || !visible(visible_bytes, pieces, cards as usize) {
            return INVALID;
        }
        let slot = 2 * u64::from(ids[deal]) + word(visible_bytes, 0) as u64;
        sources.push((slot, visible_bytes.split_at(2 * (STATE + pieces * BOARD))));
        b = b.max(pieces);
        a = a.max(moves);
        rows = &rows[2 * words..];
    }
    if !rows.is_empty() {
        return INVALID;
    }
    let split = 2 * (STATE + b * BOARD);
    let width = split + 2 * a * ACTION;
    if n > LIMIT / (8 + width) {
        return TOO_LARGE;
    }
    let required = n * (8 + width);
    unsafe {
        shape.write(b as u32);
        shape.add(1).write(a as u32);
    }
    if capacity >= required {
        let packed = unsafe { slice::from_raw_parts_mut(dst, required) };
        let (prefix, output) = packed.split_at_mut(8 * n);
        for ((index, row), (slot, (head, menu))) in prefix
            .chunks_exact_mut(8)
            .zip(output.chunks_exact_mut(width))
            .zip(sources)
        {
            index.copy_from_slice(&slot.to_le_bytes());
            let (board, actions) = row.split_at_mut(split);
            board[..head.len()].copy_from_slice(head);
            board[head.len()..].fill(0);
            actions[..menu.len()].copy_from_slice(menu);
            actions[menu.len()..].fill(0);
        }
    }
    required as i64
}
