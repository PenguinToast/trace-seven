//! Index a compact JSON.stringify result in its original field order.
//! Offsets are relative to each container. An unchanged subtree can retain
//! its index even when earlier fields move. Scalar spelling, escaping and
//! UTF-8 bytes are exactly those emitted by the game runtime.
use serde_json::value::RawValue;
use std::cell::OnceCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct Index {
    len: usize,
    layout: Option<Rc<Layout>>,
}

struct Layout {
    children: Vec<Child>,
    sorted: Vec<usize>,
    canonical: OnceCell<Box<[u8]>>,
}

struct Child {
    start: usize,
    value: usize,
    index: Index,
}

impl Child {
    fn key<'a>(&self, raw: &'a [u8]) -> &'a [u8] {
        if self.start == self.value {
            return b"";
        }
        &raw[self.start + 1..self.value - 2]
    }
}

#[derive(Clone, Copy)]
pub struct Value<'a> {
    pub raw: &'a [u8],
    index: &'a Index,
}

impl<'a> Value<'a> {
    pub fn new(raw: &'a [u8], index: &'a Index) -> Self {
        Self {
            raw: &raw[..index.len],
            index,
        }
    }

    pub fn len(self) -> usize {
        self.index.layout.as_ref().map_or(0, |l| l.children.len())
    }

    pub fn at(self, i: usize) -> Self {
        let child = &self.index.layout.as_ref().unwrap().children[i];
        Self::new(&self.raw[child.value..], &child.index)
    }

    pub fn key(self, i: usize) -> &'a [u8] {
        self.index.layout.as_ref().unwrap().children[i].key(self.raw)
    }

    pub fn field(self, i: usize, key: &[u8]) -> Option<Self> {
        if i < self.len() && self.key(i) == key {
            return Some(self.at(i));
        }
        let i = self
            .index
            .layout
            .as_ref()?
            .children
            .iter()
            .position(|c| c.key(self.raw) == key)?;
        Some(self.at(i))
    }

    /// Keep optional envelope metadata in the stored map, outside the v3
    /// digest. Only the root is filtered. Nested fields are always hashed.
    pub fn canonical_position(self, out: &mut Vec<u8>) -> Option<()> {
        let layout = self.index.layout.as_ref()?;
        out.push(b'{');
        for &i in &layout.sorted {
            let key = self.key(i);
            match key {
                b"hash" | b"delta" => return None,
                b"formatVersion" if self.at(i).raw != b"3" => return None,
                b"requires" if self.at(i).raw != b"[]" => return None,
                _ => {}
            }
            if !trace7_archive::wire::POSITION_FIELDS
                .iter()
                .any(|field| field.as_bytes() == key)
            {
                continue;
            }
            if out.len() > 1 {
                out.push(b',');
            }
            let child = &layout.children[i];
            out.extend_from_slice(&self.raw[child.start..child.value]);
            self.at(i).canonical(out);
        }
        out.push(b'}');
        Some(())
    }

    fn canonical(self, out: &mut Vec<u8>) {
        let Some(layout) = self.index.layout.as_ref() else {
            out.extend_from_slice(self.raw);
            return;
        };
        if let Some(cached) = layout.canonical.get() {
            out.extend_from_slice(cached);
            return;
        }
        let start = out.len();
        let object = self.raw[0] == b'{';
        out.push(self.raw[0]);
        for n in 0..self.len() {
            if n > 0 {
                out.push(b',');
            }
            let i = if object { layout.sorted[n] } else { n };
            let child = &layout.children[i];
            out.extend_from_slice(&self.raw[child.start..child.value]);
            self.at(i).canonical(out);
        }
        out.push(if object { b'}' } else { b']' });
        // Cache only containers shared with the previous position.
        if (64..=8192).contains(&self.raw.len()) && Rc::strong_count(layout) > 1 {
            let _ = layout.canonical.set(out[start..].into());
        }
    }
}

fn token(input: &[u8]) -> Option<usize> {
    let mut values = serde_json::Deserializer::from_slice(input).into_iter::<&RawValue>();
    Some(values.next()?.ok()?.get().len())
}

// Integer indices precede lexically sorted keys in JavaScript. Keep the
// fallback encoder for unusual keys needing unescaping or UTF-16 ordering.
fn array_index(key: &[u8]) -> u32 {
    if key.is_empty() || !key[0].is_ascii_digit() || (key[0] == b'0' && key.len() > 1) {
        return u32::MAX;
    }
    std::str::from_utf8(key)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(u32::MAX)
}

impl Index {
    pub fn parse(raw: &[u8], old: Option<Value<'_>>) -> Option<Self> {
        let parsed = Self::read(raw, old, 0)?;
        (parsed.len == raw.len()).then_some(parsed)
    }

    fn read(raw: &[u8], old: Option<Value<'_>>, depth: usize) -> Option<Self> {
        // Reserve two levels for the delta envelope and a replacement
        // or a splice around a changed subtree. Deeper inputs use v3.
        if depth >= trace7_archive::wire::MAX_DEPTH - 2 {
            return None;
        }
        if let Some(old) = old
            && matches!(raw.get(old.raw.len()), None | Some(b',' | b']' | b'}'))
            && raw.starts_with(old.raw)
        {
            return Some(old.index.clone());
        }
        let close = match raw.first()? {
            b'{' => b'}',
            b'[' => b']',
            _ => {
                return Some(Self {
                    len: token(raw)?,
                    layout: None,
                });
            }
        };
        let object = close == b'}';
        let mut children = Vec::new();
        let mut dropped = 0;
        let mut at = 1;
        while *raw.get(at)? != close {
            if at != 1 {
                if raw[at] != b',' {
                    return None;
                }
                at += 1;
            }
            let start = at;
            if object {
                if *raw.get(at)? != b'"' || children.len() >= 2048 {
                    return None;
                }
                at += 1;
                while *raw.get(at)? != b'"' {
                    if !raw[at].is_ascii() || raw[at] == b'\\' {
                        return None;
                    }
                    at += 1;
                }
                at += 1;
                if *raw.get(at)? != b':' {
                    return None;
                }
                at += 1;
            }
            let value = at;
            let prior = old.and_then(|v| {
                if object {
                    v.field(children.len(), &raw[start + 1..value - 2])
                } else {
                    // A rolling transcript drops its oldest rows. Search
                    // near the start only, allowing two clipped entries
                    // whose audiences changed. read() still requires exact
                    // bytes before sharing an index or canonical bytes.
                    let i = children.len();
                    if dropped == 0 && i < 3 && v.len() >= 6 && raw[value] == b'{' {
                        for offset in i..v.len().min(i + 24) {
                            if raw[value..].starts_with(v.at(offset).raw) {
                                dropped = offset - i;
                                break;
                            }
                        }
                    }
                    (i + dropped < v.len()).then(|| v.at(i + dropped))
                }
            });
            let index = Self::read(&raw[value..], prior, depth + 1)?;
            at += index.len;
            children.push(Child {
                start,
                value,
                index,
            });
        }
        let mut sorted = Vec::new();
        if object {
            sorted.extend(0..children.len());
            sorted.sort_unstable_by_key(|&i| {
                let key = children[i].key(raw);
                (array_index(key), key)
            });
        }
        Some(Self {
            len: at + 1,
            layout: (!children.is_empty()).then(|| {
                Rc::new(Layout {
                    children,
                    sorted,
                    canonical: OnceCell::new(),
                })
            }),
        })
    }
}
