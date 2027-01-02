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
    (heist::SETS, heist::TYPES),
    (historical::SETS, historical::TYPES),
    (liberation::SETS, liberation::TYPES),
    (system_gateway::SETS, system_gateway::TYPES),
    (vantage_point::SETS, vantage_point::TYPES),
];

struct Registry {
    by_print: Box<[Option<&'static Definition>]>,
    before_approach: Vec<PrintId>,
    after_discard: Vec<(PrintId, i16)>,
    encounter_defenses: Vec<(PrintId, crate::eligibility::EncounterRez)>,
    purge_defenses: Vec<PrintId>,
    before_steal: Vec<PrintId>,
    preventable_damage: Vec<PrintId>,
    damage_operations: Vec<PrintId>,
}

fn register(
    by_print: &mut [Option<&'static Definition>],
    id: PrintId,
    kind: Kind,
    rule: &'static Definition,
) {
    assert_eq!(id.card().kind, kind, "Wrong type for {id}");
    assert!(
        by_print[id.index()].replace(rule).is_none(),
        "Duplicate definition for {id}"
    );
    rule.validate(id.name());
}

static REGISTRY: LazyLock<Registry> = LazyLock::new(|| {
    let mut by_print = vec![None; trace7_catalog::all().len()];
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
                register(&mut by_print, id, kind, rule);
            }
        }
    }
    // Reboot editions span multiple existing cycles. They have their own
    // physical prints and their own replacements for individual rules.
    for &(kind, rows) in reboot::TYPES {
        for &(name, rule) in rows {
            let id = trace7_catalog::id(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(id.card().designer, "reboot", "Wrong designer for {name}");
            register(&mut by_print, id, kind, rule);
        }
    }
    // Resolve only confirmed shared rules. Derive the timing index after
    // registration so defenses are filtered against the exact legal print.
    reboot::inherit(&mut by_print);
    let before_approach = trace7_catalog::prints()
        .filter(|id| by_print[id.index()].is_some_and(|rule| rule.timing.before_approach))
        .collect();
    let before_steal = trace7_catalog::prints()
        .filter(|id| by_print[id.index()].is_some_and(|rule| rule.timing.before_steal))
        .collect();
    let preventable_damage = trace7_catalog::prints()
        .filter(|id| {
            by_print[id.index()].is_some_and(|rule| rule.timing.preventable_damage.is_some())
        })
        .collect();
    Registry {
        preventable_damage,
        damage_operations: trace7_catalog::prints()
            .filter(|id| {
                by_print[id.index()].is_some_and(|d| {
                    d.timing.damage_threat.is_some() || d.timing.preventable_damage.is_some()
                })
            })
            .collect(),
        before_approach,
        after_discard: trace7_catalog::prints()
            .filter_map(|id| Some((id, by_print[id.index()]?.timing.after_discard_move?)))
            .collect(),
        encounter_defenses: trace7_catalog::prints()
            .filter_map(|id| Some((id, by_print[id.index()]?.timing.encounter_rez?)))
            .collect(),
        purge_defenses: trace7_catalog::prints()
            .filter(|id| by_print[id.index()].is_some_and(|rule| rule.timing.purge_bluff))
            .collect(),
        before_steal,
        by_print: by_print.into_boxed_slice(),
    }
});

impl Definition {
    pub fn ability(&self, id: usize) -> Option<&'static crate::Ability> {
        self.abilities.iter().find(|ability| ability.id == id)
    }

    pub fn granted_ability(&self, id: usize) -> Option<&'static crate::Ability> {
        self.grants_host.iter().find(|ability| ability.id == id)
    }

    fn validate(&self, name: &str) {
        for list in [self.abilities, self.grants_host] {
            for (i, ability) in list.iter().enumerate() {
                assert!(
                    list[..i].iter().all(|prior| prior.id != ability.id),
                    "Duplicate ability ID {} for {name}",
                    ability.id
                );
            }
        }
        if let Some(menu) = self.rewards {
            for (index, option) in menu.options.iter().enumerate() {
                assert!(
                    menu.options[..index]
                        .iter()
                        .all(|prior| prior.key != option.key),
                    "Duplicate reward key for {name}"
                );
            }
        }
        if let Some(menu) = self.modes {
            menu.validate();
        }
        let threshold = self.triggers.iter().any(|t| {
            matches!(
                t.body,
                Body::Instruction(
                    Effect::RunInstruction(selection::RunInstruction::AllModesAtThreat(_)),
                    _
                )
            )
        });
        assert_eq!(
            threshold,
            self.modes
                .is_some_and(|menu| matches!(menu.count, modes::Count::OrderAtThreat { .. })),
            "A threat order needs a default reward for {name}"
        );
        if self.identity_caption.is_some() {
            assert_eq!(
                self.abilities.len(),
                1,
                "Ambiguous identity caption for {name}"
            );
        }
        if let Some(crate::orders::Rule::Modes(menu)) = self.order_rule {
            menu.validate();
        }
        for (index, ability) in self.abilities.iter().enumerate() {
            let Some(mode) = ability.mode else { continue };
            assert_ne!(mode.id, Some(""), "Empty ability mode for {name}");
            assert!(
                self.abilities[..index]
                    .iter()
                    .filter_map(|other| other.mode)
                    .all(|other| (mode.id.is_none() || other.id != mode.id)
                        && (mode.order.is_none() || other.order != mode.order)),
                "Duplicate ability mode or order for {name}"
            );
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
        for &event in self.persistent_events {
            assert!(
                self.triggers.iter().any(|t| t.on == event),
                "Missing persistent trigger for {name}: {event:?}"
            );
        }
        for (index, trigger) in self.triggers.iter().enumerate() {
            let earlier = &self.triggers[..index];
            if trigger.order_rule().is_some() {
                assert!(
                    !self.reactions.iter().any(|r| r.event == trigger.on)
                        && self.triggers.iter().filter(|t| t.on == trigger.on).count() == 1,
                    "Order rule needs one unambiguous instruction for {name}: {:?}",
                    trigger.on
                );
            }
            if trigger.body.callback().is_some() {
                assert!(
                    !earlier
                        .iter()
                        .any(|t| t.on == trigger.on && t.body.callback().is_some()),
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

pub fn purge_defenses() -> &'static [PrintId] {
    &REGISTRY.purge_defenses
}

pub fn encounter_defenses() -> &'static [(PrintId, crate::eligibility::EncounterRez)] {
    &REGISTRY.encounter_defenses
}

pub fn before_approach_defenses() -> &'static [PrintId] {
    &REGISTRY.before_approach
}

pub fn after_discard_defenses() -> &'static [(PrintId, i16)] {
    &REGISTRY.after_discard
}

pub fn before_steal_defenses() -> &'static [PrintId] {
    &REGISTRY.before_steal
}

pub fn preventable_damage() -> &'static [PrintId] {
    &REGISTRY.preventable_damage
}

pub fn damage_operations() -> &'static [PrintId] {
    &REGISTRY.damage_operations
}

#[test]
fn a_saved_activation_follows_its_printed_id_when_abilities_move() {
    use crate::ability::{Counters, collect};
    const A: Ability = collect::<1>().identified(9);
    const B: Ability = collect::<2>().identified(22);
    let original = Definition {
        abilities: &[A, B],
        ..Definition::EMPTY
    };
    let reordered = Definition {
        abilities: &[B, A],
        ..Definition::EMPTY
    };
    let changed = Definition {
        abilities: const { &[collect::<3>().identified(9)] },
        ..Definition::EMPTY
    };
    let resolve = |definition: &Definition| {
        let contract = definition.ability(9).unwrap().contract(Counters::default());
        serde_json::to_vec(&contract).unwrap()
    };
    assert_eq!(resolve(&original), resolve(&reordered));
    assert_ne!(resolve(&original), resolve(&changed));
    assert!(changed.ability(22).is_none());
}
