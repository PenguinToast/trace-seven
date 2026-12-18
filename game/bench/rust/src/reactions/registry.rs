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
    access: Vec<String>,
    empty: Vec<String>,
    install: Vec<String>,
    encounter: Vec<String>,
    rez: Vec<String>,
    steal: Vec<String>,
    score: Vec<String>,
    trash: Vec<String>,
    stolen_active: Vec<String>,
    persistent: BTreeMap<String, Vec<String>>,
    discard: BTreeMap<String, Vec<String>>,
    once_per_trash: Vec<String>,
    on: BTreeMap<String, Vec<String>>,
    when: BTreeMap<String, Vec<String>>,
}

/// All printed effects, including families that still have their own
/// collectors. A source normally has zero or one, so scan the short slice
/// for this print instead of hashing strings on every queued occurrence.
#[derive(Debug)]
pub(super) struct Ability {
    event: String,
    pub intrinsic: bool,
    pub persistent: bool,
    pub discard: bool,
    pub once_per_trash: bool,
}

impl Rules {
    fn abilities(&self) -> Result<Vec<Vec<Ability>>, String> {
        let mut cards: Vec<Vec<Ability>> = (0..=self.count).map(|_| Vec::new()).collect();
        let intrinsic = [
            ("access", &self.access),
            ("empty", &self.empty),
            ("install", &self.install),
            ("encounter", &self.encounter),
            ("rez", &self.rez),
            ("score", &self.score),
            ("steal", &self.steal),
            ("trash", &self.trash),
        ];
        for (event, names, intrinsic) in intrinsic
            .into_iter()
            .map(|(e, n)| (e, n, true))
            .chain(self.on.iter().map(|(e, n)| (e.as_str(), n, false)))
        {
            for name in names {
                let keys = &mut cards[catalog::id(name)? as usize];
                // Window entries currently identify a rule by print and
                // event. Do not guess if a future card has both forms.
                if keys.iter().any(|key| key.event == event) {
                    return Err(format!("Ambiguous {event} reaction for {name}"));
                }
                keys.push(Ability {
                    event: event.to_owned(),
                    intrinsic,
                    persistent: false,
                    discard: false,
                    once_per_trash: false,
                });
            }
        }
        for (event, names) in &self.when {
            for name in names {
                let keys = &cards[catalog::id(name)? as usize];
                let matched = keys.iter().any(|k| {
                    if event == "selfTrash" {
                        k.event == "trash" && k.intrinsic
                    } else {
                        k.event == *event
                    }
                });
                if !matched {
                    return Err(format!("Orphan {event} condition for {name}"));
                }
            }
        }
        let mut mark = |name: &str, event: &str, field: fn(&mut Ability) -> &mut bool| {
            let key = cards[catalog::id(name)? as usize]
                .iter_mut()
                .find(|k| k.event == event && !k.intrinsic)
                .ok_or_else(|| format!("Missing {event} listener for {name}"))?;
            if std::mem::replace(field(key), true) {
                return Err(format!("Repeated {event} exception for {name}"));
            }
            Ok(())
        };
        for (name, events) in &self.persistent {
            for e in events {
                mark(name, e, |k| &mut k.persistent)?;
            }
        }
        for (name, events) in &self.discard {
            for e in events {
                mark(name, e, |k| &mut k.discard)?;
            }
        }
        for name in &self.once_per_trash {
            mark(name, "trash", |k| &mut k.once_per_trash)?;
        }
        Ok(cards)
    }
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

// Keep the dispatch key and its one expected printed definition together.
// The enum makes a handler match exhaustive. The registration pass also
// checks the reverse direction, from the TS list back to these keys.
macro_rules! listeners {
    ($name:ident, $load:ident, $field:ident, $event:literal;
        $($variant:ident => ($id:expr, $side:ident, $kind:ident, $when:literal)),+ $(,)?
    ) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum $name {
            $($variant),+
        }

        fn $load(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
            let sources = [
                $(($id, Side::$side, Kind::$kind, $when, $name::$variant)),+
            ];
            register(rules, index, $event, &sources, |t, rule| t.$field = Some(rule))
        }
    };
}

listeners! { PassIce, register_pass_ice, on_pass_ice, "passIce";
    Congratulations => ("congratulations", Corp, Ice, true),
    Phoneutria => ("phoneutria", Corp, Ice, true),
    Pichacao => ("pichacao", Runner, Program, true),
    Sipa => ("sipa", Runner, Program, true),
    Sisyphus => ("sisyphus_protocol", Corp, Agenda, true),
    TatuBola => ("tatu_bola", Corp, Ice, true),
    Vertigo => ("vertigo", Corp, Ice, true),
    VirtualServiceAgent => ("virtual_service_agent", Corp, Ice, true),
}

listeners! { RunStart, register_run_start, run_start, "runStart";
    Padma => ("captain_padma_isbister_intrepid_explorer", Runner, Identity, true),
    Front => ("front_company", Corp, Asset, true),
    Knickknack => ("knickknack_obrian", Runner, Resource, true),
    Laboratory => ("lightning_laboratory", Corp, Agenda, true),
    Masterwork => ("masterwork_v37", Runner, Hardware, false),
    Methuselah => ("methuselah", Runner, Hardware, false),
    QLoop => ("prognostic_q_loop", Runner, Hardware, true),
    SideHustle => ("side_hustle", Runner, Resource, false),
    Stegodon => ("stegodon_mk_iv", Corp, Agenda, true),
    Sync => ("sync_rerouting", Corp, Operation, false),
    Tiered => ("tiered_subscription", Corp, Asset, true),
    Tributary => ("tributary", Corp, Ice, true),
    WindowOfOpportunity => ("window_of_opportunity", Runner, Event, false),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstallZone {
    Identity,
    Rig,
    Root,
    DelayedHeap,
}

listeners! { Install, register_install, on_install, "install";
    Teia => ("a_teia_ip_recovery", Corp, Identity, true),
    Avgustina => ("avgustina_ivanovskaya", Runner, Resource, true),
    Az => ("az_mccaffrey_mechanical_prodigy", Runner, Identity, true),
    Bangun => ("bangun_when_disaster_strikes", Corp, Identity, true),
    Bling => ("bling", Runner, Hardware, true),
    Cookbook => ("cookbook", Runner, Resource, true),
    Talut => ("cybertrooper_talut", Runner, Resource, true),
    Testing => ("environmental_testing", Runner, Resource, true),
    Hiram => ("hiram_0mission_svensson_shadow_of_the_past", Runner, Identity, true),
    Groove => ("in_the_groove", Runner, Event, true),
    Keiko => ("keiko", Runner, Hardware, true),
    Shelter => ("lago_paranoa_shelter", Runner, Resource, true),
    LilyPad => ("lilypad", Runner, Hardware, true),
    Masterwork => ("masterwork_v37", Runner, Hardware, true),
    Nihilist => ("the_nihilist", Runner, Resource, true),
    Topan => ("topan_ormas_leader", Runner, Identity, true),
    Tranquility => ("tranquility_home_grid", Corp, Upgrade, true),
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

listeners! { Rez, register_rez, on_rez, "rez";
    Barry => (crate::rig::offers::BARRY, Runner, Identity, true),
    Brasilia => ("brasilia_government_grid", Corp, Upgrade, true),
    Harvester => ("cybersand_harvester", Corp, Asset, true),
    Echo => ("echo", Corp, Ice, false),
    Saci => ("saci", Runner, Program, true),
    Thunderbolt => ("thunderbolt_armaments_peace_through_power", Corp, Identity, true),
    Prototype => ("working_prototype", Corp, Asset, false),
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

pub(crate) fn on_rez(id: CardId, source: RezSource, ice: bool) -> Option<Rez> {
    triggers(id)
        .on_rez
        .filter(|listener| listener.matches(source, ice))
}

listeners! { Steal, register_steal, on_steal, "steal";
    Cacophony => ("cacophony", Runner, Resource, true),
    Daeg => ("daeg_first_net_cat", Runner, Resource, false),
    Divested => ("divested_trust", Corp, Agenda, false),
    Epiphany => ("epiphany_analytica_nations_undivided", Corp, Identity, true),
    Fencer => ("fencer_fueno", Runner, Resource, false),
    Hermes => ("hermes", Runner, Hardware, false),
    Lamplighter => ("lamplighter", Corp, Ice, true),
    Mystic => ("mystic_maemi", Runner, Resource, false),
    Nanuq => ("nanuq", Runner, Program, false),
    Paladin => ("paladin_poemu", Runner, Resource, false),
    Pantograph => ("pantograph", Runner, Hardware, false),
    Perfect => ("perfect_recall", Corp, Upgrade, true),
    Phat => ("phat_gioan_baotixita", Corp, Asset, true),
    Poetri => ("poetri_luxury_brands_all_the_rage", Corp, Identity, false),
    Tao => ("tao_salonga_telepresence_magician", Runner, Identity, false),
    RedRoom => ("the_red_room", Corp, Upgrade, true),
    Thule => ("thule_subsea_safety_below", Corp, Identity, false),
    Trickster => ("trickster_taka", Runner, Resource, false),
    Tucana => ("tucana", Corp, Upgrade, true),
    Vera => ("vera_ivanovna_shuyskaya", Corp, Asset, false),
}

listeners! { ScoreListener, register_score, on_score, "score";
    Daeg => ("daeg_first_net_cat", Runner, Resource, false),
    Djupstad => ("djupstad_grid", Corp, Upgrade, true),
    Precision => ("haas_bioroid_precision_design", Corp, Identity, false),
    Hermes => ("hermes", Runner, Hardware, false),
    Issuaq => ("issuaq_adaptics_sustaining_diversity", Corp, Identity, true),
    Lamplighter => ("lamplighter", Corp, Ice, true),
    Magistrate => ("magistrate_revontulet", Corp, Asset, false),
    Malapert => ("malapert_data_vault", Corp, Upgrade, true),
    Marrow => ("marrow", Runner, Hardware, false),
    Nanuq => ("nanuq", Runner, Program, false),
    Pantograph => ("pantograph", Runner, Hardware, false),
    Perfect => ("perfect_recall", Corp, Upgrade, true),
    Phat => ("phat_gioan_baotixita", Corp, Asset, true),
    Poetri => ("poetri_luxury_brands_all_the_rage", Corp, Identity, false),
    Salvo => ("salvo_testing", Corp, Agenda, false),
    Tao => ("tao_salonga_telepresence_magician", Runner, Identity, false),
    Powers => ("the_powers_that_be", Corp, Asset, false),
    RedRoom => ("the_red_room", Corp, Upgrade, true),
    Tucana => ("tucana", Corp, Upgrade, true),
    Vera => ("vera_ivanovna_shuyskaya", Corp, Asset, false),
    Word => (crate::rig::companions::WORD, Runner, Resource, true),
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
    pub on_score: Option<ScoreListener>,
    pub trash: bool,
    pub on_trash: bool,
    pub stolen_active: bool,
    pub on_steal: Option<Steal>,
    pub on_turn_start: bool,
    pub on_action_end: bool,
    pub on_purge: bool,
    pub on_turn_end: bool,
    pub on_run_end: bool,
    pub on_success: bool,
    pub on_breach: bool,
    pub on_pass_ice: Option<PassIce>,
}

struct Index {
    cards: Vec<Triggers>,
    abilities: Result<Vec<Vec<Ability>>, String>,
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
    mark(&rules.trash, |t| t.trash = true);
    mark(&rules.on["trash"], |t| t.on_trash = true);
    mark(&rules.stolen_active, |t| t.stolen_active = true);
    mark(&rules.on["turnStart"], |t| t.on_turn_start = true);
    mark(&rules.on["actionEnd"], |t| t.on_action_end = true);
    mark(&rules.on["purge"], |t| t.on_purge = true);
    mark(&rules.on["turnEnd"], |t| t.on_turn_end = true);
    mark(&rules.on["runEnd"], |t| t.on_run_end = true);
    mark(&rules.on["success"], |t| t.on_success = true);
    mark(&rules.on["breach"], |t| t.on_breach = true);
    let abilities = register_run_start(&rules, &mut index)
        .and_then(|()| register_pass_ice(&rules, &mut index))
        .and_then(|()| register_install(&rules, &mut index))
        .and_then(|()| register_rez(&rules, &mut index))
        .and_then(|()| register_steal(&rules, &mut index))
        .and_then(|()| register_score(&rules, &mut index))
        .and_then(|()| rules.abilities());
    Index {
        cards: index,
        abilities,
    }
});

/// Refuse a mismatched binary before the first deal, even if the missing
/// source would never appear in a particular pair of registrations.
pub(crate) fn validate_sources() -> Result<(), String> {
    INDEX.abilities.as_ref().map(|_| ()).map_err(Clone::clone)
}

pub(super) fn ability(id: CardId, event: &str) -> Option<&'static Ability> {
    INDEX
        .abilities
        .as_ref()
        .ok()?
        .get(id as usize)?
        .iter()
        .find(|k| k.event == event)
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
    fn conditions_cover_both_intrinsics_and_listeners_but_never_stand_alone() {
        let mut rules = snapshot();
        rules.abilities().unwrap();
        rules.trash.retain(|name| name != "strike_fund");
        assert!(rules.abilities().unwrap_err().contains("selfTrash"));
        let mut rules = snapshot();
        rules
            .on
            .get_mut("rez")
            .unwrap()
            .push("nico_campaign".to_owned());
        assert!(rules.abilities().unwrap_err().contains("Ambiguous rez"));
        let mut rules = snapshot();
        rules
            .persistent
            .get_mut("tucana")
            .unwrap()
            .push("runStart".into());
        assert!(rules.abilities().unwrap_err().contains("runStart"));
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
    fn pass_ice_checks_each_print_and_its_matching_condition() {
        let check = |rules: &Rules| {
            register_pass_ice(rules, &mut vec![Triggers::default(); rules.count + 1])
        };
        check(&snapshot()).unwrap();
        let mut added = snapshot();
        added.on.get_mut("passIce").unwrap().push("anemone".into());
        assert!(check(&added).unwrap_err().contains("anemone"));
        let mut missing = snapshot();
        missing
            .when
            .get_mut("passIce")
            .unwrap()
            .retain(|id| id != "sipa");
        assert!(check(&missing).unwrap_err().contains("sipa"));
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
