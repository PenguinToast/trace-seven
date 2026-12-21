//! E1051 decoder for owned_linux.Pipe. Previous boards live in the already
//! retained, append-only trajectory pool. Credit and action edits touch
//! only the row header. The full compact validator still runs downstream.
const GAMES: usize = 432;
const LIMIT: usize = 16 << 20;
type History = [u64; 2 * GAMES];

fn word(bytes: &[u8], at: usize) -> usize {
    u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize
}

fn claim(data: &[u8], taken: &mut [bool; GAMES]) -> Option<usize> {
    let i = u32::from_le_bytes(data[..4].try_into().ok()?) as usize;
    if std::mem::replace(taken.get_mut(i)?, true) {
        return None;
    }
    Some(i)
}

fn restore(
    source: &[u8],
    pool: &mut [u8],
    start: usize,
    n: usize,
    done: usize,
    history: &mut History,
) -> Option<()> {
    if !(1..=384).contains(&n)
        || done > 384
        || n + done > GAMES
        || source.len() > LIMIT
        || pool.len() > 1 << 31
        || start > pool.len()
        || pool.len() - start > LIMIT
    {
        return None;
    }
    let (earlier, out) = pool.split_at_mut(start);
    let mut taken = [false; GAMES];
    let mut next = *history;
    let mut p = done * 16;
    let mut q = p;
    let terminals = source.get(..p)?;
    for entry in terminals.chunks_exact(16) {
        claim(entry, &mut taken)?;
    }
    out.get_mut(..q)?.copy_from_slice(terminals);
    for _ in 0..n {
        // Original length is implicit in the unchanged board and menu counts.
        let header = source.get(p..p + 112)?;
        let deal = claim(header, &mut taken)?;
        let (front, back) = (word(header, 4), word(header, 6));
        let (b, a, side) = (word(header, 8), word(header, 10), word(header, 16));
        if !(1..=32767).contains(&b)
            || !(1..=32767).contains(&a)
            || side > 1
            || word(header, 12) != 65535
            || word(header, 14) != 0
        {
            return None;
        }
        let index = 2 * deal + side;
        let pointer = history[index];
        let offset = pointer as u32 as usize;
        let length = (pointer >> 32) as usize;
        if length > 32767 || front + back > b.min(length) {
            return None;
        }
        let prior = earlier.get(offset..offset + 64 * length)?;
        let count = 52 + 33 * b + 36 * a;
        let row = out.get_mut(q..q + 8 + 2 * count)?;
        row[..4].copy_from_slice(&header[..4]);
        row[4..8].copy_from_slice(&(count as u32).to_le_bytes());
        row[8..112].copy_from_slice(&header[8..]);
        p += 112;
        let end = 112 + 64 * b;
        let changed = 64 * (b - front - back);
        row[112..112 + 64 * front].copy_from_slice(&prior[..64 * front]);
        row[112 + 64 * front..end - 64 * back].copy_from_slice(source.get(p..p + changed)?);
        row[end - 64 * back..end].copy_from_slice(&prior[prior.len() - 64 * back..]);
        p += changed;
        row[end..end + 72 * a].copy_from_slice(source.get(p..p + 72 * a)?);
        row[end + 72 * a..].fill(0xff);
        p += 72 * a;
        next[index] = ((b as u64) << 32) | (start + q + 112) as u64;
        q += row.len();
    }
    if p != source.len() || q != out.len() {
        return None;
    }
    *history = next;
    Some(())
}

/// # Safety
/// Provide disjoint, valid buffers with the indicated byte lengths, and
/// an aligned array of 864 u64s initialized to zero for each stream. The
/// writable pool spans all prior retained frames and this frame only.
/// On rejection discard the current frame. Earlier frames are immutable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn restore_delta_v1(
    source: *const u8,
    size: usize,
    pool: *mut u8,
    start: usize,
    bytes: usize,
    n: u32,
    done: u32,
    history: *mut History,
) -> i32 {
    if source.is_null()
        || pool.is_null()
        || history.is_null()
        || !history.is_aligned()
        || size > LIMIT
        || bytes > LIMIT
        || start > (1 << 31) - bytes
    {
        return -1;
    }
    let ok = unsafe {
        restore(
            std::slice::from_raw_parts(source, size),
            std::slice::from_raw_parts_mut(pool, start + bytes),
            start,
            n as usize,
            done as usize,
            &mut *history,
        )
    };
    if ok.is_some() { 0 } else { -1 }
}

#[cfg(test)]
#[path = "policy_delta.rs"]
mod codec;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(deal: usize, seat: i16, board: &[i16], cache: &mut [Vec<i16>]) -> (Vec<u8>, Vec<u8>) {
        let mut words = vec![board.len() as i16, 1, -1, 0, seat];
        words.resize(52, 9);
        for &v in board {
            words.extend([v; 32]);
        }
        words.extend([7; 36]);
        words.extend(vec![-1; board.len()]);
        let mut buf = vec![];
        codec::encode(&mut buf, cache, deal, &words).unwrap();
        let mut plain = (deal as u32).to_le_bytes().to_vec();
        plain.extend((words.len() as u32).to_le_bytes());
        plain.extend(words.iter().flat_map(|v| v.to_le_bytes()));
        (buf.as_flattened().to_vec(), plain)
    }

    #[test]
    fn insert_remove_and_reuse_only_within_one_seat() {
        let mut cache = vec![vec![]; 864];
        let mut history = [0; 864];
        let mut bytes = vec![];
        for (i, s, b, sent) in [
            (0, 0, &[1, 2, 3][..], 3),
            (0, 1, &[1, 2, 3], 3),
            (1, 0, &[1, 2, 3], 3),
            (0, 0, &[1, 2, 3], 0),
            (0, 0, &[1, 9, 2, 3], 1),
            (0, 0, &[1, 3], 0),
            (0, 1, &[7, 2, 3], 1),
            (1, 0, &[1, 2, 5], 1),
        ] {
            let (delta, plain) = sample(i, s, b, &mut cache);
            assert_eq!(delta.len(), 184 + sent * 64);
            let start = bytes.len();
            bytes.resize(start + plain.len(), 0);
            restore(&delta, &mut bytes, start, 1, 0, &mut history).unwrap();
            assert_eq!(&bytes[start..], plain);
            bytes[start + 12..start + 16].fill(1); // action and credit
        }
    }

    #[test]
    fn reject_truncation_overlap_cross_seat_and_duplicate_without_publishing() {
        let mut cache = vec![vec![]; 864];
        let mut history = [0; 864];
        let (full, plain) = sample(3, 1, &[1, 2], &mut cache);
        let size = plain.len();
        let mut bytes = vec![0; 3 * size];
        restore(&full, &mut bytes[..size], 0, 1, 0, &mut history).unwrap();
        let saved = history;
        let (delta, _) = sample(3, 1, &[1, 2], &mut cache);
        for (at, value) in [(4, 3), (6, 1), (16, 0), (0, 4), (10, 0)] {
            let mut bad = delta.clone();
            bad[at] = value;
            assert!(restore(&bad, &mut bytes[..2 * size], size, 1, 0, &mut history).is_none());
        }
        for end in 0..delta.len() {
            assert!(
                restore(
                    &delta[..end],
                    &mut bytes[..2 * size],
                    size,
                    1,
                    0,
                    &mut history
                )
                .is_none()
            );
        }
        assert!(restore(&delta, &mut bytes[..2 * size - 1], size, 1, 0, &mut history).is_none());
        assert!(
            restore(
                &[delta.clone(), delta].concat(),
                &mut bytes,
                size,
                2,
                0,
                &mut history
            )
            .is_none()
        );
        assert_eq!(saved, history);
        assert_eq!(&bytes[..size], plain);
    }
}
