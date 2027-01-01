//! Evaluate authored predicates against numbered piles. Each parent contributes
//! a separate pile. An empty pile is a match for zero, a missing host is not.
use super::{Deserialize, Game, PrintId, Serialize, Side};
use trace7_live::manual::{CounterKind, Piece};

#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Condition {
    All {
        all: Vec<Condition>,
    },
    Any {
        any: Vec<Condition>,
    },
    Resource {
        side: Side,
        resource: Resource,
        #[serde(flatten)]
        comparison: Comparison,
    },
    Count {
        zone: Zone,
        server: Option<String>,
        hosts: Option<Vec<Host>>,
        start: Option<usize>,
        count: Option<usize>,
        card: Option<PrintId>,
        counter: Option<Counter>,
        #[serde(flatten)]
        comparison: Comparison,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Host {
    position: Option<usize>,
    id: Option<PrintId>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Resource {
    Credits,
    Clicks,
    Tags,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Zone {
    Hq,
    Rd,
    Archives,
    Grip,
    Stack,
    Heap,
    CorpScored,
    RunnerScored,
    CorpRemoved,
    RunnerRemoved,
    Rig,
    Ice,
    Root,
}

impl Zone {
    fn cards<'a>(&self, g: &'a Game, server: Option<&str>) -> Option<Vec<&'a Piece>> {
        use Zone::*;
        let pile = match self {
            Hq => &g.corp.hand,
            Rd => &g.corp.deck,
            Archives => &g.corp.discard,
            Grip => &g.runner.hand,
            Stack => &g.runner.deck,
            Heap => &g.runner.discard,
            CorpScored => &g.corp.scored,
            RunnerScored => &g.runner.scored,
            CorpRemoved => &g.corp.removed,
            RunnerRemoved => &g.runner.removed,
            Rig => &g.rig,
            Ice => &g.server(server?)?.ice,
            Root => return Some(g.server(server?)?.root_slots().collect()),
        };
        Some(pile.iter().filter(|p| p.host.is_none()).collect())
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Counter {
    Advancement,
    Credit,
    Agenda,
    Virus,
    Power,
    BadPub,
}
impl Counter {
    fn amount(self, p: &Piece) -> i32 {
        i32::from(
            p.counter(match self {
                Self::Advancement => CounterKind::Advancement,
                Self::Credit => CounterKind::Credits,
                Self::Agenda => CounterKind::Agenda,
                Self::Virus => CounterKind::Virus,
                Self::Power => CounterKind::Power,
                Self::BadPub => CounterKind::BadPublicity,
            })
            .unwrap_or(0),
        )
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Comparison {
    Equals(i32),
    AtLeast(i32),
    AtMost(i32),
}
impl Comparison {
    fn valid(&self) -> bool {
        let (Self::Equals(n) | Self::AtLeast(n) | Self::AtMost(n)) = self;
        (0..=9999).contains(n)
    }

    fn accepts(&self, value: i32) -> bool {
        match self {
            Self::Equals(n) => value == *n,
            Self::AtLeast(n) => value >= *n,
            Self::AtMost(n) => value <= *n,
        }
    }
}

/// Only the private author replay requests a breakdown. Plan selection
/// stops at the first decisive child and exposes just the root result.
#[derive(Serialize)]
pub(super) struct Evaluation {
    matches: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<i32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<Evaluation>,
}

impl Condition {
    pub(super) fn valid(&self) -> bool {
        self.validate(0, &mut 64)
    }

    fn validate(&self, depth: usize, budget: &mut usize) -> bool {
        if depth > 4 || *budget == 0 {
            return false;
        }
        *budget -= 1;
        match self {
            Self::All { all: group } | Self::Any { any: group } => {
                (1..=8).contains(&group.len())
                    && group.iter().all(|child| child.validate(depth + 1, budget))
            }
            Self::Resource {
                side,
                resource,
                comparison,
            } => comparison.valid() && !matches!((side, resource), (Side::Corp, Resource::Tags)),
            Self::Count {
                zone,
                server,
                hosts,
                start,
                count,
                counter,
                comparison,
                ..
            } => {
                let site = matches!(zone, Zone::Ice | Zone::Root);
                let may_host = site || matches!(zone, Zone::Rig);
                let slots = 1..=1000;
                comparison.valid()
                    && site == server.is_some()
                    && server
                        .as_deref()
                        .is_none_or(crate::native::puzzles::valid_server)
                    && start.is_none_or(|n| slots.contains(&n))
                    && count.is_none_or(|n| slots.contains(&n))
                    && hosts.as_ref().is_none_or(|path| {
                        may_host
                            && (1..=trace7_live::manual::puzzle::limits::HOST_DEPTH)
                                .contains(&path.len())
                            && path
                                .iter()
                                .all(|h| h.position.is_none_or(|n| slots.contains(&n)))
                    })
                    && (counter.is_none()
                        || may_host
                        || matches!(zone, Zone::CorpScored | Zone::RunnerScored))
            }
        }
    }

    // Only plan selection sees the entire board. It returns a boolean,
    // never private cards or solver-side information to the AI.
    pub(super) fn matches(&self, g: &Game) -> bool {
        self.matches_for(g, None)
    }

    pub(super) fn matches_for(&self, g: &Game, seat: Option<Side>) -> bool {
        self.evaluate(g, seat, false).matches
    }

    pub(super) fn preview(&self, g: &Game) -> Evaluation {
        self.evaluate(g, None, true)
    }

    fn evaluate(&self, g: &Game, seat: Option<Side>, details: bool) -> Evaluation {
        let visible =
            |p: &Piece| seat.is_none_or(|side| p.id.card().side == side || p.faceup || p.rezzed);
        let (comparison, value) = match self {
            Self::All { all: group } | Self::Any { any: group } => {
                let all = matches!(self, Self::All { .. });
                let mut matches = all;
                let mut children = Vec::new();
                for child in group {
                    let result = child.evaluate(g, seat, details);
                    if result.matches != all {
                        matches = !all;
                        if !details {
                            break;
                        }
                    }
                    if details {
                        children.push(result);
                    }
                }
                return Evaluation {
                    matches,
                    value: None,
                    children,
                };
            }
            Self::Resource {
                side,
                resource,
                comparison,
            } => {
                let player = g.player(*side);
                (
                    comparison,
                    Some(match resource {
                        Resource::Credits => i32::from(player.credits),
                        Resource::Clicks => i32::from(player.clicks),
                        Resource::Tags => i32::from(player.tags),
                    }),
                )
            }
            Self::Count {
                zone,
                server,
                hosts,
                start,
                count,
                card,
                counter,
                comparison,
            } => {
                let value = zone.cards(g, server.as_deref()).and_then(|top| {
                    let hosts = hosts.as_deref().unwrap_or_default();
                    let mut piles = vec![top];
                    for (i, host) in hosts.iter().enumerate() {
                        let installed = counter.is_some() || i + 1 < hosts.len();
                        let mut next = Vec::new();
                        for pile in piles {
                            for (index, p) in pile.into_iter().enumerate() {
                                if host.position.is_some_and(|pos| pos != index + 1)
                                    || host.id.is_some_and(|id| !visible(p) || p.id != id)
                                {
                                    continue;
                                }
                                if let Some(children) = g.puzzle_hosted(p, installed, visible(p)) {
                                    next.push(children);
                                }
                            }
                        }
                        if next.is_empty() {
                            return None;
                        }
                        piles = next;
                    }
                    let offset = start.unwrap_or(1).checked_sub(1)?;
                    let value = piles
                        .into_iter()
                        .flat_map(|pile| {
                            pile.into_iter()
                                .skip(offset)
                                .take(count.unwrap_or(usize::MAX))
                        })
                        .filter(|p| card.is_none_or(|id| visible(p) && p.id == id))
                        .map(|p| counter.map_or(1, |c| c.amount(p)))
                        .sum();
                    Some(value)
                });
                (comparison, value)
            }
        };
        Evaluation {
            matches: value.is_some_and(|n| comparison.accepts(n)),
            value,
            children: Vec::new(),
        }
    }
}
