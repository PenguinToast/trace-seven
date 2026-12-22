//! Write the same T7v3 rows as the TypeScript server. Hash the entire new
//! position independently of its delta. The caller supplies both inputs,
//! so changing tables, recovering or rewinding cannot reuse another branch.
mod delta;
mod document;
mod scores;

use document::{Index, Value};
use flate2::{Compress, Compression, FlushCompress, Status};
use std::cell::RefCell;
use std::collections::VecDeque;
use trace7_archive::digest;

struct Writer {
    recent: VecDeque<(Vec<u8>, Index)>,
    scratch: Vec<u8>,
    compressor: Compress,
}

impl Writer {
    fn new() -> Self {
        Self {
            recent: VecDeque::new(),
            scratch: Vec::new(),
            compressor: Compress::new(Compression::new(6), true),
        }
    }

    fn encode(&mut self, previous: &[u8], input: &[u8], out: &mut [u8]) -> Option<usize> {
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
        record.canonical(raw);
        let checksum = digest(raw);
        raw.clear();
        raw.push(b'{');
        for i in 0..record.len() {
            let key = record.key(i);
            if matches!(key, b"state" | b"rev") {
                continue;
            }
            raw.push(b'"');
            raw.extend_from_slice(key);
            raw.extend_from_slice(b"\":");
            raw.extend_from_slice(record.at(i).raw);
            raw.push(b',');
        }
        raw.extend_from_slice(b"\"hash\":\"");
        raw.extend_from_slice(checksum.as_bytes());
        raw.extend_from_slice(b"\",\"delta\":");
        if !delta::changes(raw, prior, state) {
            raw.extend_from_slice(b"[]");
        }
        raw.push(b'}');
        out.get_mut(..3)?.copy_from_slice(b"T7\x03");
        self.compressor.reset();
        if self
            .compressor
            .compress(raw, &mut out[3..], FlushCompress::Finish)
            .ok()?
            != Status::StreamEnd
        {
            return None;
        }
        let size = self.compressor.total_out() as usize + 3;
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
}
