//! Count click actions by printed action or physical ability. Only a
//! registered observer needs this history. Resolve the event after the
//! action finishes, so installation and rez reactions can change observers.
use crate::{Action, Game, effects::Task};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Repeat {
    Credit,
    Draw,
    Install,
    Play,
    Advance,
    Trash,
    Purge,
    Expend,
    Ability(u64, usize),
}

impl Game {
    pub(crate) fn record_corp_action(&mut self, action: &Action) {
        if self.repeats.is_none() {
            return;
        }
        let key = match action {
            Action::Credit => Repeat::Credit,
            Action::Draw => Repeat::Draw,
            Action::Install { .. } => Repeat::Install,
            Action::Play { .. } => Repeat::Play,
            Action::Advance(_) => Repeat::Advance,
            Action::Trash(_) => Repeat::Trash,
            Action::Purge => Repeat::Purge,
            Action::Ability { uid, index } => {
                let Some(p) = self.piece(*uid) else { return };
                if self.corp.hand.iter().any(|q| q.uid == *uid) {
                    Repeat::Expend
                } else {
                    Repeat::Ability(p.handle, *index)
                }
            }
            _ => return,
        };
        if let Some(history) = &mut self.repeats {
            history.push(key);
            self.queue.push(Task::CorpAction);
        }
    }

    pub(crate) fn action_count(&self) -> usize {
        let Some(history) = &self.repeats else {
            return 0;
        };
        let Some(last) = history.last() else { return 0 };
        history.iter().filter(|key| *key == last).count()
    }
}
