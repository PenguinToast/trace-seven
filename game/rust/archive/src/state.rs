// The T7v3 checksum covers the entire reconstructed position, including
// fields this reader has never seen. Deserialize directly into immutable,
// shared nodes. Unchanged children keep their canonical bytes across edits.
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::cell::{Cell, OnceCell};
use std::cmp::Ordering;
use std::rc::Rc;

#[derive(Clone)]
pub enum Node {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(Rc<str>),
    Container(Rc<Data>),
}

pub struct Data {
    value: Value,
    canonical: OnceCell<Box<[u8]>>,
    seen: Cell<bool>,
    layout: OnceCell<Rc<Layout>>,
    projected: Cell<(u32, u32)>,
    // Count reachable nodes and string bytes across delta applications.
    // A small patch can otherwise extend a rolling array without limit.
    weight: usize,
}
enum Value {
    Object(Vec<(Rc<str>, Node)>),
    Array(Vec<Node>),
}

// Larger objects often keep identical keys across many changes. Reuse
// their sorted order and escaped prefixes until a key is added or removed.
struct Layout {
    prefixes: Vec<u8>,
    entries: Vec<(usize, usize)>,
}
impl Layout {
    fn new(fields: &[(Rc<str>, Node)]) -> Self {
        let mut entries: Vec<_> = (0..fields.len()).map(|i| (i, 0)).collect();
        entries.sort_unstable_by(|a, b| order(&fields[a.0].0, &fields[b.0].0));
        let mut prefixes = Vec::new();
        for (index, end) in &mut entries {
            if !prefixes.is_empty() {
                prefixes.push(b',');
            }
            serde_json::to_writer(&mut prefixes, fields[*index].0.as_ref()).unwrap();
            prefixes.push(b':');
            *end = prefixes.len();
        }
        Self { prefixes, entries }
    }
}

const MAX_SAFE: i64 = 9_007_199_254_740_991;

impl Node {
    fn new(value: Value) -> Self {
        let children: usize = match &value {
            Value::Object(fields) => fields.iter().map(|(k, v)| k.len() + v.weight()).sum(),
            Value::Array(items) => items.iter().map(Node::weight).sum(),
        };
        Node::Container(Rc::new(Data {
            weight: size_of::<Data>() + children,
            value,
            canonical: OnceCell::new(),
            seen: Cell::new(false),
            layout: OnceCell::new(),
            projected: Cell::new((0, 0)),
        }))
    }
    pub(crate) fn weight(&self) -> usize {
        match self {
            Node::Container(data) => data.weight,
            Node::Text(text) => size_of::<Self>() + text.len(),
            _ => size_of::<Self>(),
        }
    }
    fn data(&self) -> Option<&Data> {
        if let Self::Container(data) = self {
            Some(data)
        } else {
            None
        }
    }
    pub(crate) fn projected(&self) -> Option<&Cell<(u32, u32)>> {
        self.data().map(|data| &data.projected)
    }
    pub(crate) fn null() -> Self {
        Self::Null
    }
    pub(crate) fn array(items: Vec<Node>) -> Self {
        Self::new(Value::Array(items))
    }
    pub(crate) fn object(fields: Vec<(Rc<str>, Node)>) -> Self {
        Self::new(Value::Object(fields))
    }
    pub fn get(&self, key: &str) -> Option<&Node> {
        self.as_object()?
            .iter()
            .find(|f| f.0.as_ref() == key)
            .map(|f| &f.1)
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Node::Null)
    }
    pub fn as_array(&self) -> Option<&[Node]> {
        if let Value::Array(v) = &self.data()?.value {
            Some(v)
        } else {
            None
        }
    }
    pub fn as_object(&self) -> Option<&[(Rc<str>, Node)]> {
        if let Value::Object(v) = &self.data()?.value {
            Some(v)
        } else {
            None
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let Node::Text(v) = self {
            Some(v)
        } else {
            None
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        if let Node::Bool(v) = self {
            Some(*v)
        } else {
            None
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        if let Node::Int(v) = self {
            Some(*v)
        } else {
            None
        }
    }
    /// Materialize an owned JSON value. Accessors above borrow the retained
    /// subtree without copying its siblings.
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::Value as Json;
        match self {
            Self::Null => Json::Null,
            Self::Bool(v) => Json::Bool(*v),
            Self::Int(v) => Json::from(*v),
            Self::Float(v) => Json::from(*v),
            Self::Text(v) => Json::from(v.as_ref()),
            Self::Container(data) => match &data.value {
                Value::Array(items) => Json::Array(items.iter().map(Self::to_json).collect()),
                Value::Object(fields) => Json::Object(
                    fields
                        .iter()
                        .map(|(key, value)| (key.to_string(), value.to_json()))
                        .collect(),
                ),
            },
        }
    }
    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        self.encode::<false>(out, &Cell::new(0))
    }
    pub(crate) fn canonical(&self, out: &mut Vec<u8>, budget: &Cell<usize>) {
        self.encode::<true>(out, budget)
    }

    fn encode<const SORT: bool>(&self, out: &mut Vec<u8>, budget: &Cell<usize>) {
        let data = match self {
            Node::Null => return out.extend_from_slice(b"null"),
            Node::Bool(v) => return out.extend_from_slice(if *v { b"true" } else { b"false" }),
            Node::Int(v) => return serde_json::to_writer(out, v).unwrap(),
            Node::Float(v) => return float(*v, out),
            Node::Text(v) => return serde_json::to_writer(out, v.as_ref()).unwrap(),
            Node::Container(data) => data,
        };
        if SORT && let Some(bytes) = data.canonical.get() {
            out.extend_from_slice(bytes);
            return;
        }
        let start = out.len();
        match &data.value {
            Value::Array(values) => {
                out.push(b'[');
                for (i, v) in values.iter().enumerate() {
                    if i != 0 {
                        out.push(b',');
                    }
                    v.encode::<SORT>(out, budget);
                }
                out.push(b']');
            }
            Value::Object(fields) => {
                out.push(b'{');
                let mut field = |(key, value): &(Rc<str>, Node)| {
                    if out.len() > start + 1 {
                        out.push(b',');
                    }
                    serde_json::to_writer(&mut *out, key.as_ref()).unwrap();
                    out.push(b':');
                    value.encode::<SORT>(out, budget);
                };
                if SORT && fields.len() > 8 {
                    let layout = data.layout.get_or_init(|| Rc::new(Layout::new(fields)));
                    let mut offset = 0;
                    for &(i, end) in &layout.entries {
                        out.extend_from_slice(&layout.prefixes[offset..end]);
                        fields[i].1.encode::<SORT>(out, budget);
                        offset = end;
                    }
                } else if SORT && fields.len() > 1 {
                    let mut indices = [0, 1, 2, 3, 4, 5, 6, 7];
                    let keys = &mut indices[..fields.len()];
                    keys.sort_unstable_by(|&a, &b| order(&fields[a].0, &fields[b].0));
                    for &key in keys.iter() {
                        field(&fields[key]);
                    }
                } else {
                    for key in fields {
                        field(key);
                    }
                }
                out.push(b'}');
            }
        }
        // Only copy on reuse. Most newly created ancestors change next frame.
        let length = out.len() - start;
        if SORT && length <= 8192 && data.seen.replace(true) && budget.get() >= length {
            budget.set(budget.get() - length);
            let _ = data.canonical.set(out[start..].into());
        }
    }
}

impl From<&str> for Node {
    fn from(v: &str) -> Self {
        Self::Text(v.into())
    }
}
impl From<i64> for Node {
    fn from(v: i64) -> Self {
        if (-MAX_SAFE..=MAX_SAFE).contains(&v) {
            Self::Int(v)
        } else {
            Self::Float(v as f64)
        }
    }
}
impl From<bool> for Node {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

// Borrow unescaped keys from the input during deserialization, copying
// once directly into shared storage.
struct Key(Rc<str>);
impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl Visitor<'_> for Read {
            type Value = Key;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("object key")
            }
            fn visit_str<E>(self, v: &str) -> Result<Key, E> {
                Ok(Key(v.into()))
            }
        }
        d.deserialize_str(Read)
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Node;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("JSON")
            }
            fn visit_unit<E>(self) -> Result<Node, E> {
                Ok(Node::null())
            }
            fn visit_bool<E>(self, v: bool) -> Result<Node, E> {
                Ok(v.into())
            }
            fn visit_i64<E>(self, v: i64) -> Result<Node, E> {
                Ok(v.into())
            }
            fn visit_u64<E>(self, v: u64) -> Result<Node, E> {
                if v <= MAX_SAFE as u64 {
                    Ok((v as i64).into())
                } else {
                    Ok(Node::Float(v as f64))
                }
            }
            fn visit_f64<E>(self, v: f64) -> Result<Node, E> {
                if v.fract() == 0. && v.abs() <= MAX_SAFE as f64 {
                    Ok((v as i64).into())
                } else {
                    Ok(Node::Float(v))
                }
            }
            fn visit_str<E>(self, v: &str) -> Result<Node, E> {
                Ok(v.into())
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Node, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = a.next_element()? {
                    items.push(item);
                }
                Ok(Node::array(items))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Node, A::Error> {
                let mut fields: Vec<(Rc<str>, Node)> = Vec::new();
                while let Some((Key(key), v)) = a.next_entry::<Key, Node>()? {
                    // Keep duplicate detection on wide objects bounded. Unusual
                    // historical frames use the compatible TypeScript reader.
                    if fields.len() >= 2048 {
                        return Err(serde::de::Error::custom("too many fields"));
                    }
                    // JSON.stringify never emits duplicate fields.
                    if fields.iter().any(|(k, _)| k == &key) {
                        return Err(serde::de::Error::custom("duplicate key"));
                    }
                    fields.push((key, v));
                }
                Ok(Node::object(fields))
            }
        }
        d.deserialize_any(Read)
    }
}

// JS enumerates canonical uint32 array indices before the sorted keys.
pub(crate) fn index(key: &str) -> Option<u32> {
    match key.as_bytes().first() {
        Some(b'0') if key.len() == 1 => Some(0),
        Some(b'1'..=b'9') => key.parse::<u32>().ok().filter(|n| *n != u32::MAX),
        _ => None,
    }
}
fn order(a: &str, b: &str) -> Ordering {
    match (index(a), index(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) if a.is_ascii() || b.is_ascii() => a.cmp(b),
        _ => a.encode_utf16().cmp(b.encode_utf16()),
    }
}

// Ryu supplies the shortest round-tripping decimal. JS uses fixed point
// from 1e-6 to below 1e21, and an explicit '+' on positive exponents.
fn float(n: f64, out: &mut Vec<u8>) {
    if n == 0. {
        out.push(b'0');
        return;
    }
    if n < 0. {
        out.push(b'-');
    }
    let mut buffer = ryu::Buffer::new();
    let v = buffer.format_finite(n.abs());
    let Some((digits, exp)) = v.split_once('e') else {
        out.extend_from_slice(v.strip_suffix(".0").unwrap_or(v).as_bytes());
        return;
    };
    let e: i32 = exp.parse().unwrap();
    if !(-6..21).contains(&e) {
        out.extend_from_slice(digits.as_bytes());
        out.push(b'e');
        if e > 0 {
            out.push(b'+');
        }
        out.extend_from_slice(exp.as_bytes());
    } else {
        let digits = digits.replace('.', "");
        let split = e + 1;
        if split <= 0 {
            out.extend_from_slice(b"0.");
            out.resize(out.len() + (-split) as usize, b'0');
            out.extend_from_slice(digits.as_bytes());
        } else if split as usize >= digits.len() {
            out.extend_from_slice(digits.as_bytes());
            out.resize(out.len() + split as usize - digits.len(), b'0');
        } else {
            out.extend_from_slice(&digits.as_bytes()[..split as usize]);
            out.push(b'.');
            out.extend_from_slice(&digits.as_bytes()[split as usize..]);
        }
    }
}

const INVALID: &str = "invalid state delta";

fn splice(mut items: Vec<Node>, edit: &Node) -> Result<Node, &'static str> {
    let Some([at, remove, more @ ..]) = edit.as_array() else {
        return Err(INVALID);
    };
    let at = at.as_i64().ok_or(INVALID)?;
    let remove = remove.as_i64().ok_or(INVALID)?;
    if at < -1 || remove < 0 || at.max(0) + remove > items.len() as i64 {
        return Err(INVALID);
    }
    if at == -1 {
        items.drain(..remove as usize);
        items.extend_from_slice(more);
    } else {
        items.splice(at as usize..(at + remove) as usize, more.iter().cloned());
    }
    Ok(Node::array(items))
}

pub fn apply(old: Option<&Node>, edit: &Node) -> Result<Node, &'static str> {
    if let Some(list) = edit.as_array() {
        return match list {
            [] => old.cloned().ok_or(INVALID),
            [value] => {
                if old.is_some_and(|o| {
                    o.as_array().is_some() && value.as_array().is_some()
                        || o.as_object().is_some() && value.as_object().is_some()
                }) {
                    return Err(INVALID);
                }
                Ok(value.clone())
            }
            _ => splice(old.and_then(Node::as_array).ok_or(INVALID)?.to_vec(), edit),
        };
    }
    let fields = edit.as_object().ok_or(INVALID)?;
    let old = old.ok_or(INVALID)?;
    if let Some(items) = old.as_array() {
        let mut next = items.to_vec();
        let mut tail = None;
        for (k, child) in fields {
            if k.is_empty() {
                tail = Some(child);
                continue;
            }
            let i = index(k).ok_or(INVALID)? as usize;
            let item = items.get(i).ok_or(INVALID)?;
            next[i] = apply(Some(item), child)?;
        }
        return if let Some(tail) = tail {
            splice(next, tail)
        } else {
            Ok(Node::array(next))
        };
    }
    let mut next = old.as_object().ok_or(INVALID)?.to_vec();
    let mut layout = old.data().and_then(|d| d.layout.get());
    for (key, child) in fields {
        let i = next.iter().position(|f| f.0 == *key);
        if child.is_null() {
            layout = None;
            next.remove(i.ok_or(INVALID)?);
        } else if let Some(i) = i {
            next[i].1 = apply(Some(&next[i].1), child)?;
        } else {
            layout = None;
            next.push((key.clone(), apply(None, child)?));
        }
    }
    let result = Node::object(next);
    if let (Some(layout), Some(data)) = (layout, result.data()) {
        let _ = data.layout.set(layout.clone());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(json: &str) -> Node {
        serde_json::from_str(json).unwrap()
    }
    fn encoded(n: &Node) -> String {
        let mut out = vec![];
        n.canonical(&mut out, &Cell::new(65536));
        String::from_utf8(out).unwrap()
    }
    #[test]
    fn writer_order_and_number_format() {
        let input = r#"{"𐀀":-0,"\uE000":1.0,"10":2e21,"2":3e-7,"01":4e-6,"4294967295":5e20,"4294967294":"\u0001/\t"}"#;
        assert_eq!(
            encoded(&node(input)),
            "{\"2\":3e-7,\"10\":2e+21,\"4294967294\":\"\\u0001/\\t\",\"01\":0.000004,\"4294967295\":500000000000000000000,\"𐀀\":0,\"\u{E000}\":1}"
        );
    }
    #[test]
    fn edit_before_rolling_without_touching_parent_or_cache() {
        let old = node(r#"[0,{"a":1},[2],3]"#);
        let before = encoded(&old);
        assert_eq!(before, encoded(&old));
        let next = apply(
            Some(&old),
            &node(r#"{"":[-1,1,4],"1":{"a":null,"__proto__":[8]}}"#),
        )
        .unwrap();
        assert_eq!(encoded(&next), r#"[{"__proto__":8},[2],3,4]"#);
        assert_eq!(before, encoded(&old));
        assert!(std::ptr::eq(
            next.as_array().unwrap()[1].data().unwrap(),
            old.as_array().unwrap()[2].data().unwrap()
        ));
        for invalid in [
            r#"{"01":[0]}"#,
            "[[]]",
            "[2,3]",
            "[-2,1]",
            r#"{"1":{"missing":null}}"#,
        ] {
            assert!(apply(Some(&old), &node(invalid)).is_err());
        }
    }
}
