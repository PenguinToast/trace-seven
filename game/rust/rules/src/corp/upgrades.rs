//! Continuously applied effects from active cards in the target server.
use super::*;
use cards::Modifier;

impl Game {
    /// Physical card identity is important here. A second copy in HQ, or
    /// in a different root, cannot benefit from a server-local effect.
    pub(crate) fn local_modifiers(
        &self,
        target: &Piece,
        ice: bool,
    ) -> impl Iterator<Item = Modifier> {
        self.servers
            .iter()
            .find(|s| {
                let zone = if ice { &s.ice } else { &s.root };
                zone.iter().any(|p| p.uid == target.uid)
            })
            .into_iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !self.suppressed(p.uid))
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers)
            .copied()
    }

    pub fn root_rez_cost(&self, p: &Piece) -> Option<i16> {
        let mut price = p.id.card().cost?;
        if (self.scored_this_turn || self.stolen_this_turn)
            && let Some(rule) = crate::definition(p.id)
        {
            for modifier in rule.modifiers {
                if let Modifier::RezDiscountAfterAgenda(amount) = *modifier {
                    price -= amount;
                }
            }
        }
        for m in self.local_modifiers(p, false) {
            match m {
                Modifier::RootRezDiscountHere(n) => price -= n,
                Modifier::RootRezDiscountAtThreat { minimum, amount }
                    if self.corp.points.max(self.runner.points) >= minimum =>
                {
                    price -= amount
                }
                _ => {}
            }
        }
        Some(price.max(0))
    }
}
