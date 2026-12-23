//! Printed choices. Continuations identify benefits independently of
//! their display order and of any localized label.
use super::Install;
use crate::modes::Chosen;
use serde::{Deserialize, Serialize};

/// Stable action and checkpoint keys, with the original wire spellings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeId {
    Advance,
    Arrange,
    Decline,
    Draw,
    DrawAndShuffle,
    DrawCards,
    Gain,
    GainClick,
    GainCredits,
    Grip,
    InstallIceForFree,
    InstallNonAgenda,
    PlaceAdvancement,
    Purge,
    Reinstall,
    RemoveVirus,
    Return,
    Stack,
}

impl ModeId {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Advance => "advance",
            Self::Arrange => "arrange",
            Self::Decline => "decline",
            Self::Draw => "draw",
            Self::DrawCards => "draw-2-cards",
            Self::DrawAndShuffle => "draw-and-shuffle",
            Self::Gain => "gain",
            Self::GainClick => "gain-1-click",
            Self::Grip => "grip",
            Self::Stack => "stack",
            Self::GainCredits => "gain-2-credits",
            Self::InstallNonAgenda => "install-a-non-agenda",
            Self::InstallIceForFree => "install-ice-for-free",
            Self::PlaceAdvancement => "place-1-advancement-counter",
            Self::Purge => "purge",
            Self::Reinstall => "reinstall",
            Self::RemoveVirus => "remove-virus",
            Self::Return => "return",
        }
    }
}

#[derive(Debug)]
pub struct Menu {
    /// A public activation is still identifiable after a benefit removes
    /// its source from play. The hidden card's new handle remains private.
    pub public_trigger: Option<crate::Event>,
    pub count: Count,
    pub rows: &'static [(ModeId, Benefit)],
    pub install: Option<Install>,
}

impl Menu {
    pub fn benefit(&self, id: ModeId) -> Option<Benefit> {
        self.rows.iter().find(|row| row.0 == id).map(|row| row.1)
    }

    pub fn other(&self, first: ModeId) -> Option<(ModeId, Benefit)> {
        match self.rows {
            [a, b] if a.0 == first => Some(*b),
            [a, b] if b.0 == first => Some(*a),
            _ => None,
        }
    }

    pub(crate) fn validate(&self) {
        for (i, (id, _)) in self.rows.iter().enumerate() {
            assert!(
                !self.rows[..i].iter().any(|row| row.0 == *id),
                "Duplicate choice {id:?}"
            );
        }
        match self.count {
            Count::RepeatPerDefendedRemote(_) | Count::SecondAtThreat(_) => {
                assert_eq!(self.rows.len(), 2)
            }
            Count::MoreIfOnlyAsset { maximum, .. } => {
                assert!((1..=self.rows.len()).contains(&usize::from(maximum)));
                assert!(usize::from(maximum) <= crate::modes::MAX_CHOICES);
            }
            Count::TwoDifferent => assert!(self.rows.len() >= 2),
            Count::One(_) => assert!(!self.rows.is_empty()),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Count {
    /// One effect. Use the printed card title when no prompt is supplied.
    One(Option<&'static str>),
    TwoDifferent,
    SecondAtThreat(i16),
    /// One mandatory choice with another rezzed asset, several optional
    /// choices otherwise. Fix the limit before resolving the first benefit.
    MoreIfOnlyAsset {
        maximum: u8,
        one: &'static str,
        many: &'static str,
    },
    RepeatPerDefendedRemote(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub enum Target {
    Advanceable,
    Virus,
}

/// Select a public pile, never a hidden physical copy. Sampling a hand
/// consumes randomness only after the chosen benefit commits.
#[derive(Debug, Clone, Copy)]
pub enum RevealSource {
    RandomHand(trace7_catalog::Side),
    TopOfDeck(trace7_catalog::Side),
}

#[derive(Debug, Clone, Copy)]
pub enum Benefit {
    Reveal {
        from: RevealSource,
        effect: &'static str,
        detail: &'static str,
    },
    Targeted {
        label: &'static str,
        empty: &'static str,
        /// Alternate playback identity if the selected benefit has no legal target.
        empty_mode: Option<&'static str>,
        requires: Target,
        effect: crate::Effect,
    },
    /// Labeled choices omit the richer payment and benefit ribbons.
    Labeled(crate::ability::Text, &'static [crate::Effect]),
    Credits(i16),
    Draw(u8),
    Clicks(u8),
    Install {
        label: &'static str,
        empty: &'static str,
    },
    Advance(&'static str),
    AdvanceIce(&'static str),
    ReturnSource,
    DrawThenShuffle(&'static str),
    DrawThenShuffleHand(&'static str),
    ReinstallIce,
    ArrangeRd(u8),
    PayToPurge(i16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Progress {
    First,
    AfterFirst(ModeId),
    Different {
        taken: Chosen<ModeId>,
        total: u8,
    },
    /// The two repeatable effects can be chosen in any combination.
    Repeating {
        taken: [(ModeId, u16); 2],
        total: u16,
    },
}

impl Progress {
    pub fn taken(self, id: ModeId) -> u16 {
        match self {
            Self::First => 0,
            Self::AfterFirst(first) => u16::from(first == id),
            Self::Different { taken, .. } => u16::from(taken.contains(id)),
            Self::Repeating { taken, .. } => {
                taken.iter().find(|row| row.0 == id).map_or(0, |row| row.1)
            }
        }
    }
    pub fn step(self) -> usize {
        match self {
            Self::First => 1,
            Self::AfterFirst(_) => 2,
            Self::Different { taken, .. } => taken.len() + 1,
            Self::Repeating {
                taken: [(_, a), (_, b)],
                ..
            } => usize::from(a) + usize::from(b) + 1,
        }
    }
    pub fn available(self, id: ModeId) -> bool {
        match self {
            Self::Repeating { taken, .. } => taken.iter().any(|row| row.0 == id),
            _ => self.taken(id) == 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ModeId::{Draw, Gain};

    fn restored(progress: Progress) -> Progress {
        serde_json::from_value(serde_json::to_value(progress).unwrap()).unwrap()
    }

    #[test]
    fn the_remaining_choice_and_the_repeat_counts_follow_the_benefits_after_reordering() {
        const DRAW: (ModeId, Benefit) = (Draw, Benefit::Draw(1));
        const GAIN: (ModeId, Benefit) = (Gain, Benefit::Credits(2));
        let original = [DRAW, GAIN];
        let first = original[0].0;
        let reordered = Menu {
            public_trigger: None,
            count: Count::SecondAtThreat(3),
            rows: &[GAIN, DRAW],
            install: None,
        };
        let Progress::AfterFirst(chosen) = restored(Progress::AfterFirst(first)) else {
            panic!("lost first selection");
        };
        assert!(matches!(
            reordered.other(chosen),
            Some((Gain, Benefit::Credits(2)))
        ));
        let mut taken = Chosen::EMPTY;
        assert!(taken.insert(first));
        let distinct = restored(Progress::Different { taken, total: 2 });
        assert!(distinct.available(reordered.rows[0].0));
        assert!(!distinct.available(reordered.rows[1].0));

        let repeats = restored(Progress::Repeating {
            taken: [(first, 2), (original[1].0, 1)],
            total: 4,
        });
        assert_eq!(repeats.step(), 4);
        assert_eq!(repeats.taken(reordered.rows[0].0), 1);
        assert_eq!(repeats.taken(reordered.rows[1].0), 2);
        assert!(repeats.available(first));
    }
}
