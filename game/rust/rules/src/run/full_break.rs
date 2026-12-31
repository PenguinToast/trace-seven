//! CR 6.5.7. Full break is an occurrence in one encounter. The live
//! layout only determines when it first happens. Later rows, even those
//! broken by a different object, cannot change the original attribution.
use super::*;
use crate::installation::CardBinding;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) enum Credit {
    RunnerOnly,
    By(CardBinding),
}

impl Credit {
    pub(crate) fn source(self) -> Option<Uid> {
        match self {
            Self::RunnerOnly => None,
            Self::By(source) => Some(source.uid()),
        }
    }

    fn capture(rows: &[Sub], rig: &[Piece]) -> Self {
        let Some(uid) = rows.first().and_then(|r| r.by) else {
            return Self::RunnerOnly;
        };
        if !rows.iter().all(|row| row.broken_by(uid)) {
            return Self::RunnerOnly;
        }
        Self::By(
            rig.iter()
                .find(|p| p.uid == uid)
                .map_or(CardBinding::Copy(uid), |p| p.installation_id().into()),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "Saved", into = "Saved")]
pub(super) enum FullBreak {
    #[default]
    Pending,
    Earned(Credit),
    Legacy,
}

// Keep both older flag spellings readable during rollout. Only a save
// without attribution requires a one-time inference at import.
#[derive(Serialize, Deserialize)]
struct Saved {
    #[serde(
        default,
        alias = "full_break",
        skip_serializing_if = "crate::is_default"
    )]
    full_break_triggered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    full_break_credit: Option<Credit>,
}

impl TryFrom<Saved> for FullBreak {
    type Error = &'static str;

    fn try_from(saved: Saved) -> Result<Self> {
        match (saved.full_break_triggered, saved.full_break_credit) {
            (true, Some(credit)) => Ok(Self::Earned(credit)),
            (true, None) => Ok(Self::Legacy),
            (false, None) => Ok(Self::Pending),
            (false, Some(_)) => Err("Full break credit without a full break"),
        }
    }
}

impl From<FullBreak> for Saved {
    fn from(value: FullBreak) -> Self {
        Self {
            full_break_triggered: !matches!(value, FullBreak::Pending),
            full_break_credit: match value {
                FullBreak::Earned(credit) => Some(credit),
                _ => None,
            },
        }
    }
}

pub(super) fn suspended<S: serde::Serializer>(
    value: &FullBreak,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Suspended {
        full_break: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        full_break_credit: Option<Credit>,
    }
    let saved = Saved::from(*value);
    Suspended {
        full_break: saved.full_break_triggered,
        full_break_credit: saved.full_break_credit,
    }
    .serialize(serializer)
}

impl EncounterState {
    pub(super) fn has_break_credit(&self) -> bool {
        matches!(self.full_break, FullBreak::Earned(_))
    }

    pub fn fully_broken(&self) -> bool {
        !matches!(self.full_break, FullBreak::Pending)
    }

    pub(crate) fn fully_broken_by_piece(&self, source: &Piece) -> bool {
        matches!(self.full_break, FullBreak::Earned(Credit::By(CardBinding::Installed { installation }))
            if installation == source.installation_id())
    }

    pub(super) fn bind_full_break(&mut self, rig: &[Piece]) {
        if matches!(self.full_break, FullBreak::Legacy) {
            self.full_break = FullBreak::Earned(Credit::capture(&self.subs, rig));
        }
    }

    pub(crate) fn earn_full_break(&mut self, rig: &[Piece]) -> Option<Credit> {
        if self.fully_broken() || self.subs.iter().any(|row| !row.broken) {
            return None;
        }
        let credit = Credit::capture(&self.subs, rig);
        self.full_break = FullBreak::Earned(credit);
        Some(credit)
    }
}
