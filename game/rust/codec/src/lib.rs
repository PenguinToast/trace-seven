//! Node-API adapter for the compatibility worker. Each isolate owns a
//! bounded writer and its parse cache. Never retain a JS buffer or expose
//! a view of scratch space reused on a subsequent call.
use napi::bindgen_prelude::{Buffer, BufferSlice};
use napi_derive::napi;
use std::cell::RefCell;
use trace7_record::{Codec, Writer};

const MAX_INPUT: usize = 1024 * 1024;

thread_local! {
    static WRITER: RefCell<(Writer, Vec<u8>)> = {
        let format = std::env::var("TRACE7_STORAGE_FORMAT").ok();
        let writer = Writer::with_codec(Codec::live(true, format.as_deref()));
        RefCell::new((writer, vec![0; MAX_INPUT]))
    };
}

/// A missing result requests the original v3 writer for the entire row.
#[napi(catch_unwind)]
pub fn encode(previous: BufferSlice<'_>, input: BufferSlice<'_>) -> Option<Buffer> {
    if previous.len() > MAX_INPUT || input.len() > MAX_INPUT {
        return None;
    }
    WRITER.with_borrow_mut(|(writer, out)| {
        let size = writer.encode(&previous, &input, out)?;
        Some(Buffer::from(&out[..size]))
    })
}

#[napi(catch_unwind)]
pub fn unpack(frame: BufferSlice<'_>) -> Option<String> {
    String::from_utf8(trace7_archive::unpack_row(&frame)?).ok()
}
