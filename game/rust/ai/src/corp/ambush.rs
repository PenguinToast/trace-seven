//! An optional access can be declined before the new card is revealed.
//! The owner sees legal traps in HQ. The Runner can only price the public
//! counters and threats from their permitted opponent list.
use super::*;

impl Seat<'_> {
    pub(crate) fn ambush_choice(&self, a: &Offer) -> Option<i64> {
        if self.corp() {
            let source = self.view.focus.as_ref()?;
            let id = source.id?.name();
            if !matches!(id, "toshiyuki_sakai" | "hangeki") || a.kind != "select" {
                return None;
            }
            let candidate = printed(a)?;
            if candidate.kind == Kind::Agenda || candidate.id == "toshiyuki_sakai" {
                return Some(-1);
            }
            let target = if id == "hangeki" {
                a.card.as_ref()?
            } else {
                &source.uid
            };
            let placed = self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .find(|p| &p.uid == target)
                .map_or(0, |p| p.counters.advancement);
            let hit = rules(a)?
                .ai
                .iter()
                .find_map(|h| match *h {
                    Hint::AccessDamage {
                        base,
                        cost,
                        per_advance,
                        ..
                    } if self.credits >= i64::from(cost) => {
                        Some(i64::from(base) + placed * i64::from(per_advance))
                    }
                    _ => None,
                })
                .unwrap_or(0);
            if id == "hangeki" {
                return Some(10 * hit.min(30));
            }
            return Some(if hit > 0 || candidate.has_subtype("ambush") {
                100 + 10 * hit.min(12)
            } else {
                40
            });
        }
        let answer = a.answer?;
        let grip = self.view.runner.hand_size as i64;
        let accept = match a.pick_purpose {
            Some("damageOrPoints") => a.amount? <= grip,
            Some("accessLimit") => false,
            Some("includeInBreach") => true,
            Some("accessReplacement") => {
                let name = self
                    .view
                    .access_server
                    .as_ref()
                    .or_else(|| self.view.run.as_ref().map(|r| &r.server))?;
                let site = self.server(name);
                let repeat =
                    self.memory.visits.accepted_replacement(name) && !site.root.iter().any(agenda);
                !repeat && self.ambush_buffer(site) <= grip
            }
            _ => return None,
        };
        Some(if answer == accept { 150 } else { -1 })
    }
}
