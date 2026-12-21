//! E1088. For compact_packet.Index descriptors, build actor_graph.gather's
//! static plan and inverse in caller-owned storage. No cross-call row cache.
#[path = "../rust/frame_offsets.rs"]
mod offsets;

const SLOTS: usize = 1 << 15;
const MAX: usize = 192;
const DENSE: usize = MAX * 1024;
const _: () = assert!(DENSE / 4 <= u16::MAX as usize);
type Entry = [i32; 8];
type Piece = [u8; 64];

#[repr(C)]
struct Work {
    // One-based representatives. The source byte addresses are needed
    // only for distinct isolated rows.
    table: [u16; SLOTS],
    address: [u32; DENSE / 4],
    index: [u16; DENSE],
    // One byte per representative, so publish visits links only on misses.
    origin: [u8; DENSE / 4],
    end: [u16; 1024],
}

#[unsafe(no_mangle)]
pub extern "C" fn actor_route_work_bytes_v1() -> usize {
    size_of::<Work>()
}

fn slot(row: &Piece) -> usize {
    let mut hash = 0u64;
    for word in row.chunks_exact(8) {
        hash = (hash ^ u64::from_le_bytes(word.try_into().unwrap()))
            .wrapping_mul(0x9e3779b97f4a7c15)
            .rotate_left(23);
    }
    hash as usize & (SLOTS - 1)
}

fn word(row: &[u8], i: usize) -> usize {
    u16::from_le_bytes([row[i * 2], row[i * 2 + 1]]) as usize
}

fn links(row: &Piece) -> [usize; 2] {
    [word(row, 20), word(row, 21)]
}

fn pieces<'b>(body: &'b [u8], row: &Entry) -> &'b [Piece] {
    let start = 2 * (row[2] as usize + 52);
    body[start..start + row[3] as usize * 64]
        .as_chunks::<64>()
        .0
}

// Descriptors come from frame_offsets_v1. Check the dimensions and byte
// ranges again so a truncated or mismatched input can never index outside
// the board. Stream validation, action vocabulary and audit stay upstream.
fn validate(body: &[u8], rows: &[Entry], stride: usize) -> bool {
    let mut end = 0;
    for (i, &[deal, seat, pos, b, a, size, _, _]) in rows.iter().enumerate() {
        if !(1..=stride as i32).contains(&b)
            || !(1..=if stride == 160 { 32 } else { 64 }).contains(&a)
            || size != 52 + b * 33 + a * 36
            || pos < 4
            || pos as usize > body.len() / 2
        {
            return false;
        }
        let start = pos as usize * 2;
        if (i == 0 && !(start - 8).is_multiple_of(16))
            || (i > 0 && start != end + 8)
            || size as usize > (body.len() - start) / 2
        {
            return false;
        }
        end = start + size as usize * 2;
        let row = &body[start..end];
        if body[start - 8..start - 4] != deal.to_le_bytes()
            || body[start - 4..start] != size.to_le_bytes()
            || word(row, 0) != b as usize
            || word(row, 1) != a as usize
            || word(row, 4) != seat as usize
        {
            return false;
        }
    }
    end == body.len()
}

impl Work {
    // Stage only a narrow inverse. The body itself owns every comparison
    // row; collisions require all 64 bytes to match, exactly as in E1082.
    fn stage(
        &mut self,
        body: &[u8],
        rows: &[Entry],
        stride: usize,
        capacity: usize,
    ) -> Result<(usize, usize), ()> {
        self.table.fill(0);
        let mut used = 0;
        let mut pad = rows.len() * stride;
        for (i, row) in rows.iter().enumerate() {
            let base = i * stride;
            let board = pieces(body, row);
            if board.len() < stride {
                pad = pad.min(base + board.len());
            }
            let mut isolated = [true; MAX];
            // E1105. Compute independent hashes while checking links. Only
            // the second pass can see all incoming edges. Its original order
            // still decides every table lookup, collision and replacement.
            #[cfg(actor_prehashed)]
            let mut slots = [0u16; MAX];
            for (j, p) in board.iter().enumerate() {
                if !(1..32).contains(&word(p, 1)) {
                    return Err(());
                }
                #[cfg(actor_prehashed)]
                {
                    const _: () = assert!(SLOTS - 1 <= u16::MAX as usize);
                    slots[j] = slot(p) as u16;
                }
                for target in links(p) {
                    if target > board.len() {
                        return Err(());
                    }
                    if target != 0 {
                        isolated[j] = false;
                        isolated[target - 1] = false;
                    }
                }
            }
            for (j, p) in board.iter().enumerate() {
                if isolated[j] {
                    #[cfg(actor_prehashed)]
                    let at = slots[j] as usize;
                    #[cfg(not(actor_prehashed))]
                    let at = slot(p);
                    let cell = &mut self.table[at];
                    if *cell != 0 {
                        let at = self.address[*cell as usize - 1] as usize;
                        if body[at..at + 64] == *p {
                            self.index[base + j] = *cell - 1;
                            continue;
                        }
                    }
                    self.address[used] = ((row[2] as usize + 52) * 2 + 64 * j) as u32;
                    *cell = (used + 1) as u16;
                }
                // The final group must remain disjoint from every live row.
                if used + 1 >= capacity {
                    return Ok((0, 0));
                }
                self.index[base + j] = used as u16;
                self.origin[used] = j as u8;
                used += 1;
            }
            self.end[i] = used as u16;
        }
        Ok((used, pad))
    }

    fn publish(
        &self,
        body: &[u8],
        rows: &[Entry],
        stride: usize,
        pad: usize,
        inverse: &mut [i32],
        plan: &mut [[i32; 3]],
    ) {
        let zero = (plan.len() - 1) as i32;
        let mut next = 0;
        for (i, row) in rows.iter().enumerate() {
            let base = i * stride;
            let board = pieces(body, row);
            let groups = &self.index[base..base + board.len()];
            for (dst, &group) in inverse[base..base + groups.len()].iter_mut().zip(groups) {
                *dst = i32::from(group);
            }
            let end = self.end[i] as usize;
            for (out, &origin) in plan[next..end].iter_mut().zip(&self.origin[next..end]) {
                let j = origin as usize;
                let [a, b] = links(&board[j]).map(|link| {
                    if link == 0 {
                        0
                    } else {
                        i32::from(groups[link - 1]) + 1
                    }
                });
                *out = [(base + j) as i32, a, b];
            }
            next = end;
            inverse[base + board.len()..base + stride].fill(zero);
        }
        inverse[rows.len() * stride..].fill(zero);
        plan[next..].fill([pad as i32, 0, 0]);
    }
}

/// Return a positive group count on success. Zero means dense fallback,
/// negative means bad input. In either case no output has been published.
///
/// # Safety
/// All buffers are live and nonoverlapping for this synchronous call.
/// Body and descriptors contain bytes and n rows, respectively. Work is
/// aligned writable storage of work_bytes bytes. Inverse and plan hold
/// dense i32s and capacity triples of i32s, respectively.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn actor_route_v1(
    body: *const u8,
    bytes: usize,
    entries: *const i32,
    n: usize,
    stride: usize,
    work: *mut u64,
    work_bytes: usize,
    inverse: *mut i32,
    dense: usize,
    plan: *mut i32,
    capacity: usize,
) -> i32 {
    if body.is_null()
        || bytes > 1 << 29
        || entries.is_null()
        || !entries.is_aligned()
        || work.is_null()
        || !work.is_aligned()
        || work_bytes < size_of::<Work>()
        || inverse.is_null()
        || !inverse.is_aligned()
        || plan.is_null()
        || !plan.is_aligned()
        || !(1..=1024).contains(&n)
        || !matches!(stride, 160 | 192)
        || dense < n * stride
        || dense > 1024 * stride
        || !dense.is_multiple_of(stride)
        || capacity != dense / 4
    {
        return -1;
    }
    // SAFETY: bounds above plus the caller's buffer ownership contract.
    let (data, rows, work) = unsafe {
        (
            std::slice::from_raw_parts(body, bytes),
            std::slice::from_raw_parts(entries.cast::<Entry>(), n),
            &mut *work.cast::<Work>(),
        )
    };
    if !validate(data, rows, stride) {
        return -1;
    }
    let Ok((used, pad)) = work.stage(data, rows, stride, capacity) else {
        return -1;
    };
    if used == 0 || pad == dense {
        return 0;
    }
    // SAFETY: same contract, after all capacity and link checks.
    let (inverse, plan) = unsafe {
        (
            std::slice::from_raw_parts_mut(inverse, dense),
            std::slice::from_raw_parts_mut(plan.cast::<[i32; 3]>(), capacity),
        )
    };
    work.publish(data, rows, stride, pad, inverse, plan);
    used as i32
}
