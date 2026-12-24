use std::collections::BTreeMap;
use trace7_archive::{Error, Node, Position, Recovery, Runtime, Viewer, digest};
use trace7_chance::{Chance, Piles};

type Result<T> = std::result::Result<T, Error>;

/// All references name the original physical copy. Never expose this
/// structure to a viewer. Independent projections belong to the archive.
pub struct Player<'a> {
    pub identity: &'a Node,
    pub piles: Piles<&'a Node>,
    pub discard: Vec<&'a Node>,
    pub scored: Vec<&'a Node>,
    pub other: Vec<&'a Node>,
    pub credits: i64,
    pub clicks: i64,
    pub points: i64,
    pub core: i64,
    pub extra_points: i64,
    pub tags: i64,
    pub bad_publicity: i64,
}

pub struct Checkpoint<'a> {
    pub corp: Player<'a>,
    pub runner: Player<'a>,
    pub generation: u64,
    pub decision: Option<String>,
    pub phase: Option<String>,
    pub next_uid: u64,
    pub root: &'a Node,
    pub runtime: Runtime<'a>,
    #[cfg(all(feature = "checkpoint", any(test, feature = "replay-audit")))]
    pub(crate) position: &'a Position,
    deal: &'a str,
    random_index: u64,
}

fn count(node: &Node, key: &str) -> Result<u64> {
    node.get(key)
        .and_then(Node::as_i64)
        .and_then(|i| u64::try_from(i).ok())
        .ok_or(Error::Invalid)
}

impl<'a> Checkpoint<'a> {
    /// Private early answers can show one seat a choice during a paid
    /// window. The saved priority state identifies the actual window.
    pub fn active_window(&self) -> Option<&str> {
        let r = &self.runtime.resolution;
        if r.choice.choose != "paid-ability" {
            return None;
        }
        let state = r.resolve(r.selection.get("state")?).ok()?;
        state.get("window")?.as_str()
    }

    /// Join the compact engine image and each player's own board. A card
    /// can occur in multiple links, but its mutable state has one owner.
    /// Do not rerun opening effects, consume chance or reset the UID stream.
    pub fn load(position: &'a Position) -> Result<Self> {
        let image = position.engine().ok_or(Error::Unsupported)?;
        let root = image.get("root").ok_or(Error::Invalid)?;
        let runtime = Runtime::load(image)?;
        let piece = |id: &str| runtime.pieces.get(id).ok_or(Error::Invalid);
        let corp = position.recovery(Viewer::Corp)?;
        let runner = position.recovery(Viewer::Runner)?;
        let player = |board: &Recovery| -> Result<Player<'a>> {
            let seat = board.seat();
            let saved = root.get(seat).ok_or(Error::Invalid)?;
            let pile = |zone: &str| -> Result<Vec<&'a Node>> {
                let data = saved.get(zone).ok_or(Error::Invalid)?;
                if data.as_str() == Some("board") {
                    board.pile(zone)?.map(|uid| piece(uid?)).collect()
                } else {
                    data.as_array()
                        .ok_or(Error::Invalid)?
                        .iter()
                        .map(|v| piece(v.as_str().ok_or(Error::Invalid)?))
                        .collect()
                }
            };
            let deck = pile("deck")?;
            if board.balance("deck")? != deck.len() as i64 {
                return Err(Error::Invalid);
            }
            Ok(Player {
                identity: piece(
                    saved
                        .get("identity")
                        .and_then(Node::as_str)
                        .ok_or(Error::Invalid)?,
                )?,
                piles: Piles {
                    deck,
                    hand: pile("hand")?,
                },
                scored: pile("scored")?,
                discard: pile("discard")?,
                other: pile("other")?,
                credits: board.balance("credits")?,
                clicks: board.balance("clicks")?,
                points: board.balance("points")?,
                core: count(saved, "core")? as i64,
                extra_points: saved
                    .get("extraPoints")
                    .and_then(Node::as_i64)
                    .ok_or(Error::Invalid)?,
                tags: if seat == "runner" {
                    board.balance("tags")?
                } else {
                    0
                },
                bad_publicity: if seat == "corp" {
                    board.balance("badPub")?
                } else {
                    0
                },
            })
        };
        Ok(Self {
            decision: corp.decision().map(str::to_owned),
            phase: (if corp.decision() == Some("runner") {
                &runner
            } else {
                &corp
            })
            .phase()
            .map(str::to_owned),
            corp: player(&corp)?,
            runner: player(&runner)?,
            generation: count(root, "generation")?,
            next_uid: count(root, "uidIndex")?,
            random_index: count(root, "randomIndex")?,
            deal: image
                .get("deal")
                .and_then(Node::as_str)
                .ok_or(Error::Invalid)?,
            root,
            runtime,
            #[cfg(all(feature = "checkpoint", any(test, feature = "replay-audit")))]
            position,
        })
    }

    /// Match.dealFingerprint binds the seed and original print counts in
    /// Corp, Runner order. It excludes identities, formats and current piles.
    /// Resuming does not draw a word or advance the independent UID stream.
    pub fn resume_chance(&self, seed: &str, lists: [&BTreeMap<String, u32>; 2]) -> Result<Chance> {
        // Print IDs are ASCII. Tuples preserve the original sorted [id,n] sequence.
        let terms = lists.map(|list| list.iter().collect::<Vec<_>>());
        let bytes = serde_json::to_vec(&(seed, terms)).map_err(|_| Error::Invalid)?;
        if digest(&bytes) != self.deal {
            return Err(Error::Invalid);
        }
        Ok(Chance::resume(seed.as_bytes(), self.random_index))
    }
}
