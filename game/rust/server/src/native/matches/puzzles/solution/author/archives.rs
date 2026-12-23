//! A solver may undo a single answer. Save only those actions that
//! actually resolved, keeping the full quote for authored replies only.
use super::*;

impl Editor {
    pub(super) fn record_archives(&mut self, choice: BoardChoice, req: &Input) -> Result<()> {
        let initial = choice.index;
        let mut next = choice.into_archive_steps(&self.game)?;
        let mut index = next(&self.game).filter(|i| *i == initial).ok_or(STALE)?;
        loop {
            if self.moves.len() >= 300 {
                return Err("A solution can have up to 300 decisions.".into());
            }
            let menu = super::super::menu::Menu::new(&self.game, self.side).ok_or(INVALID)?;
            let record = json!(menu.record(index).ok_or(STALE)?);
            let before = state(&menu, self.side, Some(index));
            self.apply(self.side, index.into())?;
            self.moves.push(record);
            self.states.push(before);
            let interrupted = self.game.trusted_game().side != self.side;
            self.reply(req, true)?;
            if interrupted || self.offer.is_some() {
                break;
            }
            let Some(i) = next(&self.game) else {
                break;
            };
            index = i;
        }
        Ok(())
    }
}
