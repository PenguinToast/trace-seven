//! Each interrupt belongs to one attempt. A stopped attempt stays on top
//! until all of its guards have unwound, even if a parent is still eligible.
use super::*;
use crate::{effects::Task, installation::CardVersion};
use trace7_cards::selection::Prediction::ReturnMatch;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Installations {
    target: CardVersion,
    guards: Vec<(Uid, CardVersion)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExposureAttempt {
    target: Uid,
    prevented: bool,
    follow: Exposure,
    // The original save contained only the three fields above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    installations: Option<Installations>,
}

impl ExposureAttempt {
    fn current(&self, g: &Game) -> Option<Uid> {
        if self.prevented {
            return None;
        }
        let p = g.piece(self.target)?;
        if self
            .installations
            .as_ref()
            .is_some_and(|i| i.target != p.version())
        {
            return None;
        }
        g.can_expose(p).then_some(self.target)
    }

    pub(crate) fn resolve(self, g: &mut Game) -> Result<()> {
        if let Some(target) = self.current(g) {
            g.complete_exposure(target, self.follow)?;
        }
        Ok(())
    }
}

impl Game {
    pub fn can_expose(&self, target: &Piece) -> bool {
        target.id.card().side == Side::Corp
            && !target.rezzed
            && !target.faceup
            && self.installed().any(|p| p.uid == target.uid)
            && !self
                .local_modifiers(target, target.id.card().kind == Kind::Ice)
                .any(|m| matches!(m, Modifier::NoExposeHere))
    }

    /// Keep the installed physical copy facedown and record the Runner's
    /// knowledge. Subsequent installs reset that memory through detach.
    pub fn expose(&mut self, uid: Uid) -> Result<()> {
        self.attempt_exposure(uid, Exposure::None)
    }

    pub(crate) fn attempt_exposure(&mut self, uid: Uid, follow: Exposure) -> Result<()> {
        let Some(target) = self.piece(uid).filter(|p| self.can_expose(p)) else {
            return Ok(());
        };
        let installations = self.exposure_installations(target);
        if installations.guards.is_empty() {
            return self.complete_exposure(uid, follow);
        }
        let guards = installations.guards.iter().map(|&(uid, _)| uid).collect();
        self.queue
            .push(Task::CompleteExposure(Box::new(ExposureAttempt {
                target: uid,
                prevented: false,
                follow,
                installations: Some(installations),
            })));
        self.queue_guards(guards)
    }

    fn exposure_installations(&self, target: &Piece) -> Installations {
        let guards: Vec<_> = self
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| {
                !self.suppressed(p.uid)
                    && definition(p.id).is_some_and(|d| {
                        d.modifiers
                            .iter()
                            .any(|m| matches!(m, trace7_cards::Modifier::PreventExposure(_)))
                    })
            })
            .map(|p| (p.uid, p.version()))
            .collect();
        Installations {
            target: target.version(),
            guards,
        }
    }

    pub fn has_bound_exposure(&self) -> bool {
        self.queue.iter().any(|task| {
            matches!(task, Task::CompleteExposure(attempt) if attempt.installations.is_some())
        })
    }

    pub(crate) fn bind_exposures(&mut self) {
        for index in 0..self.queue.len() {
            // Older pauses after a successful reveal queued just the ice UID.
            // Bind it in place so the reaction above it keeps its own caller.
            if let Some(Task::Apply {
                owner: Runner,
                source,
                effect: effect @ Effect::Predict(ReturnMatch(uid, _)),
                ..
            }) = self.queue.get(index)
            {
                if let (Some(source), Some(target)) = (self.piece(*source), self.piece(*uid)) {
                    let bound = Task::InstalledEffect {
                        source: source.into(),
                        target: target.into(),
                        owner: run::RunOwner::current(self).unwrap_or_default(),
                        effect: *effect,
                    };
                    if let Some(task) = self.queue.get_mut(index) {
                        *task = bound;
                    }
                }
                continue;
            }
            let Some(Task::CompleteExposure(attempt)) = self.queue.get(index) else {
                continue;
            };
            if attempt.prevented || attempt.installations.is_some() {
                continue;
            }
            let captured = self
                .piece(attempt.target)
                .map(|p| self.exposure_installations(p));
            if let Some(Task::CompleteExposure(attempt)) = self.queue.get_mut(index) {
                attempt.prevented = captured.is_none();
                attempt.installations = captured;
            }
        }
    }

    fn pending_exposure(&self) -> Option<(usize, &ExposureAttempt)> {
        self.queue
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, task)| match task {
                Task::CompleteExposure(attempt) => Some((i, attempt.as_ref())),
                _ => None,
            })
    }

    pub fn exposure_target(&self) -> Option<Uid> {
        self.pending_exposure()?.1.current(self)
    }

    pub(crate) fn exposure_guard(&self, source: Uid) -> Option<usize> {
        let (index, attempt) = self.pending_exposure()?;
        attempt.current(self)?;
        let guard = self
            .installed()
            .find(|p| p.uid == source && !self.suppressed(source))?;
        attempt
            .installations
            .as_ref()?
            .guards
            .contains(&(source, guard.version()))
            .then_some(index)
    }

    pub(crate) fn prevent_exposure(&mut self, source: Uid, cost: i16, paid: i16) -> Result<()> {
        let index = self.exposure_guard(source).ok_or("Exposure has ended")?;
        let Some(Task::CompleteExposure(attempt)) = self.queue.get_mut(index) else {
            return Err(INVALID.into());
        };
        attempt.prevented = true;
        if paid == 0 {
            self.trash_by(Side::Corp, source)
        } else {
            self.pay(Side::Corp, cost)
        }
    }

    fn complete_exposure(&mut self, uid: Uid, follow: Exposure) -> Result<()> {
        match follow {
            Exposure::None => (),
            Exposure::Reward(source, reward) => {
                self.effects(Runner, source, &[Effect::Gain(reward)])?
            }
            Exposure::Return(source, class) => self.queue_on_installation(source, uid, |ice| {
                Effect::Predict(ReturnMatch(ice, class))
            })?,
            Exposure::Trigger(source) => self.trigger_on(source, Event::OwnExposure, Some(uid))?,
        }
        let p = self.piece_mut(uid).ok_or(INVALID)?;
        p.remember_installation();
        let print = p.id;
        self.reveal_one(Runner, print, Some(crate::Location::Installed(None)));
        self.trigger(uid, Event::Exposed)?;
        notify_on(self, Event::Exposed, Some(uid))?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Exposure {
    None,
    Reward(Uid, i16),
    Return(Uid, trace7_cards::Class),
    Trigger(Uid),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        corp_extra::orders::Choice::Amount,
        test_support::{install, restore, table},
    };

    fn target(g: &mut Game, print: &str) -> Uid {
        let uid = install(g, print);
        g.piece_mut(uid).unwrap().rezzed = false;
        uid
    }

    #[test]
    fn prevented_child_finishes_its_guards_before_returning_to_parent() {
        for reopen in [false, true] {
            let mut g = table();
            let outer = target(&mut g, "ice_wall");
            let inner = target(&mut g, "enigma");
            let first = install(&mut g, "zaibatsu_loyalty");
            let second = install(&mut g, "zaibatsu_loyalty");
            let corp = g.corp.credits;
            let runner = g.runner.credits;
            let source = g.runner.identity.uid;
            g.attempt_exposure(outer, Exposure::Reward(source, 2))
                .unwrap();
            g.attempt_exposure(inner, Exposure::Reward(source, 3))
                .unwrap();
            g.settle().unwrap();
            for uid in [inner, outer] {
                if reopen {
                    g = restore(&g);
                }
                assert_eq!(g.exposure_target(), Some(uid));
                assert_eq!(g.prompt.unwrap().source, first);
                assert!(g.actions().contains(&Action::Answer(false)));
                g.apply(Action::CorpChoice(Amount(1))).unwrap();
            }
            assert!(g.prompt.is_none());
            assert_eq!(g.exposure_target(), None);
            assert_eq!((g.corp.credits, g.runner.credits), (corp - 2, runner));
            assert!(g.piece(second).unwrap().rezzed);
            for uid in [inner, outer] {
                assert!(!g.piece(uid).unwrap().runner_seen);
            }
        }
    }

    #[test]
    fn changing_installations_expires_only_the_affected_exposure_part() {
        for replace_target in [false, true] {
            let mut g = table();
            let card = target(&mut g, "ice_wall");
            install(&mut g, "zaibatsu_loyalty");
            install(&mut g, "zaibatsu_loyalty");
            let runner = g.runner.credits;
            g.attempt_exposure(card, Exposure::Reward(g.runner.identity.uid, 2))
                .unwrap();
            if !replace_target {
                g.settle().unwrap();
            }
            let mut g = restore(&g);
            // Model the same copy leaving and returning during an interrupt.
            let mut piece = if replace_target {
                g.server_mut("hq").unwrap().ice.pop().unwrap()
            } else {
                g.server_mut("hq").unwrap().root.pop().unwrap()
            };
            g.rotate(&mut piece);
            let server = g.server_mut("hq").unwrap();
            if replace_target {
                server.ice.push(piece);
            } else {
                server.root.push(piece);
            }
            if replace_target {
                assert_eq!(g.exposure_target(), None);
                g.settle().unwrap();
            } else {
                g.apply(Action::Answer(false)).unwrap();
            }
            assert!(g.prompt.is_none());
            assert_eq!(g.piece(card).unwrap().runner_seen, !replace_target);
            assert_eq!(
                g.runner.credits,
                runner + if replace_target { 0 } else { 2 }
            );
        }
    }

    #[test]
    fn a_correct_prediction_can_only_return_the_installation_that_was_exposed() {
        let mut g = table();
        let ice = target(&mut g, "ice_wall");
        let source = install(&mut g, "wari");
        let program = g.take(source).unwrap();
        g.runner.discard.push(program);
        let class = trace7_cards::Class::Barrier;
        g.attempt_exposure(ice, Exposure::Return(source, class))
            .unwrap();
        assert!(g.piece(ice).unwrap().runner_seen);

        // A previous writer could pause during an exposure reaction with
        // only the original prediction queued underneath it.
        let mut legacy = g.clone();
        let task = legacy
            .queue
            .iter_mut()
            .find(|t| matches!(t, Task::InstalledEffect { .. }))
            .unwrap();
        *task = Task::Apply {
            owner: Runner,
            source,
            subject: None,
            event: None,
            sibling: None,
            effect: Effect::Predict(ReturnMatch(ice, class)),
        };
        for (revealed, reopen) in [(restore(&legacy), true), (g.clone(), true), (g, false)] {
            for replaced in [false, true] {
                let mut branch = revealed.clone();
                if replaced {
                    let mut card = branch.take(ice).unwrap();
                    branch.begin_corp_installation(&mut card);
                    branch.server_mut("hq").unwrap().ice.push(card);
                }
                if reopen {
                    branch = restore(&branch);
                }
                branch.settle().unwrap();
                assert_eq!(branch.corp.hand.iter().any(|p| p.uid == ice), !replaced);
                assert_eq!(branch.installed().any(|p| p.uid == ice), replaced);
                assert!(branch.runner.discard.iter().any(|p| p.uid == source));
            }
        }
    }

    #[test]
    fn legacy_exposure_binds_on_load_and_can_still_be_declined() {
        let mut g = table();
        let card = target(&mut g, "ice_wall");
        install(&mut g, "zaibatsu_loyalty");
        g.expose(card).unwrap();
        g.settle().unwrap();
        assert!(g.has_bound_exposure());
        let (index, _) = g.pending_exposure().unwrap();
        let old = serde_json::json!({"CompleteExposure": {
            "target":card,"prevented":false,"follow":"None"
        }});
        let expected = g.actions();
        *g.queue.get_mut(index).unwrap() = serde_json::from_value(old.clone()).unwrap();
        assert!(!g.has_bound_exposure());
        assert_eq!(
            serde_json::to_value(g.queue.get(index).unwrap()).unwrap(),
            old
        );
        let mut legacy: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
        legacy
            .bind("production-rules", [&g.formats[0], &g.formats[1]])
            .unwrap();
        let g = legacy;
        assert_eq!(g.actions(), expected);
        assert!(g.has_bound_exposure());
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert!(g.piece(card).unwrap().runner_seen);
        assert!(!g.has_bound_exposure());
        assert!(g.prompt.is_none());
    }
}
