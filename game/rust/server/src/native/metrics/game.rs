//! Match counters describe durable writes. Keep only bounded labels while the
//! command is running, then publish after its transaction acknowledges COMMIT.
use super::{Histogram, LATENCY, Label, Series};
use crate::native::{matches::Match, now};
use trace7_catalog::{Kind, Side};
use trace7_live::manual::{ManualMatch, Occurrence};

pub(super) const COMMIT: &[f64] = &[0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.];
pub(super) const DURATION: &[f64] = &[
    30., 60., 120., 300., 600., 900., 1800., 2700., 3600., 7200., 21600., 86400.,
];
pub(super) const TURNS: &[f64] = &[0., 1., 2., 3., 4., 5., 7., 10., 12., 15., 20., 30., 50.];
pub(super) const THINK: &[f64] = &[
    0.0001, 0.0005, 0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1., 2.5, 5.,
];
const SIDES: [Label; 2] = ["corp", "runner"];
const LEVELS: [Label; 4] = ["easy", "medium", "hard", "neural"];
const REASONS: [Label; 7] = [
    "points",
    "flatline",
    "exhaustion",
    "concession",
    "mission",
    "puzzle",
    "alternate",
];
const HEIST: [Label; 4] = [
    "project_scored",
    "job_complete",
    "bonus_secured",
    "lockdown",
];

#[derive(Clone, Default)]
pub(super) struct Stats {
    pub started: Series<1, i64>,
    pub finished: Series<5, i64>,
    pub endings: Series<2, i64>,
    pub matchups: Series<4, i64>,
    pub moves: Series<3, i64>,
    pub runs: Series<4, i64>,
    pub rewinds: Series<1, i64>,
    pub errors: Series<2, i64>,
    pub attempts: Series<2, i64>,
    pub restored: Series<1, i64>,
    pub reads: Series<2, i64>,
    pub steps: Series<2, i64>,
    pub seconds: Series<2, f64>,
    pub recovery: Series<1, Histogram>,
    pub commit: Series<0, Histogram>,
    pub duration: Series<1, Histogram>,
    pub turns: Series<1, Histogram>,
    pub think: Series<2, Histogram>,
}

impl Stats {
    pub fn baseline() -> Self {
        let mut s = Self::default();
        s.commit.entry([]).or_default();
        for path in ["history", "log", "log_page"] {
            for outcome in ["cached", "incremental", "cold"] {
                let labels = [path, outcome];
                s.reads.insert(labels, 0);
                s.steps.insert(labels, 0);
                s.seconds.insert(labels, 0.);
            }
        }
        for outcome in [
            "cached",
            "incremental",
            "cold",
            "fallback",
            "invalid",
            "error",
        ] {
            s.restored.insert([outcome], 0);
        }
        for path in ["cached", "incremental", "cold", "fallback"] {
            s.recovery.entry([path]).or_default();
        }
        for side in SIDES {
            for level in LEVELS {
                s.think.entry([level, side]).or_default();
                s.attempts.insert([level, side], 0);
                s.errors.insert([level, side], 0);
            }
        }
        for reason in HEIST {
            s.endings.insert(["heist", reason], 0);
        }
        let factions = |side| {
            trace7_catalog::all()
                .iter()
                .filter(|c| c.kind == Kind::Identity && c.side == side)
                .map(|c| c.faction.as_str())
                .collect::<std::collections::BTreeSet<_>>()
        };
        let corp = factions(Side::Corp);
        let runner = factions(Side::Runner);
        for mode in [
            "skirmish",
            "campaign",
            "lesson",
            "heist",
            "puzzle",
            "multiplayer",
        ] {
            let multi = mode == "multiplayer";
            s.started.insert([mode], 0);
            s.rewinds.insert([mode], 0);
            s.duration.entry([mode]).or_default();
            s.turns.entry([mode]).or_default();
            for reason in REASONS {
                s.endings.insert([mode, reason], 0);
            }
            for &actor in if multi {
                &["human"][..]
            } else {
                &["human", "ai"][..]
            } {
                for side in SIDES {
                    s.moves.insert([mode, actor, side], 0);
                }
                for server in ["hq", "rd", "archives", "remote"] {
                    for outcome in ["success", "jack", "ice", "stop"] {
                        s.runs.insert([mode, actor, server, outcome], 0);
                    }
                }
            }
            for winner in ["corp", "runner", "draw"] {
                if matches!(mode, "multiplayer" | "skirmish") {
                    for &c in &corp {
                        for &r in &runner {
                            s.matchups.insert([mode, c, r, winner], 0);
                        }
                    }
                }
                let difficulties: &[Label] = match mode {
                    "multiplayer" => &["none"],
                    "puzzle" => &["hard"],
                    "skirmish" => &LEVELS,
                    _ => &LEVELS[..3],
                };
                let opponents: &[Label] = if multi { &["none"] } else { &SIDES };
                for &level in difficulties {
                    for &bot in opponents {
                        for finish in ["played", "conceded"] {
                            s.finished.insert([mode, level, bot, winner, finish], 0);
                        }
                    }
                }
            }
        }
        s
    }
}

pub(super) enum Event {
    Deal(Label),
    Move([Label; 3]),
    Run([Label; 4]),
    Rewind(Label),
    Finish {
        labels: [Label; 5],
        reason: Label,
        matchup: Option<[Label; 4]>,
        duration: f64,
        turns: u32,
    },
    Reconstruction {
        path: Label,
        steps: usize,
        seconds: f64,
    },
}

impl Event {
    pub fn publish(self, s: &mut Stats) {
        match self {
            Self::Deal(mode) => *s.started.entry([mode]).or_default() += 1,
            Self::Move(labels) => *s.moves.entry(labels).or_default() += 1,
            Self::Run(labels) => *s.runs.entry(labels).or_default() += 1,
            Self::Rewind(mode) => *s.rewinds.entry([mode]).or_default() += 1,
            Self::Finish {
                labels,
                reason,
                matchup,
                duration,
                turns,
            } => {
                let mode = labels[0];
                *s.finished.entry(labels).or_default() += 1;
                *s.endings.entry([mode, reason]).or_default() += 1;
                if let Some(key) = matchup {
                    *s.matchups.entry(key).or_default() += 1;
                }
                s.duration
                    .entry([mode])
                    .or_default()
                    .record(DURATION, duration);
                s.turns
                    .entry([mode])
                    .or_default()
                    .record(TURNS, f64::from(turns));
            }
            Self::Reconstruction {
                path,
                steps,
                seconds,
            } => {
                // Native replay reads authenticated chains, never TS view caches.
                let labels = [path, "cold"];
                *s.reads.entry(labels).or_default() += 1;
                *s.steps.entry(labels).or_default() += steps as i64;
                *s.seconds.entry(labels).or_default() += seconds;
            }
        }
    }
}

fn mode(m: &Match) -> Label {
    if m.option("room").is_string() {
        "multiplayer"
    } else if m.option("puzzle").is_string() {
        "puzzle"
    } else if m.option("lesson").is_string() || m.option("runId") == "lessons" {
        "lesson"
    } else if m.is_heist() {
        "heist"
    } else if m.option("chapter").is_string() {
        "campaign"
    } else {
        "skirmish"
    }
}

fn level(m: &Match) -> Label {
    match m.option("level").as_u64() {
        Some(0) => "easy",
        Some(1) => "medium",
        Some(2) => "hard",
        Some(crate::native::neural::LEVEL) if mode(m) == "skirmish" => "neural",
        _ => "none",
    }
}

fn reason(key: Option<&str>) -> Label {
    match key {
        Some("points" | "simultaneousPoints") => "points",
        Some("flatline") => "flatline",
        Some("exhaustion") => "exhaustion",
        Some("concession") => "concession",
        Some("puzzleSolved" | "wrongGoal" | "turnEnded") => "puzzle",
        Some("missionComplete" | "missionBreach" | "missionDeadline") => "mission",
        Some("projectScored") => "project_scored",
        Some("jobComplete") => "job_complete",
        Some("bonusSecured") => "bonus_secured",
        Some("lockdown") => "lockdown",
        _ => "alternate",
    }
}

fn actor(m: &Match, side: Side) -> Label {
    if m.owner(side) == "AI" { "ai" } else { "human" }
}

fn result(m: &Match, game: &ManualMatch, mode: Label, at: u64) -> Option<Event> {
    let winner = m.winner?.name();
    if m.option("reopened") == true {
        return None;
    }
    let state = game.trusted_game();
    let reason = reason(state.reason.as_deref());
    let finish = if reason == "concession" {
        "conceded"
    } else {
        "played"
    };
    let bot = [Side::Corp, Side::Runner]
        .into_iter()
        .find(|s| m.owner(*s) == "AI")
        .map_or("none", Side::name);
    let matchup = if finish == "played" && matches!(mode, "skirmish" | "multiplayer") {
        let faction = |side| {
            let print = trace7_catalog::id(m.deck(side).identity.as_deref()?)
                .ok()?
                .card();
            (print.kind == Kind::Identity && print.side == side).then_some(print.faction.as_str())
        };
        faction(Side::Corp)
            .zip(faction(Side::Runner))
            .map(|(corp, runner)| [mode, corp, runner, winner])
    } else {
        None
    };
    Some(Event::Finish {
        labels: [mode, level(m), bot, winner, finish],
        reason,
        matchup,
        duration: now().saturating_sub(at) as f64 / 1000.,
        turns: state.turn,
    })
}

pub(in crate::native) fn started(m: &Match, game: &ManualMatch, at: u64) {
    super::observe::defer(|pending| {
        let mode = mode(m);
        pending.push(Event::Deal(mode));
        pending.extend(result(m, game, mode, at));
    });
}

pub(in crate::native) fn moved(m: &Match, game: &ManualMatch, at: u64, side: Side, choice: bool) {
    super::observe::defer(|pending| {
        let mode = mode(m);
        if choice {
            pending.push(Event::Move([mode, actor(m, side), side.name()]));
        }
        for entry in &game.trusted_game().activity().events {
            let (server, outcome) = match &entry.fact {
                Occurrence::SuccessfulRun(server) => (server.as_str(), "success"),
                Occurrence::RunEnded {
                    stopped: Some((server, reason)),
                    ..
                } => (server.as_str(), reason.name()),
                _ => continue,
            };
            let server = super::known(&["hq", "rd", "archives"], server).unwrap_or("remote");
            pending.push(Event::Run([mode, actor(m, Side::Runner), server, outcome]));
        }
        pending.extend(result(m, game, mode, at));
    });
}

pub(in crate::native) fn rewound(m: &Match) {
    super::observe::defer(|pending| pending.push(Event::Rewind(mode(m))));
}

pub(in crate::native) fn thought<T, E>(
    m: &Match,
    side: Side,
    choose: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let started = super::observe::start();
    let result = choose();
    if let Some(started) = started {
        let labels = [level(m), side.name()];
        super::observe::sample("ai.plan", started, result.is_err(), |stats, seconds| {
            *stats.attempts.entry(labels).or_default() += 1;
            if result.is_err() {
                *stats.errors.entry(labels).or_default() += 1;
            }
            stats
                .think
                .entry(labels)
                .or_default()
                .record(THINK, seconds);
        });
    }
    result
}

pub(super) fn restore(stats: &mut Stats, source: Option<&'static str>, seconds: f64) {
    let outcome = source.unwrap_or("error");
    *stats.restored.entry([outcome]).or_default() += 1;
    if let Some(source) = source {
        stats
            .recovery
            .entry([source])
            .or_default()
            .record(LATENCY, seconds);
    }
}
