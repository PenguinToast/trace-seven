//! Byte deltas against the authenticated parent. Each unsigned LEB128 tag
//! packs length << 2 and an operation. A literal advances the predicted
//! parent position too, so replacing a field of equal width costs no offset.
//! Copies always read the immutable parent, never partially decoded output.
use super::MAX;

const ADD: usize = 0;
const NEXT: usize = 1;
const COPY: usize = 2; // followed by an absolute parent offset
const BLOCK: usize = 8;

fn put(out: &mut Vec<u8>, mut n: usize) {
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

fn take(input: &mut &[u8]) -> Option<usize> {
    // Even a maximum-size literal tag fits in four bytes. Reject overlong
    // encodings, including an extra zero group, and unterminated numbers.
    let mut n = 0;
    for shift in [0, 7, 14, 21] {
        let (&byte, rest) = input.split_first()?;
        *input = rest;
        n |= usize::from(byte & 127) << shift;
        if byte < 128 {
            return (shift == 0 || byte != 0).then_some(n);
        }
    }
    None
}

fn literal(out: &mut Vec<u8>, bytes: &[u8]) {
    if !bytes.is_empty() {
        put(out, bytes.len() << 2);
        out.extend_from_slice(bytes);
    }
}

// Index one aligned word per block and try one candidate per byte of
// changed data. Collisions only lose compression. Keeping the first match
// lets even a long fill of identical bytes copy in a single instruction.
struct Index {
    slots: Vec<u32>,
    shift: u32,
}

impl Index {
    fn new(parent: &[u8]) -> Self {
        let size = (parent.len() / BLOCK * 2).next_power_of_two().min(1 << 18);
        let mut index = Self {
            slots: vec![u32::MAX; size],
            shift: 64 - size.ilog2(),
        };
        for (i, block) in parent.as_chunks::<BLOCK>().0.iter().enumerate() {
            let slot = index.hash(block);
            if index.slots[slot] == u32::MAX {
                index.slots[slot] = (i * BLOCK) as u32;
            }
        }
        index
    }

    fn hash(&self, block: &[u8; BLOCK]) -> usize {
        (u64::from_le_bytes(*block).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> self.shift) as usize
    }
}

fn common(left: &[u8], right: &[u8]) -> usize {
    let mut n = 0;
    for (a, b) in left
        .as_chunks::<BLOCK>()
        .0
        .iter()
        .zip(right.as_chunks::<BLOCK>().0)
    {
        let diff = u64::from_le_bytes(*a) ^ u64::from_le_bytes(*b);
        if diff != 0 {
            return n + diff.trailing_zeros() as usize / 8;
        }
        n += BLOCK;
    }
    n + left[n..]
        .iter()
        .zip(&right[n..])
        .take_while(|(a, b)| a == b)
        .count()
}

pub(super) fn encode(parent: &[u8], raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = None;
    let (mut start, mut scan, mut cursor) = (0, 0, 0);
    if parent.len() >= BLOCK {
        while let Some(block) = raw[scan..].first_chunk::<BLOCK>() {
            let predicted = cursor + (scan - start);
            let at = if parent.get(predicted..predicted + BLOCK) == Some(block) {
                predicted
            } else {
                let index = index.get_or_insert_with(|| Index::new(parent));
                let slot = index.slots[index.hash(block)];
                if slot == u32::MAX || parent[slot as usize..].first_chunk() != Some(block) {
                    scan += 1;
                    continue;
                }
                slot as usize
            };
            // A shifted region can start between indexed blocks. Extend
            // only into the pending literal, and commit the whole match.
            let mut back = 0;
            while back < scan - start && back < at && raw[scan - back - 1] == parent[at - back - 1]
            {
                back += 1;
            }
            let len = BLOCK + common(&parent[at + BLOCK..], &raw[scan + BLOCK..]);
            literal(&mut out, &raw[start..scan - back]);
            let op = if at == predicted { NEXT } else { COPY };
            put(&mut out, (len + back) << 2 | op);
            if op == COPY {
                put(&mut out, at - back);
            }
            cursor = at + len;
            scan += len;
            start = scan;
        }
    }
    literal(&mut out, &raw[start..]);
    out
}

fn walk(
    parent: &[u8],
    mut patch: &[u8],
    mut left: usize,
    mut emit: impl FnMut(&[u8]),
) -> Option<()> {
    let mut cursor = 0usize;
    while !patch.is_empty() {
        let tag = take(&mut patch)?;
        let len = tag >> 2;
        left = left.checked_sub(len)?;
        match tag & 3 {
            ADD if len > 0 => {
                let (literal, rest) = patch.split_at_checked(len)?;
                emit(literal);
                patch = rest;
                cursor += len;
            }
            op @ (NEXT | COPY) if len >= BLOCK => {
                let at = if op == NEXT {
                    cursor
                } else {
                    take(&mut patch)?
                };
                cursor = at.checked_add(len)?;
                emit(parent.get(at..cursor)?);
            }
            _ => return None,
        }
    }
    (left == 0).then_some(())
}

pub(super) fn apply(parent: &[u8], patch: &[u8], expected_len: usize) -> Option<Vec<u8>> {
    if parent.len() > MAX || expected_len > MAX || patch.len() > 2 * expected_len {
        return None;
    }
    // Validate every copy and the exact expansion before allocating. The
    // first pass touches only tags and offsets, never the payload bytes.
    walk(parent, patch, expected_len, |_| {})?;
    let mut out = Vec::with_capacity(expected_len);
    walk(parent, patch, expected_len, |data| {
        out.extend_from_slice(data)
    })?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(parent: &[u8], child: &[u8]) -> Vec<u8> {
        let patch = encode(parent, child);
        assert_eq!(apply(parent, &patch, child.len()).as_deref(), Some(child));
        patch
    }

    #[test]
    fn shifted_fields_and_moved_regions_reuse_the_parent() {
        let mut seed = 7u32;
        let parent: Vec<u8> = (0..15_000)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect();
        let mut child = [
            &parent[..501],
            b"new field",
            &parent[8153..],
            &parent[501..8100],
        ]
        .concat();
        child[20] ^= 1;
        let patch = roundtrip(&parent, &child);
        assert!(patch.len() < 64);
        for end in 0..patch.len() {
            assert!(apply(&parent, &patch[..end], child.len()).is_none());
        }
    }

    #[test]
    fn tiny_frames_and_a_maximum_size_repeated_value() {
        for n in 0..=16 {
            roundtrip(&[], &[0; 16][..n]);
            roundtrip(&[1; 16][..n], &[1; 16]);
        }
        let parent = vec![0x81; MAX];
        let mut child = parent.clone();
        child[MAX / 2] = 0;
        let patch = roundtrip(&parent, &child);
        assert!(patch.len() <= 10);
        assert_eq!(roundtrip(&[], &parent).len(), MAX + 4);
    }

    #[test]
    fn wire_tags_and_invalid_lengths_offsets_and_trailing_bytes() {
        let parent = b"0123456789ABCDEFGHIJ";
        // Copy eight bytes, replace two, resume at ten, then seek back.
        let patch = [33, 8, b'X', b'Y', 41, 34, 1];
        let child = b"01234567XYABCDEFGHIJ12345678";
        assert_eq!(apply(parent, &patch, child.len()).unwrap(), child);
        for bytes in [
            &[33, 0][..],             // zero-length trailing op
            &[33, 4, b'x'],           // extra literal
            &[29],                    // copy shorter than one block
            &[35],                    // reserved opcode
            &[32, 0],                 // truncated literal
            &[34, 13],                // copy exceeds parent by one
            &[34, 128],               // truncated offset
            &[34, 128, 0],            // noncanonical zero offset
            &[161, 0],                // noncanonical length
            &[128, 128, 128, 128, 0], // oversized integer
        ] {
            assert!(apply(parent, bytes, 8).is_none(), "{bytes:?}");
        }
        assert!(apply(parent, &[33], 9).is_none());
        assert!(apply(parent, &[33], 7).is_none());
        assert!(apply(parent, &[33], usize::MAX).is_none());
        assert!(apply(parent, &[34, 12, 33], 16).is_none());
    }
}

#[cfg(test)]
mod state_delta;
