//! A historical early answer can be stored as a bare pass, followed
//! by the opponent passing back. Ordinary playback has no need for
//! the lost queue. In the offline audit keep alternate legal queues
//! for exactly that pair of passes, checking both recorded positions.
use super::*;
use trace7_rules::run::Choice;

#[derive(Default)]
pub(super) struct Preview {
    queued: Vec<(ManualMatch, Bindings)>,
    pub recovered: usize,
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
        bindings: &mut Bindings,
        original: &'static str,
    ) -> Check<(ManualMatch, search::Witness)> {
        let mut resolution = None;
        for (candidate, mut links) in self.queued.drain(..) {
            if let Ok((resolved, witness)) =
                transition(m, &candidate, policy, step, b, &mut links, false)
            {
                // Two distinct redirects can open indistinguishable invoices.
                // The first position after payment can rule out a conflicting
                // commitment. Keep the invoice open through this revision:
                // the next transition still validates the full allocation.
                let g = resolved.trusted_game();
                if b.following["kind"] == "pay"
                    && let Some(Action::Encounter(Choice::Redirect(target))) =
                        g.funding.as_ref().and_then(|bill| bill.committed_action())
                    && let Some(route) = g.run.as_ref().and_then(|r| r.redirect_rule(g))
                    && let Some(choice) = route.choice(*target)
                    && let Some(next) = step.future.first()
                    && let Ok(board) = next.trusted_omni()
                    && let Some(server) = board["run"]["server"].as_str()
                    && server != route.origin().id()
                    && server != choice.destination.id()
                {
                    continue;
                }
                if resolution.is_some() {
                    return Err("ambiguous preview");
                }
                resolution = Some((resolved, witness, links));
            }
        }
        let (state, witness, links) = resolution.ok_or(original)?;
        *bindings = links;
        self.recovered += 1;
        Ok((state, witness))
    }

    pub(super) fn clear(&mut self) {
        self.queued.clear();
    }
}
