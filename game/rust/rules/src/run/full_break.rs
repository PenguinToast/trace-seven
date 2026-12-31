//! Rolling reader for encounter credit. Keep producing legacy awards until
//! this deployment is available as a rollback target.
use super::*;
use crate::installation::CardBinding;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Credit {
    RunnerOnly,
    By(CardBinding),
}

impl EncounterState {
    pub(super) fn has_break_credit(&self) -> bool {
        self.full_break_credit.is_some()
    }

    pub(super) fn credited_to(&self, source: &Piece) -> bool {
        matches!(self.full_break_credit, Some(Credit::By(CardBinding::Installed { installation }))
            if installation == source.installation_id())
    }
}
