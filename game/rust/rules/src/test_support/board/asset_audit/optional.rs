//! Explicit declines and costly alternatives in auditAssetOptional.test.ts.
use super::*;
use crate::{Occurrence, Piece};

mod declines;
mod inspection;
mod installs;
mod search;

fn ids(pile: &[Piece]) -> Vec<Uid> {
    pile.iter().map(|p| p.uid).collect()
}

fn atlas(b: &mut Board) -> Uid {
    let uid = install(b, "project_atlas", "new");
    edit(b, uid).advancement = 3;
    uid
}

fn revealed(b: &Board, uid: Uid) -> bool {
    let id = piece(b, uid).id;
    b.game
        .activity()
        .events
        .iter()
        .any(|e| matches!(&e.fact,Occurrence::Reveal{ids,..} if ids.contains(&id)))
}
