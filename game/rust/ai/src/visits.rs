//! Repeated optional choices are safe to decline only when the acting seat
//! has a specific legal exit. Track visible progress across nested prompts;
//! signed keys, log offsets and the positions of actions are irrelevant.
use crate::{Observation, Offer, Player, Seen};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use trace7_rules::cards::{Effect, Subroutine, definition, ice::Outside};

const WINDOW: usize = 16;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Visits {
    turn: u32,
    recent: VecDeque<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reset: Option<Encounter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    access: Option<Encounter>,
    /// A swap rotates the opaque handle and can restart the access,
    /// so an accepted replacement is scoped to the breached server.
    #[serde(skip_serializing_if = "Option::is_none")]
    replacement: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Encounter {
    fingerprint: u64,
    amounts: Vec<i64>,
    repeats: u8,
}

fn exit(v: &Observation, a: &Offer) -> Option<usize> {
    let find = |kind: &str| v.offers.iter().position(|o| o.kind == kind);
    if matches!(a.kind, "ability" | "runner-ability" | "dynamic-ability") {
        if v.window.is_some()
            && let Some(pass) = pass(v)
        {
            return Some(pass);
        }
        if v.phase == "action" && v.active == v.side && v.run.is_none() {
            let player = if v.side.is_corp() { &v.corp } else { &v.runner };
            return find(if player.clicks > 0 {
                "credit"
            } else {
                "end-turn"
            });
        }
    }
    if v.phase != "choice" || a.early_answer || v.ordering {
        return None;
    }
    if a.kind == "choice" && a.answer == Some(true) && a.pick_purpose == Some("optional") {
        return v.offers.iter().position(|o| {
            o.kind == "choice" && o.answer == Some(false) && o.pick_purpose == Some("optional")
        });
    }
    if a.kind == "select" || (a.kind == "choice" && a.card_pick) {
        return v.offers.iter().position(|o| {
            o.kind == "choice"
                && (matches!(o.mode.as_deref(), Some("decline" | "done"))
                    || o.answer == Some(false))
        });
    }
    None
}

fn pass(v: &Observation) -> Option<usize> {
    v.offers
        .iter()
        .position(|o| matches!(o.kind, "continue" | "pass"))
}

fn restarts(v: &Observation, a: &Offer) -> bool {
    let ice = if a.pick_purpose == Some("jackOut") {
        v.focus.as_ref()
    } else if a.kind == "rez" {
        v.servers
            .iter()
            .flat_map(|s| &s.ice)
            .find(|p| Some(&p.uid) == a.card.as_ref())
    } else {
        None
    };
    ice.is_some_and(resets_run)
}

pub(super) fn resets_run(ice: &Seen) -> bool {
    ice.id.and_then(definition)
        .and_then(|d| d.ice)
        .is_some_and(|i| i.subs.iter().any(|s| {
            matches!(s, Subroutine::Resolve(effects) if effects.iter().any(|effect|matches!(effect,Effect::RedirectOutside(Outside::Same))))
        }))
}

// An optional encounter can reinstall its source under another opaque handle.
// Ignore exactly that root's handle, retaining every other physical copy.
struct Reinstall<'a> {
    root: &'a str,
    ice: &'a str,
    remaining: Option<usize>,
}

fn reinstall<'a>(v: &'a Observation, a: &'a Offer) -> Option<Reinstall<'a>> {
    if !v.side.is_corp() || a.kind != "select" {
        return None;
    }
    let focus = v.focus.as_ref()?;
    let access = v.accessing.as_ref()?;
    let server = v.access_server.as_deref()?;
    let ice = a.card.as_deref()?;
    let site = v.servers.iter().find(|s| s.id == server)?;
    (focus.id.is_some()
        && focus.id == access.id
        && site.root.iter().any(|p| p.uid == focus.uid)
        && site.ice.iter().any(|p| p.uid == ice))
    .then_some(Reinstall {
        root: &focus.uid,
        ice,
        remaining: v.access_total.map(|n| n.saturating_sub(v.access_index)),
    })
}

pub(crate) fn access_ice(v: &Observation, a: &Offer) -> bool {
    reinstall(v, a).is_some()
}

// Separate renewable credit and power from the rest of the physical board.
// Credits earned on one card cannot compensate for draining a different card.
fn piece(p: &Seen, mask: Option<&str>, amounts: &mut Vec<i64>, h: &mut DefaultHasher) {
    if amounts.is_empty() && mask != Some(p.uid.as_str()) {
        p.hash(h);
        return;
    }
    (&p.used, p.rez_cost, p.cannot_score).hash(h);
    (
        p.id,
        p.seen_id,
        (mask != Some(p.uid.as_str())).then_some(&p.uid),
        p.rezzed,
        p.installed_this_turn,
        p.suppressed,
        p.strength,
        p.advancement,
        &p.ice_types,
        &p.subs,
    )
        .hash(h);
    if amounts.is_empty() {
        p.counters.hash(h);
    } else {
        (p.counters.advancement, p.counters.virus, p.counters.agenda).hash(h);
        amounts.extend([p.counters.credit, p.counters.power]);
    }
    p.hosted.len().hash(h);
    for child in &p.hosted {
        piece(child, None, amounts, h);
    }
}

fn board(v: &Observation, mask: Option<&str>, amounts: &mut Vec<i64>, h: &mut DefaultHasher) {
    v.hand.hash(h);
    v.rig.len().hash(h);
    for p in &v.rig {
        piece(p, None, amounts, h);
    }
    for site in &v.servers {
        (&site.id, site.marked, site.ice.len(), site.root.len()).hash(h);
        for p in &site.ice {
            piece(p, None, amounts, h);
        }
        for p in &site.root {
            piece(p, mask, amounts, h);
        }
    }
}

fn balance(p: &Player, h: &mut DefaultHasher) {
    (p.identity, &p.scored, &p.other, &p.visible_hand).hash(h);
    (
        p.active_identity,
        p.clicks,
        p.bad_pub,
        p.deck,
        p.points,
        p.memory,
        p.max_memory,
        p.hand_size,
        &p.discard,
    )
        .hash(h);
}

fn encounter(
    v: &Observation,
    prior: &mut Option<Encounter>,
    access: Option<&Reinstall<'_>>,
) -> (u8, bool) {
    let mut h = DefaultHasher::new();
    (v.turn, v.run.as_ref().map(|r| &r.server)).hash(&mut h);
    balance(&v.runner, &mut h);
    balance(&v.corp, &mut h);
    if let Some(x) = access {
        (
            &v.run,
            &v.access_server,
            x.ice,
            x.remaining,
            v.accessing.as_ref().and_then(|p| p.id),
        )
            .hash(&mut h);
    }
    let mut amounts = vec![
        v.runner.credits,
        v.corp.credits,
        v.runner.tags,
        v.runner.limit,
        v.corp.limit,
    ];
    board(v, access.map(|x| x.root), &mut amounts, &mut h);
    while amounts.len() > 2 && amounts.last() == Some(&0) {
        amounts.pop();
    }
    let fingerprint = h.finish();
    let old = prior.as_ref();
    let repeats = old
        .filter(|last| {
            last.fingerprint == fingerprint
                && last
                    .amounts
                    .iter()
                    .enumerate()
                    .all(|(i, n)| amounts.get(i).copied().unwrap_or_default() >= *n)
        })
        .map_or(0, |last| last.repeats.saturating_add(1));
    let earned = old
        .and_then(|p| p.amounts.first())
        .is_some_and(|&n| amounts[0] > n);
    *prior = Some(Encounter {
        fingerprint,
        amounts,
        repeats,
    });
    (repeats, earned)
}

fn fingerprint(v: &Observation, a: &Offer, access: Option<&Reinstall<'_>>) -> u64 {
    let mut h = DefaultHasher::new();
    (
        v.side.is_corp(),
        v.active.is_corp(),
        v.phase,
        v.window,
        &v.run,
        &v.central_runs,
        &v.corp,
        &v.runner,
        &v.access_server,
        v.run_bottom_access,
    )
        .hash(&mut h);
    let mut amounts = Vec::new();
    let mask = access.map(|x| x.root);
    if let Some(focus) = &v.focus {
        piece(focus, mask, &mut amounts, &mut h);
    }
    if let Some(card) = &v.accessing {
        piece(card, mask, &mut amounts, &mut h);
    }
    if let Some(x) = access {
        x.remaining.hash(&mut h);
    } else {
        (v.access_index, v.access_total).hash(&mut h);
    }
    board(v, mask, &mut amounts, &mut h);
    (
        a.kind,
        &a.card,
        a.id,
        &a.server,
        a.pick_purpose,
        &a.mode,
        a.ability_mode,
        a.ability_order,
        a.amount,
        a.sub_index,
        a.credit_cost,
        a.click_cost,
    )
        .hash(&mut h);
    h.finish()
}

impl Visits {
    pub(crate) fn accepted_replacement(&self, site: &str) -> bool {
        self.replacement.as_deref() == Some(site)
    }
    pub(super) fn record_replacement(&mut self, v: &Observation, choice: &Offer) {
        if v.run.is_none() && v.accessing.is_none() {
            self.replacement = None;
        } else if choice.pick_purpose == Some("accessReplacement") && choice.answer == Some(true) {
            self.replacement = v
                .access_server
                .clone()
                .or_else(|| v.run.as_ref().map(|r| r.server.clone()));
        }
    }

    pub(super) fn avoid(&mut self, v: &Observation, _level: u8, preferred: usize) -> usize {
        if self.turn != v.turn {
            *self = Self {
                turn: v.turn,
                ..Self::default()
            };
        }
        if v.run.is_none() && v.accessing.is_none() {
            self.access = None;
            self.reset = None;
        }
        let Some(action) = v.offers.get(preferred) else {
            return preferred;
        };
        if v.run.is_some() && restarts(v, action) {
            let (repeats, earned) = encounter(v, &mut self.reset, None);
            let limit = if earned { 2 } else { 1 };
            if v.side.is_corp() && repeats > limit {
                return pass(v).unwrap_or(preferred);
            }
            if !v.side.is_corp() && repeats >= limit && action.answer != Some(true) {
                return v
                    .offers
                    .iter()
                    .position(|o| o.pick_purpose == Some("jackOut") && o.answer == Some(true))
                    .unwrap_or(preferred);
            }
        }
        let Some(leave) = exit(v, action) else {
            return preferred;
        };
        let access = reinstall(v, action);
        if let Some(x) = &access
            && encounter(v, &mut self.access, Some(x)).0 >= 2
        {
            return leave;
        }
        let key = fingerprint(v, action, access.as_ref());
        if self
            .recent
            .iter()
            .filter(|&&other| other == key)
            .nth(1)
            .is_some()
        {
            return leave;
        }
        if self.recent.len() >= WINDOW {
            self.recent.drain(..=self.recent.len() - WINDOW);
        }
        self.recent.push_back(key);
        preferred
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::observation::{Run, Server};
    use trace7_rules::{Side, id};

    fn answer(purpose: &'static str, yes: bool) -> Offer {
        Offer {
            kind: "choice",
            pick_purpose: Some(purpose),
            answer: Some(yes),
            ..Default::default()
        }
    }

    #[test]
    fn only_explicit_exits_and_only_on_the_third_unchanged_visit() {
        let mut v = position(Side::Runner, "choice");
        v.offers = vec![answer("optional", true), answer("optional", false)];
        let mut m = Visits::default();
        for i in 0..4 {
            v.runner.tags = i % 2;
            assert_eq!(m.avoid(&v, 1, 0), 0);
        }
        v.ordering = true;
        assert_eq!(m.avoid(&v, 1, 0), 0);
        v.ordering = false;
        assert_eq!(m.avoid(&v, 1, 0), 1);
        v.offers[1].pick_purpose = None;
        assert_eq!(m.avoid(&v, 1, 0), 0);
        v.offers[1].pick_purpose = Some("optional");
        v.turn += 1;
        assert_eq!(m.avoid(&v, 1, 0), 0);
    }

    #[test]
    fn reset_allows_an_extra_profitable_trip_and_respects_draining_counters() {
        let mut v = position(Side::Runner, "choice");
        v.offers = vec![answer("jackOut", false), answer("jackOut", true)];
        v.run = Some(Run {
            server: "hq".into(),
            ..Default::default()
        });
        v.focus = Some(Seen {
            id: Some(id("cell_portal").unwrap()),
            ..Default::default()
        });
        let mut gear = Seen::default();
        gear.counters.credit = 2;
        v.rig = vec![gear];
        let mut m = Visits::default();
        for (credits, hosted, expected) in [(0, 2, 0), (1, 2, 0), (2, 1, 0), (3, 1, 0), (4, 1, 1)] {
            v.runner.credits = credits;
            v.rig[0].counters.credit = hosted;
            assert_eq!(m.avoid(&v, 2, 0), expected);
        }
    }

    #[test]
    fn reinstalling_a_root_with_a_fresh_handle_cannot_force_endless_accesses() {
        let mut v = position(Side::Corp, "choice");
        v.offers = vec![
            Offer {
                kind: "select",
                card: Some("ice".into()),
                ..Default::default()
            },
            Offer {
                kind: "choice",
                mode: Some("decline".into()),
                ..Default::default()
            },
        ];
        let mut m = Visits::default();
        v.servers = vec![Server {
            id: "hq".into(),
            ice: vec![Seen {
                uid: "ice".into(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        v.access_server = Some("hq".into());
        for i in 1..=3 {
            let root = || Seen {
                id: Some(id("caprice_nisei").unwrap()),
                uid: format!("handle{i}"),
                ..Default::default()
            };
            v.accessing = Some(root());
            v.focus = Some(root());
            v.servers[0].root = vec![root()];
            v.access_index = i;
            v.access_total = Some(i + 1);
            v.runner.tags += 1;
            assert_eq!(m.avoid(&v, 1, 0), usize::from(i == 3));
        }
    }
}

#[cfg(test)]
mod decisions;
#[cfg(test)]
mod loops;
