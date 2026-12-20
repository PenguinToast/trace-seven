// E854. Extend the unmodified, source-pinned E807 crate with completed seats.
// From game/bench/rust with the output directory already created:
// Get-Content compact_stream.rs,completed_stream.rs | rustc --edition 2024 --crate-name completed_stream -O --crate-type cdylib --out-dir ../../.neural/completed-e854 -
// On Linux replace Get-Content and the comma with cat and a space.
// For tests replace --crate-type cdylib with --test.

// E428 counts the original sources in each inbox, including a delivery
// to the sender itself when the target is zero. Grouping can hide those
// multiplicities, so count them on the validated pre-union observations.
// SAFETY: E807 build must have accepted these exact unchanged rows.
unsafe fn inbox_peaks(rows: &[Descriptor]) -> [usize; 2] {
    let mut counts = Vec::new();
    let mut peak = [0, 0];
    for &[address, _] in rows {
        let src = address as *const i16;
        let n = unsafe { *src } as usize;
        let board = unsafe { slice::from_raw_parts(src.add(52).cast::<[i16; 32]>(), n) };
        counts.clear();
        counts.resize(n, [0u16; 2]); // At most n <= i16::MAX deliveries per channel.
        for (sender, piece) in board.iter().enumerate() {
            for c in 0..2 {
                let target = piece[20 + c] as usize;
                let index = if target == 0 { sender } else { target - 1 };
                counts[index][c] += 1;
                peak[c] = peak[c].max(counts[index][c] as usize);
            }
        }
    }
    peak
}

/// Pack one or more completed seats. The result owns only compact rows
/// and metadata. The original observations may be released on return.
/// A null result indicates failure. Free every successful handle once
/// with trace7_compact_free_v1 from this same library.
///
/// # Safety
/// Supply live, aligned, nonoverlapping buffers of size descriptors, seats
/// lengths and two writable usize peaks. Each descriptor must point to an
/// immutable aligned i16 array of its declared length throughout this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_completed_build_v1(
    rows: *const Descriptor,
    size: usize,
    lengths: *const usize,
    seats: usize,
    peaks: *mut usize,
) -> *mut c_void {
    if peaks.is_null() || !peaks.is_aligned() {
        return ptr::null_mut();
    }
    unsafe { peaks.cast::<[usize; 2]>().write([0; 2]) };
    let mut view = View::default();
    let handle = unsafe { trace7_compact_stream_v1(rows, size, lengths, seats, 32, &mut view) };
    if handle.is_null() {
        return handle;
    }
    unsafe {
        peaks
            .cast::<[usize; 2]>()
            .write(inbox_peaks(slice::from_raw_parts(rows, size)));
    }
    // E807 append expects the unpadded used portions of these three
    // vectors. Absolute row pointers already address the compact board.
    let shard = unsafe { &mut *handle.cast::<Tables>() };
    shard.representatives.remove(0);
    shard.menus.remove(0);
    shard.links.remove(0);
    handle
}

// SAFETY: non-null handles must refer to live shards owned by this library.
unsafe fn join_completed(handles: &[*mut c_void]) -> Option<Tables> {
    let mut shards = Vec::with_capacity(handles.len());
    let mut unique = std::collections::HashSet::with_capacity(handles.len());
    let (mut total, mut blocks, mut dense, mut moves) = (0, 0, 1, 1);
    let (mut pieces, mut options, mut edges) = (1, 1, 1);
    for &handle in handles {
        let p = handle.cast::<Tables>();
        if p.is_null() || !p.is_aligned() || !unique.insert(p) {
            return None;
        }
        let shard = unsafe { &*p };
        let used = [
            shard.representatives.len(),
            shard.menus.len(),
            shard.links.len(),
        ];
        if shard.offsets.last()?.map(|x| x as usize) != used {
            return None; // Must be a completed shard, never a joined result.
        }
        dense += shard.info.iter().map(|m| m[1] as usize).sum::<usize>();
        moves += shard.actions.len() - 1;
        if dense >= LIMIT || moves >= LIMIT {
            return None;
        }
        total += shard.info.len();
        blocks += shard.indices.len();
        pieces += used[0];
        options += used[1];
        edges += used[2];
        shards.push(shard);
    }

    // Avoid geometric growth and a second copy of the largest tables.
    let mut out = Tables {
        board: Vec::with_capacity(pieces + total),
        actions: Vec::with_capacity(moves),
        states: Vec::with_capacity(total + 1),
        info: Vec::with_capacity(total),
        indices: Vec::with_capacity(blocks),
        shapes: Vec::with_capacity(blocks),
        representatives: Vec::with_capacity(pieces),
        menus: Vec::with_capacity(options),
        links: Vec::with_capacity(edges),
        prior: Vec::with_capacity(total),
        back: Vec::with_capacity(moves),
        offsets: Vec::with_capacity(blocks + 1),
    };
    out.board.push([0; 32]);
    out.actions.push([0; 36]);
    out.representatives.push([0; 2]);
    out.menus.push([0; 4]);
    out.links.push([0; 3]);
    out.offsets.push([0; 3]);
    out.back.push(0);
    let mut firsts = Vec::with_capacity(total);
    for shard in shards {
        // Complete seats never continue across a shard boundary. E807
        // rebases terminal pointers to the one global state sentinel.
        out.append(shard, &mut firsts, total, false);
    }
    out.states.push([0; 48]);
    for (i, meta) in out.info.iter_mut().enumerate() {
        meta[0] = (pieces + i) as i64;
    }
    out.board.extend_from_slice(&firsts);
    Some(out)
}

/// Join in canonical seat order, irrespective of completion order. Borrows
/// the shards until return. The output owns separate tables and can outlive
/// all shards. Returns null on failure and leaves all shards untouched.
///
/// # Safety
/// Supply disjoint aligned buffers for count handles and one writable View.
/// Each non-null handle must be a live trace7_completed_build_v1 result
/// from this library. Release the output with trace7_compact_free_v1 from
/// this library only after all uses of its View finish.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_completed_join_v1(
    handles: *const *mut c_void,
    count: usize,
    view: *mut View,
) -> *mut c_void {
    if view.is_null() || !view.is_aligned() {
        return ptr::null_mut();
    }
    unsafe { view.write(View::default()) };
    if usize::BITS < 64
        || count == 0
        || count >= LIMIT
        || handles.is_null()
        || !handles.is_aligned()
    {
        return ptr::null_mut();
    }
    let result = unsafe { join_completed(slice::from_raw_parts(handles, count)) };
    let Some(tables) = result else {
        return ptr::null_mut();
    };
    let owner = Box::new(tables);
    unsafe { view.write(owner.view()) };
    Box::into_raw(owner).cast()
}

#[cfg(test)]
mod completed_tests {
    use super::*;

    fn row(i: usize) -> Vec<i16> {
        let (b, a) = (4 + i % 3, 1 + i % 5);
        let mut r = vec![0; 52 + 33 * b + 36 * a];
        r[0..3].copy_from_slice(&[b as i16, a as i16, (a - 1) as i16]);
        r[9] = i as i16;
        for j in 0..b {
            let p = &mut r[52 + j * 32..][..32];
            p[1] = if j == 3 { 22 } else { 11 };
            // Two identical senders plus the destination's self delivery.
            if j == 1 || j == 2 {
                p[20] = 4;
            }
            if j == 0 {
                p[21] = 2;
                p[5] = (i % 7) as i16;
            }
        }
        for j in 0..a {
            let action = &mut r[52 + 32 * b + j * 36..][..36];
            action[1..4].copy_from_slice(&[5, 4, (j % 2 + 1) as i16]);
        }
        r[52 + 32 * b + 36 * a..].fill(-1);
        r
    }

    fn completed(rows: &[Descriptor], seats: &[usize]) -> *mut c_void {
        let mut peaks = [99; 2];
        let handle = unsafe {
            trace7_completed_build_v1(
                rows.as_ptr(),
                rows.len(),
                seats.as_ptr(),
                seats.len(),
                peaks.as_mut_ptr(),
            )
        };
        assert!(!handle.is_null());
        assert_eq!(peaks, [3, 2]);
        handle
    }

    #[test]
    fn reverse_completion_and_multiseat_shards_match_one_pass() {
        let lengths = [1, 16, 15, 513, 17, 32];
        let n = lengths.iter().sum();
        let source: Vec<_> = (0..n).map(row).collect();
        let rows: Vec<_> = source
            .iter()
            .map(|r| [r.as_ptr() as usize, r.len()])
            .collect();
        let expected = unsafe { build(&rows, &lengths, 32) }.unwrap();
        let mut handles = Vec::new();
        let mut end = n;
        for seats in lengths.chunks(2).rev() {
            let start = end - seats.iter().sum::<usize>();
            handles.push(completed(&rows[start..end], seats));
            end = start;
        }
        drop(source);
        handles.reverse();
        let mut view = View::default();
        let first = unsafe { trace7_completed_join_v1(handles.as_ptr(), handles.len(), &mut view) };
        assert!(!first.is_null());
        let second =
            unsafe { trace7_completed_join_v1(handles.as_ptr(), handles.len(), &mut view) };
        assert!(!second.is_null());
        unsafe {
            for h in handles {
                trace7_compact_free_v1(h);
            }
            assert_eq!(&*first.cast::<Tables>(), &expected);
            trace7_compact_free_v1(first);
            assert_eq!(&*second.cast::<Tables>(), &expected);
            assert_eq!(*view.states.add(n), [0; 48]);
            let mut t = 0;
            for seat in lengths {
                t += seat;
                assert_eq!((*view.info.add(t - 1))[5], n as i64);
            }
            trace7_compact_free_v1(second);
        }
    }

    #[test]
    fn reject_bad_observations_and_partial_joins_without_consuming_good_shards() {
        let mut r = row(0);
        let rows = [[r.as_ptr() as usize, r.len()]];
        let good = completed(&rows, &[1]);
        // Invalid one-based target on an otherwise well-formed row.
        r[52 + 21] = r[0] + 1;
        let rows = [[r.as_ptr() as usize, r.len()]];
        let mut peaks = [7; 2];
        let bad = unsafe {
            trace7_completed_build_v1(rows.as_ptr(), 1, [1].as_ptr(), 1, peaks.as_mut_ptr())
        };
        assert!(bad.is_null());
        assert_eq!(peaks, [0; 2]);
        let mut view = View::default();
        for handles in [[good, bad], [good, good]] {
            view.blocks = 3;
            let result = unsafe { trace7_completed_join_v1(handles.as_ptr(), 2, &mut view) };
            assert!(result.is_null() && view.blocks == 0 && view.board.is_null());
        }
        let result = unsafe { trace7_completed_join_v1(&good, 1, &mut view) };
        assert!(!result.is_null() && view.blocks == 1);
        unsafe {
            trace7_compact_free_v1(good);
            trace7_compact_free_v1(result);
        }
    }
}
