//! Public choices are versioned independently from the executable catalog.
//! Ordering, membership and bluff opportunities must depend only on public
//! settings, even when restoring a game from an earlier publication.
use super::{Kind, PrintId, card, count, data::CATALOG, id};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};
use trace7_formats::PublicEdition;

pub const CURRENT_CARD_POOL: u8 = 10;
pub const LAST_UNVERSIONED_POOL: u8 = 1;
const ICE_TYPES: &[&str] = &[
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

#[derive(Deserialize)]
struct Membership<'a> {
    since: u8,
    #[serde(borrow)]
    formats: Vec<&'a str>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest<'a> {
    #[serde(borrow)]
    membership: Vec<Membership<'a>>,
    #[serde(deserialize_with = "ordered")]
    ordered: Vec<(PrintId, usize)>,
    subtypes: BTreeMap<&'a str, u8>,
    fixed_corp: Vec<PrintId>,
}

// serde_json::Value and sorted maps would reorder the menu at each historical
// expansion. Visit the checked-in manifest in its original publication order.
fn ordered<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(PrintId, usize)>, D::Error> {
    struct Order;
    impl<'de> de::Visitor<'de> for Order {
        type Value = Vec<(PrintId, usize)>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("the ordered public print manifest")
        }
        fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut result = Vec::with_capacity(count());
            while let Some(entry) = map.next_entry()? {
                result.push(entry)
            }
            Ok(result)
        }
    }
    d.deserialize_map(Order)
}

static MANIFEST: LazyLock<Manifest> = LazyLock::new(|| {
    serde_json::from_slice(include_bytes!("../../../engine/cardPool2026.json"))
        .expect("saved public print manifest")
});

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
                let permitted = if version < 6 {
                    (historical == 1 || format == Some("unlimited") || edition.is_some() || m)
                        && !card(print).side.is_corp()
                        && card(print).kind != Kind::Identity
                } else {
                    includes(format.unwrap_or(if historical == 1 { "unlimited" } else { "open" }))
                };
                if permitted {
                    title_list.push(print);
                }
            }
        };
        for &(print, group) in &MANIFEST.ordered {
            let entry = &MANIFEST.membership[group];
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
            for name in &CATALOG.reboot {
                if pool.includes(name) {
                    add(id(name)?, None);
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
        let mut types: BTreeSet<_> = MANIFEST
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
    pub fn nameable(&self, historical: bool) -> &[PrintId] {
        &self.0.names[usize::from(historical)]
    }
    pub fn agendas(&self) -> &[PrintId] {
        &self.0.agendas
    }
    pub fn has(&self, print: PrintId) -> bool {
        self.0.members[print.index()]
    }
    pub fn defense(&self, print: PrintId, identity: PrintId) -> bool {
        if MANIFEST.fixed_corp.contains(&identity) {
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
