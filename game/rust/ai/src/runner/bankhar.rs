//! Assigning Bankhar changes only the first encounter at the chosen site.
//! The remembered choice expires on that encounter or the next turn.
use super::*;

impl Seat<'_> {
    pub(super) fn assigning_bankhar(&self) -> bool {
        self.level == ARCHITECT
            && self.view.phase == "choice"
            && self.view.run.is_none()
            && self
                .view
                .focus
                .as_ref()
                .and_then(|p| p.id)
                .is_some_and(|p| p.name() == "tsakhia_bankhar_gantulga")
    }
    pub(super) fn bankhar_assignment(&self) -> Option<usize> {
        if !self.assigning_bankhar() {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.pick_purpose == Some(PickPurpose::TargetServer))
            .filter_map(|(index, a)| {
                let name = a.mode.as_deref()?;
                if name == "decline" {
                    return Some((index, 0));
                }
                let outer = self.server(name).ice.last()?;
                let hits = if outer.rezzed { outer.subs.len() } else { 3 };
                if self.hand.len() < hits
                    || (outer.rezzed && self.row_price(outer).is_some_and(|n| n <= 1))
                {
                    return None;
                }
                let value = self.run(name, 0);
                (value > 0).then_some((index, value))
            })
            .max_by_key(|(_, score)| *score)
            .map(|(index, _)| index)
    }
}
