//! Receiver for E861's compact-9 temporal board experiment. One owner
//! per actor. A broken stream is terminal: no resync or stale-row reuse.
use std::slice;

const LIMIT: usize = 1 << 29;
const HEAD: usize = 104;
const ROW: usize = 64;

#[derive(Default)]
struct Deal {
    seats: [Vec<[u8; ROW]>; 2],
    retired: bool,
}

#[derive(Default)]
struct Reader {
    games: Vec<Deal>,
    failed: bool,
}

fn take<'a>(bytes: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
    let (found, rest) = bytes.split_at_checked(len)?;
    *bytes = rest;
    Some(found)
}

fn copy<'a>(from: &mut &'a [u8], to: &mut &mut [u8], len: usize) -> Option<&'a [u8]> {
    let item = take(from, len)?;
    to.split_off_mut(..len)?.copy_from_slice(item);
    Some(item)
}

fn number(b: &[u8]) -> usize {
    u32::from_le_bytes(b[..4].try_into().unwrap()) as usize
}

impl Reader {
    fn decode(&mut self, mut wire: &[u8], n: usize, done: usize, mut dst: &mut [u8]) -> Option<()> {
        if n > 384 || done > 384 || number(take(&mut wire, 4)?) != dst.len() {
            return None;
        }
        for _ in 0..done {
            let index = number(copy(&mut wire, &mut dst, 16)?);
            let game = self.games.get_mut(index)?;
            if game.retired {
                return None;
            }
            *game = Deal {
                retired: true,
                ..Deal::default()
            };
        }
        let mut seen = [false; 432];
        for _ in 0..n {
            let prefix = copy(&mut wire, &mut dst, 8 + HEAD)?;
            let id = number(prefix);
            let field = |i| u16::from_le_bytes([prefix[i], prefix[i + 1]]) as usize;
            let (board, menu, seat) = (field(8), field(10), field(16));
            let words = number(&prefix[4..]);
            if !(1..=1024).contains(&board)
                || !(1..=32767).contains(&menu)
                || words != 52 + board * 33 + menu * 36
                || id >= seen.len()
                || seen[id]
            {
                return None;
            }
            seen[id] = true;
            if id == self.games.len() {
                self.games.push(Deal::default());
            }
            let game = self.games.get_mut(id)?;
            if game.retired {
                return None;
            }
            let cache = game.seats.get_mut(seat)?;
            let prior = cache.len();
            cache.resize(board, [0; ROW]);
            for (group, rows) in cache.chunks_mut(32).enumerate() {
                let mut mask = number(take(&mut wire, 4)?) as u64;
                let valid = u32::MAX as u64 >> (32 - rows.len());
                let old = prior.saturating_sub(32 * group).min(rows.len());
                let required = valid & !((1u64 << old) - 1);
                if mask > valid || mask & required != required {
                    return None;
                }
                while mask != 0 {
                    let slot = mask.trailing_zeros() as usize;
                    rows[slot].copy_from_slice(take(&mut wire, ROW)?);
                    mask &= mask - 1;
                }
            }
            dst.split_off_mut(..board * ROW)?
                .copy_from_slice(cache.as_flattened());
            copy(&mut wire, &mut dst, 2 * (board + menu * 36))?;
        }
        (wire.is_empty() && dst.is_empty()).then_some(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn board_new() -> *mut std::ffi::c_void {
    Box::into_raw(Box::<Reader>::default()).cast()
}

/// # Safety
/// The caller exclusively owns the live handle and two non-overlapping
/// buffers for these lengths. Discard the frame and handle on any error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn board_decode(
    handle: *mut std::ffi::c_void,
    wire: *const u8,
    len: usize,
    n: u32,
    done: u32,
    dst: *mut u8,
    raw: usize,
) -> i32 {
    if handle.is_null() {
        return 1;
    }
    let reader = unsafe { &mut *handle.cast::<Reader>() };
    if std::mem::replace(&mut reader.failed, true)
        || wire.is_null()
        || dst.is_null()
        || len > LIMIT
        || raw > LIMIT
    {
        return 1;
    }
    let bytes = unsafe { slice::from_raw_parts(wire, len) };
    let out = unsafe { slice::from_raw_parts_mut(dst, raw) };
    if reader
        .decode(bytes, n as usize, done as usize, out)
        .is_some()
    {
        reader.failed = false;
        0
    } else {
        1
    }
}

/// # Safety
/// Must be null or an unaliased handle returned by board_new, exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn board_drop(handle: *mut std::ffi::c_void) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle.cast::<Reader>()) });
    }
}
