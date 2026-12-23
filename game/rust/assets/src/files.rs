use crate::{Body, full};
use bytes::Bytes;
use futures_util::TryStreamExt;
use http::{HeaderMap, header};
use http_body::Frame;
use http_body_util::{BodyExt, StreamBody};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
#[cfg(unix)]
use std::{collections::HashMap, path::PathBuf, sync::Mutex};
use tokio::io::AsyncReadExt;
use tokio_util::io::ReaderStream;

pub fn open(path: &Path) -> io::Result<(File, std::fs::Metadata)> {
    if path.canonicalize()? != path {
        return Err(io::Error::other("Unexpected asset path"));
    }
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.read(true).open(path)?;
    let stat = file.metadata()?;
    if !stat.is_file() {
        return Err(io::Error::other("Expected a regular file"));
    }
    Ok((file, stat))
}

// A weak HTTP validator identifies the bytes, including across deployments.
// These metadata are only used to invalidate a process-local digest.
#[cfg(unix)]
fn revision(stat: &std::fs::Metadata) -> Revision {
    use std::os::unix::fs::MetadataExt;
    Revision {
        dev: stat.dev(),
        ino: stat.ino(),
        size: stat.len(),
        mtime: (stat.mtime(), stat.mtime_nsec()),
        ctime: (stat.ctime(), stat.ctime_nsec()),
    }
}

#[cfg(unix)]
#[derive(PartialEq)]
struct Revision {
    dev: u64,
    ino: u64,
    size: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

#[derive(Default)]
pub struct Digests {
    #[cfg(unix)]
    hashes: Mutex<HashMap<PathBuf, (Revision, String)>>,
}

pub enum Payload {
    File(File),
    Bytes(Bytes),
}

impl Payload {
    pub fn body(self, start: u64, length: u64) -> io::Result<Body> {
        match self {
            Self::Bytes(bytes) => Ok(full(bytes.slice(start as usize..(start + length) as usize))),
            Self::File(mut file) => {
                file.seek(SeekFrom::Start(start))?;
                let stream = tokio::fs::File::from_std(file).take(length);
                Ok(StreamBody::new(
                    ReaderStream::with_capacity(stream, 64 * 1024).map_ok(Frame::data),
                )
                .boxed_unsync())
            }
        }
    }
}

impl Digests {
    pub fn read(&self, path: &Path) -> io::Result<(Payload, u64, String)> {
        let (mut file, stat) = open(path)?;
        let size = stat.len();
        if size == 0 {
            return Err(io::Error::other("Empty asset"));
        }
        #[cfg(unix)]
        if let Some((rev, hash)) = self.hashes.lock().unwrap().get(path)
            && *rev == revision(&stat)
        {
            return Ok((Payload::File(file), size, hash.clone()));
        }
        let mut digest = Sha256::new();
        // Avoid reading small assets twice during cold load. Bound memory for
        // larger recordings and bundles even when many players connect.
        let bytes = if size <= 64 * 1024 {
            let mut bytes = vec![0; size as usize];
            file.read_exact(&mut bytes)?;
            digest.update(&bytes);
            Some(Bytes::from(bytes))
        } else {
            io::copy(&mut file, &mut digest)?;
            None
        };
        let hash = format!("{:x}", digest.finalize());
        #[cfg(unix)]
        {
            if revision(&file.metadata()?) != revision(&stat) {
                return Err(io::Error::other("Asset changed during read"));
            }
            self.hashes
                .lock()
                .unwrap()
                .insert(path.to_owned(), (revision(&stat), hash.clone()));
        }
        Ok((
            bytes.map_or(Payload::File(file), Payload::Bytes),
            size,
            hash,
        ))
    }
}

pub fn cached(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|line| {
            line.split(',')
                .map(str::trim)
                .any(|v| v == "*" || v == etag || v == &etag[2..])
        })
}

// Ignore invalid and multipart ranges. A weak validator can never satisfy
// If-Range. A syntactically valid but empty selection produces a 416.
pub fn byte_range(headers: &HeaderMap, size: u64) -> Option<(u64, u64)> {
    if headers.contains_key(header::IF_RANGE) || headers.get_all(header::RANGE).iter().count() != 1
    {
        return None;
    }
    let (left, right) = headers
        .get(header::RANGE)?
        .to_str()
        .ok()?
        .strip_prefix("bytes=")?
        .split_once('-')?;
    if left.is_empty() && right.is_empty()
        || !left
            .bytes()
            .chain(right.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let start = if left.is_empty() {
        size.saturating_sub(right.parse().unwrap_or(u64::MAX))
    } else {
        left.parse().unwrap_or(u64::MAX)
    };
    let end = if left.is_empty() {
        size - 1
    } else {
        right.parse().unwrap_or(u64::MAX).min(size - 1)
    };
    Some((start, end))
}

pub fn mime(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("webmanifest") => "application/manifest+json",
        Some("txt") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("jpg") => "image/jpeg",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("mp3") => "audio/mpeg",
        Some("ttf") => "font/ttf",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/vnd.microsoft.icon",
        _ => "application/octet-stream",
    }
}
