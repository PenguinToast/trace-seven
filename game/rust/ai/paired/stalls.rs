//! Offline diagnostic. Select probes from Runner-visible offers, then test
//! the immediate run and an install followed by that run on separate branches.
//! Branches use the current policy in both seats. A witness demonstrates
//! access on this deal. It does not demonstrate a higher chance of winning.
use super::{Deal, roll};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::{BTreeMap, BTreeSet};
use trace7_ai::{Context, List, Memory};
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    DecisionPoint, Kind, Occurrence, PrintId, definition,
    observation::{Card, Interaction, Observation, Server},
};

#[derive(Default, Serialize)]
pub(super) struct Audit {
    probes: usize,
    witness: Option<Value>,
    error: Option<String>,
    #[serde(skip)]
    memory: [Memory; 2],
    #[serde(skip)]
    deferred: BTreeMap<PrintId, usize>,
    #[serde(skip)]
    tried: BTreeSet<(u32, String, PrintId)>,
}

pub(super) struct Seats<'a> {
    pub deal: &'a Deal,
    pub lists: &'a [List; 2],
    pub seed: &'a Sha256,
}

impl Seats<'_> {
    fn context(&self, p: &DecisionPoint, v: &Observation) -> Context<'_> {
        let i = v.side as usize;
        Context {
            level: self.deal.level,
            practice: true,
            own: Some(&self.lists[i]),
            opponent: (self.deal.level == 2).then_some(&self.lists[1 - i]),
            roll: roll(self.seed, v, p.game().decision_number()),
        }
    }
}

fn runner(v: &Observation) -> bool {
    !v.side.is_corp() && v.side == v.active && v.phase == "action" && v.run.is_none()
}
fn run(v: &Observation, site: &str) -> Option<usize> {
    v.offers
        .iter()
        .position(|a| a.kind == OfferKind::Run && a.server.as_deref() == Some(site))
}
fn agenda(p: &Card) -> bool {
    p.id.or(p.seen_id)
        .is_some_and(|id| id.card().kind == Kind::Agenda)
}
fn priority(v: &Observation, s: &Server) -> Option<usize> {
    if s.ice.is_empty()
        || s.ice.iter().any(|p| !p.rezzed || p.id.is_none())
        || run(v, &s.id).is_none()
    {
        return None;
    }
    if s.root.iter().any(agenda) {
        return Some(0);
    }
    match s.id.as_str() {
        "archives" => v.corp.discard.iter().any(agenda).then_some(0),
        "hq" => (v.corp.visible_hand.len() < v.corp.hand_size
            || v.corp.visible_hand.iter().any(agenda))
        .then_some(2),
        "rd" => (v.corp.deck > 0 && !v.central_runs.contains(&s.id)).then_some(3),
        _ => s
            .root
            .iter()
            .any(|c| c.id.or(c.seen_id).is_none())
            .then_some(1),
    }
}

#[derive(Default, Serialize)]
struct Route {
    moves: Vec<usize>,
    overrides: usize,
    accesses: usize,
    points: i64,
    power: i64,
    breaks: usize,
    bypasses: usize,
    corp_replies: usize,
}

struct Probe<'a> {
    point: &'a DecisionPoint,
    seats: &'a Seats<'a>,
    step: u32,
    site: &'a str,
    tool: PrintId,
    install: usize,
}

impl Probe<'_> {
    // Follow the current policy through the run. Reject redirects, unfinished
    // paths and a loss on the run. Only count use of the copy just installed.
    fn replay(&self, mut memory: [Memory; 2], prepare: bool) -> Result<Option<Route>, String> {
        let mut p = self.point.clone();
        let mut route = Route::default();
        let mut launch = true;
        let mut copy = None;
        let mut success = false;
        for n in 0..160 {
            let v = p.observation()?;
            let i = v.side as usize;
            let ctx = self.seats.context(&p, &v);
            let native = trace7_ai::decide(&v, &memory[i], ctx)?;
            let k = if n == 0 && prepare {
                self.install
            } else if launch && runner(&v) {
                let Some(k) = run(&v, self.site) else {
                    return Ok(None);
                };
                launch = false;
                k
            } else {
                native.index
            };
            if k != native.index {
                route.overrides += 1;
            }
            if v.side.is_corp() && v.offers.len() > 1 && route.accesses == 0 {
                route.corp_replies += 1
            }
            let a = &v.offers[k];
            let bypass = matches!(a.interaction, Some(Interaction::Bypass))
                && (a.id == Some(self.tool)
                    || v.focus.as_ref().is_some_and(|t| t.id == Some(self.tool)));
            memory[i] = if k == native.index {
                native.memory
            } else {
                trace7_ai::memory_after(&v, &memory[i], ctx, k)?
            };
            route.moves.push(k);
            p.begin_revision(self.step + n);
            p = p.play(k)?;
            if !self.seats.deal.manual {
                p = p.settle_smart()?.0;
            }
            let mut done = false;
            for e in &p.game().activity().events {
                match &e.fact {
                    Occurrence::Installed { card, .. } if prepare && card.print == self.tool => {
                        copy = Some(card.uid)
                    }
                    Occurrence::RunStarted { server, .. } if launch || server != self.site => {
                        return Ok(None);
                    }
                    Occurrence::Redirected { .. } => return Ok(None),
                    Occurrence::Broken {
                        source, indices, ..
                    } if Some(source.uid) == copy => route.breaks += indices.len(),
                    Occurrence::Bypassed { payment, .. }
                        if copy.is_some()
                            && (bypass
                                || e.origin
                                    .cause
                                    .source()
                                    .is_some_and(|c| Some(c.uid) == copy)) =>
                    {
                        route.bypasses += 1;
                        if let Some(trace7_rules::run::BypassCharge::Power(n)) = payment {
                            route.power += i64::from(*n);
                        }
                    }
                    Occurrence::SuccessfulRun(server) if server == self.site => success = true,
                    Occurrence::Accessed { direct: false, .. } if success => route.accesses += 1,
                    Occurrence::Scored { side, points, .. } if success && !side.is_corp() => {
                        route.points += i64::from(*points)
                    }
                    Occurrence::RunEnded { .. } => done = true,
                    _ => (),
                }
            }
            if p.game().result().is_some_and(|r| r.name() == "corp") {
                return Ok(None);
            }
            if done || p.game().is_finished() {
                return Ok(Some(route));
            }
            if p.game().turn != self.point.game().turn {
                return Ok(None);
            }
        }
        Ok(None)
    }
}

impl Audit {
    pub(super) fn record(
        &mut self,
        point: &DecisionPoint,
        v: &Observation,
        step: u32,
        index: usize,
        seats: Seats<'_>,
    ) {
        // Bound diagnostic work. Never change the real menu, policy or game.
        if self.probes >= 8 || self.witness.is_some() || self.error.is_some() {
            return;
        }
        let i = v.side as usize;
        let result = self.probe(point, v, step, index, &seats).and_then(|()| {
            trace7_ai::memory_after(v, &self.memory[i], seats.context(point, v), index)
        });
        match result {
            Ok(memory) => self.memory[i] = memory,
            Err(error) => self.error = Some(error),
        }
    }

    fn probe(
        &mut self,
        point: &DecisionPoint,
        v: &Observation,
        step: u32,
        index: usize,
        seats: &Seats<'_>,
    ) -> Result<(), String> {
        if !runner(v) {
            return Ok(());
        }
        let mut held = BTreeMap::new();
        for (i, a) in v.offers.iter().enumerate() {
            if let Some(id) = a.id
                && a.kind == OfferKind::Play
                && matches!(
                    id.card().kind,
                    Kind::Program | Kind::Hardware | Kind::Resource
                )
                && !v.rig.iter().any(|p| p.id == Some(id))
                && let Some(d) = definition(id)
                && (d.bypass.is_some() || d.breaker.is_some())
            {
                held.entry(id).or_insert((i, d));
            }
        }
        self.deferred.retain(|id, _| held.contains_key(id));
        let selected = v.offers[index].kind;
        if !matches!(selected, OfferKind::Draw | OfferKind::Credit) {
            return Ok(());
        }
        for id in held.keys() {
            *self.deferred.entry(*id).or_default() += 1;
        }
        if v.runner.clicks < 2 {
            return Ok(());
        }
        let mut candidates = vec![];
        for site in &v.servers {
            let Some(rank) = priority(v, site) else {
                continue;
            };
            for (&tool, &(install, d)) in &held {
                if self.deferred[&tool] < 2 {
                    continue;
                }
                let breaker = d.breaker.is_some_and(|b| {
                    site.ice
                        .iter()
                        .any(|p| b.class.subtype().is_none_or(|t| p.ice_has_type(t)))
                });
                if d.bypass.is_some() || breaker {
                    candidates.push((
                        (rank, d.bypass.is_none(), site.ice.len(), install),
                        site,
                        tool,
                        install,
                    ));
                }
            }
        }
        candidates.sort_by_key(|t| t.0);
        for ((rank, ..), site, tool, install) in candidates {
            if self.probes >= 8 {
                break;
            }
            if !self.tried.insert((v.turn, site.id.clone(), tool)) {
                continue;
            }
            self.probes += 1;
            let probe = Probe {
                point,
                seats,
                step,
                site: &site.id,
                tool,
                install,
            };
            let Some(direct) = probe.replay(self.memory.clone(), false)? else {
                continue;
            };
            if direct.accesses > 0 {
                continue;
            }
            let Some(route) = probe.replay(self.memory.clone(), true)? else {
                continue;
            };
            if route.accesses > 0 && (route.bypasses > 0 || route.breaks > 0) {
                self.witness = Some(
                    json!({"step":step,"turn":v.turn,"index":index,"selected":selected,
                    "deferred":self.deferred[&tool],"cash":v.runner.credits,"clicks":v.runner.clicks,
                    "tool":tool.name(),"site":site.id,"visible_agenda":rank==0,"direct":direct,"route":route}),
                );
                break;
            }
        }
        Ok(())
    }
}
