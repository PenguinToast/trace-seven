//! Generated TS membership, indexed once by native vocabulary. Card logic
//! still owns conditions and effects. Optional target checks never gate a
//! manual match. No JSON lookups or string sets in the simulation loop.
use crate::catalog::{self, Kind, Side};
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

/// Native dispatch for all sources in the printed runStart registry. The
/// accompanying condition flag means TS has a `when` at matching time.
/// Optional decisions made later by the effect do not count as conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunStart {
    Padma,
    Front,
    Knickknack,
    Laboratory,
    Masterwork,
    Methuselah,
    QLoop,
    SideHustle,
    Stegodon,
    Sync,
    Tiered,
    Tributary,
    WindowOfOpportunity,
}

fn register_run_start(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    use Kind::{Agenda, Asset, Event, Hardware, Ice, Identity, Operation, Resource};
    use RunStart::*;
    use Side::{Corp, Runner};
    let sources = [
        (
            "captain_padma_isbister_intrepid_explorer",
            Runner,
            Identity,
            true,
            Padma,
        ),
        ("front_company", Corp, Asset, true, Front),
        ("knickknack_obrian", Runner, Resource, true, Knickknack),
        ("lightning_laboratory", Corp, Agenda, true, Laboratory),
        ("masterwork_v37", Runner, Hardware, false, Masterwork),
        ("methuselah", Runner, Hardware, false, Methuselah),
        ("prognostic_q_loop", Runner, Hardware, true, QLoop),
        ("side_hustle", Runner, Resource, false, SideHustle),
        ("stegodon_mk_iv", Corp, Agenda, true, Stegodon),
        ("sync_rerouting", Corp, Operation, false, Sync),
        ("tiered_subscription", Corp, Asset, true, Tiered),
        ("tributary", Corp, Ice, true, Tributary),
        (
            "window_of_opportunity",
            Runner,
            Event,
            false,
            WindowOfOpportunity,
        ),
    ];
    let mut on = rules.on.get("runStart").cloned().unwrap_or_default();
    let mut when = rules.when.get("runStart").cloned().unwrap_or_default();
    for (name, side, kind, conditional, listener) in sources {
        let id = catalog::id(name)?;
        let card = catalog::card(id);
        if (card.side, card.kind) != (side, kind) {
            return Err(format!("Unexpected runStart source type for {name}"));
        }
        let Some(i) = on.iter().position(|s| s == name) else {
            return Err(format!("Missing runStart listener for {name}"));
        };
        on.swap_remove(i);
        if conditional {
            let Some(i) = when.iter().position(|s| s == name) else {
                return Err(format!("Missing runStart condition for {name}"));
            };
            when.swap_remove(i);
        }
        index[id as usize].run_start = Some(listener);
    }
    if let Some(id) = on.first().or(when.first()) {
        return Err(format!("Unhandled runStart listener or condition for {id}"));
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Triggers {
    pub run_start: Option<RunStart>,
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

struct Index {
    cards: Vec<Triggers>,
    registration: Result<(), String>,
}

static INDEX: LazyLock<Index> = LazyLock::new(|| {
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
    let registration = register_run_start(&rules, &mut index);
    Index {
        cards: index,
        registration,
    }
});

/// Refuse a mismatched binary before the first deal, even if the missing
/// source would never appear in a particular pair of registrations.
pub(crate) fn validate_sources() -> Result<(), String> {
    INDEX.registration.clone()
}

pub(crate) fn triggers(id: CardId) -> Triggers {
    INDEX.cards[id as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_start_fails_closed_for_new_listeners_or_changed_matching_conditions() {
        let snapshot = || -> Rules {
            serde_json::from_str(include_str!("../../reactions_registry.json")).unwrap()
        };
        let check = |rules: &Rules| {
            let mut index = vec![Triggers::default(); rules.count + 1];
            register_run_start(rules, &mut index)
        };
        check(&snapshot()).unwrap();
        let mut added = snapshot();
        added
            .on
            .get_mut("runStart")
            .unwrap()
            .push("the_class_act".into());
        assert!(check(&added).unwrap_err().contains("the_class_act"));
        let mut removed = snapshot();
        removed
            .on
            .get_mut("runStart")
            .unwrap()
            .retain(|id| id != "methuselah");
        assert!(check(&removed).unwrap_err().contains("methuselah"));
        let mut changed = snapshot();
        changed
            .when
            .get_mut("runStart")
            .unwrap()
            .push("side_hustle".into());
        assert!(check(&changed).unwrap_err().contains("side_hustle"));
        let mut missing = snapshot();
        missing
            .when
            .get_mut("runStart")
            .unwrap()
            .retain(|id| id != "tributary");
        assert!(check(&missing).unwrap_err().contains("tributary"));
    }
}
