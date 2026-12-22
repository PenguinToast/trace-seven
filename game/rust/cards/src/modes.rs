//! Printed alternatives for a successful run. A mode with no useful target
//! is still selectable. Warning text and ability eligibility are separate.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug)]
pub enum Count {
    Fixed(u8),
    IcePassed {
        one: &'static str,
        many: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Menu {
    pub count: Count,
    /// Registration order also defines the slot numbers in older saves.
    pub choices: &'static [OptionText],
}

impl Menu {
    /// Existing saves record either a set of stable keys or a byte mask.
    /// Verify the correspondence once when constructing the registry.
    pub fn validate(&self) {
        assert!((1..=8).contains(&self.choices.len()));
        if let Count::Fixed(count) = self.count {
            assert!((1..=self.choices.len()).contains(&usize::from(count)));
        }
        for (i, option) in self.choices.iter().enumerate() {
            assert!(!option.id.is_empty());
            let unique = self.choices[..i]
                .iter()
                .all(|prior| prior.id != option.id && prior.reward.key() != option.reward.key());
            assert!(unique, "Ambiguous printed mode {}", option.id);
        }
    }

    pub fn mask(&self, taken: &[Key]) -> Option<u8> {
        taken.iter().try_fold(0u8, |used, key| {
            let bit = 1 << self.slot(*key)?;
            (used & bit == 0).then_some(used | bit)
        })
    }

    pub fn limit(&self, passed: usize) -> usize {
        self.choices.len().min(match self.count {
            Count::Fixed(n) => usize::from(n),
            Count::IcePassed { .. } => passed,
        })
    }

    pub fn available(&self, used: u8) -> impl Iterator<Item = (u8, &'static OptionText)> {
        self.choices
            .iter()
            .enumerate()
            .filter_map(move |(i, option)| (used & (1 << i) == 0).then_some((i as u8, option)))
    }

    pub fn slot(&self, key: Key) -> Option<u8> {
        self.choices
            .iter()
            .position(|o| o.reward.key() == key)
            .map(|i| i as u8)
    }
}

/// Stable names in existing checkpoints, independent of translated text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    Gain,
    Program,
    Charge,
    Draw,
    Install,
    RemoveTags,
    TrashBudget,
}

#[derive(Clone, Copy, Debug)]
pub enum Reward {
    Gain(i16),
    Program,
    Charge,
    Draw(u8),
    Install { discount: i16 },
    RemoveTags(u8),
    TrashBudget(i16),
}
impl Reward {
    pub const fn key(self) -> Key {
        match self {
            Self::Gain(_) => Key::Gain,
            Self::Program => Key::Program,
            Self::Charge => Key::Charge,
            Self::Draw(_) => Key::Draw,
            Self::Install { .. } => Key::Install,
            Self::RemoveTags(_) => Key::RemoveTags,
            Self::TrashBudget(_) => Key::TrashBudget,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Label {
    Text(&'static str),
    Number(&'static str, i16),
}

#[derive(Clone, Copy, Debug)]
pub struct Terms {
    /// If omitted, use the option label.
    pub effect: Option<&'static str>,
    pub detail: Option<&'static str>,
    pub cue: Option<&'static str>,
}

#[derive(Clone, Copy, Debug)]
pub struct OptionText {
    pub id: &'static str,
    pub reward: Reward,
    pub label: Label,
    pub terms: Option<Terms>,
    pub warning: Option<&'static str>,
}
impl OptionText {
    pub const fn new(id: &'static str, reward: Reward, label: Label) -> Self {
        Self {
            id,
            reward,
            label,
            terms: None,
            warning: None,
        }
    }

    pub const fn warn(mut self, text: &'static str) -> Self {
        self.warning = Some(text);
        self
    }

    pub const fn terms(mut self, terms: Terms) -> Self {
        self.terms = Some(terms);
        self
    }
}
