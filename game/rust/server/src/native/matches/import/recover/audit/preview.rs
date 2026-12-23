//! A historical early answer can be stored as a bare pass, followed
//! by the opponent passing back. Ordinary playback has no need for
//! the lost queue. In the offline audit keep alternate legal queues
//! for exactly that pair of passes, checking both recorded positions.
use super::*;

#[derive(Default)]
pub(super) struct Preview {
    queued: Vec<(ManualMatch, Bindings)>,
}

impl Preview {
    pub(super) fn retain(
        &mut self,
        prior: &ManualMatch,
        by: Side,
        p: &Position,
        b: &Boundary,
        bindings: &Bindings,
    ) {
        if b.following["kind"] != "pass" || b.actor() != Some(by.other().name()) {
            return;
        }
        for (i, action) in prior.menu(by).iter().enumerate() {
            if !prior.trusted_game().early_answer(action) {
                continue;
            }
            let mut state = prior.clone();
            state.begin_revision(p.revision() as u32);
            if state.apply(by, prior.revision(), i).is_err() || b.check(&state).is_err() {
                continue;
            }
            let mut links = bindings.clone();
            if links
                .verify_position(state.trusted_game(), &b.board, p)
                .is_ok()
            {
                self.queued.push((state, links));
            }
        }
    }

    pub(super) fn confirm(
        &mut self,
        m: &Match,
        policy: &Timing,
        step: StepRef<'_>,
        b: &Boundary,
    ) -> Vec<Successor> {
        let mut answers = Vec::new();
        for (candidate, links) in self.queued.drain(..) {
            if let Ok(next) = transition(m, &candidate, policy, step, b, &links, false) {
                answers.extend(next);
            }
        }
        answers
    }
}
