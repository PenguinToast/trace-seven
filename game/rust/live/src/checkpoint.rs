use std::collections::{BTreeMap, HashMap};
use trace7_archive::{Error, Node, Position, Viewer, digest};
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
    pub next_uid: u64,
    pub root: &'a Node,
    pub resolution: &'a Node,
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
    /// Join the compact engine image and each player's own board. A card
    /// can occur in multiple links, but its mutable state has one owner.
    /// Do not rerun opening effects, consume chance or reset the UID stream.
    pub fn load(position: &'a Position) -> Result<Self> {
        let image = position.engine().ok_or(Error::Unsupported)?;
        let root = image.get("root").ok_or(Error::Invalid)?;
        let cards: HashMap<_, _> = image
            .get("pieces")
            .and_then(Node::as_object)
            .ok_or(Error::Invalid)?
            .iter()
            .map(|(id, p)| (id.as_ref(), p))
            .collect();
        let piece = |id: &str| cards.get(id).copied().ok_or(Error::Invalid);
        let player = |seat: &str, viewer| -> Result<Player<'a>> {
            let saved = root.get(seat).ok_or(Error::Invalid)?;
            let board = position.project(viewer)?;
            let view = &board[seat];
            let visible = |key: &str| view[key].as_i64().ok_or(Error::Invalid);
            let visible_count =
                |key: &str| view[key].as_i64().filter(|&n| n >= 0).ok_or(Error::Invalid);
            let pile = |zone: &str| -> Result<Vec<&'a Node>> {
                let data = saved.get(zone).ok_or(Error::Invalid)?;
                if data.as_str() == Some("board") && matches!(zone, "scored" | "discard" | "hand") {
                    view[zone]
                        .as_array()
                        .ok_or(Error::Invalid)?
                        .iter()
                        .map(|v| piece(v["uid"].as_str().ok_or(Error::Invalid)?))
                        .collect()
                } else {
                    data.as_array()
                        .ok_or(Error::Invalid)?
                        .iter()
                        .map(|v| piece(v.as_str().ok_or(Error::Invalid)?))
                        .collect()
                }
            };
            let deck = pile("deck")?;
            if visible_count("deck")? != deck.len() as i64 {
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
                credits: visible("credits")?,
                clicks: visible("clicks")?,
                points: visible("points")?,
                core: count(saved, "core")? as i64,
                extra_points: saved
                    .get("extraPoints")
                    .and_then(Node::as_i64)
                    .ok_or(Error::Invalid)?,
                tags: if seat == "runner" {
                    visible_count("tags")?
                } else {
                    0
                },
                bad_publicity: if seat == "corp" {
                    visible_count("badPub")?
                } else {
                    0
                },
            })
        };
        Ok(Self {
            corp: player("corp", Viewer::Corp)?,
            runner: player("runner", Viewer::Runner)?,
            generation: count(root, "generation")?,
            next_uid: count(root, "uidIndex")?,
            random_index: count(root, "randomIndex")?,
            deal: image
                .get("deal")
                .and_then(Node::as_str)
                .ok_or(Error::Invalid)?,
            root,
            resolution: image.get("resolution").ok_or(Error::Invalid)?,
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
