//! Compare raw, audience-selected facts against the TypeScript reader,
//! then verify that the wire privacy filter can deliver every perspective.
//! The optional offline server test may expand the sanitized board. An
//! unredacted per-seat projection never leaves the archive crate.
use super::{Audience, owned, seat};
use crate::{Error, Position, Viewer, pieces::Side, reader::Reader};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    env, fs,
    io::{self, BufRead},
    path::Path,
};

type Proof = (i32, i32, u8, String);
type Expand = fn(&mut Value) -> Result<(), String>;

// verifyFacts.mjs compares the transcript and its linked outcomes after
// expanding caption variants and borrowed sources. The primary compact check
// covers the whole board and checks redactions independently.
const EXPANDED_FIELDS: &[&str] = &[
    "logMessages",
    "log",
    "events",
    "resources",
    "clickChanges",
    "statChanges",
    "advancements",
    "boardReceipts",
    "receipts",
    "resultCause",
    "resultAction",
    "cascades",
    "run",
    "agendaWin",
    "failedDraw",
    "incomingDamage",
    "flatline",
];

// Privacy fixes deliberately hide the original order and handles of HQ.
// Compare all remaining face fields and the multiset of disclosed copies.
fn hand(mut hand: Value) -> Result<Vec<String>, &'static str> {
    let mut faces = vec![];
    for card in hand.as_array_mut().ok_or("hand")? {
        card.as_object_mut().ok_or("card")?.remove("uid");
        faces.push(card.to_string());
    }
    faces.sort_unstable();
    Ok(faces)
}

fn verify_delivery(
    mut recorded: Value,
    audience: Audience,
    state: &crate::Node,
) -> Result<Value, &'static str> {
    let delivered = seat::sanitize(recorded.clone(), audience, state).map_err(|_| "wire filter")?;
    if let Audience::Full(_) = audience {
        recorded["side"] = "runner".into();
    }
    if audience == Audience::Limited(Viewer::Runner) {
        if recorded["corp"]["hand"] != delivered["corp"]["hand"] {
            let visible = &delivered["corp"]["hand"];
            if hand(recorded["corp"]["hand"].take())? != hand(visible.clone())? {
                return Err("HQ disclosure");
            }
            recorded["corp"]["hand"] = visible.clone();
        }
        for key in ["focus", "traceBid", "psiBid"] {
            if let Some(uid) = delivered[key]["uid"].as_str()
                && (uid == "access" || uid.starts_with("seen-"))
                && recorded[key]["uid"].is_string()
            {
                recorded[key]["uid"] = uid.into();
            }
        }
    }
    if recorded != delivered {
        return Err("delivery differs");
    }
    Ok(delivered)
}

fn verify_position(
    position: &Position,
    mask: u8,
    expected: &str,
    expand: Option<Expand>,
) -> Result<usize, &'static str> {
    let mut hash = Sha256::new();
    let mut bytes = Vec::new();
    let mut count = 0;
    for (bit, audience) in [
        (1, Audience::Limited(Viewer::Corp)),
        (2, Audience::Limited(Viewer::Runner)),
        (4, Audience::Full(Side::Runner)),
        (8, Audience::Limited(Viewer::Spectator)),
    ] {
        let board = owned(&position.state, bit);
        if mask & bit == 0 {
            if board != Err(Error::MissingPerspective) {
                return Err("unexpected audience");
            }
            continue;
        }
        let board = board.map_err(|_| "missing audience")?;
        let mut append = |selected: &Value| {
            bytes.clear();
            bytes.push(bit);
            crate::Node::deserialize(selected)
                .map_err(|_| "canonical board")?
                .canonical(&mut bytes, &Cell::new(0));
            hash.update(&bytes);
            Ok::<(), &'static str>(())
        };
        if let Some(expand) = expand {
            let mut delivered = verify_delivery(board, audience, &position.state)?;
            expand(&mut delivered).map_err(|_| "expansion")?;
            delivered
                .as_object_mut()
                .ok_or("expanded board")?
                .retain(|k, _| EXPANDED_FIELDS.contains(&k.as_str()));
            append(&delivered)?;
        } else {
            append(&board)?;
            verify_delivery(board, audience, &position.state)?;
        }
        count += 1;
    }
    if URL_SAFE_NO_PAD.encode(hash.finalize()) != expected {
        return Err(if expand.is_some() {
            "expanded transcript differs"
        } else {
            "facts differ"
        });
    }
    Ok(count)
}

fn verify_game(
    data: &str,
    proofs: &[Proof],
    at: &mut i32,
    expand: Option<Expand>,
) -> Result<usize, &'static str> {
    let mut lines = data.lines();
    let header: Value =
        serde_json::from_str(lines.next().ok_or("empty")?).map_err(|_| "metadata")?;
    let mut reader = Reader::new();
    let mut bases = HashMap::new();
    let last: HashMap<_, _> = proofs
        .iter()
        .map(|&(rev, parent, ..)| (parent, rev))
        .collect();
    let mut head = header["replayExpired"] == true && header["head"] == -1 && proofs.is_empty();
    let mut views = 0;
    for (rev, parent, mask, expected) in proofs {
        *at = *rev;
        let mut fields = lines.next().ok_or("missing line")?.split('\t');
        let mut number = || fields.next().and_then(|n| n.parse().ok());
        if number() != Some(*rev) || number() != Some(*parent) {
            return Err("wrong branch");
        }
        let side = fields.next().ok_or("side")?;
        let frame = STANDARD
            .decode(fields.next().ok_or("frame")?)
            .map_err(|_| "frame")?;
        let pos = reader
            .read(bases.get(parent), *rev, *parent, &frame)
            .map_err(|_| "checksum or frame")?;
        let owner = if side == "corp" {
            Viewer::Corp
        } else {
            Viewer::Runner
        };
        if *rev != 0 && pos.playback.get("actor").and_then(crate::Node::as_str) != Some(side) {
            return Err("actor");
        }
        if pos.visible_move(owner).map_err(|_| "move")? != pos.playback.to_json() {
            return Err("move differs");
        }
        views += verify_position(&pos, *mask, expected, expand)?;
        if header["head"] == *rev {
            head = true;
        }
        if last.contains_key(rev) {
            bases.insert(*rev, pos);
        }
        if last.get(parent) == Some(rev) {
            bases.remove(parent);
        }
    }
    if !head || lines.next().is_some() {
        return Err("coverage");
    }
    Ok(views)
}

#[test]
#[ignore = "requires a private offline snapshot and TypeScript verifyFacts.mjs proofs on stdin"]
fn retained_branches() {
    verify(None);
}

/// Offline only. The server's actual message reader receives one filtered
/// perspective at a time and has no access to the underlying state.
#[cfg(feature = "replay-audit")]
pub fn verify_replay_expansion(expand: fn(&mut Value) -> Result<(), String>) {
    verify(Some(expand));
}

fn verify(expand: Option<Expand>) {
    let root = env::var_os("ARCHIVE_SNAPSHOT").expect("set ARCHIVE_SNAPSHOT");
    let (mut games, mut expired, mut frames, mut views, mut errors) = (0, 0, 0, 0, 0);
    let mut seen = HashSet::new();
    for line in io::stdin().lock().lines() {
        let (id, proofs): (String, Vec<Proof>) = serde_json::from_str(&line.unwrap()).unwrap();
        assert!(!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
        assert!(seen.insert(id.clone()), "duplicate ordinal");
        let data = fs::read_to_string(Path::new(&root).join(format!("{id}.play"))).unwrap();
        let mut at = -1;
        match verify_game(&data, &proofs, &mut at, expand) {
            Ok(count) => {
                games += 1;
                expired += usize::from(proofs.is_empty());
                frames += proofs.len();
                views += count;
            }
            Err(reason) => {
                eprintln!("snapshot {id} at {at}: {reason}");
                errors += 1;
            }
        }
        if seen.len().is_multiple_of(250) {
            eprintln!(
                "checked {games} expired {expired} frames {frames} views {views} errors {errors}"
            );
        }
    }
    eprintln!("total {games} expired {expired} frames {frames} views {views} errors {errors}");
    assert!(games > expired && errors == 0);
}
