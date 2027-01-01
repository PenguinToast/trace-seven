//! Trusted executor. A proposed deal must recreate the complete action
//! window, not merely the particular move we hope to simulate.
use super::*;
use trace7_rules::DecisionPoint;

pub struct Branch<G = Game> {
    pub game: G,
    pub view: Observation,
    pub(crate) addresses: Addresses,
    pub evidence: Evidence,
}

impl<G> Branch<G> {
    pub fn resolve(&self, original: &Offer) -> Option<usize> {
        let expected = original.in_deal(&self.addresses)?;
        let mut matches = self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, o)| **o == expected);
        let (i, _) = matches.next()?;
        matches.next().is_none().then_some(i)
    }

    fn validates(&self, v: &Observation) -> bool {
        if v.offers.len() != self.view.offers.len() || !v.same_deal(&self.view, &self.addresses) {
            return false;
        }
        let mut used = vec![false; v.offers.len()];
        for action in &v.offers {
            let Some(i) = self.resolve(action) else {
                return false;
            };
            if std::mem::replace(&mut used[i], true) {
                return false;
            }
        }
        true
    }
}

impl World {
    pub fn branch(&self, v: &Observation) -> Option<Branch> {
        let start = self.decision(v)?;
        Some(Branch {
            game: start.game.into_game(),
            view: start.view,
            addresses: start.addresses,
            evidence: start.evidence,
        })
    }

    /// Keep the exact menu that passed validation. Fork this decision once
    /// per candidate so each rollout owns its game and chance cursor.
    pub(crate) fn decision(&self, v: &Observation) -> Option<Branch<DecisionPoint>> {
        let clicks = if v.side.is_corp() {
            v.corp.clicks
        } else {
            v.runner.clicks
        };
        if self.clicks != clicks
            || v.offers.is_empty()
            || !self.evidence.valid(v)
            || !self.deal.decks[1].starts_with(&self.evidence.stack)
            || self
                .evidence
                .rd
                .iter()
                .enumerate()
                .any(|(i, p)| p.is_some() && self.deal.decks[0].get(i) != p.as_ref())
            || self
                .evidence
                .held
                .iter()
                .any(|p| !self.deal.hands[v.side.other() as usize].contains(p))
        {
            return None;
        }
        let deck = |side| copies(self.registration(side), side);
        let (game, addresses) =
            self.deal
                .open(v, &self.seed, [deck(Side::Corp)?, deck(Side::Runner)?])?;
        let game = DecisionPoint::new(game);
        let view = game.observation().ok()?;
        let mut evidence = self.evidence.as_ref().clone();
        evidence.roots = evidence
            .roots
            .into_iter()
            .filter_map(|(k, id)| Some((addresses.get(&k)?.clone(), id)))
            .collect();
        evidence.stack_stamp = (view.side, view.stack.cursor, view.runner.deck);
        let branch = Branch {
            evidence,
            game,
            view,
            addresses,
        };
        branch.validates(v).then_some(branch)
    }
}
