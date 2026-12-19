//! CPU route check for compact 9. Reads the existing pinned host frame.
//! Build separately using rustc --edition 2024 -O --crate-type cdylib.

use std::slice;

const STATE: usize = 48;
const BOARD: usize = 32;
const ACTION: usize = 36;

fn inspect(host: &[i16], width: usize, pieces: usize, counts: &mut [[u16; 2]]) -> u64 {
    let mut peak = 1;
    let mut sends = 0_u64;
    for row in host.chunks_exact(width) {
        counts.fill([0; 2]);
        let board = &row[STATE..STATE + pieces * BOARD];
        for piece in board.chunks_exact(BOARD) {
            for channel in 0..2 {
                let address = piece[20 + channel];
                if address == 0 {
                    continue;
                }
                // Negative addresses also fail this check before any index.
                if !(1..=pieces as i16).contains(&address) || piece[1] == 0 {
                    return 0;
                }
                let dest = address as usize - 1;
                if board[dest * BOARD + 1] == 0 {
                    return 0;
                }
                let count = &mut counts[dest][channel];
                *count += 1;
                sends += 1;
                // A null pointer emits a zero to its own slot. A non-null
                // self link already appears in the count and adds no extra.
                let null = board[dest * BOARD + 20 + channel] == 0;
                peak = peak.max(*count + u16::from(null));
            }
        }
    }
    (sends << 16) | u64::from(peak)
}

/// Return nonzero sends in the upper 48 bits, peak concurrent writers in
/// the lower 16. Zero indicates an invalid layout or address. There are
/// at most 2 * u32::MAX * i16::MAX sends and i16::MAX writers per group.
///
/// # Safety
/// `ptr` must point to `words` initialized contiguous i16s that stay
/// readable and unmodified for this call. No pointers are retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actor_guard_v1(
    ptr: *const i16,
    words: usize,
    n: u32,
    b: u32,
    a: u32,
) -> u64 {
    if ptr.is_null()
        || !ptr.is_aligned()
        || n == 0
        || !(1..=i16::MAX as u32).contains(&b)
        || !(1..=i16::MAX as u32).contains(&a)
        || words > isize::MAX as usize / 2
    {
        return 0;
    }
    let b = b as usize;
    let width = STATE + b * BOARD + a as usize * ACTION;
    if (width + 4).checked_mul(n as usize) != Some(words) {
        return 0;
    }
    // The first four words per game form a single contiguous history
    // address prefix. None of those words are visible to the encoder.
    let frame = &unsafe { slice::from_raw_parts(ptr, words) }[4 * n as usize..];
    if b <= 256 {
        inspect(frame, width, b, &mut [[0; 2]; 256][..b])
    } else {
        inspect(frame, width, b, &mut vec![[0; 2]; b])
    }
}
