//! A shortcut binds one exact offered destination to its physical source.
//! A valid first action may still open a payment or reaction. Only an
//! immediately matching second question may be answered without a pause.
use crate::{
    Action, Game, Piece, Side, Uid, definition,
    runner::{Choice, Pending},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClickTarget {
    Run(String),
    Host(String),
    Rig(String),
}

pub struct BoundTarget<'a> {
    target: &'a ClickTarget,
    source: Uid,
    handle: u64,
    turn: u32,
    window: Option<crate::run::RunOwner>,
}

impl ClickTarget {
    /// Call on an executable action from this seat's menu. All client-sent
    /// targets except server names are the same opaque handles as the view.
    pub fn bind(&self, g: &Game, action: &Action) -> Option<BoundTarget<'_>> {
        if g.side != Side::Runner {
            return None;
        }
        let source = match (self, action) {
            (Self::Run(server), Action::Play { uid, .. } | Action::Ability { uid, .. })
                if g.offered_servers(action)?.contains(&server.as_str()) =>
            {
                *uid
            }
            (
                Self::Host(_) | Self::Rig(_),
                Action::Install {
                    uid, server: None, ..
                },
            ) => {
                let placement = g.rig_placement(g.piece(*uid)?, true);
                let eligible = match self {
                    Self::Host(ice) => placement.ice_hosts?.iter().any(|&id| g.uid(id) == *ice),
                    Self::Rig(host) => placement
                        .rig_hosts
                        .iter()
                        .any(|&(id, _)| g.uid(id) == *host),
                    Self::Run(_) => unreachable!(),
                };
                if !eligible {
                    return None;
                }
                *uid
            }
            _ => return None,
        };
        Some(BoundTarget {
            source,
            handle: g.piece(source)?.handle,
            turn: g.serial,
            window: crate::run::RunOwner::last_opened(g),
            target: self,
        })
    }
}

impl BoundTarget<'_> {
    pub fn follow(&self, g: &Game, menu: &[Action]) -> Option<usize> {
        // A run can begin and end before control comes back to the same
        // source. The turn's visits survive that boundary even with no log.
        if g.side != Side::Runner
            || g.run.is_some()
            || g.is_finished()
            || g.serial != self.turn
            || crate::run::RunOwner::last_opened(g) != self.window
        {
            return None;
        }
        let p = match (self.target, g.runner_pending.as_ref()?) {
            (ClickTarget::Run(_), Pending::Route { source, .. }) if g.route_is_direct() => {
                g.route_focus(*source).filter(|p| p.faceup)?
            }
            (ClickTarget::Host(_) | ClickTarget::Rig(_), Pending::Host { incoming }) => incoming,
            _ => return None,
        };
        if (p.uid, p.handle) != (self.source, self.handle) {
            return None;
        }
        let mut matches =
            menu.iter()
                .enumerate()
                .filter(|(_, action)| match (self.target, *action) {
                    (ClickTarget::Run(server), Action::Runner(Choice::Run(name))) => server == name,
                    (ClickTarget::Rig(host), Action::Runner(Choice::Host(uid))) => g
                        .piece(*uid)
                        .is_some_and(|p| p.id.card().side == Side::Runner && g.handle(p) == *host),
                    (ClickTarget::Host(ice), Action::Runner(Choice::Host(uid))) => g
                        .piece(*uid)
                        .is_some_and(|p| p.id.card().side == Side::Corp && g.handle(p) == *ice),
                    _ => false,
                });
        let (index, _) = matches.next()?;
        matches.next().is_none().then_some(index)
    }
}

impl Game {
    /// An activation paid by trashing its source has no focus until the
    /// selected server becomes a live run with a public source.
    pub fn route_focus(&self, source: Uid) -> Option<&Piece> {
        self.piece(source)
            .filter(|_| !self.runner.discard.iter().any(|p| p.uid == source))
    }

    pub fn route_is_direct(&self) -> bool {
        !matches!(self.runner_pending, Some(Pending::Route { source, .. })
            if self.piece(source).and_then(|p| definition(p.id))
                .is_some_and(|d| d.run_notes.server_menu))
    }
}
