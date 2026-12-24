//! Inspect declined rewards, remote returns and basic income clicks.
//! Neither observation from a fork is passed to the player.
use serde::Serialize;
use std::collections::BTreeMap;
use trace7_rules::{
    DecisionPoint, PrintId,
    cards::{Cost, Effect},
    observation::{Observation, Offer},
};

#[derive(Default, Serialize)]
pub(super) struct Audit {
    // [declines, accepts] by source, purpose, mode and price.
    unclassified: BTreeMap<String, [usize; 2]>,
    comparisons: usize,
    better_income: Vec<serde_json::Value>,
    remote_returns: Vec<RemoteReturn>,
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
    match server.root.as_slice() {
        [p] if site.starts_with("remote") => Some(&p.uid),
        _ => None,
    }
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
            if act.kind == "run" {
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
        if act.access != Some("leave") {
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

impl Audit {
    pub fn record(&mut self, point: &DecisionPoint, v: &Observation, step: u32, index: usize) {
        let act = &v.offers[index];
        if let Some(hit) = self.remotes.observe(v, act, step) {
            self.remote_returns.push(hit);
        }
        if let Some(answer) = act.answer
            && v.offers.len() == 2
            && v.offers.iter().all(|o| {
                o.answer.is_some()
                    && o.interaction.is_none()
                    && o.question.is_none()
                    && o.toll.is_none()
            })
            && let Some(yes) = v.offers.iter().find(|o| o.answer == Some(true))
        {
            let side = if v.side.is_corp() { "corp" } else { "runner" };
            let source = yes.id.or_else(|| v.focus.as_ref()?.id);
            let key = format!(
                "{} {} {} {} {} {} {}",
                side,
                v.phase,
                source.map_or("-", |id| id.name()),
                yes.pick_purpose.unwrap_or("-"),
                yes.mode.as_deref().unwrap_or("-"),
                yes.credit_cost,
                yes.click_cost
            );
            self.unclassified.entry(key).or_default()[answer as usize] += 1;
        }
        if v.phase != "action"
            || v.side.is_corp()
            || v.runner.clicks < 2
            || !matches!(act.kind, "draw" | "credit")
            || act.early_answer
        {
            return;
        }
        let mut basic = None;
        for (j, o) in v.offers.iter().enumerate() {
            if o.kind != "ability"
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
