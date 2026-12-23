//! Collection saves are client-owned progress, distinct from game results
//! and server-awarded designs. Accept both the legacy and current rosters.
use super::*;

const TEAMS: [[&str; 4]; 3] = [
    ["criminal", "sable", "mercury", "muslihat"],
    ["anarch", "loup", "hoshiko", "topan"],
    ["shaper", "tao", "arissana", "lat"],
];
const LEGACY: [&str; 8] = [
    "jailbreak",
    "docklands_pass",
    "swift",
    "bravado",
    "boomerang",
    "tread_lightly",
    "conduit",
    "overclock",
];
use trace7_heist::SIGNATURES as KITS;
const MASTERY: [&str; 12] = [
    "pan_weave",
    "masterwork_v37",
    "malandragem",
    "prognostic_q_loop",
    "stargate",
    "carnivore",
    "the_twinning",
    "bling",
    "endurance",
    "sipa",
    "muse",
    "world_tree",
];
pub(in crate::native::account) const CURRENT: [[&str; 4]; 3] = [
    ["criminal", "sable", "muslihat", "mercury"],
    ["loup", "hoshiko", "anarch", "topan"],
    ["shaper", "lat", "tao", "arissana"],
];

fn unlocked(v: &Value, runner: &str, old: bool) -> bool {
    let teams = if old { TEAMS } else { CURRENT };
    let goals = if old { [0, 4, 4, 18] } else { [0, 4, 10, 18] };
    teams.iter().enumerate().any(|(faction, team)| {
        let Some(index) = team.iter().position(|id| *id == runner) else {
            return false;
        };
        v["attempts"].as_u64().unwrap_or(0) >= faction as u64
            && v["raids"][TEAMS[faction][0]].as_u64().unwrap_or(0) >= goals[index]
            && (index < 2
                || v["records"].as_object().is_some_and(|items| {
                    items.keys().any(|key| {
                        key.split_once('/')
                            .is_some_and(|(name, _)| name == team[index - 1])
                    })
                }))
    })
}

pub(in crate::native::account) fn available(v: &Value, id: &str) -> bool {
    let legacy = if v["edition"] != 3 && v["attempts"] != 0 {
        unlocked(v, id, true)
    } else {
        v["legacy"]["crew"]
            .as_array()
            .is_some_and(|crew| crew.iter().any(|name| name == id))
    };
    legacy || unlocked(v, id, false)
}

pub(in crate::native::account) fn mastery(id: &str) -> Option<&'static str> {
    TEAMS
        .iter()
        .flatten()
        .position(|name| *name == id)
        .map(|i| MASTERY[i])
}

pub(in crate::native::account) fn previous_stock(kits: usize) -> u64 {
    if kits < 2 { 1 } else { 2 * kits.min(5) as u64 }
}

pub(in crate::native) fn heist_progress(profile: &Value) -> (u64, usize, usize) {
    let v = &profile["heist"];
    let roster = CURRENT.iter().flatten().count();
    if !valid(v) {
        return (1, 1, roster);
    }
    let security = v["clears"]
        .as_object()
        .into_iter()
        .flat_map(|s| s.values())
        .filter_map(Value::as_u64)
        .max()
        .unwrap_or(0);
    let count = CURRENT
        .iter()
        .flatten()
        .filter(|id| available(v, id))
        .count();
    ((1 + security).min(4), count, roster)
}

fn runner(id: &str) -> bool {
    TEAMS.iter().any(|team| team.contains(&id))
}
fn corp(id: &str) -> bool {
    matches!(id, "jinteki" | "nbn" | "weyland" | "hb")
}
fn division(id: &str) -> bool {
    corp(id)
        || matches!(
            id,
            "au" | "untaian" | "epiphany" | "synapse" | "bangun" | "zwicky" | "leo" | "thule"
        )
}
fn contact(id: &str) -> bool {
    matches!(
        id,
        "courier" | "technician" | "dockworker" | "fence" | "journalist"
    )
}

fn unique(values: &Value, valid: impl Fn(&str) -> bool) -> bool {
    let mut seen = HashSet::new();
    values.as_array().is_some_and(|arr| {
        arr.iter()
            .all(|v| v.as_str().is_some_and(|id| valid(id) && seen.insert(id)))
    })
}

pub(in crate::native::account) fn valid(v: &Value) -> bool {
    if !only(
        v,
        &[
            "edition",
            "unlocked",
            "attempts",
            "clears",
            "perfect",
            "records",
            "favors",
            "crews",
            "raids",
            "opposition",
            "citySeed",
            "legacy",
        ],
    ) {
        return false;
    }
    let Some(attempts) = v["attempts"].as_u64().filter(|n| *n <= MAX_INT) else {
        return false;
    };
    let modern = v.get("edition").is_some();
    if modern && !matches!(v["edition"].as_u64(), Some(2 | 3)) {
        return false;
    }
    let kits = if modern { KITS } else { LEGACY };
    let Some(unlocked) = v["unlocked"].as_array() else {
        return false;
    };
    if !unique(&v["unlocked"], |id| kits.contains(&id)) || !unlocked.iter().any(|k| k == kits[0]) {
        return false;
    }
    let earned = |id: &str| unlocked.iter().any(|k| k == id) || modern && MASTERY.contains(&id);
    if !v["clears"].as_object().is_some_and(|entries| {
        entries
            .iter()
            .all(|(id, n)| earned(id) && matches!(n.as_u64(), Some(1..=4)))
    }) || !unique(&v["perfect"], |id| {
        earned(id) && matches!(v["clears"][id].as_u64(), Some(3..=4))
    }) {
        return false;
    }
    if let Some(seed) = v.get("citySeed")
        && !(v["edition"] == 3
            && attempts > 0
            && seed.as_u64().is_some_and(|n| u32::try_from(n).is_ok()))
    {
        return false;
    }
    for key in ["records", "crews", "favors", "opposition", "raids"] {
        let Some(records) = v.get(key) else { continue };
        let Some(entries) = records.as_object() else {
            return false;
        };
        if !modern || key == "opposition" && entries.len() as u64 > attempts {
            return false;
        }
        let mut total = 0;
        for (id, score) in entries {
            let valid = match key {
                "records" => {
                    id.split_once('/')
                        .is_some_and(|(r, c)| runner(r) && corp(c))
                        && matches!(score.as_u64(), Some(1..=4))
                }
                "favors" => contact(id) && matches!(score.as_u64(), Some(0..=4)),
                "crews" => {
                    contact(id)
                        && v["favors"].get(id).is_some()
                        && score.as_array().is_some_and(|list| !list.is_empty())
                        && unique(score, runner)
                }
                "opposition" => division(id) && matches!(score.as_u64(), Some(0..=4)),
                "raids" => {
                    let Some(n) = score.as_u64().filter(|n| (1..=18).contains(n)) else {
                        return false;
                    };
                    total += n;
                    TEAMS.iter().any(|team| team[0] == id) && total <= 3 * attempts
                }
                _ => false,
            };
            if !valid {
                return false;
            }
        }
    }
    if let Some(legacy) = v.get("legacy") {
        let stock = previous_stock(unlocked.len());
        if v["edition"] != 3
            || attempts == 0
            || !only(legacy, &["stock", "crew"])
            || !legacy["stock"]
                .as_u64()
                .is_some_and(|n| (1..=stock).contains(&n))
            || !legacy["crew"]
                .as_array()
                .is_some_and(|list| !list.is_empty())
        {
            return false;
        }
        return unique(&legacy["crew"], |r| self::unlocked(v, r, true));
    }
    true
}
