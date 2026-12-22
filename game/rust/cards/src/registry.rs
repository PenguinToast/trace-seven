//! Validate definitions once, then resolve a stable print with one indexed load.
use super::*;
use std::collections::HashSet;
use std::sync::LazyLock;
use trace7_catalog::Kind;

type Cycle = (&'static [&'static str], &'static [(Kind, Definitions)]);
const CYCLES: &[Cycle] = &[
    (ashes::SETS, ashes::TYPES),
    (borealis::SETS, borealis::TYPES),
    (elevation::SETS, elevation::TYPES),
    (historical::SETS, historical::TYPES),
    (liberation::SETS, liberation::TYPES),
    (system_gateway::SETS, system_gateway::TYPES),
    (vantage_point::SETS, vantage_point::TYPES),
];

struct Registry {
    by_print: Box<[Option<&'static Definition>]>,
    before_approach: Vec<PrintId>,
}

static REGISTRY: LazyLock<Registry> = LazyLock::new(|| {
    let mut by_print = vec![None; trace7_catalog::all().len()];
    let mut before_approach = Vec::new();
    let mut claimed = HashSet::new();
    for &(sets, types) in CYCLES {
        for &set in sets {
            assert!(claimed.insert(set), "Overlapping card set {set}");
        }
        for &(kind, rows) in types {
            for &(name, rule) in rows {
                let id = trace7_catalog::id(name).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(
                    sets.contains(&id.card().set.as_str()),
                    "Wrong cycle for {name}"
                );
                assert_eq!(id.card().kind, kind, "Wrong type for {name}");
                assert!(
                    by_print[id.index()].replace(rule).is_none(),
                    "Duplicate definition for {name}"
                );
                rule.validate(name);
                if rule.timing.before_approach {
                    before_approach.push(id);
                }
            }
        }
    }
    Registry {
        by_print: by_print.into_boxed_slice(),
        before_approach,
    }
});

impl Definition {
    fn validate(&self, name: &str) {
        if let Some(menu) = self.modes {
            menu.validate();
        }
        for (index, ability) in self.abilities.iter().enumerate() {
            let Some(mode) = ability.mode else { continue };
            assert!(!mode.id.is_empty(), "Empty ability mode for {name}");
            assert!(
                self.abilities[..index]
                    .iter()
                    .filter_map(|other| other.mode)
                    .all(|other| other.id != mode.id && other.order != mode.order),
                "Duplicate ability mode or order for {name}"
            );
        }
        for hint in self.ai {
            if let ai::Hint::EconomyAction { mode: Some(id), .. } = hint {
                assert!(
                    self.abilities
                        .iter()
                        .any(|a| a.mode.is_some_and(|mode| mode.id == *id)),
                    "Unknown economy mode {id} for {name}"
                );
            }
        }
        for (index, order) in self.reactions.iter().enumerate() {
            assert!(
                self.reactions[..index]
                    .iter()
                    .all(|o| o.event != order.event),
                "Duplicate reaction rule for {name}: {:?}",
                order.event
            );
        }
        for (index, trigger) in self.triggers.iter().enumerate() {
            let earlier = &self.triggers[..index];
            if let Body::Callback(_) = trigger.body {
                assert!(
                    !earlier
                        .iter()
                        .any(|t| t.on == trigger.on && matches!(t.body, Body::Callback(_))),
                    "Ambiguous saved reaction for {name}: {:?}",
                    trigger.on
                );
            }
            // The early approach menu has one payment per source.
            // Reject an unrepresentable menu at registration.
            if trigger.on == Event::ApproachServer {
                assert!(
                    !earlier.iter().any(|t| t.on == trigger.on)
                        && trigger
                            .effect(None)
                            .is_some_and(|effect| effect.approach_offer().is_some()),
                    "Unsupported approach offer for {name}"
                );
            }
        }
    }
}

/// Catalog presence alone never enables play. Even the introductory
/// identities with no printed ability are registered explicitly.
pub fn definition(id: PrintId) -> Option<&'static Definition> {
    REGISTRY.by_print[id.index()]
}

pub fn before_approach_defenses() -> &'static [PrintId] {
    &REGISTRY.before_approach
}
