//! Public choices are versioned independently from the executable catalog.
//! Ordering, membership and bluff opportunities must depend only on public
//! settings, even when restoring a game from an earlier publication.
use super::{CURRENT_CARD_POOL, Kind, PrintId, card, count, data::CATALOG, model::Membership};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use trace7_formats::PublicEdition;

pub const LAST_UNVERSIONED_POOL: u8 = 1;
/// Mechanical vocabulary for counting and copying subtypes. Player choices
/// must use Scope::ice_subtypes to respect the saved pool.
pub const ICE_TYPES: &[&str] = &[
    "barrier",
    "code gate",
    "sentry",
    "bioroid",
    "ap",
    "destroyer",
    "observer",
    "harmonic",
    "mythic",
    "trap",
    "tracer",
    "advertisement",
    "ambush",
    "deep net",
    "deflector",
    "expendable",
    "grail",
    "liability",
    "morph",
    "next",
    "psi",
];

fn historic(format: &str) -> bool {
    format.starts_with("history:") && trace7_formats::known_format(format)
}

fn reboot(format: &str) -> bool {
    format.starts_with("history:reboot-")
}

/// A shared historical edition stays pinned. Reboot mixed play includes the
/// complete Unlimited pool regardless of which designs the two decks use.
pub fn solo_card_format(corp: &str, runner: &str) -> Option<String> {
    if corp == runner && historic(corp) {
        return Some(corp.to_owned());
    }
    if let Some(f) = [corp, runner].into_iter().find(|f| reboot(f)) {
        return Some(format!("mixed:{f}"));
    }
    [corp, runner]
        .into_iter()
        .any(|f| f == "unlimited" || historic(f))
        .then(|| "unlimited".to_owned())
}

struct Pool {
    version: u8,
    format: Option<String>,
    all: Vec<PrintId>,
    modern: Vec<PrintId>,
    members: Vec<bool>,
    defenses: Vec<bool>,
    intro_defenses: Vec<bool>,
    names: [Vec<PrintId>; 2],
    pinned_names: Option<[Vec<PrintId>; 2]>,
    agendas: Vec<PrintId>,
    subtypes: Vec<&'static str>,
    root_price: i16,
}

impl Pool {
    fn build(version: u8, format: Option<&str>) -> Result<Self, String> {
        if !(1..=CURRENT_CARD_POOL).contains(&version) {
            return Err(format!("Unknown saved card pool: {version}"));
        }
        let mixed = format.and_then(|f| f.strip_prefix("mixed:"));
        let edition_id = mixed.or_else(|| format.filter(|f| f.starts_with("history:")));
        let is_reboot = edition_id.is_some_and(reboot);
        let edition = if let Some(f) = edition_id {
            if !historic(f) || mixed.is_some() && !is_reboot || is_reboot && version < 8 {
                return Err("Unknown saved edition".into());
            }
            Some(PublicEdition::open(f).ok_or("Invalid edition")?)
        } else {
            None
        };
        let mut all = vec![];
        let mut modern = vec![];
        let mut members = vec![false; count()];
        let mut defenses = vec![false; count()];
        let mut intro_defenses = vec![false; count()];
        let mut names = [vec![], vec![]];
        let mut pinned_names = (version < 6).then(|| [vec![], vec![]]);
        let mut add = |print: PrintId, group: Option<&Membership>| {
            let m = group.is_some_and(|entry| entry.since == 1);
            let includes = |announced: &str| match edition {
                Some(_) => Some(announced) == format,
                None => group.is_some_and(|entry| entry.formats.contains(&announced)),
            };
            let i = print.index();
            all.push(print);
            if m {
                modern.push(print);
            }
            members[i] = true;
            defenses[i] = format.map_or(m, includes);
            intro_defenses[i] =
                edition.is_none() && defenses[i] && (includes("starter") || includes("boosted"));
            for (historical, title_list) in names.iter_mut().enumerate() {
                if includes(format.unwrap_or(if historical == 1 { "unlimited" } else { "open" })) {
                    title_list.push(print);
                }
                if let Some(pinned) = &mut pinned_names
                    && (historical == 1 || format == Some("unlimited") || edition.is_some() || m)
                    && !card(print).side.is_corp()
                    && card(print).kind != Kind::Identity
                {
                    pinned[historical].push(print);
                }
            }
        };
        for &(index, group) in &CATALOG.ordered {
            let print = PrintId(index);
            let entry = &CATALOG.membership[group];
            if entry.since <= version
                && (edition
                    .as_ref()
                    .is_none_or(|pool| pool.includes(print.name()))
                    || mixed.is_some() && entry.formats.contains(&"unlimited"))
            {
                add(print, Some(entry));
            }
        }
        if let Some(pool) = &edition
            && is_reboot
        {
            for &index in &CATALOG.reboot {
                let print = PrintId(index);
                if pool.includes(print.name()) {
                    add(print, None);
                }
            }
        }
        let public = if edition.is_some() || format == Some("unlimited") {
            &all
        } else {
            &modern
        };
        let agendas = public
            .iter()
            .copied()
            .filter(|&p| card(p).kind == Kind::Agenda)
            .collect();
        let root_price = all
            .iter()
            .map(|&p| card(p))
            .filter(|c| matches!(c.kind, Kind::Asset | Kind::Upgrade))
            .filter_map(|c| c.cost)
            .max()
            .unwrap_or(0);
        let mut types: BTreeSet<_> = CATALOG
            .subtypes
            .iter()
            .filter_map(|(&name, &since)| (since <= version).then_some(name))
            .collect();
        if edition.is_some() {
            let selected = all
                .iter()
                .flat_map(|&p| card(p).subtypes.iter().map(String::as_str))
                .collect::<BTreeSet<_>>();
            if is_reboot {
                types = selected;
            } else {
                types.retain(|s| selected.contains(s));
            }
        }
        Ok(Self {
            version,
            format: format.map(str::to_owned),
            all,
            modern,
            members,
            defenses,
            intro_defenses,
            names,
            pinned_names,
            agendas,
            subtypes: types.into_iter().collect(),
            root_price,
        })
    }
}

/// The compact, serializable public pool pin for one match. Clones share
/// prepared choices. Retain a bounded number of recently used editions.
#[derive(Clone)]
pub struct Scope(Arc<Pool>);

impl Scope {
    pub fn new(version: u8, format: Option<&str>) -> Result<Self, String> {
        static CACHE: Mutex<VecDeque<Arc<Pool>>> = Mutex::new(VecDeque::new());
        if let Some(found) = CACHE
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.version == version && p.format.as_deref() == format)
        {
            return Ok(Self(found.clone()));
        }
        let pool = Arc::new(Pool::build(version, format)?);
        let mut cache = CACHE.lock().unwrap();
        if cache.len() >= 32 {
            cache.pop_front();
        }
        cache.push_back(pool.clone());
        Ok(Self(pool))
    }
    /// Both registrations in an announced room must match its public
    /// format. Solo registrations are deck provenance, a different rule.
    pub fn room(version: u8, corp: &str, runner: &str) -> Result<Self, String> {
        if corp != runner || !trace7_formats::known_format(corp) {
            return Err("Invalid room format".into());
        }
        Self::new(version, Some(corp))
    }

    pub fn solo(version: u8, corp: &str, runner: &str) -> Result<Self, String> {
        Self::new(version, solo_card_format(corp, runner).as_deref())
    }
    pub fn format(&self) -> Option<&str> {
        self.0.format.as_deref()
    }
    pub fn version(&self) -> u8 {
        self.0.version
    }
    pub fn all(&self) -> &[PrintId] {
        &self.0.all
    }
    pub fn modern(&self) -> &[PrintId] {
        &self.0.modern
    }
    pub fn public_prints(&self) -> &[PrintId] {
        match self.format() {
            Some(f) if f == "unlimited" || f.starts_with("history:") || f.starts_with("mixed:") => {
                self.all()
            }
            _ => self.modern(),
        }
    }
    /// Existing public naming menus retain the vocabulary at deal time.
    pub fn nameable(&self, historical: bool) -> &[PrintId] {
        &self.0.pinned_names.as_ref().unwrap_or(&self.0.names)[usize::from(historical)]
    }
    /// A new naming instruction replacing a physical card pick has no old
    /// menu to preserve. It still uses this deal's membership and format.
    pub fn current_names(&self, historical: bool) -> &[PrintId] {
        &self.0.names[usize::from(historical)]
    }
    pub fn agendas(&self) -> &[PrintId] {
        &self.0.agendas
    }
    pub fn has(&self, print: PrintId) -> bool {
        self.0.members[print.index()]
    }
    pub fn defense(&self, print: PrintId, identity: PrintId) -> bool {
        if CATALOG.fixed_corp.contains(&identity.0) {
            self.0.intro_defenses[print.index()]
        } else {
            self.0.defenses[print.index()]
        }
    }
    pub fn root_price(&self) -> i16 {
        self.0.root_price
    }
    pub fn subtypes(&self) -> &[&'static str] {
        &self.0.subtypes
    }
    pub fn ice_subtypes(&self) -> &'static [&'static str] {
        if self.version() < 5 {
            &ICE_TYPES[..11]
        } else {
            ICE_TYPES
        }
    }
}

pub fn nameable(scope: &Scope, historical: bool) -> &[PrintId] {
    scope.nameable(historical)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pin {
    card_pool_version: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    public_format: Option<String>,
}

impl std::fmt::Debug for Scope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scope")
            .field("version", &self.version())
            .field("format", &self.format())
            .finish()
    }
}
impl Serialize for Scope {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Pin {
            card_pool_version: self.version(),
            public_format: self.0.format.clone(),
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for Scope {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let pin = Pin::deserialize(d)?;
        Self::new(pin.card_pool_version, pin.public_format.as_deref()).map_err(de::Error::custom)
    }
}
