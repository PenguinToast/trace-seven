//! Adjust the public score as soon as a card joins the score area or
//! its agenda counters change, before later reactions can resolve.
use crate::{Game, Piece, Result, Side, definition};
use trace7_cards::behavior::{ScoreEntry, Scoring};

#[cfg(test)]
mod tests;

impl Piece {
    fn scoring(&self) -> Option<&'static Scoring> {
        definition(self.id)?.scoring
    }

    pub(crate) fn score_active(&self, side: Side) -> bool {
        self.scoring()
            .map_or(side == Side::Corp && self.agenda > 0, |rule| {
                (rule.active)(side, self.agenda)
            })
    }

    pub(crate) fn score_points(&self, side: Side) -> Option<i16> {
        let base = self.score_value.or(self.id.card().points)?;
        Some(
            self.scoring()
                .map_or(base, |rule| rule.value(side, self.agenda, base)),
        )
    }
}

impl Game {
    pub(crate) fn enter_score_area(
        &mut self,
        mut piece: Piece,
        side: Side,
        from_archives: bool,
    ) -> Result<()> {
        if let Some(rule) = piece.scoring() {
            let n = (rule.added_counters)(ScoreEntry {
                side,
                from_archives,
            });
            piece.agenda = piece.agenda.checked_add(n).ok_or("Agenda counter limit")?;
        }
        let points = piece.score_points(side).ok_or("Missing score value")?;
        let player = self.player_mut(side);
        player.points = player.points.checked_add(points).ok_or("Point limit")?;
        player.scored.push(piece);
        Ok(())
    }
}
