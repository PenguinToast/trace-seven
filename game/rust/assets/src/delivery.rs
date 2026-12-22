//! Validate content before honoring conditional requests or ranges.
use crate::{
    IMMUTABLE, Reply, Store, faces,
    files::{self, Payload},
    finish, full,
    media::Source,
};
use bytes::Bytes;
use http::{HeaderMap, StatusCode, response::Builder};

pub struct Selection<'a> {
    pub source: Source<'a>,
    pub logical: &'a str,
    pub expected: Option<&'a str>,
    pub immutable: bool,
    pub reply: Builder,
}

impl Selection<'_> {
    pub fn respond(self, store: &Store, headers: &HeaderMap, head: bool) -> Reply {
        let Self {
            source,
            logical,
            expected,
            immutable,
            mut reply,
        } = self;
        let (payload, size, hash, mime) = match source {
            Source::Face(cache) => {
                let digest = expected.ok_or(StatusCode::NOT_FOUND)?;
                let svg = faces::load(cache, &store.root, logical, digest)
                    .map_err(|_| StatusCode::NOT_FOUND)?;
                let len = svg.len() as u64;
                (Payload::Bytes(svg), len, digest.to_owned(), "image/svg+xml")
            }
            Source::File(file) => {
                let (data, size, hash) = store
                    .digests
                    .read(&file)
                    .map_err(|_| StatusCode::NOT_FOUND)?;
                (data, size, hash, files::mime(&file.to_string_lossy()))
            }
        };
        // A stale fingerprint must never turn into a cache hit, even for '*'.
        if expected.is_some_and(|v| v != hash) {
            return Err(StatusCode::NOT_FOUND);
        }
        let etag = format!("W/\"{hash}\"");
        let cache = if immutable { IMMUTABLE } else { "no-cache" };
        if files::cached(headers, &etag) {
            return finish(
                reply
                    .status(StatusCode::NOT_MODIFIED)
                    .header("etag", etag)
                    .header("cache-control", cache),
                full(Bytes::new()),
            );
        }

        let mut range = (0, size - 1);
        if logical.starts_with("/voice/") {
            reply = reply.header("accept-ranges", "bytes");
            if !head && let Some((start, end)) = files::byte_range(headers, size) {
                if start > end {
                    return finish(
                        reply
                            .status(StatusCode::RANGE_NOT_SATISFIABLE)
                            .header("content-range", format!("bytes */{size}")),
                        full(Bytes::new()),
                    );
                }
                range = (start, end);
                reply = reply
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header("content-range", format!("bytes {start}-{end}/{size}"));
            }
        }
        let length = range.1 - range.0 + 1;
        let body = if head {
            full(Bytes::new())
        } else {
            payload
                .body(range.0, length)
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        };
        finish(
            reply
                .header("content-type", mime)
                .header("content-length", length)
                .header("etag", etag)
                .header("cache-control", cache),
            body,
        )
    }
}
