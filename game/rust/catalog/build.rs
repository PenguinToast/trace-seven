//! Compile the publication and print data once, without generating a large
//! Rust syntax tree or rebuilding this script when only the inputs change.
#[path = "src/model.rs"]
mod model;
#[path = "src/systems.rs"]
mod systems;

use model::{CURRENT_CARD_POOL, Card, Catalog, Membership};
use serde::{Deserialize, Deserializer, de};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env, fs,
    num::NonZeroU16,
    path::PathBuf,
};

// Postcard encodes structs positionally. Include even absent optional fields.
fn omit_missing<T>(_: &Option<T>) -> bool {
    false
}

fn input(path: &str) -> Vec<u8> {
    println!("cargo::rerun-if-changed={path}");
    fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest<'a> {
    #[serde(borrow)]
    membership: Vec<Membership<'a>>,
    #[serde(deserialize_with = "ordered")]
    ordered: Vec<(String, usize)>,
    subtypes: BTreeMap<&'a str, u8>,
    fixed_corp: Vec<String>,
}

// serde_json::Value and sorted maps would reorder the menu at each historical
// expansion. Visit the checked-in manifest in its original publication order.
fn ordered<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, usize)>, D::Error> {
    struct Order;
    impl<'de> de::Visitor<'de> for Order {
        type Value = Vec<(String, usize)>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("the ordered public print manifest")
        }
        fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut result = Vec::with_capacity(map.size_hint().unwrap_or(0));
            while let Some(entry) = map.next_entry()? {
                result.push(entry)
            }
            Ok(result)
        }
    }
    d.deserialize_map(Order)
}

#[derive(Deserialize)]
struct Bans<'a> {
    #[serde(borrow)]
    banned: HashSet<&'a str>,
}

#[derive(Deserialize)]
struct Reboot<'a> {
    #[serde(borrow)]
    pools: Vec<Edition<'a>>,
    sets: HashMap<&'a str, Vec<&'a str>>,
}
#[derive(Deserialize)]
struct Edition<'a> {
    id: &'a str,
    sets: Vec<&'a str>,
}

fn prints() -> (Vec<Card>, Vec<String>) {
    let mut cards: Vec<Card> =
        serde_json::from_slice(&input("../../data/cards.json")).expect("current cards");
    let bans_file = input("../../data/banLists.json");
    let bans: HashMap<&str, Bans> =
        serde_json::from_slice(&bans_file).expect("current restrictions");
    for c in &mut cards {
        c.formats.retain(|f| {
            !bans
                .get(f.as_str())
                .is_some_and(|b| b.banned.contains(c.id.as_str()))
        });
        if c.formats.iter().any(|f| f == "open") {
            c.formats.push("unlimited".into());
        }
    }
    // Workshop-only designs are deliberately absent even from lookup.
    let rules_file = input("../../data/historicalRules.json");
    let enabled: HashSet<&str> = serde_json::from_slice(&rules_file).expect("enabled rules");
    let archive: Vec<Card> = serde_json::from_slice(&input("../../data/historicalCards.json"))
        .expect("historical prints");
    for mut c in archive {
        if !enabled.contains(c.id.as_str()) {
            continue;
        }
        c.formats.clear();
        if !matches!(
            c.set.as_str(),
            "terminal_directive_campaign" | "draft" | "napd_multiplayer"
        ) {
            c.formats.push("unlimited".into());
        }
        cards.push(c);
    }
    let editions_file = input("../../data/rebootPools.json");
    let editions: Reboot = serde_json::from_slice(&editions_file).expect("Reboot editions");
    let pools: Vec<_> = editions
        .pools
        .iter()
        .map(|p| {
            let name = format!("history:{}:", p.id);
            let pool: HashSet<_> = p
                .sets
                .iter()
                .flat_map(|set| editions.sets[set].iter().copied())
                .collect();
            (name, pool)
        })
        .collect();
    let additional: Vec<Card> =
        serde_json::from_slice(&input("../../data/rebootCards.json")).expect("Reboot prints");
    let mut reboot = Vec::with_capacity(additional.len());
    for mut c in additional {
        c.formats = pools
            .iter()
            .filter(|(_, pool)| pool.contains(c.id.as_str()))
            .map(|(f, _)| f.clone())
            .collect();
        reboot.push(c.id.clone());
        cards.push(c);
    }
    let systems_file = input("src/systems.json");
    let systems = serde_json::from_slice(&systems_file).expect("system descriptions");
    cards.extend(systems::prints(systems));
    // The source data encodes ability costs as symbols before the colon.
    // Compile this once for every edition, including alternate printings.
    for card in &mut cards {
        card.has_trash_cost = card.text.lines().any(|line| {
            line.split_once(':')
                .is_some_and(|(cost, _)| cost.contains("[trash]"))
        });
    }
    // Match.player orders the unshuffled deck by print name, separately
    // from registration order and the pinned public choice manifest.
    cards.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    assert!(cards.len() <= usize::from(u16::MAX));
    assert!(cards.windows(2).all(|w| w[0].id != w[1].id));
    assert!(cards.iter().all(|p| p.id.is_ascii()));
    (cards, reboot)
}

fn compile(manifest: Manifest<'_>) -> Catalog<'_> {
    let (cards, reboot_names) = prints();
    let index = |name: &str| {
        let position = cards
            .binary_search_by(|c| c.id.as_str().cmp(name))
            .unwrap_or_else(|_| panic!("unknown public print: {name}"));
        NonZeroU16::new((position + 1) as u16).unwrap()
    };
    let reboot = reboot_names.iter().map(|name| index(name)).collect();
    let renamed: BTreeMap<String, String> =
        serde_json::from_slice(&input("../../data/formerSystemTitles.json"))
            .expect("former system titles");
    let mut former_titles = BTreeMap::new();
    for (system, title) in renamed {
        for form in systems::FORMS {
            former_titles.insert(index(&format!("heist_{form}_{system}")), title.clone());
        }
    }
    let fixed_corp = manifest.fixed_corp.iter().map(|name| index(name)).collect();
    for entry in &manifest.membership {
        assert!((1..=CURRENT_CARD_POOL).contains(&entry.since));
    }
    let mut seen = HashSet::new();
    let ordered = manifest
        .ordered
        .into_iter()
        .map(|(name, group)| {
            let print = index(&name);
            assert!(seen.insert(print), "duplicate public print: {name}");
            assert!(
                group < manifest.membership.len(),
                "invalid group for {name}"
            );
            (print, group)
        })
        .collect();
    Catalog {
        requires_card_id: systems::required_ids(&cards, former_titles.values().map(String::as_str)),
        former_titles,
        cards,
        reboot,
        membership: manifest.membership,
        ordered,
        subtypes: manifest.subtypes,
        fixed_corp,
    }
}

fn main() {
    let pools = input("../../engine/cardPool2026.json");
    let manifest = serde_json::from_slice(&pools).expect("saved public print manifest");
    let catalog = compile(manifest);
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("catalog.bin");
    let bytes = postcard::to_extend(&catalog, Vec::new()).expect("encode print catalog");
    if fs::read(&output).ok().as_deref() != Some(bytes.as_slice()) {
        fs::write(output, bytes).expect("write print catalog");
    }
}
