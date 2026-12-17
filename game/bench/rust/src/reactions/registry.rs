//! Generated TS membership, indexed once by native vocabulary. Card logic
//! still owns conditions and effects. Optional target checks never gate a
//! manual match. No JSON lookups or string sets in the simulation loop.
use crate::catalog;
use crate::deal::CardId;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rules {
    count: usize,
    install: Vec<String>,
    encounter: Vec<String>,
    rez: Vec<String>,
    steal: Vec<String>,
    score: Vec<String>,
    trash: Vec<String>,
    stolen_active: Vec<String>,
    on: BTreeMap<String, Vec<String>>,
    when: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Triggers {
    pub install: bool,
    pub encounter: bool,
    pub rez: bool,
    pub on_rez: bool,
    pub on_encounter: bool,
    pub on_before_encounter: bool,
    pub on_before_damage: bool,
    pub on_before_approach: bool,
    pub on_bypass: bool,
    pub on_install: bool,
    pub steal: bool,
    pub score: bool,
    pub on_score: bool,
    pub when_score: bool,
    pub trash: bool,
    pub on_trash: bool,
    pub stolen_active: bool,
    pub on_steal: bool,
    pub on_turn_start: bool,
    pub on_action_end: bool,
    pub on_purge: bool,
    pub on_turn_end: bool,
    pub on_run_end: bool,
    pub on_success: bool,
    pub on_breach: bool,
    pub on_pass_ice: bool,
    pub when_steal: bool,
}

static INDEX: LazyLock<Vec<Triggers>> = LazyLock::new(|| {
    let rules: Rules = serde_json::from_str(include_str!("../../reactions_registry.json"))
        .expect("invalid reactions registry");
    assert_eq!(rules.count, catalog::count(), "stale reactions registry");
    let mut index = vec![Triggers::default(); rules.count + 1];
    let mut mark = |ids: &[String], set: fn(&mut Triggers)| {
        for id in ids {
            set(&mut index[catalog::id(id).expect("unregistered reaction source") as usize]);
        }
    };
    mark(&rules.install, |t| t.install = true);
    mark(&rules.encounter, |t| t.encounter = true);
    mark(&rules.rez, |t| t.rez = true);
    mark(&rules.on["rez"], |t| t.on_rez = true);
    mark(&rules.on["encounter"], |t| t.on_encounter = true);
    mark(&rules.on["beforeEncounter"], |t| {
        t.on_before_encounter = true
    });
    mark(&rules.on["beforeApproach"], |t| t.on_before_approach = true);
    mark(&rules.on["beforeDamage"], |t| t.on_before_damage = true);
    mark(&rules.on["bypass"], |t| t.on_bypass = true);
    mark(&rules.on["install"], |t| t.on_install = true);
    mark(&rules.steal, |t| t.steal = true);
    mark(&rules.score, |t| t.score = true);
    mark(&rules.on["score"], |t| t.on_score = true);
    mark(&rules.when["score"], |t| t.when_score = true);
    mark(&rules.trash, |t| t.trash = true);
    mark(&rules.on["trash"], |t| t.on_trash = true);
    mark(&rules.stolen_active, |t| t.stolen_active = true);
    mark(&rules.on["steal"], |t| t.on_steal = true);
    mark(&rules.on["turnStart"], |t| t.on_turn_start = true);
    mark(&rules.on["actionEnd"], |t| t.on_action_end = true);
    mark(&rules.on["purge"], |t| t.on_purge = true);
    mark(&rules.on["turnEnd"], |t| t.on_turn_end = true);
    mark(&rules.on["runEnd"], |t| t.on_run_end = true);
    mark(&rules.on["success"], |t| t.on_success = true);
    mark(&rules.on["breach"], |t| t.on_breach = true);
    mark(&rules.on["passIce"], |t| t.on_pass_ice = true);
    mark(&rules.when["steal"], |t| t.when_steal = true);
    index
});

pub(crate) fn triggers(id: CardId) -> Triggers {
    INDEX[id as usize]
}
