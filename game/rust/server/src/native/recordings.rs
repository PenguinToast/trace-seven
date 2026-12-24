//! Immutable historical evidence. A recording is never a live checkpoint.
//! Authenticate the database identity, exact original document (including
//! deck order), auxiliary data and all retained forks as one unit.
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::io;

mod verify;
pub(crate) use verify::archive_cli;

const LIMIT: usize = 64 * 1024 * 1024;
const TAG: usize = 32;
const MAGIC: &[u8] = b"T7R\x01";

/// Call only after authorizing the requested seat or administrator.
pub(super) async fn retained(
    tx: &tokio_postgres::Transaction<'_>,
    id: &str,
) -> Result<Option<tokio_postgres::Row>, tokio_postgres::Error> {
    tx.query_opt(
        "SELECT CASE WHEN octet_length(a.metadata::text)<=$2 THEN a.metadata END,
                CASE WHEN octet_length(a.payload)<=$2 THEN a.payload END
         FROM native_archives a WHERE kind='match' AND id=$1",
        &[&id, &(LIMIT as i32)],
    )
    .await
}

/// Check the original registration and signed game before using any of its
/// private fields for a new deal. Authorize the seat against the effective
/// projection first. The mutable claim and abandonment flags are separate.
pub(super) async fn authenticate_match(
    tx: &tokio_postgres::Transaction<'_>,
    id: &str,
) -> io::Result<()> {
    let row = retained(tx, id)
        .await
        .map_err(|_| invalid())?
        .ok_or_else(invalid)?;
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || {
        let tokio_postgres::types::Json(meta) = row.try_get(0).map_err(|_| invalid())?;
        let payload = row.try_get(1).map_err(|_| invalid())?;
        authenticated_body(super::signing_key(), "match", &id, &meta, payload).map(|_| ())
    })
    .await
    .map_err(|_| invalid())?
}

pub(super) struct Frame {
    pub rev: i32,
    pub parent: i32,
    pub bytes: Vec<u8>,
    pub actor: Option<String>,
}

pub(super) fn branch(row: tokio_postgres::Row, id: &str, head: i32) -> io::Result<Vec<Frame>> {
    let path = path(row, id, head, false)?;
    if path.iter().any(|f| f.bytes.is_empty()) {
        return Err(invalid());
    }
    Ok(path)
}

/// Only new reports require the ancestry shared with the current head.
/// Existing reports can still point into an authenticated, pinned fork.
pub(super) fn shared_branch(
    row: tokio_postgres::Row,
    id: &str,
    head: i32,
) -> io::Result<Vec<Frame>> {
    path(row, id, head, true)
}

fn path(row: tokio_postgres::Row, id: &str, mut head: i32, shared: bool) -> io::Result<Vec<Frame>> {
    let tokio_postgres::types::Json(meta) = row.try_get(0).map_err(|_| invalid())?;
    let payload = row.try_get(1).map_err(|_| invalid())?;
    let recording = Recording::open(super::signing_key(), "match", id, &meta, payload)?;
    #[derive(Deserialize)]
    struct Header {
        head: i32,
    }
    let mut current = if shared {
        serde_json::from_str::<Header>(&meta.data)
            .map_err(|_| invalid())?
            .head
    } else {
        head
    };
    let mut path = Vec::new();
    for ((rev, parent, bytes), step) in recording.frames.into_iter().zip(recording.steps).rev() {
        let common = rev == head && rev == current;
        if (rev == head || rev == current) && (rev < 0 || parent >= rev) {
            return Err(invalid());
        }
        if rev == current {
            current = parent;
        }
        if rev == head {
            head = parent;
        }
        if common {
            path.push(Frame {
                rev,
                parent,
                bytes,
                actor: step.side,
            });
        }
    }
    if current != -1 || head != -1 || path.last().is_none_or(|f| f.rev != 0) {
        return Err(invalid());
    }
    path.reverse();
    if shared && let Some(first_missing) = path.iter().position(|f| f.bytes.is_empty()) {
        path.truncate(first_missing);
    }
    Ok(path)
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Metadata {
    data: String,
    c: Option<String>,
    r: Option<String>,
    puzzle: Option<Puzzle>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Puzzle {
    author: String,
    definition: String,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Step {
    side: Option<String>,
    key: Option<String>,
    reported: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Decision {
    rev: i32,
    turn: Option<i32>,
    phase: Option<String>,
    label: Option<String>,
    memory: Option<String>,
    memory_rev: Option<i32>,
}

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
struct Recording {
    frames: Vec<(i32, i32, Vec<u8>)>,
    steps: Vec<Step>,
    decisions: Vec<Decision>,
}

fn invalid() -> io::Error {
    crate::diagnostic::configuration(
        "Archive verification failed. Inspect the recovery backup before continuing.",
    )
}

fn signature(
    key: &[u8; 32],
    kind: &str,
    id: &str,
    meta: &Metadata,
    body: &[u8],
) -> io::Result<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|_| invalid())?;
    mac.update(b"trace7/recording/v1\0");
    let document = serde_json::to_vec(meta).map_err(|_| invalid())?;
    for field in [kind.as_bytes(), id.as_bytes(), &document, body] {
        mac.update(&(field.len() as u64).to_be_bytes());
        mac.update(field);
    }
    Ok(mac)
}

fn authenticated_body<'a>(
    key: &[u8; 32],
    kind: &str,
    id: &str,
    meta: &Metadata,
    bytes: &'a [u8],
) -> io::Result<&'a [u8]> {
    if bytes.len() > LIMIT || bytes.len() < TAG + MAGIC.len() {
        return Err(invalid());
    }
    let (body, tag) = bytes.split_at(bytes.len() - TAG);
    signature(key, kind, id, meta, body)?
        .verify_slice(tag)
        .map_err(|_| invalid())?;
    body.strip_prefix(MAGIC).ok_or_else(invalid)
}

impl Recording {
    #[cfg(test)]
    fn convert(&mut self) -> io::Result<()> {
        for (_, _, frame) in &mut self.frames {
            if !frame.is_empty() {
                *frame = trace7_archive::native_frame(frame).map_err(|_| {
                    crate::diagnostic::configuration("Cannot repack a historical frame.")
                })?;
            }
        }
        trace7_archive::verify_forest(&self.frames)
            .map_err(|_| crate::diagnostic::configuration("Broken historical frame or ancestry."))
    }

    #[cfg(test)]
    fn seal(&self, key: &[u8; 32], kind: &str, id: &str, meta: &Metadata) -> io::Result<Vec<u8>> {
        let mut bytes = postcard::to_extend(self, MAGIC.to_vec()).map_err(|_| invalid())?;
        if bytes.len() > LIMIT - TAG || self.steps.len() != self.frames.len() {
            return Err(invalid());
        }
        let tag = signature(key, kind, id, meta, &bytes)?
            .finalize()
            .into_bytes();
        bytes.extend_from_slice(&tag);
        Ok(bytes)
    }

    fn open(
        key: &[u8; 32],
        kind: &str,
        id: &str,
        meta: &Metadata,
        bytes: &[u8],
    ) -> io::Result<Self> {
        let body = authenticated_body(key, kind, id, meta, bytes)?;
        let (recording, remaining) =
            postcard::take_from_bytes::<Self>(body).map_err(|_| invalid())?;
        if !remaining.is_empty() || recording.steps.len() != recording.frames.len() {
            return Err(invalid());
        }
        Ok(recording)
    }
}

#[cfg(test)]
type FixtureStep = (i32, i32, Option<String>, Vec<u8>, bool);

#[cfg(test)]
pub(super) async fn test_archive(
    tx: &(impl tokio_postgres::GenericClient + Sync),
    data: &serde_json::Value,
    frames: Vec<FixtureStep>,
) {
    let key = super::KEY.get_or_init(|| [47; 32]);
    let mut tape = Recording::default();
    let id = data["id"].as_str().unwrap();
    let meta = Metadata {
        data: data.to_string(),
        c: data["seats"]["corp"]["owner"].as_str().map(str::to_owned),
        r: data["seats"]["runner"]["owner"].as_str().map(str::to_owned),
        puzzle: None,
    };
    let mut retained = vec![];
    let mut reported = vec![];
    for (rev, parent, side, bytes, pin) in frames {
        if !bytes.is_empty() {
            retained.push(rev);
        }
        if pin {
            reported.push(rev);
        }
        tape.frames.push((rev, parent, bytes));
        tape.steps.push(Step {
            side,
            key: None,
            reported: Some(pin),
        });
    }
    let bytes = tape.seal(key, "match", id, &meta).unwrap();
    tx.execute("INSERT INTO native_archives(kind,id,metadata,payload,retained,reported)
          VALUES('match',$1,$2,$3,$4,$5) ON CONFLICT(kind,id) DO UPDATE SET metadata=excluded.metadata,
          payload=excluded.payload,retained=excluded.retained,reported=excluded.reported",
          &[&id,&tokio_postgres::types::Json(&meta),&bytes,&retained,&reported]).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_binds_identity_seats_snapshots_tombstones_and_decisions() {
        let mut meta = Metadata {
            data: "{}".into(),
            c: Some("a".into()),
            r: Some("b".into()),
            puzzle: Some(Puzzle {
                author: "A".into(),
                definition: "{}".into(),
            }),
        };
        let mut source = Recording {
            frames: vec![(0, -1, vec![])],
            steps: vec![Step {
                side: None,
                key: None,
                reported: Some(true),
            }],
            decisions: vec![Decision {
                rev: 0,
                turn: Some(3),
                phase: None,
                label: None,
                memory: None,
                memory_rev: Some(0),
            }],
        };
        source.convert().unwrap();
        let mut bytes = source.seal(&[1; 32], "match", "a", &meta).unwrap();
        let read = |kind: &str, id: &str, m: &Metadata, b: &[u8]| {
            Recording::open(&[1; 32], kind, id, m, b)
        };
        assert_eq!(read("match", "a", &meta, &bytes).unwrap(), source);
        assert!(read("room", "a", &meta, &bytes).is_err());
        assert!(read("match", "b", &meta, &bytes).is_err());
        assert!(Recording::open(&[2; 32], "match", "a", &meta, &bytes).is_err());
        bytes[MAGIC.len()] ^= 1;
        assert!(read("match", "a", &meta, &bytes).is_err());
        bytes[MAGIC.len()] ^= 1;
        meta.c = Some("c".into());
        assert!(read("match", "a", &meta, &bytes).is_err());
        meta.c = Some("a".into());
        meta.puzzle = None;
        assert!(read("match", "a", &meta, &bytes).is_err());
        source.frames[0].2.push(1);
        assert!(source.convert().is_err());
    }
}
