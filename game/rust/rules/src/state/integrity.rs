//! Independent checks at decision boundaries, including cold restores.
//! A successful replay may repeat an invalid transition exactly.
use super::{Game, Kind, Side, Uid};
use std::collections::HashSet;

impl Game {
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
        for p in self.installed().chain(&self.hosted) {
            let mut child = p;
            for _ in 0..copies.len() {
                let Some(host) = child.host else { break };
                child = self.piece(host).expect("Missing host");
            }
            assert!(child.host.is_none(), "Host cycle");
        }
        for p in &self.hosted {
            assert!(p.host.is_some(), "Storage without a host");
        }
        assert!(self.rig.iter().all(|p| p.id.card().side == Side::Runner));
        assert!(
            self.this_turn.successful.len() <= self.this_turn.ran.len(),
            "More successful runs than attempts"
        );
        copies
    }
}
