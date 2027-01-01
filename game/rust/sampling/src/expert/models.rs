//! Column order is part of the trained model. The only inputs are the
//! public board, the observing seat's hand and its previous observations.
use std::collections::BTreeMap;
use trace7_ai::{Model, matches_class, remote_features};
use trace7_catalog::{Kind, Side};
use trace7_rules::{
    cards::Class,
    observation::{Card, HeistPlan, Observation, Server},
};

include!(concat!(env!("OUT_DIR"), "/expert.rs"));

fn cap(n: i64, limit: i64) -> f64 {
    n.clamp(0, limit) as f64 / limit as f64
}
fn count(n: usize, limit: i64) -> f64 {
    cap(n as i64, limit)
}
fn bit(value: bool) -> f64 {
    f64::from(u8::from(value))
}
fn plans(v: &Observation) -> [f64; 9] {
    use HeistPlan::*;
    let public = v.heist.as_ref().and_then(|h| h.plan);
    [
        Rush, Assets, Damage, Blackout, Paywall, Fortress, Demolition, Overwrite, Skunkworks,
    ]
    .map(|p| bit(public == Some(p)))
}
fn remote(s: &Server) -> bool {
    !matches!(s.id.as_str(), "archives" | "hq" | "rd")
}
fn breaker(f: &Card) -> Option<Class> {
    let card = f.id?.card();
    if !card.has_subtype("icebreaker") {
        return None;
    }
    Some(
        card.subtypes
            .iter()
            .find_map(|name| match name.as_str() {
                "fracter" => Some(Class::Barrier),
                "killer" => Some(Class::Sentry),
                "decoder" => Some(Class::CodeGate),
                "ai" => Some(Class::Any),
                _ => None,
            })
            .unwrap_or(Class::Any),
    )
}

pub fn features(v: &Observation) -> [f64; 77] {
    let r = &v.runner;
    let c = &v.corp;
    let runner = v.side == Side::Runner;
    let ice = || v.servers.iter().flat_map(|s| &s.ice);
    let roots = || v.servers.iter().flat_map(|s| s.root_contents());
    let remotes = || v.servers.iter().filter(|s| remote(s));
    let kind = |p: &Card| p.id.map(|id| id.card().kind);
    let tools: Vec<_> = v.faceup_rig(None).filter(|p| !p.suppressed).collect();
    let classes = || tools.iter().copied().filter_map(breaker);
    let guard = |id: &str| {
        let Some(s) = v.servers.iter().find(|s| s.id == id) else {
            return [0.; 3];
        };
        [
            count(s.ice.len(), 4),
            count(s.ice.iter().filter(|p| p.rezzed).count(), 3),
            count(
                s.ice
                    .iter()
                    .filter(|p| p.id.is_some() && !classes().any(|c| matches_class(p, c)))
                    .count(),
                3,
            ),
        ]
    };
    let agendas = || roots().filter(|p| kind(p) == Some(Kind::Agenda));
    let hand = |k| v.hand.iter().filter(|p| kind(p) == Some(k)).count();
    let systems = |side: Side| {
        count(
            v.heist
                .as_ref()
                .map_or(0, |h| h.systems.owned[side as usize].len()),
            3,
        )
    };
    let mut row = [0.; 77];
    row[..22].copy_from_slice(&[
        cap(v.turn.into(), 16),
        bit(v.active == Side::Runner),
        bit(v.heist.is_some()),
        cap(r.points, 7),
        cap(c.points, 7),
        cap(r.goal - r.points, 7),
        cap(c.goal - c.points, 7),
        bit(r.points >= r.goal - 2),
        bit(c.points >= c.goal - 2),
        cap(r.credits, 6),
        cap(r.credits, 18),
        cap(c.credits, 6),
        cap(c.credits, 18),
        count(r.hand_size, 6),
        count(c.hand_size, 6),
        cap(r.limit, 6),
        cap(r.deck, 35),
        cap(c.deck, 40),
        cap(r.tags, 3),
        cap(c.bad_pub, 3),
        count(v.rig.len(), 9),
        cap(r.max_memory - r.memory, 5),
    ]);
    row[22..26].copy_from_slice(
        &[Class::Barrier, Class::CodeGate, Class::Sentry, Class::Any]
            .map(|class| bit(classes().any(|b| b == class))),
    );
    row[26..38].copy_from_slice(
        &[
            "coalescence",
            "k2cp_turbine",
            "boomerang",
            "conduit",
            "docklands_pass",
            "wake_implant_v2a_jrj",
            "daily_casts",
            "gourmand",
            "devadatta_drone",
            "dreamnet",
            "cacophony",
            "swift",
        ]
        .map(|name| {
            bit(tools
                .iter()
                .any(|p| p.id.is_some_and(|id| id.name() == name)))
        }),
    );
    row[38] = cap(
        v.rig
            .iter()
            .map(|p| p.counters.power + p.counters.virus)
            .sum(),
        9,
    );
    row[39] = count(
        r.scored
            .iter()
            .filter(|p| p.id.is_some_and(|id| id.name() == "jeitinho"))
            .count(),
        2,
    );
    row[40..43].copy_from_slice(&guard("hq"));
    row[43..46].copy_from_slice(&guard("rd"));
    let economy = v
        .hand
        .iter()
        .filter(|p| {
            p.id.is_some_and(|id| {
                matches!(
                    id.name(),
                    "sure_gamble"
                        | "creative_commission"
                        | "clean_getaway"
                        | "hedge_fund"
                        | "government_subsidy"
                        | "hansei_review"
                )
            })
        })
        .count();
    row[46..61].copy_from_slice(&[
        count(remotes().count(), 6),
        count(ice().count(), 10),
        count(ice().filter(|p| p.rezzed).count(), 7),
        count(
            remotes()
                .filter(|s| !s.ice.is_empty() && !s.root_slots().is_empty())
                .count(),
            4,
        ),
        count(
            roots()
                .filter(|p| p.rezzed && kind(p) == Some(Kind::Asset))
                .count(),
            5,
        ),
        count(roots().filter(|p| !p.rezzed).count(), 5),
        cap(
            roots().map(|p| p.counters.advancement).max().unwrap_or(0),
            4,
        ),
        count(agendas().count(), 3),
        cap(
            agendas().map(|p| p.counters.advancement).max().unwrap_or(0),
            4,
        ),
        count(economy, 3),
        count(hand(if runner { Kind::Program } else { Kind::Ice }), 4),
        count(hand(Kind::Agenda), 4),
        count(hand(if runner { Kind::Event } else { Kind::Operation }), 5),
        systems(Side::Corp),
        systems(Side::Runner),
    ]);
    row[61..64].copy_from_slice(
        &["anarch", "criminal", "shaper"]
            .map(|s| bit(r.identity.is_some_and(|p| p.card().faction == s))),
    );
    row[64..68].copy_from_slice(
        &["jinteki", "nbn", "weyland_consortium", "haas_bioroid"]
            .map(|s| bit(c.identity.is_some_and(|p| p.card().faction == s))),
    );
    row[68..].copy_from_slice(&plans(v));
    row
}

pub fn value(v: &Observation) -> f64 {
    let model = if v.side == Side::Runner {
        &RUNNER
    } else {
        &CORP
    };
    model.probability(&features(v))
}

#[derive(Clone, Debug, PartialEq)]
pub struct History {
    known: BTreeMap<String, (u32, i64)>,
    hand: i64,
    credits: i64,
    deck: i64,
    score: i64,
    ice: i64,
}
fn ice_count(v: &Observation) -> i64 {
    v.servers.iter().map(|s| s.ice.len() as i64).sum()
}
impl History {
    pub fn snapshot(v: &Observation, previous: Option<&Self>) -> Self {
        let known = v
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .map(|p| {
                let since = previous.and_then(|h| h.since(&p.uid)).unwrap_or(v.turn);
                (p.uid.clone(), (since, p.counters.advancement))
            })
            .collect();
        Self {
            known,
            hand: v.corp.hand_size as i64,
            credits: v.corp.credits,
            deck: v.corp.deck,
            score: v.corp.points,
            ice: ice_count(v),
        }
    }
    pub fn since(&self, id: &str) -> Option<u32> {
        self.known.get(id).map(|p| p.0)
    }
}

pub fn behavior(v: &Observation, prev: Option<&History>) -> Option<[f64; 22]> {
    if v.side != Side::Runner {
        return None;
    }
    let c = &v.corp;
    let diff = |n: i64, scale: i64| n.clamp(-scale, scale) as f64 / scale as f64;
    let mut row = [0.; 22];
    row[..7].copy_from_slice(&[
        count(c.hand_size, 6),
        cap(c.deck, 44),
        cap(c.points, 7),
        cap(v.runner.points, 7),
        cap(c.credits, 12),
        cap(v.turn.into(), 14),
        bit(prev.is_none()),
    ]);
    if let Some(h) = prev {
        row[7..12].copy_from_slice(&[
            diff(c.hand_size as i64 - h.hand, 4),
            diff(c.credits - h.credits, 10),
            diff(h.deck - c.deck, 5),
            diff(c.points - h.score, 3),
            diff(ice_count(v) - h.ice, 3),
        ]);
    }
    row[12] = count(
        v.servers
            .iter()
            .flat_map(|s| s.root_contents())
            .filter(|p| p.id.is_none() && prev.and_then(|h| h.since(&p.uid)).is_none())
            .count(),
        3,
    );
    row[13..].copy_from_slice(&plans(v));
    Some(row)
}

pub fn location(v: &Observation, s: &Server, prev: Option<&History>) -> Option<[f64; 44]> {
    let mut row = [0.; 44];
    row[..18].copy_from_slice(&remote_features(v, s, |id| prev.and_then(|h| h.since(id)))?);
    row[18..40].copy_from_slice(&behavior(v, prev)?);
    let mut fresh = 0;
    let mut advancement = 0;
    for p in s.root_contents().filter(|p| p.id.is_none()) {
        let old = prev.and_then(|h| h.known.get(&p.uid));
        fresh += usize::from(old.is_none());
        advancement = advancement.max(p.counters.advancement - old.map_or(0, |q| q.1));
    }
    row[40..].copy_from_slice(&[
        count(fresh, 2),
        cap(advancement, 3),
        bit(s.id == "remote1"),
        bit(!s.ice.is_empty() && fresh > 0),
    ]);
    Some(row)
}
pub fn hq_probability(v: &Observation, prev: Option<&History>) -> Option<f64> {
    Some(HQ.probability(&behavior(v, prev)?))
}
pub fn remote_probability(v: &Observation, s: &Server, prev: Option<&History>) -> Option<f64> {
    Some(REMOTE.probability(&location(v, s, prev)?))
}
