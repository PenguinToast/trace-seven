//! Reverse lookup for portable copy references. Only the actor's visible
//! slots participate. A hidden face never acquires a print during lookup.
use super::{Card, Menu, Print, Side};

fn find(cards: &[Card], uid: &str, path: &str) -> Option<String> {
    cards.iter().enumerate().find_map(|(i, c)| {
        if c.uid == uid {
            return Some(format!("{path}.{}", i + 1));
        }
        if c.hosted.is_empty() {
            return None;
        }
        find(&c.hosted, uid, &format!("{path}.{}.hosted", i + 1))
    })
}

impl Menu<'_> {
    pub(in super::super) fn slot_of(&self, uid: &str) -> Option<String> {
        let v = &self.seat;
        let hand = if v.side == Side::Runner { "grip" } else { "hq" };
        let zones = [
            (v.hand.as_slice(), hand),
            (&v.rig, "rig"),
            (&v.runner.discard, "heap"),
            (&v.corp.discard, "archives"),
            (&v.corp.scored, "corp.scored"),
            (&v.runner.scored, "runner.scored"),
            (&v.corp.other, "corp.other"),
            (&v.runner.other, "runner.other"),
        ];
        for (side, identity) in ["corp", "runner"].into_iter().zip(&self.identities) {
            if uid == identity {
                return Some(format!("{side}.identity.1"));
            }
        }
        for (zone, path) in zones {
            if let Some(s) = find(zone, uid, path) {
                return Some(s);
            }
        }
        for site in &v.servers {
            for (zone, name) in [(&site.ice, "ice"), (&site.root, "root")] {
                if let Some(s) = find(zone, uid, &format!("{}.{name}", site.id)) {
                    return Some(s);
                }
            }
        }
        let ice = v.run.as_ref().filter(|r| r.temporary)?.ice.as_ref()?;
        if ice.uid == uid {
            return Some("encounter.1".into());
        }
        find(&ice.hosted, uid, "encounter.1.hosted")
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
