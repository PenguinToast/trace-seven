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
    empty_identities: Vec<String>,
    access: Vec<String>,
    empty: Vec<String>,
    install: Vec<String>,
    encounter: Vec<String>,
    rez: Vec<String>,
    steal: Vec<String>,
    score: Vec<String>,
    trash: Vec<String>,
    faceup: Vec<String>,
    stolen_active: Vec<String>,
    persistent: BTreeMap<String, Vec<String>>,
    discard: BTreeMap<String, Vec<String>>,
    once_per_trash: Vec<String>,
    paid_prevention: Vec<String>,
    on: BTreeMap<String, Vec<String>>,
    when: BTreeMap<String, Vec<String>>,
}

/// All printed effects, including families that still have their own
/// collectors. A source normally has zero or one, so scan the short slice
/// for this print instead of hashing strings on every queued occurrence.
#[derive(Debug, Default)]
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
                    ..Ability::default()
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
    // The TS when.encounter list also gates two printed ice instructions.
    // They never enter the listener tape. Account for their predicates once
    // without ignoring a new, duplicated or removed condition.
    if event == "encounter" {
        for name in ["jaguarundi", "starlit_knight"] {
            let Some(i) = when
                .iter()
                .position(|s| s == name && rules.encounter.contains(s))
            else {
                return Err(format!("Missing intrinsic encounter condition for {name}"));
            };
            when.swap_remove(i);
        }
    }
    // Access predicates also gate intrinsic text on the accessed card.
    // Those are dispatched separately, never as printed observers.
    if event == "access" {
        for name in [
            "angelique_garza_correa",
            "behold",
            "byte",
            "cerebral_overwriter",
            "chekist_scion",
            "ganked",
            "mr_hendrik",
            "urtica_cipher",
        ] {
            let Some(i) = when
                .iter()
                .position(|s| s == name && rules.access.contains(s))
            else {
                return Err(format!("Missing intrinsic access condition for {name}"));
            };
            when.swap_remove(i);
        }
    }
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

listeners! { BreakListener, register_break, on_break, "break";
    Flux => ("flux_capacitor", Runner, Program, true),
    Farmer => ("gold_farmer", Corp, Ice, true),
    Tailor => ("the_tungsten_tailor", Runner, Hardware, true),
}

listeners! { FullBreak, register_full_break, on_full_break, "fullBreak";
    Abaasy => ("abaasy", Runner, Program, true),
    Bukhgalter => ("bukhgalter", Runner, Program, true),
    Curupira => ("curupira", Runner, Program, true),
    Lethe => ("lethe", Corp, Ice, true),
    Lobisomem => ("lobisomem", Runner, Program, true),
    Makler => ("makler", Runner, Program, true),
    Orca => ("orca", Runner, Program, true),
}

listeners! { IceBreakClick, register_ice_break_click, on_ice_break_click, "iceBreakClick";
    Tyr => ("tyr", Corp, Ice, false),
}

listeners! { Fire, register_fire, on_fire, "fire";
    Raindrops => ("raindrops_cut_stone", Runner, Event, false),
}

listeners! { ApproachIce, register_approach_ice, on_approach_ice, "approachIce";
    Mitra => ("mitra_aman", Corp, Upgrade, true),
}

listeners! { ApproachServer, register_approach_server, on_approach_server, "approachServer";
    Anoetic => ("anoetic_void", Corp, Upgrade, true),
    Cayambe => ("cayambe_grid", Corp, Upgrade, true),
    Letheia => ("letheia_nisei", Corp, Upgrade, true),
    Manegarm => ("manegarm_skunkworks", Corp, Upgrade, true),
    Nanisivik => ("nanisivik_grid", Corp, Upgrade, true),
}

listeners! { EncounterEnd, register_encounter_end, on_encounter_end, "encounterEnd";
    Cloud => ("cloud_eater", Corp, Ice, true),
    Dragon => ("gamedragon_pro", Runner, Hardware, true),
    Seeker => ("knowledge_seeker", Corp, Ice, true),
}

listeners! { Tag, register_tag, on_tag, "tag";
    Reality => ("nbn_reality_plus", Corp, Identity, true),
    Privileged => ("privileged_access", Runner, Event, true),
    Sebastiao => ("sebastiao_souza_pessoa_activist_organizer", Runner, Identity, true),
}

listeners! { RemoveTag, register_remove_tag, on_remove_tag, "removeTag";
    Amanuensis => ("amanuensis", Runner, Hardware, true),
    Synapse => ("synapse_global_faster_than_thought", Corp, Identity, true),
    Valentina => ("valentina_ferreira_carvalho", Runner, Resource, true),
}

listeners! { Trash, register_trash, on_trash, "trash";
    Trend => ("aggressive_trendsetting", Corp, Agenda, true),
    Aniccam => ("aniccam", Runner, Hardware, true),
    Clones => ("au_co_the_gold_standard_in_clones", Corp, Identity, true),
    Buffer => ("buffer_drive", Runner, Hardware, true),
    Cacophony => ("cacophony", Runner, Resource, true),
    Demolisher => ("demolisher", Runner, Hardware, true),
    Epiphany => ("epiphany_analytica_nations_undivided", Corp, Identity, true),
    Hiram => ("hiram_0mission_svensson_shadow_of_the_past", Runner, Identity, true),
    Hostile => ("hostile_architecture", Corp, Asset, true),
    Nuvem => ("nuvem_sa_law_of_the_land", Corp, Identity, true),
    Ob => ("ob_superheavy_logistics_extract_export_excel", Corp, Identity, true),
    Saisentan => ("saisentan", Corp, Ice, true),
    Badge => ("solidarity_badge", Runner, Hardware, true),
    Resonator => ("storgotic_resonator", Corp, Asset, true),
    Yakov => ("yakov_erikovich_avdakov", Corp, Upgrade, true),
}

listeners! { DamageListener, register_damage, on_damage, "damage";
    Clones => ("au_co_the_gold_standard_in_clones", Corp, Identity, true),
    Esa => ("esa_afontov_eco_insurrectionist", Runner, Identity, true),
}

listeners! { BeforeDraw, register_before_draw, on_before_draw, "beforeDraw";
    ClassAct => ("the_class_act", Runner, Resource, true),
}

listeners! { AccessListener, register_access, on_access, "access";
    Bangun => ("bangun_when_disaster_strikes", Corp, Identity, true),
    Charm => ("charm_offensive", Runner, Event, true),
}

listeners! { AccessCount, register_access_count, on_access_count, "accessCount";
    PrettyMary => ("pretty_mary_da_silva", Runner, Resource, true),
}

listeners! { AccessTrash, register_access_trash, on_access_trash, "accessTrash";
    Audrey => ("audrey_v2", Runner, Program, false),
    Loup => ("rene_loup_arcemont_party_animal", Runner, Identity, true),
}

listeners! { ArchivesFlipped, register_flipped, on_flipped, "archivesFlipped";
    Nurse => ("nurse_hanh", Runner, Resource, true),
}

listeners! { BeforeArchivesAccess, register_before_archives, before_archives, "beforeArchivesAccess";
    Heliamphora => ("heliamphora", Runner, Program, true),
}

listeners! { Breach, register_breach, on_breach, "breach";
    Cupellation => ("cupellation", Runner, Program, true),
    Devadatta => ("devadatta_drone", Runner, Program, true),
    Eru => ("eru_ayase_pessoa", Runner, Resource, true),
    Manuel => ("manuel_lattes_de_moura", Runner, Resource, true),
    Mercury => ("mercury_chrome_libertador", Runner, Identity, true),
    Rotary => ("rotary", Runner, Hardware, true),
    Twinning => ("the_twinning", Runner, Resource, true),
    Wake => ("wake_implant_v2a_jrj", Runner, Hardware, true),
}

listeners! { ReplaceBreach, register_replacements, on_replace_breach, "replaceBreach";
    Beatriz => ("beatriz_friere_gonzalez", Runner, Resource, true),
    Burner => ("burner", Runner, Event, true),
    Cataloguer => ("cataloguer", Runner, Hardware, true),
    Chastushka => ("chastushka", Runner, Event, true),
    Eru => ("eru_ayase_pessoa", Runner, Resource, true),
    Khusyuk => ("khusyuk", Runner, Event, true),
    Pinhole => ("pinhole_threading", Runner, Event, false),
    Privileged => ("privileged_access", Runner, Event, true),
    Stargate => ("stargate", Runner, Program, true),
}

listeners! { RunEnd, register_end_listeners, on_run_end, "runEnd";
    Aircheck => ("aircheck", Runner, Event, true),
    Backup => ("always_have_a_backup_plan", Runner, Event, true),
    Amaze => ("amaze_amusements", Corp, Upgrade, true),
    Amelia => ("amelia_earhart", Runner, Resource, true),
    Arissana => ("arissana_rocha_nahu_street_artist", Runner, Identity, true),
    BetaBuild => ("beta_build", Runner, Event, true),
    Boomerang => ("boomerang", Runner, Hardware, true),
    Bravado => ("bravado", Runner, Event, false),
    Charm => ("charm_offensive", Runner, Event, false),
    Conduit => ("conduit", Runner, Program, true),
    Hannah => ("hannah_wheels_pilintra", Runner, Resource, true),
    InfoBounty => ("info_bounty", Runner, Resource, true),
    Kompromat => ("kompromat", Runner, Event, false),
    Mayfly => ("mayfly", Runner, Program, true),
    Raindrops => ("raindrops_cut_stone", Runner, Event, false),
    TrickShot => ("trick_shot", Runner, Event, true),
    Virtuoso => ("virtuoso", Runner, Hardware, true),
    WindowOfOpportunity => ("window_of_opportunity", Runner, Event, false),
    Zahya => (crate::identity::ZAHYA, Runner, Identity, true),
}

fn register_run_end(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    register_end_listeners(rules, index)?;
    // Amaze follows its server through a trash. Boomerang instead uses
    // a deferred occurrence: ordinary copies in the heap do not match.
    for name in &rules.on["runEnd"] {
        let listens = |map: &BTreeMap<String, Vec<String>>| {
            map.get(name)
                .is_some_and(|events| events.iter().any(|e| e == "runEnd"))
        };
        let persistent = index[catalog::id(name)? as usize].on_run_end == Some(RunEnd::Amaze);
        if listens(&rules.persistent) != persistent || listens(&rules.discard) {
            return Err(format!("Unexpected runEnd source lifetime for {name}"));
        }
    }
    Ok(())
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

listeners! { Success, register_success, on_success, "success";
    Adrian => ("adrian_seis", Corp, Upgrade, true),
    Argus => ("argus_crackdown", Corp, Operation, false),
    Bahia => ("bahia_bands", Runner, Event, false),
    Getaway => ("clean_getaway", Runner, Event, false),
    Cordyceps => ("cordyceps", Runner, Program, true),
    Quest => ("daily_quest", Corp, Asset, true),
    Detente => ("detente", Runner, Hardware, true),
    Dewi => (crate::identity::DEWI, Runner, Identity, true),
    Dreamnet => ("dreamnet", Runner, Resource, true),
    Earth => ("earth_station_sea_headquarters", Corp, Identity, true),
    Endurance => ("endurance", Runner, Hardware, true),
    Eye => ("eye_for_an_eye", Runner, Event, true),
    Finality => ("finality", Runner, Event, true),
    Manifold => ("hyoubu_precog_manifold", Corp, Operation, true),
    Illumination => ("illumination", Runner, Event, true),
    Depths => ("into_the_depths", Runner, Event, true),
    Jailbreak => ("jailbreak", Runner, Event, true),
    JoyRide => ("joy_ride", Runner, Event, true),
    Katorga => ("katorga_breakout", Runner, Event, false),
    Leech => ("leech", Runner, Program, true),
    LightTheFire => ("light_the_fire", Runner, Resource, true),
    Maglectric => ("maglectric_rapid_748_mod", Runner, Hardware, true),
    Melies => (crate::identity::MELIES, Corp, Identity, true),
    Safecracker => ("mu_safecracker", Runner, Hardware, true),
    Nebula => ("nebula_talent_management_making_stars", Corp, Identity, true),
    Nga => ("nga", Runner, Program, true),
    Sable => ("nyusha_sable_sintashta_symphonic_prodigy", Runner, Identity, true),
    PanWeave => ("pan_weave", Runner, Hardware, true),
    Pennyshaver => ("pennyshaver", Runner, Hardware, false),
    Pravdivost => ("pravdivost_consulting_political_solutions", Corp, Identity, true),
    RedTeam => ("red_team", Runner, Resource, true),
    Reduced => ("reduced_service", Corp, Upgrade, true),
    Ryo => ("ryo_phoenix_ono_out_of_the_ashes", Runner, Identity, true),
    Sacrifice => ("sacrifice_zone_expansion", Corp, Agenda, true),
    Stowaway => ("stowaway", Runner, Program, true),
    Tailgate => ("tailgate", Runner, Event, true),
    TakeADive => ("take_a_dive", Runner, Event, true),
    Transfer => ("transfer_of_wealth", Runner, Event, true),
    TrickShot => ("trick_shot", Runner, Event, true),
    Virtuoso => ("virtuoso", Runner, Hardware, true),
    Wake => ("wake_implant_v2a_jrj", Runner, Hardware, true),
    Whistleblower => ("whistleblower", Runner, Resource, false),
    WorldTree => ("world_tree", Runner, Program, true),
    Zenit => ("zenit_chip_jz_2mj", Runner, Hardware, true),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SuccessSource {
    Identity(Side),
    Rig,
    Root,
    Event,
    Lockdown,
    DelayedHeap,
}

/// Check the location as well as the printed ability. Light the Fire! is
/// a resource, but only the physical copy that initiated the run matches.
/// A different copy in the rig must not contribute a second listener.
pub(crate) fn success_at(
    id: CardId,
    source: SuccessSource,
) -> Result<Option<Success>, &'static str> {
    use Success::*;
    use SuccessSource::*;
    let Some(rule) = triggers(id).on_success else {
        return Ok(None);
    };
    let expected = match rule {
        Earth | Melies | Nebula | Pravdivost => Identity(Side::Corp),
        Dewi | Ryo | Sable => Identity(Side::Runner),
        Adrian | Quest | Reduced | Sacrifice => Root,
        Argus | Manifold => Lockdown,
        LightTheFire if source == Rig => return Ok(None),
        LightTheFire => DelayedHeap,
        Bahia | Getaway | Eye | Finality | Illumination | Depths | Jailbreak | JoyRide
        | Katorga | Tailgate | TakeADive | Transfer | TrickShot => Event,
        Cordyceps | Detente | Dreamnet | Endurance | Leech | Maglectric | Safecracker | Nga
        | PanWeave | Pennyshaver | RedTeam | Stowaway | Virtuoso | Wake | Whistleblower
        | WorldTree | Zenit => Rig,
    };
    if expected != source {
        return Err("Unexpected successful run listener source");
    }
    Ok(Some(rule))
}

listeners! { ActionListener, register_action, on_action, "action";
    Juli => ("juli_moreira_lee", Runner, Resource, true),
    Mirror => ("mirrormorph_endless_iteration", Corp, Identity, true),
    Nuvem => ("nuvem_sa_law_of_the_land", Corp, Identity, true),
    Workers => ("wage_workers", Corp, Asset, true),
}

listeners! { Play, register_play, on_play, "play";
    Nuvem => ("nuvem_sa_law_of_the_land", Corp, Identity, true),
}

listeners! { Played, register_played, on_played, "played";
    Debbie => ("debbie_downtown_moreira", Runner, Resource, true),
    Nebula => (crate::identity::NEBULA, Corp, Identity, true),
    Swift => ("swift", Runner, Hardware, true),
    Touchstone => ("touchstone", Runner, Hardware, true),
}

listeners! { ActionEnd, register_action_end, on_action_end, "actionEnd";
    Cacophony => ("cacophony", Runner, Resource, true),
    Melies => (crate::identity::MELIES, Corp, Identity, true),
    Mercia => ("mercia_b4ll4rd", Corp, Upgrade, true),
    Nebula => (crate::identity::NEBULA, Corp, Identity, true),
    Underdome => ("underdome_irregulars", Runner, Resource, true),
    WitchHunt => ("witch_hunt", Corp, Agenda, true),
}

listeners! { Purge, register_purge, on_purge, "purge";
    Cyberdex => ("cyberdex_sandbox", Corp, Agenda, true),
    Heliamphora => ("heliamphora", Runner, Program, false),
    Physarum => ("physarum_entangler", Runner, Program, false),
}

listeners! { TurnEnd, register_turn_end_listeners, on_turn_end, "turnEnd";
    Adrian => ("adrian_seis", Corp, Upgrade, true),
    Amanuensis => ("amanuensis", Runner, Hardware, true),
    Bling => ("bling", Runner, Hardware, true),
    Reporting => ("embedded_reporting", Corp, Agenda, true),
    Fencer => ("fencer_fueno", Runner, Resource, true),
    Hoshiko => (crate::identity::HOSHIKO, Runner, Identity, true),
    Isaac => ("isaac_liberdade", Corp, Upgrade, true),
    Jeitinho => ("jeitinho", Runner, Hardware, true),
    Restoring => (crate::identity::RESTORING, Corp, Identity, true),
    Lat => (crate::identity::LAT, Runner, Identity, true),
    Laboratory => ("lightning_laboratory", Corp, Agenda, true),
    Lycian => ("lycian_multi_munition", Corp, Ice, false),
    Melies => (crate::identity::MELIES, Corp, Identity, false),
    Maemi => ("mystic_maemi", Runner, Resource, true),
    Nihilo => ("nihilo_agent", Corp, Asset, true),
    Books => ("off_the_books", Corp, Agenda, true),
    Poemu => ("paladin_poemu", Runner, Resource, true),
    Phat => ("phat_gioan_baotixita", Corp, Asset, true),
    Ingatan => ("project_ingatan", Corp, Agenda, true),
    Untaian => (crate::identity::UNTAIAN, Corp, Identity, true),
    Sericulture => ("sericulture_expansion", Corp, Agenda, true),
    Supercorridor => ("supercorridor", Runner, Hardware, true),
    ClassAct => ("the_class_act", Runner, Resource, true),
    Taka => ("trickster_taka", Runner, Resource, true),
    Vovo => ("vovo_ozetti", Corp, Upgrade, true),
}

fn register_turn_end_and_purge(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    // These collectors only visit active sources and scored agendas.
    // A new retained or discard listener needs a corresponding collector.
    for (id, events) in rules.persistent.iter().chain(&rules.discard) {
        for event in events {
            if matches!(
                event.as_str(),
                "action" | "play" | "played" | "actionEnd" | "purge" | "turnEnd"
            ) {
                return Err(format!("Unexpected {event} source lifetime for {id}"));
            }
        }
    }
    register_action_end(rules, index)?;
    register_purge(rules, index)?;
    register_turn_end_listeners(rules, index)
}

listeners! { EncounterListener, register_encounter, on_encounter, "encounter";
    Afterimage => ("afterimage", Runner, Program, true),
    Alarm => ("alarm_clock", Runner, Hardware, true),
    Backup => ("always_have_a_backup_plan", Runner, Event, true),
    Backstitching => ("backstitching", Runner, Resource, true),
    Baklan => ("baklan_bochkin", Runner, Resource, true),
    Chisel => ("chisel", Runner, Program, true),
    Curupira => ("curupira", Runner, Program, true),
    DevilCharm => ("devil_charm", Runner, Hardware, false),
    Fransofia => ("fransofia_ward", Runner, Resource, true),
    LaserPointer => ("laser_pointer", Runner, Program, true),
    Malandragem => ("malandragem", Runner, Program, false),
    Physarum => ("physarum_entangler", Runner, Program, true),
    Dobrado => ("s_dobrado", Runner, Event, true),
    StickAndPoke => ("stick_and_poke", Runner, Resource, true),
    Zato => ("zato_city_grid", Corp, Upgrade, true),
}

listeners! { TurnStart, register_turn_start, on_turn_start, "turnStart";
    Alarm => ("alarm_clock", Runner, Hardware, true),
    Amelia => ("amelia_earhart", Runner, Resource, true),
    Anthill => ("anthill_excavation_contract", Corp, Asset, true),
    Asmund => ("asmund_pudlat", Runner, Resource, true),
    Clones => ("au_co_the_gold_standard_in_clones", Corp, Identity, true),
    Backstitching => ("backstitching", Runner, Resource, true),
    Balanced => ("balanced_coverage", Corp, Asset, true),
    Bladderwort => ("bladderwort", Corp, Asset, true),
    Botulus => ("botulus", Runner, Program, true),
    Cayambe => ("cayambe_grid", Corp, Upgrade, true),
    Charlotte => ("charlotte_cacador", Corp, Asset, true),
    Clearinghouse => ("clearinghouse", Corp, Asset, true),
    Showdown => ("climactic_showdown", Runner, Resource, true),
    Cohort => ("cohort_guidance_program", Corp, Asset, true),
    ColdSite => ("cold_site_server", Corp, Upgrade, true),
    Csr => ("csr_campaign", Corp, Asset, true),
    DailyCasts => ("daily_casts", Runner, Resource, true),
    DailyQuest => ("daily_quest", Corp, Asset, true),
    Descent => ("descent", Corp, Ice, false),
    Keeling => ("dr_vientiane_keeling", Corp, Asset, true),
    Envelopment => ("envelopment", Corp, Ice, false),
    Federal => ("federal_fundraising", Corp, Asset, true),
    Fencer => ("fencer_fueno", Runner, Resource, true),
    Fermenter => ("fermenter", Runner, Program, true),
    Dragon => ("gamedragon_pro", Runner, Hardware, true),
    Gaslight => ("gaslight", Corp, Asset, true),
    Hearts => ("hearts_and_minds", Corp, Asset, true),
    Hoshiko => ("hoshiko_shiro_untold_protagonist", Runner, Identity, true),
    Idiosyncresis => ("idiosyncresis", Corp, Asset, true),
    Bounty => ("info_bounty", Runner, Resource, true),
    Janaina => ("janaina_jk_dumont_kindelan", Corp, Asset, true),
    Costa => ("la_costa_grid", Corp, Upgrade, true),
    Luana => ("luana_campos", Corp, Asset, true),
    Matryoshka => ("matryoshka", Runner, Program, true),
    Muslihat => ("muslihat_multifarious_marketeer", Runner, Identity, true),
    Maemi => ("mystic_maemi", Runner, Resource, true),
    Nico => ("nico_campaign", Corp, Asset, true),
    Nihilo => ("nihilo_agent", Corp, Asset, true),
    Sable => ("nyusha_sable_sintashta_symphonic_prodigy", Runner, Identity, true),
    Market => ("open_market", Runner, Resource, true),
    Otto => ("otto_campaign", Corp, Asset, true),
    Poemu => ("paladin_poemu", Runner, Resource, true),
    Plutus => ("plutus", Corp, Asset, true),
    Vacheron => ("project_vacheron", Corp, Agenda, true),
    Plaza => ("public_access_plaza", Corp, Asset, true),
    Portal => ("public_health_portal", Corp, Asset, true),
    Share => ("read_write_share", Runner, Program, true),
    Reaper => ("reaper_function", Corp, Asset, true),
    Income => ("refuge_campaign", Corp, Asset, true),
    Rezeki => ("rezeki", Runner, Program, true),
    Smartware => ("smartware_distributor", Runner, Resource, true),
    Badge => ("solidarity_badge", Runner, Hardware, true),
    Borehole => ("superdeep_borehole", Corp, Asset, true),
    Excavator => ("svyatogor_excavator", Corp, Asset, true),
    Holo => ("the_holo_man", Corp, Upgrade, true),
    Nihilist => ("the_nihilist", Runner, Resource, true),
    Bomb => ("time_bomb", Runner, Hardware, true),
    Tranquilizer => ("tranquilizer", Runner, Program, true),
    Taka => ("trickster_taka", Runner, Resource, true),
    Bankhar => ("tsakhia_bankhar_gantulga", Runner, Resource, true),
    Tunnel => ("tunnel_vision", Runner, Program, true),
    Vig => ("ubiquitous_vig", Corp, Asset, true),
    Urban => ("urban_art_vernissage", Runner, Resource, true),
    Virtuoso => ("virtuoso", Runner, Hardware, true),
    WallToWall => ("wall_to_wall", Corp, Asset, true),
    Warm => ("warm_reception", Corp, Asset, true),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartSource {
    Identity(Side),
    Rig,
    Root,
    Ice,
    Stolen,
}

/// At turn start only protecting ice can match on both players' turns.
/// The one stolen-active ability belongs to the Corp even in Runner score.
pub(crate) fn turn_start_at(
    id: CardId,
    source: StartSource,
) -> Result<Option<TurnStart>, &'static str> {
    use StartSource::*;
    use TurnStart::*;
    let Some(rule) = triggers(id).on_turn_start else {
        return Ok(None);
    };
    let expected = match rule {
        Alarm | Amelia | Asmund | Backstitching | Botulus | Showdown | DailyCasts | Fencer
        | Fermenter | Dragon | Bounty | Matryoshka | Maemi | Market | Poemu | Share | Rezeki
        | Smartware | Badge | Nihilist | Bomb | Tranquilizer | Taka | Bankhar | Tunnel | Urban
        | Virtuoso => Rig,
        Anthill | Balanced | Bladderwort | Cayambe | Charlotte | Clearinghouse | Cohort
        | ColdSite | Csr | DailyQuest | Keeling | Federal | Gaslight | Hearts | Idiosyncresis
        | Janaina | Costa | Luana | Nico | Nihilo | Otto | Plutus | Plaza | Portal | Reaper
        | Income | Borehole | Excavator | Holo | Vig | WallToWall | Warm => Root,
        Clones => Identity(Side::Corp),
        Descent | Envelopment => Ice,
        Hoshiko | Muslihat | Sable => Identity(Side::Runner),
        Vacheron => Stolen,
    };
    if source != expected {
        return Err("Unexpected turn-start listener source");
    }
    Ok(Some(rule))
}

fn register_entry(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    register_before_approach(rules, index)?;
    register_before_encounter(rules, index)?;
    register_bypass(rules, index)?;
    // Only Jeitinho matches from discard. Baker can follow its own run
    // after removal via useSource, not as a general heap listener.
    for event in ["beforeApproach", "beforeEncounter", "bypass"] {
        for name in &rules.on[event] {
            let listens = |map: &BTreeMap<String, Vec<String>>| {
                map.get(name)
                    .is_some_and(|events| events.iter().any(|e| e == event))
            };
            let heap = event == "bypass"
                && index[catalog::id(name)? as usize].on_bypass == Some(Bypass::Jeitinho);
            if listens(&rules.persistent) || listens(&rules.discard) != heap {
                return Err(format!("Unexpected {event} source lifetime for {name}"));
            }
        }
    }
    Ok(())
}

listeners! { BeforeApproach, register_before_approach, on_before_approach, "beforeApproach";
    Baker => ("baker", Runner, Program, true),
    MaintenanceAccess => ("maintenance_access", Runner, Event, false),
}

listeners! { BeforeEncounter, register_before_encounter, on_before_encounter, "beforeEncounter";
    Airblade => ("airbladex_jsrf_ed", Runner, Hardware, true),
}

listeners! { Bypass, register_bypass, on_bypass, "bypass";
    Capybara => ("capybara", Runner, Hardware, false),
    Jeitinho => ("jeitinho", Runner, Hardware, true),
    Lethe => ("lethe", Corp, Ice, true),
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

listeners! { BeforeDamage, register_damage_listeners, on_before_damage, "beforeDamage";
    Airblade => ("airbladex_jsrf_ed", Runner, Hardware, true),
    Condenser => ("prana_condenser", Corp, Asset, true),
}

fn register_prevention(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    register_damage_listeners(rules, index)?;
    // Alternating priority currently supports one unique source per side.
    // Only paid sources can become eligible after the initial snapshot.
    if rules.paid_prevention != ["airbladex_jsrf_ed"] {
        return Err("Unexpected paid damage prevention sources".into());
    }
    for name in &rules.on["beforeDamage"] {
        if !catalog::card(catalog::id(name)?).unique
            || [&rules.persistent, &rules.discard].iter().any(|map| {
                map.get(name)
                    .is_some_and(|events| events.iter().any(|e| e == "beforeDamage"))
            })
        {
            return Err(format!("Unexpected damage prevention source for {name}"));
        }
    }
    Ok(())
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

/// These instructions already know the source at the point of dispatch.
/// Validate their complete candidate sets without enlarging Triggers on
/// every print. A new source or zone needs a corresponding collector.
fn validate_local_sources(rules: &Rules, index: &mut [Triggers]) -> Result<(), String> {
    for event in rules.on.keys() {
        if !super::listener_event(event) && event != "beforeDamage" {
            return Err(format!("Untracked listener event {event}"));
        }
    }
    macro_rules! check {
        ($event:literal, $(($id:literal, $side:ident, $kind:ident, $when:literal)),+ $(,)?) => {{
            let sources = [$(($id, Side::$side, Kind::$kind, $when, ())),+];
            register(rules, index, $event, &sources, |_, ()| {})?;
            for (name, ..) in sources {
                if [&rules.persistent, &rules.discard].iter().any(|map| {
                    map.get(name).is_some_and(|events| events.iter().any(|e| e == $event))
                }) {
                    return Err(format!("Unexpected {} listener zone for {name}", $event));
                }
            }
        }};
    }
    check!(
        "advance",
        ("sacrifice_zone_expansion", Corp, Agenda, true),
        ("weyland_consortium_built_to_last", Corp, Identity, true)
    );
    check!(
        "agendaOpCredit",
        ("the_zwicky_group_invisible_hands", Corp, Identity, true)
    );
    check!(
        "badPub",
        ("editorial_division_ad_nihilum", Corp, Identity, true)
    );
    check!(
        "beforeScore",
        ("word_on_the_street", Runner, Resource, true)
    );
    check!("beforeTrace", ("flip_switch", Runner, Hardware, true));
    check!("derez", ("saci", Runner, Program, true));
    check!(
        "discard",
        (
            "magdalene_keino_chemutai_cryptarchitect",
            Runner,
            Identity,
            true
        )
    );
    check!("forfeit", ("greenmail", Corp, Agenda, true));
    check!("moveGrid", ("isaac_liberdade", Corp, Upgrade, true));
    check!(
        "powerAdded",
        ("environmental_testing", Runner, Resource, true)
    );
    check!(
        "spendInstalled",
        ("keiko", Runner, Hardware, true),
        ("the_twinning", Runner, Resource, true)
    );
    check!("spendOutside", ("shackleton_grid", Corp, Upgrade, true));
    check!(
        "unblanked",
        ("a_teia_ip_recovery", Corp, Identity, false),
        ("earth_station_sea_headquarters", Corp, Identity, false)
    );
    check!("usedHardware", ("the_back", Runner, Resource, true));
    check!(
        "wouldEndRun",
        ("lucky_charm", Runner, Hardware, true),
        ("shred", Runner, Event, true)
    );
    Ok(())
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Triggers {
    pub empty_identity: bool,
    pub persistent_listener: bool,
    pub run_start: Option<RunStart>,
    pub install: bool,
    pub encounter: bool,
    pub rez: bool,
    on_rez: Option<Rez>,
    pub on_encounter: Option<EncounterListener>,
    pub on_break: Option<BreakListener>,
    pub on_full_break: Option<FullBreak>,
    pub on_ice_break_click: Option<IceBreakClick>,
    pub on_fire: Option<Fire>,
    pub on_approach_ice: Option<ApproachIce>,
    pub on_approach_server: Option<ApproachServer>,
    pub on_encounter_end: Option<EncounterEnd>,
    pub on_before_draw: Option<BeforeDraw>,
    pub on_before_encounter: Option<BeforeEncounter>,
    pub on_before_damage: Option<BeforeDamage>,
    pub on_before_approach: Option<BeforeApproach>,
    pub on_bypass: Option<Bypass>,
    on_install: Option<Install>,
    pub steal: bool,
    pub score: bool,
    pub on_score: Option<ScoreListener>,
    pub trash: bool,
    pub on_trash: Option<Trash>,
    pub printed_faceup: bool,
    pub stolen_active: bool,
    pub on_steal: Option<Steal>,
    on_turn_start: Option<TurnStart>,
    pub on_action: Option<ActionListener>,
    pub on_play: Option<Play>,
    pub on_played: Option<Played>,
    pub on_action_end: Option<ActionEnd>,
    pub on_purge: Option<Purge>,
    pub on_turn_end: Option<TurnEnd>,
    pub on_run_end: Option<RunEnd>,
    on_success: Option<Success>,
    pub on_replace_breach: Option<ReplaceBreach>,
    pub on_access: Option<AccessListener>,
    pub on_access_count: Option<AccessCount>,
    pub on_access_trash: Option<AccessTrash>,
    pub on_flipped: Option<ArchivesFlipped>,
    pub before_archives: Option<BeforeArchivesAccess>,
    pub on_breach: Option<Breach>,
    pub on_tag: Option<Tag>,
    pub on_remove_tag: Option<RemoveTag>,
    pub on_damage: Option<DamageListener>,
    pub on_pass_ice: Option<PassIce>,
}

struct Index {
    cards: Vec<Triggers>,
    abilities: Result<Vec<Vec<Ability>>, String>,
}

static INDEX: LazyLock<Index> = LazyLock::new(|| {
    let rules: Rules = serde_json::from_str(include_str!("../../reactions_registry.json"))
        .expect("invalid reactions registry");
    // Validate the base registry independently before adding any supplemental listeners.
    assert_eq!(
        rules.count,
        catalog::primary_count(),
        "stale reactions registry"
    );
    let mut index = vec![Triggers::default(); catalog::count() + 1];
    let mut mark = |ids: &[String], set: fn(&mut Triggers)| {
        for id in ids {
            set(&mut index[catalog::id(id).expect("unregistered reaction source") as usize]);
        }
    };
    mark(&rules.empty_identities, |t| t.empty_identity = true);
    mark(&rules.install, |t| t.install = true);
    mark(&rules.encounter, |t| t.encounter = true);
    mark(&rules.rez, |t| t.rez = true);
    mark(&rules.steal, |t| t.steal = true);
    mark(&rules.score, |t| t.score = true);
    mark(&rules.trash, |t| t.trash = true);
    mark(&rules.faceup, |t| t.printed_faceup = true);
    mark(&rules.stolen_active, |t| t.stolen_active = true);
    for name in rules.persistent.keys() {
        index[catalog::id(name).expect("unregistered persistent listener") as usize]
            .persistent_listener = true;
    }
    let abilities = register_entry(&rules, &mut index)
        .and_then(|()| register_run_start(&rules, &mut index))
        .and_then(|()| register_damage(&rules, &mut index))
        .and_then(|()| register_tag(&rules, &mut index))
        .and_then(|()| register_remove_tag(&rules, &mut index))
        .and_then(|()| register_access(&rules, &mut index))
        .and_then(|()| register_access_count(&rules, &mut index))
        .and_then(|()| register_trash(&rules, &mut index))
        .and_then(|()| register_access_trash(&rules, &mut index))
        .and_then(|()| register_flipped(&rules, &mut index))
        .and_then(|()| register_before_archives(&rules, &mut index))
        .and_then(|()| register_breach(&rules, &mut index))
        .and_then(|()| register_replacements(&rules, &mut index))
        .and_then(|()| register_run_end(&rules, &mut index))
        .and_then(|()| register_pass_ice(&rules, &mut index))
        .and_then(|()| register_install(&rules, &mut index))
        .and_then(|()| register_before_draw(&rules, &mut index))
        .and_then(|()| register_rez(&rules, &mut index))
        .and_then(|()| register_steal(&rules, &mut index))
        .and_then(|()| register_score(&rules, &mut index))
        .and_then(|()| register_success(&rules, &mut index))
        .and_then(|()| register_encounter(&rules, &mut index))
        .and_then(|()| register_break(&rules, &mut index))
        .and_then(|()| register_full_break(&rules, &mut index))
        .and_then(|()| register_ice_break_click(&rules, &mut index))
        .and_then(|()| register_fire(&rules, &mut index))
        .and_then(|()| register_approach_ice(&rules, &mut index))
        .and_then(|()| register_approach_server(&rules, &mut index))
        .and_then(|()| register_encounter_end(&rules, &mut index))
        .and_then(|()| register_turn_start(&rules, &mut index))
        .and_then(|()| register_action(&rules, &mut index))
        .and_then(|()| register_play(&rules, &mut index))
        .and_then(|()| register_played(&rules, &mut index))
        .and_then(|()| register_turn_end_and_purge(&rules, &mut index))
        .and_then(|()| register_prevention(&rules, &mut index))
        .and_then(|()| validate_local_sources(&rules, &mut index))
        .and_then(|()| rules.abilities());
    #[cfg(feature = "catalog-probe")]
    let abilities = abilities.map(|mut cards| {
        // Window preparation authenticates each event separately from its
        // collector. Add both tables together from the same pinned print.
        for (id, triggers) in index.iter_mut().enumerate().skip(rules.count + 1) {
            let mut keys = Vec::new();
            let id = id as CardId;
            triggers.empty_identity = crate::catalog_probe::empty_identity(id);
            if let Some(income) = crate::catalog_probe::income(id) {
                triggers.on_turn_start = Some(TurnStart::Income);
                keys.push(Ability {
                    event: "turnStart".into(),
                    ..Ability::default()
                });
                if income.load > 0 {
                    triggers.rez = true;
                    keys.push(Ability {
                        event: "rez".into(),
                        intrinsic: true,
                        ..Ability::default()
                    });
                }
            }
            cards.push(keys);
        }
        cards
    });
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
    fn local_dispatch_rejects_unknown_windows_or_changed_matching_rules() {
        let check =
            |r: &Rules| validate_local_sources(r, &mut vec![Triggers::default(); r.count + 1]);
        check(&snapshot()).unwrap();
        let mut rules = snapshot();
        rules.on.insert("newWindow".into(), vec!["saci".into()]);
        assert!(check(&rules).unwrap_err().contains("newWindow"));
        let mut rules = snapshot();
        rules.when.get_mut("wouldEndRun").unwrap().clear();
        assert!(check(&rules).unwrap_err().contains("wouldEndRun"));
        let mut rules = snapshot();
        rules.on.get_mut("advance").unwrap().push("keiko".into());
        assert!(check(&rules).unwrap_err().contains("keiko"));
        let mut rules = snapshot();
        rules
            .discard
            .insert("shred".into(), vec!["wouldEndRun".into()]);
        assert!(check(&rules).unwrap_err().contains("shred"));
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
    fn access_intrinsics_are_checked_but_never_registered_as_observers() {
        let check = |r: &Rules| register_access(r, &mut vec![Triggers::default(); r.count + 1]);
        let intrinsic = triggers(catalog::id("ganked").unwrap());
        assert!(intrinsic.on_access.is_none());
        for missing in ["charm_offensive", "ganked"] {
            let mut rules = snapshot();
            rules
                .when
                .get_mut("access")
                .unwrap()
                .retain(|id| id != missing);
            assert!(check(&rules).unwrap_err().contains(missing));
        }
        let mut extra = snapshot();
        extra.when.get_mut("access").unwrap().push("esca".into());
        assert!(check(&extra).unwrap_err().contains("esca"));
    }

    #[test]
    fn encounter_predicates_distinguish_listeners_and_printed_ice_instructions() {
        let check = |r: &Rules| register_encounter(r, &mut vec![Triggers::default(); r.count + 1]);
        let ice = triggers(catalog::id("jaguarundi").unwrap());
        assert!(ice.encounter && ice.on_encounter.is_none());
        let program = triggers(catalog::id("malandragem").unwrap());
        assert_eq!(program.on_encounter, Some(EncounterListener::Malandragem));
        for missing in ["afterimage", "jaguarundi"] {
            let mut rules = snapshot();
            rules
                .when
                .get_mut("encounter")
                .unwrap()
                .retain(|id| id != missing);
            assert!(check(&rules).unwrap_err().contains(missing));
        }
        let mut extra = snapshot();
        extra
            .when
            .get_mut("encounter")
            .unwrap()
            .push("malandragem".into());
        assert!(check(&extra).unwrap_err().contains("malandragem"));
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
    fn break_receipts_distinguish_source_checks_from_matching_predicates() {
        let mut rules = snapshot();
        let mut index = vec![Triggers::default(); rules.count + 1];
        register_break(&rules, &mut index).unwrap();
        register_full_break(&rules, &mut index).unwrap();
        register_ice_break_click(&rules, &mut index).unwrap();
        register_fire(&rules, &mut index).unwrap();
        assert_eq!(
            index[catalog::id("tyr").unwrap() as usize].on_ice_break_click,
            Some(IceBreakClick::Tyr)
        );
        assert_eq!(
            index[catalog::id("lobisomem").unwrap() as usize].on_full_break,
            Some(FullBreak::Lobisomem)
        );
        rules.when.get_mut("break").unwrap().clear();
        rules.on.get_mut("fullBreak").unwrap().push("makler".into());
        rules
            .when
            .insert("iceBreakClick".into(), vec!["tyr".into()]);
        rules.on.get_mut("fire").unwrap().clear();
        assert!(register_break(&rules, &mut index).is_err());
        assert!(register_full_break(&rules, &mut index).is_err());
        assert!(register_ice_break_click(&rules, &mut index).is_err());
        assert!(register_fire(&rules, &mut index).is_err());
    }

    #[test]
    fn tag_windows_require_each_condition_and_no_extra_sources() {
        let mut rules = snapshot();
        let mut index = vec![Triggers::default(); rules.count + 1];
        register_tag(&rules, &mut index).unwrap();
        register_remove_tag(&rules, &mut index).unwrap();
        assert_eq!(
            index[catalog::id("privileged_access").unwrap() as usize].on_tag,
            Some(Tag::Privileged)
        );
        assert_eq!(
            index[catalog::id("amanuensis").unwrap() as usize].on_remove_tag,
            Some(RemoveTag::Amanuensis)
        );
        rules.when.get_mut("tag").unwrap().clear();
        rules
            .on
            .get_mut("removeTag")
            .unwrap()
            .push("daily_casts".into());
        assert!(register_tag(&rules, &mut index).is_err());
        assert!(register_remove_tag(&rules, &mut index).is_err());
    }

    #[test]
    fn damage_prevention_binds_paid_priority_and_conditions() {
        let check = |r: &Rules| register_prevention(r, &mut vec![Triggers::default(); r.count + 1]);
        check(&snapshot()).unwrap();
        let mut changed = snapshot();
        changed.paid_prevention.clear();
        assert!(check(&changed).is_err());
        changed.paid_prevention.push("prana_condenser".into());
        assert!(check(&changed).is_err());
        let mut changed = snapshot();
        changed.when.get_mut("beforeDamage").unwrap().clear();
        assert!(check(&changed).unwrap_err().contains("condition"));
        let mut changed = snapshot();
        changed
            .discard
            .insert("prana_condenser".into(), vec!["beforeDamage".into()]);
        assert!(check(&changed).unwrap_err().contains("prana_condenser"));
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
    fn purge_and_action_end_reject_registration_drift() {
        let check =
            |r: &Rules| register_turn_end_and_purge(r, &mut vec![Triggers::default(); r.count + 1]);
        let mut rules = snapshot();
        rules
            .when
            .get_mut("purge")
            .unwrap()
            .push("heliamphora".into());
        assert!(check(&rules).unwrap_err().contains("heliamphora"));
        let mut rules = snapshot();
        rules
            .when
            .get_mut("actionEnd")
            .unwrap()
            .retain(|s| s != "cacophony");
        assert!(check(&rules).unwrap_err().contains("cacophony"));
        let mut rules = snapshot();
        rules
            .persistent
            .insert("mercia_b4ll4rd".into(), vec!["actionEnd".into()]);
        assert!(check(&rules).unwrap_err().contains("mercia_b4ll4rd"));
    }

    #[test]
    fn turn_end_keeps_unconditional_ice_distinct_from_own_turn_hardware() {
        let check =
            |r: &Rules| register_turn_end_and_purge(r, &mut vec![Triggers::default(); r.count + 1]);
        check(&snapshot()).unwrap();
        let mut rules = snapshot();
        let names = rules.when.get_mut("turnEnd").unwrap();
        names.push("lycian_multi_munition".into());
        assert!(check(&rules).unwrap_err().contains("lycian_multi_munition"));
        let mut rules = snapshot();
        rules
            .when
            .get_mut("turnEnd")
            .unwrap()
            .retain(|s| s != "supercorridor");
        assert!(check(&rules).unwrap_err().contains("supercorridor"));
        let mut rules = snapshot();
        rules.discard.insert("bling".into(), vec!["turnEnd".into()]);
        assert!(check(&rules).unwrap_err().contains("bling"));
    }

    #[test]
    fn run_end_binds_conditional_and_delayed_source_lifetimes() {
        let check = |r: &Rules| register_run_end(r, &mut vec![Triggers::default(); r.count + 1]);
        check(&snapshot()).unwrap();
        let mut changed = snapshot();
        changed
            .when
            .get_mut("runEnd")
            .unwrap()
            .push("bravado".into());
        assert!(check(&changed).unwrap_err().contains("bravado"));
        let mut missing = snapshot();
        missing.persistent.remove("amaze_amusements");
        assert!(check(&missing).unwrap_err().contains("amaze_amusements"));
        let mut extra = snapshot();
        extra
            .discard
            .insert("boomerang".into(), vec!["runEnd".into()]);
        assert!(check(&extra).unwrap_err().contains("boomerang"));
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
    fn entry_distinguishes_matching_conditions_from_optional_targets_and_heap_sources() {
        let check = |r: &Rules| register_entry(r, &mut vec![Triggers::default(); r.count + 1]);
        check(&snapshot()).unwrap();
        for (event, print) in [
            ("beforeApproach", "baker"),
            ("beforeEncounter", "airbladex_jsrf_ed"),
        ] {
            let mut changed = snapshot();
            changed
                .when
                .get_mut(event)
                .unwrap()
                .retain(|id| id != print);
            assert!(check(&changed).unwrap_err().contains(print));
        }
        let mut changed = snapshot();
        changed
            .when
            .get_mut("bypass")
            .unwrap()
            .push("capybara".into());
        assert!(check(&changed).unwrap_err().contains("capybara"));
        let mut changed = snapshot();
        changed.discard.remove("jeitinho");
        assert!(check(&changed).unwrap_err().contains("jeitinho"));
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

    #[test]
    fn success_requires_the_right_origin_and_the_generated_predicate() {
        use SuccessSource::*;
        let light = catalog::id("light_the_fire").unwrap();
        assert_eq!(success_at(light, Rig), Ok(None));
        assert_eq!(
            success_at(light, DelayedHeap),
            Ok(Some(Success::LightTheFire))
        );
        let id = catalog::id("sacrifice_zone_expansion").unwrap();
        assert_eq!(success_at(id, Root), Ok(Some(Success::Sacrifice)));
        assert!(success_at(id, Lockdown).is_err());
        let register = |r: &Rules| register_success(r, &mut vec![Triggers::default(); r.count + 1]);
        let mut changed = snapshot();
        changed
            .when
            .get_mut("success")
            .unwrap()
            .retain(|s| s != "light_the_fire");
        assert!(register(&changed).unwrap_err().contains("light_the_fire"));
        let mut added = snapshot();
        added.on.get_mut("success").unwrap().push("sipa".into());
        assert!(register(&added).unwrap_err().contains("sipa"));
    }

    #[test]
    fn turn_start_checks_stolen_origin_and_unconditional_ice() {
        use StartSource::*;
        let agenda = catalog::id("project_vacheron").unwrap();
        assert_eq!(turn_start_at(agenda, Stolen), Ok(Some(TurnStart::Vacheron)));
        assert!(turn_start_at(agenda, Root).is_err());
        let ice = catalog::id("envelopment").unwrap();
        assert_eq!(turn_start_at(ice, Ice), Ok(Some(TurnStart::Envelopment)));
        let mut altered = snapshot();
        altered
            .when
            .get_mut("turnStart")
            .unwrap()
            .push("envelopment".into());
        let mut index = vec![Triggers::default(); altered.count + 1];
        assert!(
            register_turn_start(&altered, &mut index)
                .unwrap_err()
                .contains("envelopment")
        );
    }
}
