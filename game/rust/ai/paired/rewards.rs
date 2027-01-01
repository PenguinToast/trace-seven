//! Inspect declined rewards, remote returns and basic income clicks.
//! Neither observation from a fork is passed to the player.
use super::optional;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use trace7_rules::observation::{AccessKind, OfferKind};
use trace7_rules::{
    DecisionPoint, Game, Occurrence, PrintId,
    cards::{Cost, Effect},
    observation::{Observation, Offer},
};

/// Count one physical root per game even when many windows offer
/// it. Actual rezzes include effects with no separate rez menu.
#[derive(Default, Serialize)]
struct RootChoices {
    offered: usize,
    chosen: usize,
    rezzed: usize,
    first_offer: Option<u32>,
    #[serde(skip)]
    seen: BTreeSet<String>,
    #[serde(skip)]
    accepted: BTreeSet<String>,
}

#[derive(Default, Serialize)]
pub(super) struct Audit {
    roots: BTreeMap<&'static str, RootChoices>,
    optional: BTreeMap<String, optional::Counts>,
    // Subset without a typed reward.
    unclassified: BTreeMap<String, [usize; 2]>,
    comparisons: usize,
    better_income: Vec<serde_json::Value>,
    remote_returns: Vec<RemoteReturn>,
    repeated_stops: Vec<serde_json::Value>,
    lethal_on_run: Option<serde_json::Value>,
    #[serde(skip)]
    launch: Option<(u32, usize, BTreeMap<u64, PrintId>)>,
    #[serde(skip)]
    attempt: Option<(String, Stops)>,
    #[serde(skip)]
    stopped: BTreeMap<String, Stops>,
    #[serde(skip)]
    remotes: Remotes,
}

/// Replay steps identify a candidate, without serializing instance handles.
/// Other run rewards may justify returning even if the same card is left.
#[derive(Serialize)]
struct RemoteReturn {
    id: PrintId,
    previous_leave: u32,
    run: u32,
    leave: u32,
    same_turn: bool,
    consecutive: usize,
}

struct Left {
    uid: String,
    id: PrintId,
    turn: u32,
    step: u32,
    consecutive: usize,
}

struct BasicRun {
    site: String,
    uid: String,
    step: u32,
    turn: u32,
    preceding_leave: Option<u32>,
}

#[derive(Default)]
struct Remotes {
    left: BTreeMap<String, Left>,
    run: Option<BasicRun>,
    completed: Option<u32>,
}

fn singleton<'a>(v: &'a Observation, site: &str) -> Option<&'a str> {
    let server = v.servers.iter().find(|s| s.id == site)?;
    let mut contents = server.root_contents();
    let card = contents.next()?;
    (site.starts_with("remote") && contents.next().is_none()).then_some(&card.uid)
}

impl Remotes {
    fn observe(&mut self, v: &Observation, act: &Offer, step: u32) -> Option<RemoteReturn> {
        if v.side.is_corp() {
            return None;
        }
        // Forget changed, removed or obscured installations. Two copies of
        // the same print, or two visits to the same address, need not match.
        self.left
            .retain(|site, p| singleton(v, site) == Some(p.uid.as_str()));
        if v.active == v.side && v.phase == "action" && v.run.is_none() && !act.early_answer {
            let preceding_leave = self.completed.take();
            self.run = None;
            if act.kind == OfferKind::Run {
                let site = act.server.as_ref()?;
                self.run = Some(BasicRun {
                    site: site.clone(),
                    uid: singleton(v, site)?.into(),
                    step,
                    turn: v.turn,
                    preceding_leave,
                });
            }
            return None;
        }
        if act.access != Some(AccessKind::Leave) {
            return None;
        }
        let site = v.access_server.as_ref()?;
        // The focus links an installed card even when it is still facedown.
        let focus = v.focus.as_ref()?;
        if singleton(v, site)? != focus.uid {
            return None;
        }
        let id = focus.id?;
        let basic = self.run.take().filter(|r| {
            r.turn == v.turn
                && r.site == *site
                && r.uid == focus.uid
                && v.run
                    .as_ref()
                    .is_some_and(|run| run.source.is_none() && run.server == *site)
        });
        let previous = self.left.remove(site).filter(|p| p.id == id);
        // Count completed basic runs, including the first. A different
        // action, failed run or non-basic access breaks the streak.
        let consecutive = match (&basic, &previous) {
            (Some(r), Some(p)) if r.preceding_leave == Some(p.step) => p.consecutive + 1,
            (Some(_), _) => 1,
            _ => 0,
        };
        self.completed = basic.as_ref().map(|_| step);
        self.left.insert(
            site.clone(),
            Left {
                uid: focus.uid.clone(),
                id,
                turn: v.turn,
                step,
                consecutive,
            },
        );
        let previous = previous?;
        Some(RemoteReturn {
            id,
            previous_leave: previous.step,
            run: basic?.step,
            leave: step,
            same_turn: previous.turn == v.turn,
            consecutive,
        })
    }
}

fn after(point: &DecisionPoint, index: usize, step: u32) -> Option<Observation> {
    let mut probe = point.clone();
    probe.begin_revision(step);
    let (next, _) = probe.play(index).ok()?.settle_smart().ok()?;
    if next.game().is_finished() || point.game().side != next.game().side {
        return None;
    }
    let v = next.observation().ok()?;
    (v.phase == "action").then_some(v)
}

// Use physical handles only for matching. Never export them or unrezzed prints.
type Layers = Vec<(u64, PrintId, u8)>;
fn revealed(g: &Game, site: &str) -> Option<Layers> {
    let ice = &g.server(site)?.ice;
    (!ice.is_empty() && ice.iter().all(|p| p.rezzed))
        .then(|| ice.iter().map(|p| (p.handle, p.id, p.face)).collect())
}

struct Stops {
    ice: Layers,
    run: u32,
    count: usize,
}

impl Audit {
    pub(super) fn run_event(
        &mut self,
        g: &Game,
        fact: &Occurrence,
        step: u32,
        source: Option<u64>,
    ) {
        match fact {
            Occurrence::Rezzed { card, .. }
                if matches!(
                    card.print.card().kind,
                    trace7_rules::Kind::Asset | trace7_rules::Kind::Upgrade
                ) =>
            {
                self.roots.entry(card.print.name()).or_default().rezzed += 1;
            }
            Occurrence::RunStarted { server, .. } => {
                // Identify the exact public layer even on a partly
                // concealed server. Never serialize the physical handle.
                self.launch = g.server(server).map(|s| {
                    (
                        step,
                        g.runner.hand.len(),
                        s.ice
                            .iter()
                            .filter(|p| p.rezzed)
                            .map(|p| (p.handle, p.id))
                            .collect(),
                    )
                });
                self.attempt = revealed(g, server).map(|ice| {
                    (
                        server.clone(),
                        Stops {
                            ice,
                            run: step,
                            count: 1,
                        },
                    )
                });
                if self.attempt.is_none() {
                    self.stopped.remove(server);
                }
            }
            Occurrence::Damage {
                lethal: true,
                amount,
                ..
            } => {
                if let Some((run, grip, visible)) = &self.launch {
                    self.lethal_on_run = Some(serde_json::json!({
                        "run":run, "end":step, "grip":grip, "amount":amount,
                        "rezzed_ice":source.and_then(|h|visible.get(&h))
                    }));
                }
            }
            Occurrence::Redirected { from, server, .. } => {
                self.attempt = None;
                self.stopped.remove(from);
                self.stopped.remove(server);
            }
            Occurrence::RunEnded {
                successful,
                stopped,
                ice_ahead,
                ..
            } => {
                self.launch = None;
                let Some((site, mut current)) = self.attempt.take() else {
                    return;
                };
                let previous = self.stopped.remove(&site);
                let Some((end, reason)) = stopped else { return };
                if *successful
                    || end != &site
                    || *reason == trace7_rules::run::RunStop::Rule
                    || revealed(g, &site).as_ref() != Some(&current.ice)
                {
                    return;
                }
                if let Some(previous) = previous.filter(|p| p.ice == current.ice) {
                    current.count += previous.count;
                    let ice: Vec<_> = current.ice.iter().map(|(_, id, _)| id.name()).collect();
                    self.repeated_stops.push(serde_json::json!({
                        "site":site,"ice":ice,"previous_run":previous.run,"run":current.run,
                        "end":step,"reason":reason.name(),"ice_ahead":ice_ahead,"count":current.count
                    }));
                }
                self.stopped.insert(site, current);
            }
            _ => (),
        }
    }

    pub fn record(&mut self, point: &DecisionPoint, v: &Observation, step: u32, index: usize) {
        let act = &v.offers[index];
        if v.side.is_corp() {
            for (i, o) in v
                .offers
                .iter()
                .enumerate()
                .filter(|(_, o)| o.kind == OfferKind::Rez && !o.early_answer && !o.play_warning)
            {
                let (Some(id), Some(handle)) = (o.id, &o.card) else {
                    continue;
                };
                if !matches!(
                    id.card().kind,
                    trace7_rules::Kind::Asset | trace7_rules::Kind::Upgrade
                ) {
                    continue;
                }
                let counts = self.roots.entry(id.name()).or_default();
                counts.first_offer.get_or_insert(step);
                if counts.seen.insert(handle.clone()) {
                    counts.offered += 1;
                }
                if i == index && counts.accepted.insert(handle.clone()) {
                    counts.chosen += 1;
                }
            }
        }
        if let Some(hit) = self.remotes.observe(v, act, step) {
            self.remote_returns.push(hit);
        }
        if let Some(key) = optional::record(&mut self.optional, point.game(), v, index, step)
            && let Some(answer) = act.answer
            && v.offers.len() == 2
            && v.offers.iter().all(|o| {
                o.answer.is_some()
                    && o.interaction.is_none()
                    && o.question.is_none()
                    && o.toll.is_none()
            })
        {
            self.unclassified.entry(key).or_default()[answer as usize] += 1;
        }
        if v.phase != "action"
            || v.side.is_corp()
            || v.runner.clicks < 2
            || !matches!(act.kind, OfferKind::Draw | OfferKind::Credit)
            || act.early_answer
        {
            return;
        }
        let mut basic = None;
        for (j, o) in v.offers.iter().enumerate() {
            if o.kind != OfferKind::Ability
                || o.click_cost != 1
                || o.early_answer
                || !o.direct_ability().is_some_and(|a| {
                    matches!(a.cost, Cost::Click(1))
                        && !a.once
                        && a.effects()
                            .iter()
                            .all(|e| matches!(e, Effect::Gain(_) | Effect::Draw(_)))
                })
            {
                continue;
            }
            if basic.is_none() {
                basic = after(point, index, step);
            }
            let Some(b) = basic.as_ref() else { return };
            let Some(a) = after(point, j, step) else {
                continue;
            };
            self.comparisons += 1;
            let gain = a.runner.credits - b.runner.credits;
            // Include exactly the same grip, draw allowance and installed
            // balances. An extra draw can be costly late in a game.
            if a.turn == v.turn
                && b.turn == v.turn
                && gain > 0
                && a.hand == b.hand
                && a.runner.clicks == b.runner.clicks
                && a.runner.deck == b.runner.deck
                && a.runner.draw_limit == b.runner.draw_limit
                && a.runner.discard == b.runner.discard
                && a.runner.tags == b.runner.tags
                && a.rig == b.rig
                && a.servers == b.servers
                && a.corp == b.corp
            {
                self.better_income.push(serde_json::json!({
                    "step":step,"turn":v.turn,"basic":act.kind,"alternative":o.id,
                    "index":j,"extra_credits":gain
                }));
            }
        }
    }
}
