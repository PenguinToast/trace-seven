//! Strict private setup reader. Current unrecorded drafts can be edited
//! without a referee. Recorded choices and hosting rules require the engine.
use super::*;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use trace7_formats::profile_card;

fn plain(s: &str, max: usize, multiline: bool) -> bool {
    s.encode_utf16().count()<=max && s.chars().all(|c|{
        (multiline && matches!(c,'\n'|'\t')) ||
        (!c.is_control() && !matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    })
}

pub(super) fn description(p: &Value) -> bool {
    p["title"].as_str().is_some_and(|s| plain(s, 120, false))
        && matches!(p["difficulty"].as_u64(), Some(1..=4))
        && p["art"].as_str().and_then(profile_card).is_some()
        && p["hints"].as_array().is_some_and(|a| {
            a.len() == 2
                && a.iter()
                    .chain([&p["insight"]])
                    .all(|v| v.as_str().is_some_and(|s| plain(s, 2000, true)))
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Setup<'a> {
    id: &'a str,
    #[serde(rename = "title")]
    _title: &'a str,
    #[serde(rename = "art")]
    _art: &'a str,
    #[serde(rename = "insight")]
    _insight: &'a str,
    #[serde(rename = "hints")]
    _hints: [&'a str; 2],
    #[serde(rename = "difficulty")]
    _difficulty: u8,
    side: &'a str,
    active: Option<&'a str>,
    turns: Option<u8>,
    clicks: u8,
    solution_version: Option<u64>,
    solution_pool: Option<u64>,
    target: Target<'a>,
    corp: Seat<'a>,
    runner: Seat<'a>,
    #[serde(default)]
    rig: Vec<Slot<'a>>,
    #[serde(default)]
    servers: Vec<Server<'a>>,
    #[serde(default)]
    intel: Vec<Value>,
    #[serde(default)]
    flags: HashMap<&'a str, u16>,
    timing: Option<Timing<'a>>,
    // The editor may send empty arrays before the first decision.
    #[serde(rename = "moves")]
    _moves: [(); 0],
    decisions: Option<[(); 0]>,
    replies: Option<[(); 0]>,
    #[serde(rename = "alternatives")]
    _alternatives: Option<[(); 0]>,
    #[serde(rename = "abilitiesUsed")]
    _abilities_used: Option<[(); 0]>,
    defense: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target<'a> {
    kind: &'a str,
    count: Option<u8>,
    card: Option<&'a str>,
    server: Option<&'a str>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Timing<'a> {
    #[serde(borrow)]
    corp: Option<Stops<'a>>,
    runner: Option<Stops<'a>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Stops<'a> {
    #[serde(rename = "manualWindows")]
    _manual_windows: Option<bool>,
    #[serde(default)]
    #[serde(borrow)]
    stops: HashMap<&'a str, &'a str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seat<'a> {
    #[serde(borrow)]
    identity: Slot<'a>,
    credits: u16,
    tags: Option<u8>,
    #[serde(default)]
    hand: Vec<&'a str>,
    #[serde(default)]
    deck: Vec<&'a str>,
    #[serde(default)]
    discard: Vec<Slot<'a>>,
    #[serde(default)]
    scored: Vec<Slot<'a>>,
    #[serde(default)]
    other: Vec<Removed<'a>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Removed<'a> {
    id: &'a str,
    marks: HashMap<&'a str, u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Server<'a> {
    id: &'a str,
    #[serde(default)]
    ice: Vec<Slot<'a>>,
    #[serde(default)]
    root: Vec<Slot<'a>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Slot<'a> {
    Name(&'a str),
    Card(Placed<'a>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placed<'a> {
    id: &'a str,
    installed: Option<u8>,
    rezzed: Option<bool>,
    faceup: Option<bool>,
    marks: Option<HashMap<&'a str, u8>>,
    counters: Option<HashMap<&'a str, u8>>,
}

fn server(id: &str) -> bool {
    matches!(id, "hq" | "rd" | "archives")
        || id.strip_prefix("remote").is_some_and(|s| {
            (1..=2).contains(&s.len())
                && !s.starts_with('0')
                && s.bytes().all(|b| b.is_ascii_digit())
        })
}

fn counter(name: &str) -> bool {
    matches!(
        name,
        "advancement" | "agenda" | "credit" | "power" | "virus" | "badPub"
    )
}

impl Stops<'_> {
    fn valid(&self, runner: bool) -> bool {
        self.stops.iter().all(|(&name, &mode)| match name {
            "payment" | "program-install" => {
                (runner || name == "payment") && matches!(mode, "smart" | "always")
            }
            "start-window" | "response" | "end-window" | "initiation" | "approach-ice"
            | "encounter-ice" | "movement" | "inward" | "approach-server" => {
                matches!(mode, "smart" | "able" | "always" | "pass")
            }
            _ => false,
        })
    }
}

impl Slot<'_> {
    fn id(&self) -> &str {
        match self {
            Self::Name(id) => id,
            Self::Card(slot) => slot.id,
        }
    }
    fn marked(&self, side: &str, kind: &str) -> bool {
        profile_card(self.id()) == Some((side, kind))
            && match self {
                Self::Name(_) => true,
                Self::Card(slot) => {
                    slot.rezzed.is_none()
                        && slot.installed.is_none()
                        && slot.faceup.is_none()
                        && slot.counters.is_none()
                        && slot.marks.as_ref().is_none_or(HashMap::is_empty)
                }
            }
    }
    fn installed(&self, side: &str, kinds: &[&str], serial: u8) -> bool {
        let Some((printed, kind)) = profile_card(self.id()) else {
            return false;
        };
        printed == side
            && kinds.contains(&kind)
            && match self {
                Self::Name(_) => true,
                Self::Card(slot) => {
                    slot.faceup.is_none()
                        && slot.marks.as_ref().is_none_or(HashMap::is_empty)
                        && slot.installed.is_none_or(|n| n == serial)
                        && (slot.rezzed.is_none() || side == "corp" && kind != "agenda")
                        && slot
                            .counters
                            .as_ref()
                            .is_none_or(|c| c.iter().all(|(key, &n)| counter(key) && n <= 99))
                }
            }
    }
}

impl Seat<'_> {
    fn count(&self, side: &str) -> Option<usize> {
        let legal =
            |id: &str| profile_card(id).is_some_and(|(s, kind)| s == side && kind != "identity");
        let sizes = [
            self.hand.len(),
            self.deck.len(),
            self.discard.len(),
            self.scored.len(),
            self.other.len(),
        ];
        if !self.identity.marked(side, "identity")
            || self.credits > 999
            || self.tags.is_some_and(|n| side != "runner" || n > 99)
            || sizes.iter().any(|&n| n > 100)
            || !self.hand.iter().chain(&self.deck).all(|id| legal(id))
            || !self.discard.iter().all(|s| {
                legal(s.id())
                    && match s {
                        Slot::Name(_) => true,
                        Slot::Card(slot) => {
                            side == "corp"
                                && slot.installed.is_none()
                                && slot.rezzed.is_none()
                                && slot.marks.is_none()
                                && slot.counters.is_none()
                        }
                    }
            })
            || !self.scored.iter().all(|s| s.marked("corp", "agenda"))
            || !self
                .other
                .iter()
                .all(|s| legal(s.id) && s.marks.len() == 1 && s.marks.get("removed") == Some(&1))
        {
            return None;
        }
        Some(1 + sizes.iter().sum::<usize>())
    }
}

impl Target<'_> {
    fn valid(&self, side: &str) -> bool {
        let agenda = self.kind == if side == "runner" { "steal" } else { "score" };
        let trash = self.kind == "trash";
        if !agenda
            && !trash
            && self.kind != "points"
            && !(side == "corp" && self.kind == "flatline")
        {
            return false;
        }
        self.server.is_none_or(|s| agenda && server(s))
            && self
                .count
                .is_none_or(|n| (agenda || trash) && (1..=99).contains(&n))
            && self.card.is_none_or(|id| {
                profile_card(id).is_some_and(|(s, t)| {
                    if agenda {
                        s == "corp" && t == "agenda"
                    } else {
                        trash && s != side
                    }
                })
            })
    }
}

fn flag(name: &str, value: u16) -> bool {
    if name == "actions" {
        return value <= 99 * 13;
    }
    value <= 99
        && (matches!(
            name,
            "acted"
                | "distinct"
                | "mark:hq"
                | "mark:rd"
                | "mark:archives"
                | "action:credit"
                | "action:draw"
                | "action:install"
                | "action:run"
                | "resourceActions"
                | "action:event"
                | "action:remove-tag"
                | "action:operation"
                | "action:advance"
                | "action:expend"
                | "action:purge"
                | "action:trash-resource"
                | "spendInstalled"
                | "companion"
                | "hardwareUsesInRun"
                | "agendaOpCredit"
                | "gainedRunClick"
                | "score"
                | "scoredPoints"
                | "steal"
                | "runnerTrash"
                | "firstInstalledCorpTrash"
                | "firstFactionTrash"
                | "firstStackOrGripTrash"
                | "accessed"
                | "accessTrash"
                | "trashedEvents"
                | "tagged"
                | "removedTags"
                | "purges"
                | "install:program"
                | "install:hardware"
                | "installedVirus"
                | "played:event"
                | "playedRunEvent"
                | "double"
                | "revealed"
                | "played:operation"
                | "iceRezzed"
                | "encounters"
                | "breakOuter"
                | "brokeWeakIce"
                | "runs"
                | "success"
                | "lastSteal"
                | "lastTrash"
                | "lastSuccess"
        ) || name.split_once(':').is_some_and(|(key, site)| {
            matches!(
                key,
                "rootInstall" | "ran" | "success" | "breach" | "lastSuccess"
            ) && server(site)
        }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection<'a> {
    zone: &'a str,
    server: Option<&'a str>,
    start: Option<u8>,
    count: Option<u8>,
    counter: Option<&'a str>,
    show: Option<&'a str>,
    hosts: Option<Vec<Host<'a>>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Host<'a> {
    position: u8,
    id: Option<&'a str>,
}

fn clue(v: &Value) -> bool {
    if let Some(note) = v.as_str() {
        return plain(note, 2000, true);
    }
    if let (Some(side), Some(kind)) = (v["side"].as_str(), v["resource"].as_str()) {
        return v.as_object().is_some_and(|o| o.len() == 2)
            && matches!(
                (side, kind),
                ("runner" | "corp", "credits" | "clicks") | ("runner", "tags" | "mark")
            );
    }
    let Ok(s) = Selection::deserialize(v) else {
        return false;
    };
    let site = matches!(s.zone, "root" | "ice");
    let installed = site || s.zone == "rig";
    if !installed
        && !matches!(
            s.zone,
            "hq" | "rd"
                | "archives"
                | "grip"
                | "stack"
                | "heap"
                | "corpScored"
                | "runnerScored"
                | "corpRemoved"
                | "runnerRemoved"
        )
    {
        return false;
    }
    let start = s.start.unwrap_or(1);
    (1..=100).contains(&start)
        && s.count.is_none_or(|c| (1..=101 - start).contains(&c))
        && if site {
            s.server.is_some_and(server)
        } else {
            s.server.is_none()
        }
        && s.show
            .is_none_or(|mode| matches!(mode, "cards" | "contents" | "types" | "count"))
        && s.counter.is_none_or(|name| {
            installed && counter(name) && s.show.is_none() && s.count.unwrap_or(1) == 1
        })
        && s.hosts.is_none_or(|h| {
            installed
                && (1..=4).contains(&h.len())
                && h.iter().all(|host| {
                    (1..=30).contains(&host.position)
                        && host.id.is_none_or(|id| profile_card(id).is_some())
                })
        })
}

// Optional fields can be absent. Explicit nulls are not valid puzzle values.
fn complete(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Object(map) => map.values().all(complete),
        Value::Array(items) => items.iter().all(complete),
        _ => true,
    }
}

pub(super) fn valid(p: &Value) -> bool {
    if !complete(p) {
        return false;
    }
    let Ok(s) = Setup::deserialize(p) else {
        return false;
    };
    let side = |s: &str| matches!(s, "corp" | "runner");
    if s.id.len() > 80
        || !s.id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
        || !side(s.side)
        || s.active.is_some_and(|a| !side(a))
        || s.clicks > 12
        || s.turns.is_some_and(|n| !(1..=5).contains(&n))
        || s.solution_version
            .is_some_and(|n| !(2..=drafts::TIMING).contains(&n))
        || s.solution_pool
            .is_some_and(|n| !(4..=drafts::POOL).contains(&n))
        || s.defense == Some(false)
        || (s.decisions.is_some() && s.replies.is_some())
        || !s.target.valid(s.side)
        || s.servers.len() > 24
        || s.rig.len() > 30
        || s.intel.len() > 24
        || !s.intel.iter().all(clue)
        || !s.flags.iter().all(|(&key, &n)| flag(key, n))
        || s.timing.is_some_and(|t| {
            t.corp.is_some_and(|c| !c.valid(false)) || t.runner.is_some_and(|r| !r.valid(true))
        })
    {
        return false;
    }
    let (Some(c), Some(r)) = (s.corp.count("corp"), s.runner.count("runner")) else {
        return false;
    };
    let serial = 10 - u8::from(s.side == "corp") - u8::from(s.active.is_some_and(|a| a != s.side));
    if !s
        .rig
        .iter()
        .all(|card| card.installed("runner", &["program", "hardware", "resource"], serial))
    {
        return false;
    }
    let mut installed = s.rig.len();
    let mut seen = HashSet::new();
    for site in s.servers {
        let remote = site.id.starts_with("remote");
        let kinds: &[&str] = if remote {
            &["upgrade", "asset", "agenda"]
        } else {
            &["upgrade"]
        };
        if !server(site.id)
            || !seen.insert(site.id)
            || site.ice.len() > 30
            || site.root.len() > 30
            || !site
                .ice
                .iter()
                .all(|card| card.installed("corp", &["ice"], serial))
            || !site
                .root
                .iter()
                .all(|card| card.installed("corp", kinds, serial))
            || site
                .root
                .iter()
                .filter(|s| profile_card(s.id()) != Some(("corp", "upgrade")))
                .count()
                > 1
        {
            return false;
        }
        installed += site.ice.len() + site.root.len();
    }
    installed <= 50 && c + r + installed <= 200
}
