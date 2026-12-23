//! Count click actions by printed action or physical ability. Only a
//! registered observer needs this history. Resolve the event after the
//! action finishes, so installation and rez reactions can change observers.
use crate::{Action, Event, Game, definition, effects::Task};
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
    fn action_key(&self, action: &Action) -> Option<Repeat> {
        Some(match action {
            Action::Credit => Repeat::Credit,
            Action::Draw => Repeat::Draw,
            Action::Install { .. } => Repeat::Install,
            Action::Play { .. } => Repeat::Play,
            Action::Advance(_) => Repeat::Advance,
            Action::Trash(_) => Repeat::Trash,
            Action::Purge => Repeat::Purge,
            Action::Ability { uid, index } => {
                let p = self.piece(*uid)?;
                if self.corp.hand.iter().any(|q| q.uid == *uid) {
                    Repeat::Expend
                } else {
                    Repeat::Ability(p.handle, *index)
                }
            }
            _ => return None,
        })
    }

    pub(crate) fn unused_action(&self, action: &Action) -> bool {
        self.action_key(action).is_some_and(|key| {
            self.repeats
                .as_ref()
                .is_none_or(|history| !history.contains(&key))
        })
    }

    pub(crate) fn has_end_action_observer(&self) -> bool {
        definition(self.corp.identity.id).is_some_and(|d| {
            d.triggers.iter().any(|trigger| {
                matches!(
                    trigger.on,
                    Event::CorpActionPhaseEnded | Event::RunnerActionPhaseEnded
                )
            })
        })
    }

    pub(crate) fn record_corp_action(&mut self, action: &Action) {
        if self.repeats.is_none() {
            return;
        }
        let Some(key) = self.action_key(action) else {
            return;
        };
        self.different_action = false;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Phase,
        Side::{Corp, Runner},
        corp_extra::orders::Choice,
        id,
        test_support::{restore, table},
        view::view,
    };
    use trace7_cards::Central;

    fn game(identity: &str) -> Game {
        let mut g = table();
        g.corp.identity.id = id(identity).unwrap();
        g.side = Corp;
        g.active = Corp;
        g.corp.clicks = 3;
        g.repeats = Some(Vec::new());
        g
    }

    fn next(g: &mut Game) {
        while g.phase != Phase::Action {
            g.apply(Action::Continue).unwrap();
        }
    }

    #[test]
    fn the_same_mining_action_refunds_a_click_even_when_its_displayed_balance_changes() {
        use crate::test_support::install;
        let mut g = game("the_syndicate_profit_over_principle");
        install(&mut g, "wage_workers");
        let uid = install(&mut g, "regolith_mining_license");
        g.piece_mut(uid).unwrap().credits = 15;
        for n in 1..=3 {
            next(&mut g);
            g.apply(Action::Ability { uid, index: 0 }).unwrap();
            assert_eq!(g.action_count(), n);
            g = restore(&g);
        }
        assert_eq!(g.piece(uid).unwrap().credits, 6);
        assert_eq!(g.corp.clicks, 1);
    }

    #[test]
    fn fourth_click_only_offers_unused_actions_or_converts_to_income() {
        for installable in [true, false] {
            let mut g = game("mirrormorph_endless_iteration");
            if installable {
                g.corp.hand[1].id = id("palisade").unwrap();
            }
            g.apply(Action::Credit).unwrap();
            next(&mut g);
            g.apply(Action::Draw).unwrap();
            next(&mut g);
            g.apply(Action::Play {
                uid: g.corp.hand[0].uid,
                cost: 5,
            })
            .unwrap();
            let mut g = restore(&g);
            let before = g.corp.credits;
            g.apply(Action::CorpChoice(Choice::Different)).unwrap();
            if installable {
                assert!(g.different_action);
                assert!(!g.actions().is_empty());
                assert!(
                    g.actions()
                        .iter()
                        .all(|a| matches!(a, Action::Install { .. }))
                );
                assert!(g.apply(Action::Credit).is_err());
            } else {
                assert!(!g.different_action);
                assert_eq!((g.corp.credits, g.corp.clicks), (before + 1, 0));
            }
        }
    }

    #[test]
    fn chosen_central_stays_private_and_income_waits_for_the_end_of_the_run() {
        let mut g = game("melies_u_only_the_brightest");
        g.phase = Phase::End;
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        g.apply(Action::CorpChoice(Choice::Server(Central::Hq)))
            .unwrap();
        let mut g = restore(&g);
        next(&mut g);
        assert_eq!(view(&g, Corp, &[])["choices"][0]["server"], "hq");
        assert!(view(&g, Runner, &[])["choices"].is_null());
        let before = g.corp.credits;
        g.apply(Action::Credit).unwrap();
        assert_eq!(g.corp.credits, before);
        next(&mut g);
        g.apply(Action::Run("hq".into())).unwrap();
        while g.phase != Phase::Choice {
            g.apply(Action::Continue).unwrap();
        }
        let g = restore(&g);
        assert_eq!(g.corp.identity.face, 1);
        assert_eq!(g.corp.credits, before);
        assert!(g.secret_server.is_none());
        let waiting = view(&g, Runner, &[]);
        assert!(waiting["focus"].is_null());
        assert!(waiting["promptMessage"].is_null());
    }
}
