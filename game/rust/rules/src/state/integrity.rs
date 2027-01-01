//! Independent checks at decision boundaries, including cold restores.
//! A successful replay may repeat an invalid transition exactly.
use super::{Game, Kind, Piece, Place, Side, Uid};
use crate::effects::Task;
use std::collections::HashSet;

#[cfg(test)]
mod tests {
    use crate::id;
    use crate::{effects::Task, test_support::table};

    #[test]
    fn an_attachment_needs_a_live_host_even_when_the_physical_card_still_exists() {
        let mut g = table();
        let mut ice = g.corp.deck.pop().unwrap();
        ice.id = id("ice_wall").unwrap();
        let mut program = g.runner.deck.pop().unwrap();
        program.id = id("parasite").unwrap();
        program.host = Some(ice.uid);
        g.servers[0].ice.push(ice);
        g.rig.push(program);
        let before = g.checked_inventory(&g);
        let mut invalid = g.clone();
        invalid
            .corp
            .discard
            .push(invalid.servers[0].ice.pop().unwrap());
        assert!(std::panic::catch_unwind(|| invalid.checked_inventory(&g)).is_err());
        assert_eq!(g.checked_inventory(&g), before);
    }

    #[test]
    fn suspended_batches_own_their_copies_until_release_and_only_their_own() {
        let g = table();
        let before = g.checked_inventory(&g);
        for kind in 0..4 {
            let mut paused = g.clone();
            let cards = vec![paused.runner.deck.pop().unwrap()];
            let source = paused.runner.identity.uid;
            paused.queue.push(match kind {
                0 => Task::ReturnHeld(cards),
                1 => Task::ShuffleHeld(cards),
                2 => Task::ChooseHeldInstall {
                    source,
                    discount: 1,
                    cards,
                },
                _ => Task::ToGripAfterTrash {
                    source,
                    credits: 1,
                    cards,
                },
            });
            let restored: crate::Game =
                serde_json::from_slice(&serde_json::to_vec(&paused).unwrap()).unwrap();
            assert_eq!(restored.checked_inventory(&g), before);
        }
        let mut released = g.clone();
        let p = released.runner.deck.pop().unwrap();
        let uid = p.uid;
        released.hosted.push(p);
        let mut wrong = released.clone();
        wrong
            .queue
            .push(Task::DiscardUninstalled(vec![wrong.runner.identity.uid]));
        assert!(std::panic::catch_unwind(|| wrong.checked_inventory(&g)).is_err());
        released.queue.push(Task::DiscardUninstalled(vec![uid]));
        assert_eq!(released.checked_inventory(&g), before);
    }
}

impl Game {
    // Set-aside batches own the copies until the continuation runs. Unlike
    // incoming installs they must remain unreachable through Game::piece.
    fn suspended_cards(&self) -> impl Iterator<Item = &Piece> {
        self.queue.iter().flat_map(|task| match task {
            Task::ChooseHeldInstall { cards, .. }
            | Task::ToGripAfterTrash { cards, .. }
            | Task::ReturnHeld(cards)
            | Task::ShuffleHeld(cards) => cards.as_slice(),
            _ => &[],
        })
    }

    fn check_attachments(&self) {
        for p in self.installed().chain(&self.hosted) {
            let Some(host) = p.host else { continue };
            let location = self.place(p.uid).expect("Missing attachment");
            let stored = match location {
                Place::ConditionOn(_) => {
                    assert!(matches!(p.id.card().kind, Kind::Event | Kind::Operation));
                    true
                }
                Place::HeldOn(_) => {
                    assert!(!p.condition, "Inactive condition in storage");
                    true
                }
                Place::InstalledOn(_) => false,
                _ => panic!("Hosted card occupies a direct slot"),
            };
            // A scored agenda can hold cards or conditions. An installed
            // child, however, must end at a live installation. Check each
            // edge, including those below a temporarily departed host.
            if self.resolving_host_loss(host) || (stored && self.score_owner(host).is_some()) {
                continue;
            }
            assert!(
                matches!(
                    self.place(host),
                    Some(Place::Rig | Place::Server(..) | Place::InstalledOn(_))
                ),
                "Host outside play for {:?}",
                p.id
            );
            assert!(
                !self.lineage(host).any(|(uid, _)| uid == p.uid),
                "Host cycle"
            );
        }
        for p in self.hosted.iter().filter(|p| p.host.is_none()) {
            // A paid host can release a private group. The cleanup task
            // owns exactly the uninstalled remainder during this decision.
            assert_eq!(
                self.queue
                    .iter()
                    .filter(|task| matches!(task,
                        Task::DiscardUninstalled(ids) if ids.contains(&p.uid)
                    ))
                    .count(),
                1,
                "Unowned released card"
            );
        }
    }

    /// IDs are owned by zones or a detached card in flight. A synthetic
    /// encounter face and a last-known copy in a receipt own no cards.
    /// Compare IDs, not handles (which deliberately rotate) or printings
    /// (which can change face).
    /// Return the inventory that must survive from this exact parent.
    /// All new copies still participate in zone and uniqueness checks.
    /// Only rule-created copies can start beyond its allocation boundary.
    pub fn checked_inventory(&self, parent: &Game) -> Vec<Uid> {
        let mut copies: Vec<_> = self
            .physical_cards()
            .chain(self.suspended_cards())
            .chain(self.funding.as_ref().and_then(|payment| {
                payment
                    .detached_install()
                    .or_else(|| payment.detached_event())
            }))
            .map(|p| p.uid)
            .collect();
        copies.sort_unstable();
        assert!(
            copies.windows(2).all(|w| w[0] != w[1]),
            "A card occupies two zones"
        );
        assert!(
            self.next_handle >= parent.next_handle,
            "Copy sequence rewound"
        );
        let old = copies.partition_point(|&uid| u64::from(uid) < parent.next_handle);
        let mut replacement = false;
        for &uid in &copies[old..] {
            assert!(u64::from(uid) < self.next_handle, "Unissued physical copy");
            let p = self.piece(uid).unwrap();
            if uid == self.runner.identity.uid {
                assert_eq!(p.id.card().kind, Kind::Identity);
                assert_eq!(p.id.card().side, Side::Runner);
                replacement = true;
                continue;
            }
            let guest = p.id.card().kind == Kind::Identity
                && (self.hosted.iter().any(|q| q.uid == uid)
                    || self.runner.removed.iter().any(|q| q.uid == uid));
            let opening = self.runner_state.opening_extras.contains(&p.id)
                || crate::definition(self.corp.identity.id).and_then(|d| d.starting_upgrade)
                    == Some(p.id.name());
            assert!(
                guest || opening || (p.created && p.id.card().kind == Kind::Event),
                "Unexpected new physical copy: {:?}",
                p.id
            );
        }
        copies.truncate(old);
        if replacement {
            // Rebirth exchanges the identity itself. Both keeping the old
            // one and silently losing any other copy must fail the comparison.
            copies.push(parent.runner.identity.uid);
            copies.sort_unstable();
        }
        let mut names = HashSet::new();
        for s in &self.servers {
            assert!(names.insert(&s.id), "Duplicate server");
            for p in &s.ice {
                assert_eq!(
                    p.id.card().kind,
                    Kind::Ice,
                    "Non-ice in protective position"
                );
                assert!(p.host.is_none(), "Hosted ice cannot protect a server");
            }
            for p in &s.root {
                if p.host.is_none() {
                    assert_ne!(p.id.card().kind, Kind::Ice, "Ice in a root");
                } else if let Some(home) = self.hosted_site(p.uid).expect("Lost installation host")
                {
                    assert_eq!(home.id, s.id, "A hosted installation stayed behind");
                }
            }
        }
        self.check_attachments();
        assert!(self.rig.iter().all(|p| p.id.card().side == Side::Runner));
        assert!(
            self.this_turn.successful.len() <= self.this_turn.ran.len(),
            "More successful runs than attempts"
        );
        copies
    }
}
