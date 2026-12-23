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
        let card = match &original.card {
            None => None,
            Some(key) => Some(self.addresses.get(key)?),
        };
        let mut matches = self.view.offers.iter().enumerate().filter(|(_, o)| {
            o.kind == original.kind
                && o.id == original.id
                && o.card.as_ref() == card
                && o.server == original.server
                && o.mode == original.mode
                && o.amount == original.amount
                && o.answer == original.answer
                && o.ability_mode == original.ability_mode
                && o.ability_order == original.ability_order
                && o.credit_cost == original.credit_cost
                && o.click_cost == original.click_cost
                && o.counters_spent == original.counters_spent
                && o.trash_grip == original.trash_grip
                && o.return_grip == original.return_grip
                && o.run_targets == original.run_targets
                && o.interaction == original.interaction
                && o.early_answer == original.early_answer
        });
        let (i, _) = matches.next()?;
        matches.next().is_none().then_some(i)
    }

    // A total score can match after a condition moved to another copy.
    // Compare host/child incidence and the authorized face of every slot.
    fn preserves_attachments(&self, v: &Observation) -> bool {
        let mut actual = self.view.attachments();
        for expected in v.attachments() {
            let Some(slot) = actual.next() else {
                return false;
            };
            let (a, b) = (expected.card, slot.card);
            if self.addresses.get(expected.host).map(String::as_str) != Some(slot.host)
                || self.addresses.get(&a.uid) != Some(&b.uid)
                || expected.installed != slot.installed
                || a.hosted_side != b.hosted_side
                || a.hosted_condition != b.hosted_condition
                || a.id != b.id
                || a.seen_id != b.seen_id
                || a.orientation != b.orientation
                || a.counters != b.counters
            {
                return false;
            }
        }
        actual.next().is_none()
    }

    fn validates(&self, v: &Observation) -> bool {
        let other = &self.view;
        if (v.active, v.phase, v.side, v.turn, v.window)
            != (
                other.active,
                other.phase,
                other.side,
                other.turn,
                other.window,
            )
            || v.offers.len() != other.offers.len()
            || v.restrictions.len() != other.restrictions.len()
            || !self.preserves_attachments(v)
        {
            return false;
        }
        for (a, b) in [(&v.corp, &other.corp), (&v.runner, &other.runner)] {
            if (a.points, a.goal, a.limit, a.memory, a.credits, a.clicks)
                != (b.points, b.goal, b.limit, b.memory, b.credits, b.clicks)
                || a.scored.len() != b.scored.len()
                || a.scored.iter().zip(&b.scored).any(|(x, y)| {
                    self.addresses.get(&x.uid) != Some(&y.uid)
                        || x.id != y.id
                        || x.score_points != y.score_points
                })
            {
                return false;
            }
        }
        if v.rig
            .iter()
            .zip(&other.rig)
            .any(|(a, b)| a.suppressed != b.suppressed)
        {
            return false;
        }
        for r in &v.restrictions {
            if !other.restrictions.iter().any(|s| {
                s.rule == r.rule
                    && s.print == r.print
                    && self.addresses.get(&r.source) == Some(&s.source)
                    && r.target.as_ref().and_then(|id| self.addresses.get(id)) == s.target.as_ref()
            }) {
                return false;
            }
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
