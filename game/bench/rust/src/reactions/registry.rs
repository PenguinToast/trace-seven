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

/// Each native rule binds the printed side and kind, the presence of a
/// matching predicate, and the dispatch used by the collector. Consume both
/// TS lists exactly once so duplicates and unhandled entries fail closed.
fn register<T: Copy>(
    rules: &Rules,
    index: &mut [Triggers],
    event: &str,
    sources: &[(&str, Side, Kind, bool, T)],
    assign: fn(&mut Triggers, T),
) -> Result<(), String> {
    let mut on = rules.on.get(event).cloned().unwrap_or_default();
    let mut when = rules.when.get(event).cloned().unwrap_or_default();
    for &(name, side, kind, conditional, listener) in sources {
        let id = catalog::id(name)?;
        let card = catalog::card(id);
        if (card.side, card.kind) != (side, kind) {
            return Err(format!("Unexpected {event} source type for {name}"));
        }
        let Some(i) = on.iter().position(|s| s == name) else {
            return Err(format!("Missing {event} listener for {name}"));
        };
        on.swap_remove(i);
        if conditional {
            let Some(i) = when.iter().position(|s| s == name) else {
                return Err(format!("Missing {event} condition for {name}"));
            };
            when.swap_remove(i);
        }
        assign(&mut index[id as usize], listener);
    }
    if let Some(id) = on.first().or(when.first()) {
        return Err(format!("Unhandled {event} listener or condition for {id}"));
    }
    Ok(())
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
    register(rules, index, "runStart", &sources, |t, listener| {
        t.run_start = Some(listener);
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstallZone {
    Identity,
    Rig,
    Root,
    DelayedHeap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Install {
    Teia,
    Avgustina,
    Az,
    Bangun,
    Bling,
    Cookbook,
    Talut,
    Testing,
    Hiram,
    Groove,
    Keiko,
    Shelter,
    LilyPad,
    Masterwork,
    Nihilist,
    Topan,
    Tranquility,
}

impl Install {
    /// The side of the entering card is independent of the turn and the
    /// listener's owner. In particular, Shelter sees Corp root installs.
    fn route(self) -> (InstallZone, Side) {
        use Install::*;
        use InstallZone::*;
        use Side::*;
        match self {
            Teia | Bangun => (Identity, Corp),
            Az | Hiram | Topan => (Identity, Runner),
            Tranquility => (Root, Corp),
            Groove => (DelayedHeap, Runner),
            Shelter => (Rig, Corp),
            Avgustina | Bling | Cookbook | Talut | Testing | Keiko | LilyPad | Masterwork
            | Nihilist => (Rig, Runner),
        }
    }
}

fn register_install(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    use Install::*;
    use Kind::{Event, Hardware, Identity, Resource, Upgrade};
    use Side::{Corp, Runner};
    let sources = [
        ("a_teia_ip_recovery", Corp, Identity, true, Teia),
        ("avgustina_ivanovskaya", Runner, Resource, true, Avgustina),
        (
            "az_mccaffrey_mechanical_prodigy",
            Runner,
            Identity,
            true,
            Az,
        ),
        ("bangun_when_disaster_strikes", Corp, Identity, true, Bangun),
        ("bling", Runner, Hardware, true, Bling),
        ("cookbook", Runner, Resource, true, Cookbook),
        ("cybertrooper_talut", Runner, Resource, true, Talut),
        ("environmental_testing", Runner, Resource, true, Testing),
        (
            "hiram_0mission_svensson_shadow_of_the_past",
            Runner,
            Identity,
            true,
            Hiram,
        ),
        ("in_the_groove", Runner, Event, true, Groove),
        ("keiko", Runner, Hardware, true, Keiko),
        ("lago_paranoa_shelter", Runner, Resource, true, Shelter),
        ("lilypad", Runner, Hardware, true, LilyPad),
        ("masterwork_v37", Runner, Hardware, true, Masterwork),
        ("the_nihilist", Runner, Resource, true, Nihilist),
        ("topan_ormas_leader", Runner, Identity, true, Topan),
        ("tranquility_home_grid", Corp, Upgrade, true, Tranquility),
    ];
    register(rules, index, "install", &sources, |t, listener| {
        t.on_install = Some(listener);
    })
}

pub(crate) fn on_install(id: CardId, zone: InstallZone, installed: Side) -> Option<Install> {
    triggers(id)
        .on_install
        .filter(|listener| listener.route() == (zone, installed))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RezSource {
    Identity(Side),
    Hosted,
    Ice,
    Root,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rez {
    Barry,
    Brasilia,
    Harvester,
    Echo,
    Saci,
    Thunderbolt,
    Prototype,
}

impl Rez {
    /// Narrow by the listener's location and the type of the rezzed card.
    /// Only Echo and Working Prototype also match a root rez. Echo's
    /// harmonic check is part of its effect, not a matching predicate.
    fn matches(self, source: RezSource, ice: bool) -> bool {
        use Rez::*;
        use RezSource::*;
        match self {
            Barry => ice && source == Identity(Side::Runner),
            Thunderbolt => ice && source == Identity(Side::Corp),
            Saci => ice && source == Hosted,
            Brasilia | Harvester => ice && source == Root,
            Prototype => source == Root,
            Echo => source == Ice,
        }
    }
}

fn register_rez(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    use Kind::{Asset, Ice, Identity, Program, Upgrade};
    use Rez::*;
    use Side::{Corp, Runner};
    let sources = [
        (crate::rig::offers::BARRY, Runner, Identity, true, Barry),
        ("brasilia_government_grid", Corp, Upgrade, true, Brasilia),
        ("cybersand_harvester", Corp, Asset, true, Harvester),
        ("echo", Corp, Ice, false, Echo),
        ("saci", Runner, Program, true, Saci),
        (
            "thunderbolt_armaments_peace_through_power",
            Corp,
            Identity,
            true,
            Thunderbolt,
        ),
        ("working_prototype", Corp, Asset, false, Prototype),
    ];
    register(rules, index, "rez", &sources, |t, listener| {
        t.on_rez = Some(listener);
    })
}

pub(crate) fn on_rez(id: CardId, source: RezSource, ice: bool) -> Option<Rez> {
    triggers(id)
        .on_rez
        .filter(|listener| listener.matches(source, ice))
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Triggers {
    pub run_start: Option<RunStart>,
    pub install: bool,
    pub encounter: bool,
    pub rez: bool,
    on_rez: Option<Rez>,
    pub on_encounter: bool,
    pub on_before_encounter: bool,
    pub on_before_damage: bool,
    pub on_before_approach: bool,
    pub on_bypass: bool,
    on_install: Option<Install>,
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
    mark(&rules.on["encounter"], |t| t.on_encounter = true);
    mark(&rules.on["beforeEncounter"], |t| {
        t.on_before_encounter = true
    });
    mark(&rules.on["beforeApproach"], |t| t.on_before_approach = true);
    mark(&rules.on["beforeDamage"], |t| t.on_before_damage = true);
    mark(&rules.on["bypass"], |t| t.on_bypass = true);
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
    let registration = register_run_start(&rules, &mut index)
        .and_then(|()| register_install(&rules, &mut index))
        .and_then(|()| register_rez(&rules, &mut index));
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

    fn snapshot() -> Rules {
        serde_json::from_str(include_str!("../../reactions_registry.json")).unwrap()
    }

    #[test]
    fn rez_listener_route_is_independent_of_the_cards_own_rez_effect() {
        use RezSource::*;
        let id = |name| catalog::id(name).unwrap();
        let echo = id("echo");
        assert_eq!(on_rez(echo, Ice, false), Some(Rez::Echo));
        assert_eq!(on_rez(echo, Ice, true), Some(Rez::Echo));
        assert_eq!(on_rez(echo, Root, true), None);
        assert!(!triggers(echo).rez);
        let harvester = id("cybersand_harvester");
        assert_eq!(on_rez(harvester, Root, true), Some(Rez::Harvester));
        assert_eq!(on_rez(harvester, Root, false), None);
        let campaign = id("nico_campaign");
        assert!(triggers(campaign).rez);
        assert_eq!(on_rez(campaign, Root, false), None);
    }

    #[test]
    fn rez_refuses_unregistered_listeners_and_changed_conditions() {
        let check = |r: &Rules| register_rez(r, &mut vec![Triggers::default(); r.count + 1]);
        let mut added = snapshot();
        added
            .on
            .get_mut("rez")
            .unwrap()
            .push("nico_campaign".into());
        assert!(check(&added).unwrap_err().contains("nico_campaign"));
        let mut dropped = snapshot();
        dropped
            .when
            .get_mut("rez")
            .unwrap()
            .retain(|id| id != "saci");
        assert!(check(&dropped).unwrap_err().contains("saci"));
        let mut changed = snapshot();
        changed.when.get_mut("rez").unwrap().push("echo".into());
        assert!(check(&changed).unwrap_err().contains("echo"));
    }

    #[test]
    fn install_listener_requires_its_zone_and_installing_side() {
        use InstallZone::*;
        use Side::*;
        let id = |name| catalog::id(name).unwrap();
        let shelter = id("lago_paranoa_shelter");
        assert_eq!(on_install(shelter, Rig, Corp), Some(Install::Shelter));
        assert_eq!(on_install(shelter, Rig, Runner), None);
        assert_eq!(on_install(shelter, Root, Corp), None);
        let groove = id("in_the_groove");
        assert_eq!(
            on_install(groove, DelayedHeap, Runner),
            Some(Install::Groove)
        );
        assert_eq!(on_install(groove, Rig, Runner), None);
        let console = id("masterwork_v37");
        assert_eq!(on_install(console, Rig, Runner), Some(Install::Masterwork));
        assert_eq!(triggers(console).run_start, Some(RunStart::Masterwork));
        assert!(!triggers(console).install);
        let stoke = id("stoke_the_embers");
        assert!(triggers(stoke).install);
        assert_eq!(on_install(stoke, Root, Corp), None);
    }

    #[test]
    fn install_refuses_duplicate_listeners_and_missing_conditions() {
        let check = |rules: &Rules| {
            register_install(rules, &mut vec![Triggers::default(); rules.count + 1])
        };
        let mut duplicate = snapshot();
        duplicate
            .on
            .get_mut("install")
            .unwrap()
            .push("lilypad".into());
        assert!(check(&duplicate).unwrap_err().contains("lilypad"));
        let mut missing = snapshot();
        missing
            .when
            .get_mut("install")
            .unwrap()
            .retain(|id| id != "keiko");
        assert!(check(&missing).unwrap_err().contains("keiko"));
    }

    #[test]
    fn run_start_fails_closed_for_new_listeners_or_changed_matching_conditions() {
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
