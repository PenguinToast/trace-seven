//! Immutable historical evidence. A recording is never a live checkpoint.
//! Authenticate the database identity, exact original document (including
//! deck order), auxiliary data and all retained forks as one unit.
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::io;

mod backfill;
pub(crate) use backfill::archive_cli;
#[cfg(test)]
pub(super) use backfill::copy_test_match;

const LIMIT: usize = 64 * 1024 * 1024;
const TAG: usize = 32;
const MAGIC: &[u8] = b"T7R\x01";

/// Only call after the player or administrator has been authorized against
/// the current record in this transaction. A later claim or Heist update
/// leaves the original authoritative until that discrepancy is reconciled.
pub(super) async fn retained(
    tx: &tokio_postgres::Transaction<'_>,
    id: &str,
) -> Result<Option<tokio_postgres::Row>, tokio_postgres::Error> {
    tx.query_opt(
        "SELECT CASE WHEN octet_length(a.metadata::text)<=$2 THEN a.metadata END,
                CASE WHEN octet_length(a.payload)<=$2 THEN a.payload END
         FROM native_archives a JOIN matches m ON m.id=a.id
         WHERE a.kind='match' AND a.id=$1 AND a.metadata->>'data'=m.data
           AND a.metadata->>'c'=m.c AND a.metadata->>'r'=m.r",
        &[&id, &(LIMIT as i32)],
    )
    .await
}

pub(super) struct Frame {
    pub rev: i32,
    pub parent: i32,
    pub bytes: Vec<u8>,
    pub actor: Option<String>,
}

pub(super) fn branch(row: tokio_postgres::Row, id: &str, mut head: i32) -> io::Result<Vec<Frame>> {
    let tokio_postgres::types::Json(meta) = row.try_get(0).map_err(|_| invalid())?;
    let payload = row.try_get(1).map_err(|_| invalid())?;
    let recording = Recording::open(super::signing_key(), "match", id, &meta, payload)?;
    let mut path = Vec::new();
    for ((rev, parent, bytes), step) in recording.frames.into_iter().zip(recording.steps).rev() {
        if rev != head {
            continue;
        }
        if bytes.is_empty() || parent >= rev {
            return Err(invalid());
        }
        path.push(Frame {
            rev,
            parent,
            bytes,
            actor: step.side,
        });
        head = parent;
    }
    if head != -1 || path.last().is_none_or(|f| f.rev != 0) {
        return Err(invalid());
    }
    path.reverse();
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
        "Archive verification failed. Source storage must be retained.",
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

impl Recording {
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
        if bytes.len() > LIMIT || bytes.len() < TAG + MAGIC.len() {
            return Err(invalid());
        }
        let (body, tag) = bytes.split_at(bytes.len() - TAG);
        signature(key, kind, id, meta, body)?
            .verify_slice(tag)
            .map_err(|_| invalid())?;
        let (recording, remaining) =
            postcard::take_from_bytes::<Self>(body.strip_prefix(MAGIC).ok_or_else(invalid)?)
                .map_err(|_| invalid())?;
        if !remaining.is_empty() || recording.steps.len() != recording.frames.len() {
            return Err(invalid());
        }
        Ok(recording)
    }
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
