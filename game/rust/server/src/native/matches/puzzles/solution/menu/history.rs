//! Read the first-generation selectors exactly as published. The old
//! encoding used the bytes for authorizing a single offer. Never use that
//! ordering for a new recording, including when extending an old draft.
use super::Menu;
use sha2::{Digest, Sha256};

impl Menu<'_> {
    /// A direct install or a pile pick used to record its proposed price.
    /// Other older questions used the display amount (often zero). Only
    /// accept that spelling when the selection has no fixed charge.
    pub(super) fn previous_quote(&self, i: usize, cmd: &super::Command) -> i64 {
        use super::{Action, Command, RunnerChoice, Side};
        let g = self.game.trusted_game();
        let o = &self.seat.offers[i];
        let a = &self.actions()[i];
        if self.seat.side == Side::Runner && matches!(cmd, Command::Install { .. }) {
            match a {
                Action::Install { cost, .. } => return i64::from(*cost),
                Action::Runner(RunnerChoice::Pick(uid))
                    if o.pick_purpose == Some(super::PickPurpose::Install)
                        || super::picks::legacy_install(g, a, self.purpose(a, o)) =>
                {
                    // Even a trash pick once used the pre-placement cost
                    // of that copy. It need not be an incoming program.
                    if let Some(p) = g.piece(*uid) {
                        return i64::from(trace7_live::manual::runner_install_cost(g, p));
                    }
                }
                _ => {}
            }
        }
        o.credit_cost
    }

    /// Before grouped refusals kept their scope, the portable encoder used
    /// the focused subject and the policy's generic mode for these commands.
    /// Only consider these spellings for an actual grouped refusal.
    pub(super) fn historical_decline(
        &self,
        action: &super::Action,
        answer: Option<bool>,
        mode: Option<&str>,
    ) -> bool {
        use super::{Action, RunChoice, RunnerChoice};
        match action {
            Action::Answer(false) => answer == Some(false) && mode.is_none(),
            Action::CorpChoice(trace7_live::manual::CorpChoice::SkipWindow { .. }) => {
                answer.is_none() && mode == Some("skip-window")
            }
            Action::Runner(
                RunnerChoice::SkipEncounterCopies(_)
                | RunnerChoice::SkipArchiveCopies(_)
                | RunnerChoice::SkipProtectionCopies { .. },
            )
            | Action::Encounter(RunChoice::SkipBypasses(_)) => {
                answer.is_none() && mode == Some("decline")
            }
            _ => false,
        }
    }

    fn historical_offer(&self, i: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.game.write_offer(&self.actions()[i], &mut bytes);
        bytes
    }

    pub(super) fn historical_pick(&self, which: usize) -> Option<usize> {
        let a = &self.seat.offers[which];
        let mut copies = self
            .seat
            .offers
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                row.id == a.id
                    && row.kind == a.kind
                    && row.pick_purpose == a.pick_purpose
                    && row.credit_cost == a.credit_cost
                    && row.click_cost == a.click_cost
            })
            .map(|(i, _)| self.historical_offer(i))
            .collect::<Vec<_>>();
        copies.sort_unstable();
        if copies.len() < 2 || copies.windows(2).any(|w| w[0] == w[1]) {
            return None;
        }
        copies.binary_search(&self.historical_offer(which)).ok()
    }

    pub(super) fn historical_variant(
        &self,
        step: &super::Step,
        group: &[usize],
        variant: &str,
    ) -> Option<usize> {
        // Before exact subjects, all collision selectors distinguished
        // the activation alone. Keep that form only on an actual collision.
        let mut legacy = group
            .iter()
            .copied()
            .filter(|&i| self.offer_variant(step, i).as_deref() == Some(variant));
        if let Some(first) = legacy.next() {
            return self.unique(step, first, legacy);
        }
        let mut matches = group.iter().copied().filter(|&i| {
            let id = Sha256::new()
                .chain_update(b"puzzle/variant/v1")
                .chain_update((group.len() as u64).to_be_bytes())
                .chain_update(self.historical_offer(i))
                .finalize();
            &format!("{id:x}")[..32] == variant
        });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}
