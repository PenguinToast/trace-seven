//! Validate bundled player decisions before executing any part of the move.
//! A replay can submit several physical copies or a prefix of an ordered
//! selection, but it may never consume a question belonging to another effect.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Plan {
    review_programs: bool,
    trash_installed: bool,
    break_plan: bool,
    funding_plan: bool,
    discards: bool,
    pick_keys: Option<bool>,
    order_keys: Option<bool>,
    pass_on_approach: Option<bool>,
    keep_turn_pass: Option<bool>,
    reverse_groups: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    runner: bool,
    control: bool,
    can_reverse: bool,
    can_order: bool,
    plan: Plan,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Verdict {
    Accept,
    Unavailable,
    Install,
    Keep,
    Approach,
    Order,
    Pick,
    Discard,
    Break,
}

impl Offer {
    fn verdict(self) -> Verdict {
        use Verdict::*;
        let p = self.plan;
        if let Some(reverse) = p.reverse_groups {
            // The caller checks the field count, including unknown properties.
            return if reverse && self.can_reverse && !self.control {
                Accept
            } else {
                Unavailable
            };
        }
        // Resolve conflicting requests in the same order as a saved move.
        // A payment may accompany none of the other plan types.
        let install = p.trash_installed || p.break_plan;
        let picking = p.pick_keys.is_some() || p.discards || install;
        let ordering = p.order_keys.is_some() || picking;
        let passing = p.pass_on_approach.is_some() || ordering;
        let any = p.keep_turn_pass.is_some() || passing;
        if p.review_programs && (!self.runner || self.control || any || p.funding_plan) {
            return Install;
        }
        if let Some(keep) = p.keep_turn_pass
            && (!keep || self.control || passing)
        {
            return Keep;
        }
        if let Some(pass) = p.pass_on_approach
            && (!pass || self.control || ordering)
        {
            return Approach;
        }
        if let Some(first) = p.order_keys
            && (!first || self.control || !self.can_order || picking)
        {
            return Order;
        }
        if let Some(first) = p.pick_keys
            && (!first || self.control || p.discards || install)
        {
            return Pick;
        }
        if p.discards && (self.control || install) {
            return Discard;
        }
        if p.break_plan && (self.control || p.trash_installed) {
            return Break;
        }
        if p.trash_installed && self.control {
            return Install;
        }
        if p.funding_plan && (self.control || any) {
            return Unavailable;
        }
        Accept
    }
}

pub(super) fn plan(bytes: &[u8]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&serde_json::from_slice::<Offer>(bytes)?.verdict())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Batch {
    income: bool,
    limit: usize,
    picked: usize,
    ordered: Option<usize>,
    minimum: Option<usize>,
    decline: bool,
    distinct: bool,
    choices: Vec<Choice>,
}

#[derive(Deserialize, Hash, PartialEq, Eq)]
#[serde(untagged)]
enum Key {
    Copy(String),
    Slot(i64),
}

#[derive(Deserialize)]
struct Choice {
    key: Option<Key>,
    title: Option<String>,
    eligible: bool,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
enum BatchResult {
    Complete,
    Partial,
    Invalid,
}

impl Batch {
    fn validate(self) -> BatchResult {
        use BatchResult::*;
        let n = self.choices.len();
        if n == 0 {
            return Invalid;
        }
        let mut titles = HashSet::new();
        let mut copies = HashSet::new();
        for item in self.choices {
            let Some(key) = item.key else { return Invalid };
            if !item.eligible
                || matches!(&key, Key::Slot(0))
                || matches!(&key, Key::Copy(uid) if uid.is_empty())
            {
                return Invalid;
            }
            if self.distinct && !self.income {
                if !titles.insert(item.title) {
                    return Invalid;
                }
            } else if !copies.insert(key) {
                return Invalid;
            }
        }
        if self.income {
            return Complete;
        }
        let left = self
            .limit
            .saturating_sub(self.ordered.unwrap_or(self.picked));
        let can_finish = self
            .minimum
            .map_or(self.decline, |min| self.picked.saturating_add(n) >= min);
        match n.cmp(&left) {
            std::cmp::Ordering::Equal => Complete,
            std::cmp::Ordering::Less if can_finish => Partial,
            _ => Invalid,
        }
    }
}

pub(super) fn batch(bytes: &[u8]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&serde_json::from_slice::<Batch>(bytes)?.validate())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn payment_cannot_be_smuggled_into_a_queued_order_or_toggle() {
        for (control, ordering) in [(false, true), (true, false)] {
            let offer = Offer {
                runner: true,
                control,
                can_reverse: false,
                can_order: true,
                plan: Plan {
                    order_keys: ordering.then_some(true),
                    funding_plan: true,
                    ..Default::default()
                },
            };
            assert_eq!(offer.verdict(), Verdict::Unavailable);
        }
    }

    #[test]
    fn ordered_copies_count_toward_the_limit_but_only_actual_picks_meet_the_minimum() {
        let mut data = json!({"choices":[{"key":"a","title":"one","eligible":true}],
            "limit":4,"ordered":2,"minimum":2,"picked":0,"decline":true});
        let check = |value: &serde_json::Value| {
            serde_json::from_value::<Batch>(value.clone())
                .unwrap()
                .validate()
        };
        assert_eq!(check(&data), BatchResult::Invalid);
        data["picked"] = 1.into();
        assert_eq!(check(&data), BatchResult::Partial);
        data["choices"]
            .as_array_mut()
            .unwrap()
            .push(json!({"key":"b","title":"one","eligible":true}));
        assert_eq!(check(&data), BatchResult::Complete);
        data["distinct"] = true.into();
        assert_eq!(check(&data), BatchResult::Invalid);
    }
}
