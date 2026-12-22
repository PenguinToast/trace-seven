//! Write v3 JSON and compact binary rows for the same logical position.
//! Hash the entire position independently of its delta. The caller supplies both inputs,
//! so changing tables, recovering or rewinding cannot reuse another branch.
mod delta;
mod document;
mod encoding;
mod scores;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use document::{Index, Value};
use encoding::{CBOR, JSON, POSTCARD};
use flate2::{Compress, Compression, FlushCompress, Status};
use std::cell::RefCell;
use std::collections::VecDeque;
use trace7_archive::digest_bytes;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Codec {
    Json,
    JsonFast,
    CborRaw,
    CborFast,
    Cbor,
    PostcardRaw,
    PostcardFast,
    Postcard,
}

impl Codec {
    pub fn live(paired: bool, format: Option<&str>) -> Self {
        match (paired, format) {
            (true, None | Some("cbor")) => Self::CborFast,
            (true, Some("postcard")) => Self::PostcardFast,
            _ => Self::Json,
        }
    }

    fn prefix(self) -> &'static [u8] {
        match self {
            Self::Json | Self::JsonFast => b"T7\x03",
            Self::PostcardRaw => b"T7\x05\x00",
            Self::PostcardFast | Self::Postcard => b"T7\x05\x01",
            Self::CborRaw => b"T7\x04\x00",
            Self::CborFast | Self::Cbor => b"T7\x04\x01",
        }
    }
}

pub struct Writer {
    codec: Codec,
    recent: VecDeque<(Vec<u8>, Index)>,
    scratch: Vec<u8>,
    compressor: Compress,
}

impl Writer {
    fn new() -> Self {
        // The isolated benchmark also exercises raw and level-6 encodings.
        #[cfg(feature = "bench-codecs")]
        if std::env::var("PORT").as_deref() == Ok("0")
            && std::env::var("DATABASE_URL").is_ok_and(|url| url.contains("nr_test_"))
        {
            match std::env::var("TRACE7_TEST_RECORD_CODEC").as_deref() {
                Ok("native") => return Self::with_codec(Codec::PostcardRaw),
                Ok("native-fast") => return Self::with_codec(Codec::PostcardFast),
                Ok("native-default") => return Self::with_codec(Codec::Postcard),
                Ok("packed") => return Self::with_codec(Codec::CborRaw),
                Ok("packed-fast") => return Self::with_codec(Codec::CborFast),
                Ok("packed-default") => return Self::with_codec(Codec::Cbor),
                _ => {}
            }
        }
        // A standalone FFI client can write JSON without installing the
        // binary decoder. The Rust server launches a paired worker.
        let paired = std::env::var("TRACE7_WORKER").as_deref() == Ok("1")
            && std::env::var_os("TRACE7_NATIVE_ARCHIVE").is_some_and(|p| !p.is_empty());
        let format = std::env::var("TRACE7_STORAGE_FORMAT").ok();
        Self::with_codec(Codec::live(paired, format.as_deref()))
    }

    pub fn with_codec(codec: Codec) -> Self {
        let level = match codec {
            Codec::JsonFast | Codec::CborFast | Codec::PostcardFast => Compression::fast(),
            _ => Compression::new(6),
        };
        Self {
            codec,
            recent: VecDeque::new(),
            scratch: Vec::new(),
            compressor: Compress::new(level, true),
        }
    }

    /// Both inputs must be compact JSON.stringify records from the trusted
    /// game runtime. Use an empty previous slice for openings. On failure
    /// discard the output and retry the entire row with the reference writer.
    pub fn encode(&mut self, previous: &[u8], input: &[u8], out: &mut [u8]) -> Option<usize> {
        // Exact bytes locate a previous tip. This is only a parse cache.
        // Missing parents (cold games and forks) work without it.
        let parent = if previous.is_empty() {
            None
        } else if let Some(i) = self.recent.iter().position(|(bytes, _)| bytes == previous) {
            self.recent.remove(i)
        } else {
            Some((Vec::new(), Index::parse(previous, None)?))
        };
        let old = parent
            .as_ref()
            .map(|(_, index)| Value::new(previous, index));
        let index = Index::parse(input, old)?;
        let record = Value::new(input, &index);
        let state = record.field(record.len().checked_sub(1)?, b"state")?;
        let prior = match old {
            Some(row) => Some(row.field(row.len().checked_sub(1)?, b"state")?),
            None => None,
        };
        let raw = &mut self.scratch;
        raw.clear();
        record.canonical_position(raw)?;
        let checksum = digest_bytes(raw);
        raw.clear();
        match self.codec {
            Codec::Json | Codec::JsonFast => row::<JSON>(raw, record, checksum, prior, state)?,
            Codec::CborRaw | Codec::CborFast | Codec::Cbor => {
                row::<CBOR>(raw, record, checksum, prior, state)?
            }
            Codec::PostcardRaw | Codec::PostcardFast | Codec::Postcard => {
                row::<POSTCARD>(raw, record, checksum, prior, state)?
            }
        }
        // In the compact encoding a short byte string can describe many
        // nodes. Before persisting an unusually large row, also check its
        // expanded allocation budget. A smaller row cannot exhaust it,
        // even with a container and dictionary name for each input byte.
        if raw.len() > 32 * 1024 {
            match self.codec {
                Codec::Json | Codec::JsonFast => {}
                Codec::PostcardRaw | Codec::PostcardFast | Codec::Postcard => {
                    trace7_archive::native::decode(raw).ok()?;
                }
                _ => {
                    trace7_archive::packed::decode(raw).ok()?;
                }
            }
        }
        let prefix = self.codec.prefix();
        let (header, body) = out.split_at_mut_checked(prefix.len())?;
        header.copy_from_slice(prefix);
        let size = prefix.len()
            + if matches!(self.codec, Codec::CborRaw | Codec::PostcardRaw) {
                body.get_mut(..raw.len())?.copy_from_slice(raw);
                raw.len()
            } else {
                self.compressor.reset();
                if self
                    .compressor
                    .compress(raw, body, FlushCompress::Finish)
                    .ok()?
                    != Status::StreamEnd
                {
                    return None;
                }
                self.compressor.total_out() as usize
            };
        // A board index is larger than its JSON, especially for narrow
        // arrays. Bound the number and combined input size of retained tips.
        const CACHE: usize = 512 * 1024;
        if input.len() <= CACHE {
            let mut bytes = parent.map(|(bytes, _)| bytes).unwrap_or_default();
            bytes.clear();
            bytes.extend_from_slice(input);
            self.recent.push_front((bytes, index));
            while self.recent.len() > 64
                || self
                    .recent
                    .iter()
                    .map(|(bytes, _)| bytes.capacity())
                    .sum::<usize>()
                    > CACHE
            {
                self.recent.pop_back();
            }
        }
        Some(size)
    }
}

fn row<const F: u8>(
    raw: &mut Vec<u8>,
    record: Value,
    hash: [u8; 32],
    prior: Option<Value>,
    state: Value,
) -> Option<()> {
    let mut out = encoding::Output::<F>::new(raw);
    let patch = |out: &mut encoding::Output<F>| {
        if !delta::changes(out, prior, state) {
            out.replacement(None);
        }
    };
    if F == POSTCARD {
        out.native_header(record, hash)?;
        patch(&mut out);
    } else {
        let mut map = out.map();
        for i in 0..record.len() {
            let key = record.key(i);
            if !matches!(key, b"state" | b"rev") {
                out.field(&mut map, key, |out| out.value(record.at(i)));
            }
        }
        out.field(&mut map, b"hash", |out| {
            out.checksum(&URL_SAFE_NO_PAD.encode(hash))
        });
        out.field(&mut map, b"delta", patch);
        out.finish_map(map);
    }
    (out.valid() && raw.len() <= trace7_archive::wire::MAX_ROW).then_some(())
}

// One bounded, replaceable scratch space per runtime thread. Only compact
// server-generated JSON reaches this encoder. An unsupported representation
// is encoded by the original writer before submitting anything to Postgres.
thread_local! { static WRITER: RefCell<Writer> = RefCell::new(Writer::new()); }

/// # Safety
/// The input pointers reference readable buffers of the specified lengths.
/// Output is a separate writable buffer. No pointer survives the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_record(
    previous: *const u8,
    previous_len: u32,
    input: *const u8,
    len: u32,
    out: *mut u8,
    capacity: u32,
) -> u32 {
    if input.is_null()
        || previous.is_null()
        || out.is_null()
        || len > 1024 * 1024
        || previous_len > 1024 * 1024
    {
        return 0;
    }
    std::panic::catch_unwind(|| {
        // SAFETY: no borrows escape the synchronous call.
        let (previous, input, out) = unsafe {
            (
                std::slice::from_raw_parts(previous, previous_len as usize),
                std::slice::from_raw_parts(input, len as usize),
                std::slice::from_raw_parts_mut(out, capacity as usize),
            )
        };
        WRITER.with_borrow_mut(|writer| writer.encode(previous, input, out).unwrap_or(0) as u32)
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::ZlibDecoder;
    use serde_json::{Value as Json, json};
    use trace7_archive::digest;

    #[test]
    fn only_a_paired_worker_defaults_to_binary() {
        assert_eq!(Codec::live(true, None), Codec::CborFast);
        assert_eq!(Codec::live(true, Some("cbor")), Codec::CborFast);
        assert_eq!(Codec::live(true, Some("postcard")), Codec::PostcardFast);
        assert_eq!(Codec::live(true, Some("json")), Codec::Json);
        for format in [None, Some("json"), Some("cbor"), Some("postcard")] {
            assert_eq!(Codec::live(false, format), Codec::Json);
        }
    }

    #[test]
    fn optional_metadata_is_skippable_but_new_state_fields_are_verified() {
        use trace7_archive::MatchHistory;
        let mut writer = Writer::with_codec(Codec::CborRaw);
        let mut buffer = [0; 4096];
        let mut position = json!({
            "formatVersion": 3, "rev": 0, "playback": {"kind":"opening"}, "reversible": true,
            "state": {"facts": {"board": {}, "audience":3}, "futureState": {"nested": [null, "verified"]}},
        });
        let input = serde_json::to_vec(&position).unwrap();
        let n = writer.encode(&[], &input, &mut buffer).unwrap();
        let original = trace7_archive::packed::decode(&buffer[4..n])
            .unwrap()
            .to_json();
        position["reserved"] = json!(["optional"]);
        let extended = serde_json::to_vec(&position).unwrap();
        let n = writer.encode(&[], &extended, &mut buffer).unwrap();
        let row = &mut buffer[..n];
        let decoded = trace7_archive::packed::decode(&row[4..]).unwrap().to_json();
        assert_eq!(decoded["reserved"], position["reserved"]);
        assert_eq!(decoded["delta"], original["delta"]);
        assert_eq!(decoded["hash"], original["hash"]);
        assert_eq!(
            decoded["delta"][0]["futureState"],
            position["state"]["futureState"]
        );
        let mut history = MatchHistory::new();
        history.push(0, -1, row).unwrap();

        // New names are literal bytes. A mutation to an envelope hint is
        // harmless, but the same edit to an opaque state field is detected.
        let replace = |frame: &mut [u8], from: &[u8], to: &[u8]| {
            let at = frame.windows(from.len()).position(|s| s == from).unwrap();
            frame[at..at + from.len()].copy_from_slice(to);
        };
        replace(row, b"optional", b"advisory");
        MatchHistory::new().push(0, -1, row).unwrap();
        replace(row, b"verified", b"tampered");
        assert!(MatchHistory::new().push(0, -1, row).is_err());
        replace(row, b"tampered", b"verified");
        replace(row, b"reserved", b"requires");
        assert!(MatchHistory::new().push(0, -1, row).is_err());

        position["base"] = json!(0);
        position["rev"] = json!(1);
        position["playback"] = json!({"kind": "private", "actor":"corp"});
        position["state"]["futureState"]["nested"][1] = json!("next");
        let child = serde_json::to_vec(&position).unwrap();
        let n = writer.encode(&extended, &child, &mut buffer).unwrap();
        history.push(1, 0, &buffer[..n]).unwrap();
        // Positional Postcard must request the reference fallback on new
        // top-level metadata instead of silently dropping it.
        let mut postcard = Writer::with_codec(Codec::PostcardFast);
        assert!(postcard.encode(&[], &extended, &mut buffer).is_none());
        position["requires"] = json!(["unknown-rule"]);
        let required = serde_json::to_vec(&position).unwrap();
        assert!(writer.encode(&extended, &required, &mut buffer).is_none());
    }

    fn saved(writer: &mut Writer, old: &[u8], input: &[u8]) -> Json {
        let mut output = [0; 4096];
        let len = writer.encode(old, input, &mut output).unwrap();
        assert_eq!(&output[..3], b"T7\x03");
        serde_json::from_reader(ZlibDecoder::new(&output[3..len])).unwrap()
    }

    #[test]
    fn a_fork_uses_its_supplied_parent_after_an_interleaved_game() {
        let mut writer = Writer::new();
        let a = br#"{"formatVersion":3,"rev":0,"state":{"facts":{"id":1,"removed":true}}}"#;
        let b = br#"{"formatVersion":3,"rev":0,"state":{"facts":{"id":12}}}"#;
        let child = br#"{"formatVersion":3,"rev":5,"base":0,"state":{"facts":{"id":12}}}"#;
        saved(&mut writer, &[], a);
        saved(&mut writer, &[], b);
        let first = saved(&mut writer, a, child);
        let second = saved(&mut writer, b, child);
        assert_eq!(first["delta"], json!({"facts":{"id":[12],"removed":null}}));
        assert_eq!(second["delta"], json!([]));
        // The digest covers the independently supplied final state.
        assert_eq!(first["hash"], second["hash"]);
        assert_eq!(
            first["hash"],
            digest(br#"{"base":0,"formatVersion":3,"rev":5,"state":{"facts":{"id":12}}}"#)
        );
    }

    #[test]
    fn update_the_first_retained_audience_before_rolling_a_log() {
        let mut writer = Writer::new();
        let old = br#"{"state":{"log":[{"$v":[3,"a"]},{"$v":[3,"a"]},2,3,4,5]}}"#;
        let new = br#"{"state":{"log":[{"$v":[1,"a"]},2,3,4,5,"b"]}}"#;
        let row = saved(&mut writer, old, new);
        assert_eq!(
            row["delta"],
            json!({"log":{"1":{"$v":{"0":[1]}},"":[-1,1,"b"]}})
        );
    }

    #[test]
    fn binary_edits_preserve_ordered_rolls_and_fall_back_on_unpaired_surrogates() {
        let mut writer = Writer::with_codec(Codec::CborRaw);
        let old = br#"{"state":{"log":[{"$v":[3,"a"]},{"$v":[3,"a"]},2,3,4,5]}}"#;
        let new = br#"{"state":{"log":[{"$v":[1,"a"]},2,3,4,5,"b\n"],"cost":1e-7}}"#;
        let mut out = [0; 4096];
        let size = writer.encode(old, new, &mut out).unwrap();
        assert_eq!(&out[..4], b"T7\x04\x00");
        let row = trace7_archive::packed::decode(&out[4..size]).unwrap();
        assert_eq!(row.to_json(), saved(&mut Writer::new(), old, new));

        let unsupported = br#"{"state":{"log":["\ud800"]}}"#;
        assert_eq!(writer.encode(new, unsupported, &mut out), None);
        assert!(Writer::new().encode(new, unsupported, &mut out).is_some());
        assert_eq!(writer.encode(old, new, &mut out), Some(size));
    }

    #[test]
    fn native_writer_never_persists_a_row_larger_than_the_reader_can_open() {
        let mut writer = Writer::with_codec(Codec::PostcardFast);
        let mut output = vec![0; 1024 * 1024];
        let position = |data: &str| {
            format!(
                r#"{{"formatVersion":3,"rev":0,"playback":{{"kind":"opening"}},"reversible":true,"state":{{"facts":{{"board":{{"extension":{data}}},"audience":3}}}}}}"#
            )
        };
        let deep = format!("{}0{}", "[".repeat(117), "]".repeat(117));
        let wide = format!("[{}0]", "0,".repeat(400_000));
        for extra in [deep, wide] {
            let input = position(&extra);
            assert!(input.len() < output.len());
            assert!(writer.encode(&[], input.as_bytes(), &mut output).is_none());
        }
        let legal = position(&format!("[{}0]", "0,".repeat(34_000)));
        let n = writer.encode(&[], legal.as_bytes(), &mut output).unwrap();
        trace7_archive::MatchHistory::new()
            .push(0, -1, &output[..n])
            .unwrap();
    }
}
