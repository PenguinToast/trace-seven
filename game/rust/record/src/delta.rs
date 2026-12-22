//! The v3 patch language in engine/stateDelta.ts. Append values directly
//! from the JSON input. Roll back unchanged fields and speculative edits.
use crate::document::Value;
use std::io::Write;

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

fn splice(out: &mut Vec<u8>, at: isize, remove: usize, b: Value, start: usize, end: usize) {
    write!(out, "[{at},{remove}").unwrap();
    for i in start..end {
        out.push(b',');
        out.extend_from_slice(b.at(i).raw);
    }
    out.push(b']');
}

fn edit(out: &mut Vec<u8>, start: usize, i: usize, a: Value, b: Value) -> bool {
    if a.raw == b.raw {
        return false;
    }
    let before = out.len();
    if before > start + 1 {
        out.push(b',');
    }
    write!(out, "\"{i}\":").unwrap();
    if changes(out, Some(a), b) {
        return true;
    }
    out.truncate(before);
    false
}

// Count changes before encoding nested edits. A rolling transcript often
// changes every slot while retaining all but one full entry. Use the same
// threshold and first matching overlap as the reference state delta.
fn roll(out: &mut Vec<u8>, a: Value, b: Value, end: usize) -> bool {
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
            splice(out, -1, first, b, keep, b.len());
            return true;
        }
        // The oldest retained entries can lose one of their audiences.
        if prefix <= 2 && keep - prefix >= 4 {
            let start = out.len();
            out.push(b'{');
            for i in 0..prefix {
                edit(out, start, first + i, a.at(first + i), b.at(i));
            }
            if out.len() > start + 1 {
                out.push(b',');
            }
            out.extend_from_slice(b"\"\":");
            splice(out, -1, first, b, keep, b.len());
            out.push(b'}');
            return true;
        }
    }
    false
}

fn array(out: &mut Vec<u8>, a: Value, b: Value) -> bool {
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
    let start = out.len();
    out.push(b'{');
    let mut count = 0;
    for i in 0..end {
        if edit(out, start, i, a.at(i), b.at(i)) {
            count += 1;
        }
    }
    if count == 0 {
        out.truncate(start);
    }
    if a.len() != b.len() {
        if count > 0 {
            out.extend_from_slice(b",\"\":");
        }
        splice(
            out,
            end as isize,
            a.len() - tail - end,
            b,
            end,
            b.len() - tail,
        );
    }
    if count > 0 {
        out.push(b'}');
    }
    out.len() > start
}

fn key(out: &mut Vec<u8>, start: usize, name: &[u8]) {
    if out.len() > start + 1 {
        out.push(b',');
    }
    out.push(b'"');
    out.extend_from_slice(name);
    out.extend_from_slice(b"\":");
}

fn object(out: &mut Vec<u8>, a: Value, b: Value) -> bool {
    let start = out.len();
    out.push(b'{');
    for i in 0..a.len() {
        if b.field(i, a.key(i)).is_none() {
            key(out, start, a.key(i));
            out.extend_from_slice(b"null");
        }
    }
    for i in 0..b.len() {
        let prev = a.field(i, b.key(i));
        if prev.is_some_and(|v| v.raw == b.at(i).raw) {
            continue;
        }
        let before = out.len();
        key(out, start, b.key(i));
        if !changes(out, prev, b.at(i)) {
            out.truncate(before);
        }
    }
    if out.len() == start + 1 {
        out.truncate(start);
        return false;
    }
    out.push(b'}');
    true
}

pub fn changes(out: &mut Vec<u8>, old: Option<Value>, next: Value) -> bool {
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
    out.push(b'[');
    out.extend_from_slice(next.raw);
    out.push(b']');
    true
}
