//! The install owns its promised consequence until placement. Only a
//! successful installation can start a lease or receive a later instruction.
use super::super::After;
use crate::{Game, InstallationId, Result, Uid, effects::Task, run::RunOwner};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::runner) enum FollowUp {
    Charge(Uid),
    Attach(Uid),
    TrashAtRunEnd { source: Uid, attack: RunOwner },
    MarkForRun(RunOwner),
    ReturnAfterRun(Uid),
    ReturnAtTurnEnd(Uid),
    RemoveAtTurnEnd,
}

impl FollowUp {
    // Reader rollout only. Keep the old pre-positioned instruction for a
    // peer without placement support. An upgraded save stays upgraded.
    pub(super) fn pending(
        g: &mut Game,
        id: InstallationId,
        follow: Option<Self>,
    ) -> Result<Option<Self>> {
        if g.runner_state.installation_ids {
            return Ok(follow);
        }
        if let Some(follow) = follow {
            follow.placed(g, id)?;
        }
        Ok(None)
    }

    pub(super) fn placed(self, g: &mut Game, target: InstallationId) -> Result<()> {
        // Put the follow-up below the install reactions. The lifetime
        // lists must already be active during those reactions.
        let next = match self {
            Self::Charge(source) => After::ChargeInstalled { source, target },
            Self::Attach(source) => After::AttachInstalled { source, target },
            Self::TrashAtRunEnd { source, attack } => After::ExpireProgram {
                source,
                target,
                attack: g.runner_state.installation_ids.then_some(attack),
            },
            Self::MarkForRun(owner) => {
                if let Some(run) = g.active_run_mut().filter(|r| r.owner == owner) {
                    run.marked_programs.push(target.uid);
                }
                return Ok(());
            }
            Self::ReturnAfterRun(source) | Self::ReturnAtTurnEnd(source) => {
                g.runner_state.return_programs.push((source, target.uid));
                if matches!(self, Self::ReturnAtTurnEnd(_)) {
                    g.delay_effect(source, Some(target.uid))?;
                }
                return Ok(());
            }
            Self::RemoveAtTurnEnd => {
                g.runner_state.expiring_installs.push(target.uid);
                return Ok(());
            }
        };
        g.queue.push(Task::RunnerAfter(next));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action, Location,
        Side::Runner,
        id,
        runner::{Pending, install::Suspended},
        test_support::{restore, table},
    };

    #[test]
    fn only_successful_placement_starts_a_temporary_installation() {
        let mut g = table();
        g.runner_state.installation_ids = true;
        g.runner.hand[0].id = id("cleaver").unwrap();
        let uid = g.runner.hand[0].uid;
        // This is the shape a detached, unpaid choice will have on upgrade.
        g.runner_state.installation = serde_json::from_value(serde_json::json!({
            "install_copy":uid, "install_from":"Hand", "install_follow_up":"RemoveAtTurnEnd"
        }))
        .unwrap();
        let paused = Suspended::take(&mut g.runner_state);
        let saved = serde_json::to_vec(&paused).unwrap();
        let resumed: Suspended = serde_json::from_slice(&saved).unwrap();
        resumed.resume(&mut g.runner_state).unwrap();
        let mut cancelled = restore(&g);
        cancelled.runner_state.cancel_install();
        for (mut branch, expires) in [(g, true), (cancelled, false)] {
            assert!(branch.runner_state.expiring_installs.is_empty());
            let card = branch.take(uid).unwrap();
            super::super::commit_install(&mut branch, card, 2, 0).unwrap();
            let live = restore(&branch);
            assert_eq!(live.runner.credits, 10);
            assert!(live.rig.iter().any(|p| p.uid == uid));
            assert_eq!(live.runner_state.expiring_installs.contains(&uid), expires);
        }
    }

    #[test]
    fn queued_and_offered_charges_keep_the_placed_copy_across_a_save() {
        let mut g = table();
        g.runner_state.installation_ids = true;
        let source = g.runner.identity.uid;
        let mut incoming = g.runner.hand.remove(0);
        incoming.id = id("hyperbaric").unwrap();
        let uid = incoming.uid;
        // Exercise the post-debit reader independently of selection. The
        // paid continuation owes placement and the charge, no second debit.
        let paid = super::super::PaidInstall {
            incoming,
            fee: 3,
            power: 0,
            from: Location::Hand,
            sponsor: None,
            follow_up: Some(FollowUp::Charge(source)),
            intrinsic: 0,
            grant: 0,
            discounts: vec![],
        };
        g.queue.push(Task::PaidRunnerInstall(Box::new(paid)));
        let credits = g.runner.credits;
        let mut g = restore(&g);
        g.settle().unwrap();
        assert!(matches!(
            g.runner_pending,
            Some(Pending::ChargeInstalled { .. })
        ));
        for yes in [true, false] {
            let mut branch = restore(&g);
            branch
                .apply(Action::Runner(crate::runner::Choice::Confirm(yes)))
                .unwrap();
            assert_eq!(branch.piece(uid).unwrap().power, 1 + i16::from(yes));
            assert_eq!(branch.runner.credits, credits);
            assert!(branch.runner_pending.is_none());
            assert_eq!(branch.side, Runner);
        }
    }

    #[test]
    fn a_reaction_can_retire_the_installation_before_any_follow_up() {
        use crate::test_support::install;
        let mut g = table();
        g.runner_state.installation_ids = true;
        let uid = install(&mut g, "hyperbaric");
        g.piece_mut(uid).unwrap().power = 1;
        g.apply(Action::Run("hq".into())).unwrap();
        let attack = g.active_run().unwrap().owner;
        let mut event = g.runner.hand.remove(0);
        event.faceup = true;
        let source = event.uid;
        g.runner.resolving.push(event);
        let target = g.piece(uid).unwrap().installation_id();
        for follow in [
            FollowUp::Charge(source),
            FollowUp::Attach(source),
            FollowUp::TrashAtRunEnd { source, attack },
        ] {
            let mut offered = g.clone();
            follow.placed(&mut offered, target).unwrap();
            for changed in [false, true] {
                let mut branch = restore(&offered);
                if changed {
                    let card = branch.take(uid).unwrap();
                    branch.rig.push(card);
                    branch = restore(&branch);
                }
                let Task::RunnerAfter(next) = branch.queue.pop().unwrap() else {
                    panic!()
                };
                crate::runner::after(&mut branch, next).unwrap();
                assert_eq!(
                    branch.runner_pending.is_some(),
                    !changed && matches!(follow, FollowUp::Charge(_))
                );
                assert_eq!(
                    branch
                        .hosted
                        .iter()
                        .any(|p| p.uid == source && p.host == Some(uid)),
                    !changed && matches!(follow, FollowUp::Attach(_))
                );
                assert_eq!(
                    branch
                        .active_run()
                        .unwrap()
                        .deferred_programs(&branch)
                        .any(|(_, p)| p.uid == uid),
                    !changed && matches!(follow, FollowUp::TrashAtRunEnd { .. })
                );
            }
        }
        let next = g.open_attack().unwrap();
        g.run.as_mut().unwrap().owner = next;
        crate::runner::after(
            &mut g,
            After::ExpireProgram {
                source,
                target,
                attack: Some(attack),
            },
        )
        .unwrap();
        assert_eq!(g.active_run().unwrap().deferred_programs(&g).count(), 0);
    }
}
