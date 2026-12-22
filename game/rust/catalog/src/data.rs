use super::{Card, PrintId, systems};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU16,
    sync::LazyLock,
};

pub(super) struct Catalog {
    pub cards: Vec<Card>,
    // Reboot editions append designs in publication order, not deck order.
    pub reboot: Vec<String>,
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

pub(super) static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let mut cards: Vec<Card> =
        serde_json::from_slice(include_bytes!("../../../data/cards.json")).expect("current cards");
    let bans: HashMap<&str, Bans> =
        serde_json::from_slice(include_bytes!("../../../data/banLists.json"))
            .expect("current restrictions");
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
    let enabled: HashSet<&str> =
        serde_json::from_slice(include_bytes!("../../../data/historicalRules.json"))
            .expect("enabled rules");
    let archive: Vec<Card> =
        serde_json::from_slice(include_bytes!("../../../data/historicalCards.json"))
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
    let editions: Reboot = serde_json::from_slice(include_bytes!("../../../data/rebootPools.json"))
        .expect("Reboot editions");
    // Filtering by a printed Reboot set only requires membership. Loading
    // normal game metadata should not initialize all historical ban lists.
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
        serde_json::from_slice(include_bytes!("../../../data/rebootCards.json"))
            .expect("Reboot prints");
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
    cards.extend(systems::prints());
    // Match.player orders the unshuffled deck by print name, separately
    // from registration order and the pinned public choice manifest.
    cards.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    assert!(cards.len() <= usize::from(u16::MAX));
    assert!(cards.windows(2).all(|w| w[0].id != w[1].id));
    assert!(cards.iter().all(|p| p.id.is_ascii()));
    Catalog { cards, reboot }
});

// The lookup table borrows its keys from stable catalog storage.
pub(super) fn lookup(name: &str) -> Option<PrintId> {
    static IDS: LazyLock<HashMap<&'static str, PrintId>> = LazyLock::new(|| {
        CATALOG
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                (
                    c.id.as_str(),
                    PrintId(NonZeroU16::new((i + 1) as u16).unwrap()),
                )
            })
            .collect()
    });
    IDS.get(name).copied()
}
