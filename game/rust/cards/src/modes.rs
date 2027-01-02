//! Printed alternatives for a successful run. A mode with no useful target
//! is still selectable. Warning text and ability eligibility are separate.
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod permutations;

#[derive(Clone, Copy, Debug)]
pub enum Count {
    Fixed(u8),
    /// The trigger supplies the threshold. Below it a single reward
    /// resolves without an order decision.
    OrderAtThreat {
        below: Key,
        prompt: &'static str,
    },
    /// Advance one slot per trigger. After the last, choose one and reset.
    PowerCycle {
        order: &'static [Key],
        prompt: &'static str,
    },
    IcePassed {
        one: &'static str,
        many: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Menu {
    pub count: Count,
    /// Display order only. A suspended choice keeps its reward key.
    pub(crate) choices: &'static [OptionText],
}

#[derive(Clone, Copy, Debug)]
pub enum AtThreat {
    Automatic(&'static OptionText),
    Order(&'static [OptionText]),
}

impl AtThreat {
    pub fn options(self) -> &'static [OptionText] {
        match self {
            Self::Automatic(option) => std::slice::from_ref(option),
            Self::Order(options) => options,
        }
    }
}

pub(crate) const MAX_CHOICES: usize = 8;

/// The registry bounds the number of alternatives. Keep selected keys
/// inline so a suspended effect remains Copy, without persisting positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen<K>([Option<K>; MAX_CHOICES]);

impl<K: Copy + PartialEq> Chosen<K> {
    pub const EMPTY: Self = Self([None; MAX_CHOICES]);

    pub fn contains(&self, key: K) -> bool {
        self.0.contains(&Some(key))
    }

    pub fn len(&self) -> usize {
        self.0.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    pub fn insert(&mut self, key: K) -> bool {
        if self.contains(key) {
            return false;
        }
        let Some(slot) = self.0.iter_mut().find(|slot| slot.is_none()) else {
            return false;
        };
        *slot = Some(key);
        true
    }
}

impl Menu {
    pub fn options(&self) -> impl ExactSizeIterator<Item = &'static OptionText> {
        self.choices.iter()
    }

    pub fn named(&self, id: &str) -> Option<&'static OptionText> {
        self.options().find(|option| option.id == id)
    }

    pub fn option(&self, key: Key) -> Option<&'static OptionText> {
        self.options().find(|option| option.reward.key() == key)
    }

    pub fn at_threat(&self, threshold: u8, threat: i64) -> Option<AtThreat> {
        let Count::OrderAtThreat { below, .. } = self.count else {
            return None;
        };
        Some(if threat < i64::from(threshold) {
            AtThreat::Automatic(self.option(below)?)
        } else {
            AtThreat::Order(self.choices)
        })
    }

    /// Power counters identify the next automatic reward. Once the cycle
    /// is full the player chooses a mode, so no single result is forced.
    pub fn next_power_reward(&self, current: usize) -> Option<Reward> {
        let Count::PowerCycle { order, .. } = self.count else {
            return None;
        };
        Some(self.option(*order.get(current)?)?.reward)
    }

    /// Verify the correspondence once when constructing the registry.
    pub fn validate(&self) {
        assert!((1..=MAX_CHOICES).contains(&self.choices.len()));
        match self.count {
            Count::Fixed(count) => assert!((1..=self.choices.len()).contains(&usize::from(count))),
            Count::OrderAtThreat { below, .. } => assert!(self.option(below).is_some()),
            Count::PowerCycle { order, .. } => {
                assert_eq!(order.len(), self.choices.len());
                for (i, &key) in order.iter().enumerate() {
                    assert!(
                        !order[..i].contains(&key) && self.option(key).is_some(),
                        "Invalid power reward {key:?}"
                    );
                }
            }
            Count::IcePassed { .. } => {}
        }
        for (i, option) in self.choices.iter().enumerate() {
            assert!(!option.id.is_empty());
            let unique = self.choices[..i]
                .iter()
                .all(|prior| prior.id != option.id && prior.reward.key() != option.reward.key());
            assert!(unique, "Ambiguous printed mode {}", option.id);
        }
    }

    pub fn limit(&self, passed: usize) -> usize {
        self.choices.len().min(match self.count {
            Count::Fixed(n) => usize::from(n),
            Count::OrderAtThreat { .. } => self.choices.len(),
            Count::PowerCycle { .. } => 1,
            Count::IcePassed { .. } => passed,
        })
    }

    pub fn available(&self, used: Chosen<Key>) -> impl Iterator<Item = &'static OptionText> {
        self.options()
            .filter(move |option| !used.contains(option.reward.key()))
    }

    pub fn recognizes(&self, used: Chosen<Key>) -> bool {
        used.0
            .iter()
            .flatten()
            .all(|&key| self.option(key).is_some())
    }
}

/// Stable names in checkpoints, independent of translated text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    ExposeAndRun,
    GainClick,
    CorpLoss,
    TrashNextAccess,
    InstallFromHeap(trace7_catalog::Kind),
    Gain,
    Program,
    Charge,
    Draw,
    Install,
    RemoveTags,
    TrashBudget,
    Load,
    Decline,
}

#[derive(Clone, Copy, Debug)]
pub enum Reward {
    Instructions(Key, &'static [crate::Effect]),
    InstallFromHeap {
        kind: trace7_catalog::Kind,
        discount: i16,
    },
    Gain(i16),
    Program,
    Charge,
    Draw(u8),
    Install {
        discount: i16,
    },
    RemoveTags(u8),
    TrashBudget(i16),
}
impl Reward {
    pub const fn key(self) -> Key {
        match self {
            Self::Instructions(key, _) => key,
            Self::InstallFromHeap { kind, .. } => Key::InstallFromHeap(kind),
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
    Combined(&'static str, &'static str),
    CorpLoss(i16),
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

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_catalog::Kind;

    #[test]
    fn restoring_a_spent_heap_install_does_not_take_the_other_install_after_reordering() {
        const fn install(id: &'static str, kind: Kind) -> OptionText {
            OptionText::new(
                id,
                Reward::InstallFromHeap { kind, discount: 0 },
                Label::Text(id),
            )
        }
        const PROGRAM: OptionText = install("program", Kind::Program);
        const RESOURCE: OptionText = install("resource", Kind::Resource);
        let mut menu = Menu {
            count: Count::OrderAtThreat {
                below: RESOURCE.reward.key(),
                prompt: "Choose",
            },
            choices: &[PROGRAM, RESOURCE],
        };
        let mut spent = Chosen::EMPTY;
        assert!(spent.insert(menu.choices[0].reward.key()));
        let saved = serde_json::to_value(spent).unwrap();
        menu.choices = &[RESOURCE, PROGRAM];
        let mut restored: Chosen<Key> = serde_json::from_value(saved).unwrap();
        assert!(menu.recognizes(restored));
        assert!(!restored.insert(PROGRAM.reward.key()));
        assert!(menu.available(restored).map(|o| o.id).eq(["resource"]));
        menu.choices = &[RESOURCE];
        assert!(!menu.recognizes(restored));
    }
}
