//! One coordinate vocabulary for both directions. This adapter has only
//! the actor's observations. Never look in the rules state for another face.
use super::{Card, Face, Menu, Observation, Print, Side};
use trace7_live::manual::puzzle::address::{Row, Slots};

#[derive(Clone, Copy)]
struct Node<'a> {
    face: Face<'a>,
    installed: &'a [Card],
    held: &'a [Card],
    holding: bool,
}

struct Seat<'a>(&'a Observation);
impl<'a> Slots for Seat<'a> {
    type Card = Node<'a>;

    fn servers(&self) -> impl Iterator<Item = &str> {
        self.0.servers.iter().map(|s| s.id.as_str())
    }

    fn at(&self, row: Row<'_, Self::Card>, i: usize) -> Option<Self::Card> {
        use Row::*;
        let v = self.0;
        let player = |s| if s == Side::Corp { &v.corp } else { &v.runner };
        let server = |id: &str| v.servers.iter().find(|s| s.id == id);
        let mut holding = false;
        let card = match row {
            Identity(s) if i == 0 => {
                let p = player(s);
                return Some(Node {
                    face: Face {
                        uid: &p.identity_handle,
                        print: p.identity,
                    },
                    installed: &[],
                    held: &p.identity_held,
                    holding: false,
                });
            }
            Hand(s) if s == v.side => v.hand.get(i)?,
            Discard(s) => player(s).discard.get(i)?,
            Scored(s) => player(s).scored.get(i)?,
            Other(s) => player(s).other.get(i)?,
            Rig => v.rig.get(i)?,
            Root(site) => server(site)?.root.get(i)?,
            Ice(site) => server(site)?.ice.get(i)?,
            Encounter if i == 0 => v.run.as_ref().filter(|r| r.temporary)?.ice.as_ref()?,
            Children(p) => {
                // Installed positions keep their indices. A stored program
                // can be selected separately, without becoming installed.
                if let Some(child) = p.installed.get(i) {
                    child
                } else {
                    holding = true;
                    p.held.get(i - p.installed.len())?
                }
            }
            Deck(_) | Hand(_) | Encounter | Identity(_) => return None,
        };
        Some(Node {
            face: card.into(),
            installed: &card.hosted,
            held: &card.held,
            holding,
        })
    }
}

impl Menu<'_> {
    pub(in super::super) fn location(&self, path: &str) -> Option<Face<'_>> {
        Some(Seat(&self.seat).resolve(path)?.face)
    }

    pub(in super::super) fn slot_of(&self, uid: &str) -> Option<String> {
        Seat(&self.seat).address(|node| node.face.uid == uid)
    }

    pub(super) fn recorded_slot(&self, uid: &str) -> Option<String> {
        Seat(&self.seat)
            .address(|node| node.face.uid == uid && (self.write_instructions || !node.holding))
    }

    pub(in super::super) fn visible_print(&self, uid: &str) -> Option<Print> {
        let slot = self.slot_of(uid)?;
        let face = self.location(&slot)?;
        (face.uid == uid).then_some(Print {
            id: face.print?,
            uid: Some(slot),
        })
    }
}

/// Independent inventory of all addressable actor faces, even when no
/// offered move currently references the face. A hidden back occupies a
/// slot without supplying a print. The other seat's hand is never indexed.
#[cfg(test)]
pub(in crate::native::matches) fn check_addresses(
    live: &super::ManualMatch,
    cold: &super::ManualMatch,
) {
    let side = live.trusted_game().side;
    let mut a = Menu::new(live, side).unwrap();
    let mut b = Menu::new(cold, side).unwrap();
    if a.seat.phase == "choice" {
        // Change all answers without changing their owner's address.
        let plan = crate::native::matches::puzzles::Plan::load_scripts(
            &serde_json::json!(side.other()),
            [serde_json::json!({})].iter(),
            0,
        )
        .unwrap();
        a.write_instructions = true;
        b.write_instructions = true;
        b.seat.offers.clear();
        let original = plan.moment(&a, side.other()).unwrap().display();
        let changed = plan.moment(&b, side.other()).unwrap().display();
        assert_eq!(original, changed);
    }
    let check = |uid: &str, print: Option<super::PrintId>| {
        let path = a.slot_of(uid).expect("missing actor coordinate");
        assert_eq!(Some(&path), b.slot_of(uid).as_ref());
        for menu in [&a, &b] {
            let face = menu.location(&path).expect("unreadable actor coordinate");
            assert_eq!((face.uid, face.print), (uid, print), "{path}");
        }
    };
    let v = &a.seat;
    let mut stack = v
        .hand
        .iter()
        .chain(&v.rig)
        .chain(v.servers.iter().flat_map(|s| s.rows()))
        .collect::<Vec<_>>();
    for player in [&v.runner, &v.corp] {
        check(&player.identity_handle, player.identity);
        stack.extend(
            player
                .identity_held
                .iter()
                .chain(&player.scored)
                .chain(&player.other)
                .chain(&player.discard),
        );
    }
    stack.extend(
        v.run
            .as_ref()
            .filter(|r| r.temporary)
            .and_then(|r| r.ice.as_ref()),
    );
    while let Some(p) = stack.pop() {
        check(&p.uid, p.id);
        stack.extend(p.hosted.iter().chain(&p.held));
    }
    for hidden in [
        "rd.1",
        "stack.1",
        if side == Side::Runner {
            "hq.1"
        } else {
            "grip.1"
        },
    ] {
        assert!(a.location(hidden).is_none());
    }
}
