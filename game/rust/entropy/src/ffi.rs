//! Synchronous calls borrow the input and output buffers for one call only.
//! Counters are JS safe integers. No match state or signing key is retained.
use crate::{keys, opening::Opening};
use std::slice;
use trace7_chance::{Chance, Piles};

const MAX_SAFE: f64 = 9_007_199_254_740_991.0;

/// # Safety
/// seed and out must cover seed_len and 4 readable and writable bytes respectively.
/// The two regions must be disjoint for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_sample(
    seed: *const u8,
    seed_len: u32,
    index: f64,
    domain: f64,
    out: *mut u8,
) -> f64 {
    if !(0.0..MAX_SAFE).contains(&index)
        || !(1.0..=4294967296.0).contains(&domain)
        || domain.fract() != 0.0
    {
        return -1.0;
    }
    let seed = unsafe { slice::from_raw_parts(seed, seed_len as usize) };
    let mut stream = Chance::resume(seed, index as u64);
    let sample = stream.random(domain as usize) as u32;
    unsafe { out.copy_from_nonoverlapping(sample.to_le_bytes().as_ptr(), 4) };
    stream.counter() as f64
}

/// # Safety
/// seed must cover seed_len bytes. out must point to a disjoint writable
/// region of 18 bytes per card, 4 for permutation and 14 for the fresh UID.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_shuffle(
    seed: *const u8,
    seed_len: u32,
    index: f64,
    next_uid: f64,
    count: u32,
    out: *mut u8,
) -> f64 {
    if !(0.0..=MAX_SAFE).contains(&index) || !(0.0..=MAX_SAFE).contains(&next_uid) {
        return -1.0;
    }
    let seed = unsafe { slice::from_raw_parts(seed, seed_len as usize) };
    let count = count as usize;
    let out = unsafe { slice::from_raw_parts_mut(out, count * (4 + keys::HANDLE)) };
    let (order, handles) = out.split_at_mut(4 * count);
    let (order, _) = order.as_chunks_mut::<4>();
    for (i, entry) in order.iter_mut().enumerate() {
        *entry = (i as u32).to_le_bytes();
    }
    let mut stream = Chance::resume(seed, index as u64);
    stream.shuffle(order);
    keys::handles(seed, next_uid as u64, handles);
    stream.counter() as f64
}

/// Deal one seat at its current counter. Slots in the input are numbered
/// hand first, then deck. Output is i32 drawn (-1 for Corp exhaustion),
/// u32 slots in post-shuffle order (drawn first), then the handle runs.
///
/// # Safety
/// seed must cover seed_len readable bytes. out must cover capacity
/// writable bytes disjoint from seed for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_deal(
    seed: *const u8,
    seed_len: u32,
    index: f64,
    next_uid: f64,
    count: u32,
    returned: u32,
    size: u32,
    corp: u8,
    out: *mut u8,
    capacity: u32,
) -> f64 {
    let slots = (1 + count as usize) * 4;
    let handles = returned as usize + count as usize + size.min(count) as usize;
    if returned > count
        || corp > 1
        || slots + handles * keys::HANDLE != capacity as usize
        || !(0.0..=MAX_SAFE).contains(&index)
        || index.fract() != 0.0
        || !(0.0..=MAX_SAFE - handles as f64).contains(&next_uid)
        || next_uid.fract() != 0.0
    {
        return -1.0;
    }
    let seed = unsafe { slice::from_raw_parts(seed, seed_len as usize) };
    let out = unsafe { slice::from_raw_parts_mut(out, capacity as usize) };
    let (order, handles) = out.split_at_mut(slots);
    let mut game = Opening::resume(seed, index as u64, next_uid as u64);
    let mut piles = Piles::new(Vec::with_capacity(count as usize));
    piles.hand.extend(0..returned);
    piles.deck.extend(returned..count);
    let drawn = game.deal(&mut piles, corp == 1, size as usize, handles);
    order[..4].copy_from_slice(&drawn.map_or(-1, |n| n as i32).to_le_bytes());
    for (target, slot) in order[4..]
        .chunks_exact_mut(4)
        .zip(piles.hand.iter().chain(&piles.deck))
    {
        target.copy_from_slice(&slot.to_le_bytes());
    }
    game.chance.counter() as f64
}

/// # Safety
/// key and data must cover their lengths. out must cover capacity writable
/// bytes that do not overlap either input. Only consume the result on success.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_key(
    kind: u8,
    key: *const u8,
    key_len: u32,
    index: f64,
    data: *const u8,
    len: u32,
    out: *mut u8,
    capacity: u32,
) -> u32 {
    if !(0.0..=MAX_SAFE).contains(&index) || index.fract() != 0.0 {
        return 0;
    }
    let index = index as u64;
    let key = unsafe { slice::from_raw_parts(key, key_len as usize) };
    let data = unsafe { slice::from_raw_parts(data, len as usize) };
    let out = unsafe { slice::from_raw_parts_mut(out, capacity as usize) };
    match kind {
        0 if out.len().is_multiple_of(keys::HANDLE) => keys::handles(key, index, out),
        1 if out.len() == keys::HANDLE => keys::action(key, index, data, out),
        2 if out.len() >= 30 => return keys::reissue(key, index, data, out) as u32,
        3 if out.len() == 43 => out.copy_from_slice(&keys::sign(key, data)),
        4 if index == 0 || index * 4 == capacity as u64 => {
            if keys::menu(key, data, index as usize, out).is_none() {
                return 0;
            }
        }
        _ => return 0,
    }
    capacity
}
