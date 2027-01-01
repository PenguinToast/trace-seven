//! A portable coordinate describes one copy in one position. The source
//! chooses the rows it can see. The opening can name a deck position,
//! while an acting seat has only its own hand and the board.
//!
//! Children are numbered relative to their immediate parent. The portable
//! spelling ".hosted." covers both installations and inactive holdings.
//! Their legal uses remain separate in the rules and in the projection.

use crate::Side::{self, Corp, Runner};

#[derive(Clone, Copy)]
pub enum Row<'a, C> {
    Identity(Side),
    Hand(Side),
    Deck(Side),
    Discard(Side),
    Scored(Side),
    Other(Side),
    Rig,
    Root(&'a str),
    Ice(&'a str),
    Encounter,
    Children(C),
}

pub fn slot(s: &str) -> Option<usize> {
    if s.starts_with('0') || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<usize>().ok()?.checked_sub(1)
}

fn roots<'a, C>(
    servers: impl Iterator<Item = &'a str>,
) -> impl Iterator<Item = (Row<'a, C>, &'static str)> {
    use Row::*;
    [
        (Identity(Corp), "corp.identity"),
        (Identity(Runner), "runner.identity"),
        (Hand(Corp), "hq"),
        (Hand(Runner), "grip"),
        (Deck(Corp), "rd"),
        (Deck(Runner), "stack"),
        (Discard(Corp), "archives"),
        (Discard(Runner), "heap"),
        (Scored(Corp), "corp.scored"),
        (Scored(Runner), "runner.scored"),
        (Other(Corp), "corp.other"),
        (Other(Runner), "runner.other"),
        (Rig, "rig"),
        (Encounter, "encounter"),
    ]
    .into_iter()
    .chain(servers.flat_map(|s| [(Root(s), "root"), (Ice(s), "ice")]))
}

impl<C> Row<'_, C> {
    fn server(&self) -> Option<&str> {
        match self {
            Self::Root(s) | Self::Ice(s) => Some(s),
            _ => None,
        }
    }
}

/// Resolving and recording use the same row access operation. Each row
/// is dense, including its facedown positions. Never skip an unnamed
/// position just because this seat cannot identify its print.
pub trait Slots {
    type Card: Copy;
    fn servers(&self) -> impl Iterator<Item = &str>;
    fn at(&self, row: Row<'_, Self::Card>, index: usize) -> Option<Self::Card>;

    fn resolve(&self, path: &str) -> Option<Self::Card> {
        let mut steps = path.split(".hosted.");
        let (zone, n) = steps.next()?.rsplit_once('.')?;
        let (row, _) = roots(self.servers()).find(|(row, key)| match row.server() {
            Some(s) => zone.rsplit_once('.') == Some((s, *key)),
            None => zone == *key,
        })?;
        let mut card = self.at(row, slot(n)?)?;
        for step in steps {
            card = self.at(Row::Children(card), slot(step)?)?;
        }
        Some(card)
    }

    fn address(&self, matches: impl Fn(Self::Card) -> bool) -> Option<String> {
        fn find<B: Slots + ?Sized>(
            board: &B,
            row: Row<'_, B::Card>,
            matches: &impl Fn(B::Card) -> bool,
        ) -> Option<String> {
            for i in 0.. {
                let face = board.at(row, i)?;
                if matches(face) {
                    return Some((i + 1).to_string());
                }
                if let Some(child) = find(board, Row::Children(face), matches) {
                    return Some(format!("{}.hosted.{child}", i + 1));
                }
            }
            unreachable!()
        }
        roots(self.servers()).find_map(|(row, key)| {
            let path = find(self, row, &matches)?;
            Some(match row.server() {
                Some(s) => format!("{s}.{key}.{path}"),
                None => format!("{key}.{path}"),
            })
        })
    }
}
