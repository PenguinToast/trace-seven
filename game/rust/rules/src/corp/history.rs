//! Count click actions by printed action or physical ability. Only a
//! registered observer needs this history. Resolve the event after the
//! action finishes, so installation and rez reactions can change observers.
use crate::{Action, Event, Game, definition, effects::Task};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum Repeat<H = u64> {
    Credit,
    Draw,
    Install,
    Play,
    Advance,
    Trash,
    Purge,
    Expend,
    Ability(H, usize),
    Archive(H),
    Run,
    RemoveTag,
    Resource,
    /// Counts supplied without the individual printed actions. These can
    /// qualify an action-count trigger but never identify a particular copy.
    Unspecified {
        actions: u16,
        distinct: u16,
    },
}

/// A card only sees clicks paid while it is active, so these totals can't
/// be inferred from all actions taken this turn. Installations are distinct.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Spend<H = u64> {
    observer: H,
    action: Repeat<H>,
    clicks: u8,
}

impl<H> Repeat<H> {
    /// Bind the stable action to a different physical inventory. A name
    /// or ability index alone cannot identify a repeated action.
    pub(crate) fn rebind<T>(&self, bind: impl Fn(&H) -> Option<T>) -> Option<Repeat<T>> {
        Some(match *self {
            Self::Ability(ref card, id) => Repeat::Ability(bind(card)?, id),
            Self::Archive(ref card) => Repeat::Archive(bind(card)?),
            Self::Credit => Repeat::Credit,
            Self::Draw => Repeat::Draw,
            Self::Install => Repeat::Install,
            Self::Play => Repeat::Play,
            Self::Advance => Repeat::Advance,
            Self::Trash => Repeat::Trash,
            Self::Purge => Repeat::Purge,
            Self::Expend => Repeat::Expend,
            Self::Run => Repeat::Run,
            Self::RemoveTag => Repeat::RemoveTag,
            Self::Resource => Repeat::Resource,
            Self::Unspecified { actions, distinct } => Repeat::Unspecified { actions, distinct },
        })
    }
}

impl<H> Spend<H> {
    pub(crate) fn rebind<T>(&self, bind: impl Fn(&H) -> Option<T>) -> Option<Spend<T>> {
        Some(Spend {
            observer: bind(&self.observer)?,
            action: self.action.rebind(bind)?,
            clicks: self.clicks,
        })
    }
}

impl Game {
    fn action_key(&self, action: &Action) -> Option<Repeat> {
        Some(match action {
            Action::Credit => Repeat::Credit,
            Action::Draw => Repeat::Draw,
            Action::Install { .. } => Repeat::Install,
            Action::Play { uid, .. } => self
                .corp
                .discard
                .iter()
                .find(|p| p.uid == *uid)
                .map_or(Repeat::Play, |p| Repeat::Archive(p.handle)),
            Action::Advance(_) => Repeat::Advance,
            Action::Run(_) => Repeat::Run,
            Action::RemoveTag => Repeat::RemoveTag,
            Action::Trash { .. } => Repeat::Trash,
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

    /// The same physical copy and stable ability ID used to filter a
    /// restricted click also identify the private reason for its absence.
    pub fn repeated_action_source(&self, action: &Action) -> Option<crate::Source> {
        self.this_turn
            .distinct_action_from
            .filter(|_| !self.unused_action(action))
    }

    pub(crate) fn unused_action(&self, action: &Action) -> bool {
        self.action_key(action).is_some_and(|key| {
            self.this_turn
                .repeats
                .as_ref()
                .is_none_or(|history| !history.contains(&key))
        })
    }

    /// Preselecting discards is safe only if nothing can change the hand
    /// between EndTurn and the discard step. Query the same active sources
    /// that will receive this seat's phase-end notifications.
    pub(crate) fn has_end_action_observer(&self) -> bool {
        let event = self.action_end_event();
        if self.matches_trigger(&self.corp.identity, event) {
            return true;
        }
        match self.active {
            crate::Side::Corp => {
                self.rezzed_root_observers(event).next().is_some()
                    || self
                        .scored_observers(Event::ScoredActionPhaseEnded, true)
                        .next()
                        .is_some()
            }
            crate::Side::Runner => crate::runner::active(self)
                .any(|p| crate::runner::Trigger::new(self, p, event, None).is_some()),
        }
    }

    pub(crate) fn action_end_event(&self) -> Event {
        match self.active {
            crate::Side::Corp => Event::CorpActionPhaseEnded,
            crate::Side::Runner => Event::RunnerActionPhaseEnded,
        }
    }

    pub(crate) fn record_click_action(&mut self, action: &Action) -> crate::Result<()> {
        if self.this_turn.repeats.is_none() {
            return Ok(());
        }
        let Some(key) = self.action_key(action) else {
            return Ok(());
        };
        self.this_turn.distinct_action_from = None;
        if let Some(history) = &mut self.this_turn.repeats {
            history.push(key);
        }
        if self.side == crate::Side::Corp {
            self.queue.push(Task::CorpAction);
            self.refund_repeated_clicks(key, action)?;
        }
        Ok(())
    }

    fn already_refunded(&self, observer: u64, threshold: u8) -> bool {
        self.this_turn
            .repeat_spend
            .iter()
            .any(|s| s.observer == observer && s.clicks >= threshold)
    }

    /// How many further single-click actions this particular copy needs.
    /// Never credit clicks spent before it was rezzed. A spent once-per-turn
    /// refund cannot be earned again by switching the type of action.
    pub(crate) fn refund_window(
        &self,
        observer: u64,
        refund: trace7_cards::economy::Refund,
    ) -> Option<crate::observation::RefundWindow> {
        use trace7_cards::economy::RepeatBasis::*;
        let history = self.this_turn.repeats.as_ref()?;
        if refund.basis == ClicksWhileActive && self.already_refunded(observer, refund.threshold) {
            return None;
        }
        let remaining = |action| {
            let progress = match refund.basis {
                ActionsThisTurn => history.iter().filter(|k| **k == action).count(),
                ClicksWhileActive => self
                    .this_turn
                    .repeat_spend
                    .iter()
                    .find(|spend| spend.observer == observer && spend.action == action)
                    .map_or(0, |spend| usize::from(spend.clicks)),
            };
            usize::from(refund.threshold).saturating_sub(progress) as u8
        };
        Some(crate::observation::RefundWindow {
            advance: remaining(Repeat::Advance),
            install: remaining(Repeat::Install),
        })
    }

    /// Check the committed action price before playing its instructions.
    /// A granted play can spend the refund immediately. This does not count
    /// additional clicks as distinct actions for post-action observers.
    fn refund_repeated_clicks(&mut self, key: Repeat, action: &Action) -> crate::Result<()> {
        use trace7_cards::economy::RepeatBasis;
        let observers: Vec<_> = self
            .corp_sources()
            .filter_map(|p| {
                let refund = definition(self.ability_print(p))?.repeat_refund()?;
                (refund.basis == RepeatBasis::ClicksWhileActive).then_some((
                    p.uid,
                    p.handle,
                    refund.threshold,
                    refund.clicks,
                ))
            })
            .collect();
        if observers.is_empty() {
            return Ok(());
        }
        let price = self.action_terms(action).clicks.unwrap_or(1);
        for (uid, observer, threshold, refund) in observers {
            if self.already_refunded(observer, threshold) {
                continue;
            }
            let spent = if let Some(entry) = self
                .this_turn
                .repeat_spend
                .iter_mut()
                .find(|s| s.observer == observer && s.action == key)
            {
                entry.clicks = entry.clicks.saturating_add(price);
                entry.clicks
            } else {
                self.this_turn.repeat_spend.push(Spend {
                    observer,
                    action: key,
                    clicks: price,
                });
                price
            };
            if spent >= threshold {
                let scope = self.queue.suspend();
                self.start_card(uid);
                let result = self.gain_clicks(crate::Side::Corp, refund);
                self.queue.resume(scope);
                result?;
            }
        }
        Ok(())
    }

    /// Number of prior actions of the same type in this turn. The engine
    /// registers this history only for games with repeated-action observers.
    pub(crate) fn prior_actions(&self, action: &Action) -> usize {
        let Some(history) = self.this_turn.repeats.as_ref() else {
            return 0;
        };
        let Some(key) = self.action_key(action) else {
            return 0;
        };
        history.iter().filter(|k| **k == key).count()
    }

    pub(crate) fn action_count(&self) -> usize {
        let Some(history) = &self.this_turn.repeats else {
            return 0;
        };
        let Some(last) = history.last() else { return 0 };
        history.iter().filter(|key| *key == last).count()
    }

    pub(crate) fn distinct_actions(&self, count: usize) -> bool {
        let Some(history) = &self.this_turn.repeats else {
            return false;
        };
        if history.len() > count {
            return false;
        }
        let mut total = 0;
        for (i, key) in history.iter().enumerate() {
            if let Repeat::Unspecified { actions, distinct } = key {
                if actions != distinct {
                    return false;
                }
                total += usize::from(*actions);
            } else {
                if history[..i].contains(key) {
                    return false;
                }
                total += 1;
            }
        }
        total == count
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
        g.this_turn.repeats = Some(Vec::new());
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
                assert!(g.this_turn.distinct_action_from.is_some());
                assert!(!g.actions().is_empty());
                assert!(
                    g.actions()
                        .iter()
                        .all(|a| matches!(a, Action::Install { .. }))
                );
                assert!(g.apply(Action::Credit).is_err());
            } else {
                assert!(g.this_turn.distinct_action_from.is_none());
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
        g.begin_recording();
        g.apply(Action::Run("hq".into())).unwrap();
        while g.phase != Phase::Choice {
            g.apply(Action::Continue).unwrap();
        }
        let flips: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                crate::Occurrence::IdentityFace { identity, face } => Some((identity.uid, face)),
                _ => None,
            })
            .collect();
        assert_eq!(flips, [(g.corp.identity.uid, 1)]);
        let g = restore(&g);
        assert_eq!(g.corp.identity.face, 1);
        assert_eq!(g.corp.credits, before);
        assert!(g.secret_server.is_none());
        let waiting = view(&g, Runner, &[]);
        assert!(waiting["focus"].is_null());
        assert!(waiting["promptMessage"].is_null());
        let top = g.corp.deck[0].uid;
        assert_eq!(g.announced_pick(&Action::Answer(true)), Some(top));
        assert_eq!(g.announced_pick(&Action::Answer(false)), None);
        let mut decline = restore(&g);
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(decline.corp.deck[0].uid, top);

        let mut accept = restore(&g);
        accept.begin_recording();
        accept.apply(Action::Answer(true)).unwrap();
        assert!(accept.corp.discard.iter().any(|p| p.uid == top));
        assert!(accept.actions().contains(&Action::Select(top)));
        let mut recover = restore(&accept);
        recover.apply(Action::Select(top)).unwrap();
        assert!(recover.corp.hand.iter().any(|p| p.uid == top));
        assert_eq!(recover.corp.deck.len() + 1, g.corp.deck.len());
    }
}
