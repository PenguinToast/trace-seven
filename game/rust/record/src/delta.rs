//! The v3 patch language in engine/stateDelta.ts. Roll back speculative
//! edits if the nested changes reduce to an empty patch.
use crate::document::Value;
use crate::encoding::{Map, Output};

fn same(a: Value, b: Value) -> bool {
    if a.raw == b.raw {
        return true;
    }
    if a.len() != b.len() || a.raw[0] != b.raw[0] {
        return false;
    }
    match a.raw[0] {
        b'[' => (0..a.len()).all(|i| same(a.at(i), b.at(i))),
        b'{' => (0..a.len()).all(|i| b.field(i, a.key(i)).is_some_and(|v| same(a.at(i), v))),
        _ => false,
    }
}

fn edit<const F: u8>(out: &mut Output<F>, map: &mut Map, i: usize, a: Value, b: Value) {
    if a.raw != b.raw {
        out.field(map, i.to_string().as_bytes(), |out| {
            changes(out, Some(a), b);
        });
    }
}

// Count changes before encoding nested edits. A rolling transcript often
// changes every slot while retaining all but one full entry. Use the same
// threshold and first matching overlap as the reference state delta.
fn roll<const F: u8>(out: &mut Output<F>, a: Value, b: Value, end: usize) -> bool {
    if end < 2 || a.len() < 3 {
        return false;
    }
    let threshold = end.div_ceil(2).max(2);
    let changed = (0..end)
        .filter(|&i| !same(a.at(i), b.at(i)))
        .take(threshold)
        .count();
    if changed < threshold {
        return false;
    }
    for first in a.len().saturating_sub(b.len()).max(1)..a.len() - 1 {
        let keep = a.len() - first;
        let mut prefix = keep;
        while prefix > 0 && same(a.at(first + prefix - 1), b.at(prefix - 1)) {
            prefix -= 1;
        }
        if prefix == 0 {
            out.splice(-1, first, b, keep, b.len());
            return true;
        }
        // The oldest retained entries can lose one of their audiences.
        if prefix <= 2 && keep - prefix >= 4 {
            let mut map = out.map();
            for i in 0..prefix {
                edit(out, &mut map, first + i, a.at(first + i), b.at(i));
            }
            out.field(&mut map, b"", |out| out.splice(-1, first, b, keep, b.len()));
            out.finish_map(map);
            return true;
        }
    }
    false
}

fn array<const F: u8>(out: &mut Output<F>, a: Value, b: Value) -> bool {
    let mut end = a.len().min(b.len());
    let mut tail = 0;
    if a.len() != b.len() {
        while tail < end && same(a.at(a.len() - 1 - tail), b.at(b.len() - 1 - tail)) {
            tail += 1;
        }
        end -= tail;
    }
    if roll(out, a, b, end) {
        return true;
    }
    let mut map = out.map();
    for i in 0..end {
        edit(out, &mut map, i, a.at(i), b.at(i));
    }
    if a.len() != b.len() {
        let splice = |out: &mut Output<F>| {
            out.splice(end as isize, a.len() - tail - end, b, end, b.len() - tail);
        };
        if map.fields == 0 {
            out.finish_map(map);
            splice(out);
            return true;
        }
        out.field(&mut map, b"", splice);
    }
    out.finish_map(map)
}

fn object<const F: u8>(out: &mut Output<F>, a: Value, b: Value) -> bool {
    let mut map = out.map();
    for i in 0..a.len() {
        if b.field(i, a.key(i)).is_none() {
            out.field(&mut map, a.key(i), Output::null);
        }
    }
    for i in 0..b.len() {
        let prev = a.field(i, b.key(i));
        if prev.is_some_and(|v| v.raw == b.at(i).raw) {
            continue;
        }
        out.field(&mut map, b.key(i), |out| {
            changes(out, prev, b.at(i));
        });
    }
    out.finish_map(map)
}

pub fn changes<const F: u8>(out: &mut Output<F>, old: Option<Value>, next: Value) -> bool {
    if let Some(a) = old {
        if a.raw == next.raw {
            return false;
        }
        match (a.raw[0], next.raw[0]) {
            (b'[', b'[') => return array(out, a, next),
            (b'{', b'{') => return object(out, a, next),
            _ => {}
        }
    }
    out.replacement(Some(next));
    true
}
