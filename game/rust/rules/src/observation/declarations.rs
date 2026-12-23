//! Declarations may outlive their source or target. Board presentation
//! and policy observations must agree about which copies remain public.
use crate::{Game, Piece, ScoreLock, Source};

impl Game {
    pub fn declared_score_locks(
        &self,
    ) -> impl Iterator<Item = (&ScoreLock, Source, Option<&Piece>)> {
        self.score_locks.iter().filter_map(|lock| {
            let source = lock.declaration?;
            let target = match lock.target {
                None => None,
                Some(uid) => Some(self.installed().find(|p| p.uid == uid)?),
            };
            Some((lock, source, target))
        })
    }
    pub fn declared_suppressions(&self) -> impl Iterator<Item = (Source, &Piece, u32, u32)> {
        self.runner_state.temporary_blanks.iter().filter_map(
            |&(source, uid, until, through_turn)| {
                if self.serial > until {
                    return None;
                }
                self.piece(source.uid)
                    .filter(|p| p.handle == source.handle)?;
                let target = self.rig.iter().find(|p| p.uid == uid && p.faceup)?;
                Some((source, target, until, through_turn))
            },
        )
    }
}
