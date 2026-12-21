//! E938. One E929 frame, existing EVP SHA-256 contexts, private PPO copy.
//! No linkage to a simulator, training process or private Python ABI.
use std::{ffi::c_void, ptr, slice};

type Update = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32;
const DEALS: usize = 432;
const EMPTY: u32 = u32::MAX;

fn number(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// # Safety
/// Pass the public EVP_DigestUpdate function and 432 live SHA-256 owners.
/// pending has 432 aligned u32s, entries has n validated E819 descriptors.
/// src and dst each span bytes bytes. All buffers must be disjoint and live
/// for this call. Discard the full update on failure, including all contexts.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drain_v1(
    update: Option<Update>,
    contexts: *const *mut c_void,
    pending: *mut u32,
    src: *const u8,
    dst: *mut u8,
    bytes: usize,
    entries: *const [i32; 8],
    n: usize,
) -> i32 {
    let Some(update) = update else { return 0 };
    if !(1..=384).contains(&n)
        || !(1..=1 << 29).contains(&bytes)
        || contexts.is_null()
        || pending.is_null()
        || src.is_null()
        || dst.is_null()
        || entries.is_null()
        || !contexts.is_aligned()
        || !pending.is_aligned()
        || !entries.is_aligned()
    {
        return 0;
    }
    let source = unsafe { slice::from_raw_parts(src, bytes) };
    let metadata = unsafe { slice::from_raw_parts(entries, n) };
    let contexts = unsafe { slice::from_raw_parts(contexts, DEALS) };
    let pending = unsafe { slice::from_raw_parts_mut(pending, DEALS) };
    let mut at = 0;
    let mut seen = [false; DEALS];
    for &[i, _, start, _, _, words, ..] in metadata {
        let i = i as usize;
        if i >= DEALS
            || seen[i]
            || contexts[i].is_null()
            || words < 52
            || at + 8 > bytes
            || 2 * i64::from(start) != (at + 8) as i64
            || number(&source[at..]) != i as u32
            || number(&source[at + 4..]) != words as u32
        {
            return 0;
        }
        seen[i] = true;
        let size = words as usize * 2;
        let end = at + 8 + size;
        if end > bytes {
            return 0;
        }
        // The wire counts words. The referee hashes bytes. Prepend the
        // previous answer to the size, except on a game's first observation.
        let mut prefix = [0; 8];
        prefix[..4].copy_from_slice(&pending[i].to_le_bytes());
        prefix[4..].copy_from_slice(&(size as u32).to_le_bytes());
        let field = &prefix[if pending[i] == EMPTY { 4 } else { 0 }..];
        unsafe {
            if update(contexts[i], field.as_ptr(), field.len()) != 1
                || update(contexts[i], src.add(at + 8), size) != 1
            {
                return 0;
            }
            ptr::copy_nonoverlapping(src.add(at), dst.add(at), size + 8);
        }
        pending[i] = EMPTY;
        at = end;
    }
    i32::from(at == bytes)
}
