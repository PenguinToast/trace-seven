//! Compare first actions in matched worlds. Each hypothesis is useful
//! only when every shortlisted move can finish its rollout.
use super::{Briefing, List, Memory, Observation, Side, World, models, priors, propose};
use trace7_ai::{Context, Decision, decide, memory_after, ranked};
use trace7_catalog::{Kind, PrintId};
use trace7_rules::observation::OfferKind;
use trace7_rules::{DecisionPoint, observation::Offer};

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub worlds: u32,
    pub width: usize,
    pub support: f64,
    pub margin: f64,
    pub explain: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            worlds: 6,
            width: 5,
            support: 0.6,
            margin: 0.045,
            explain: false,
        }
    }
}

/// No live handles or sampled identities are included in diagnostics.
#[derive(Debug, PartialEq)]
pub struct Estimate {
    pub kind: &'static str,
    pub id: Option<PrintId>,
    pub server: Option<String>,
    pub mode: Option<&'static str>,
    pub estimate: f64,
    pub better: u32,
}
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub branches: usize,
    pub incomplete: u32,
    pub valid: u32,
    pub selected: usize,
    pub choices: Vec<Estimate>,
    pub skipped: bool,
}

fn priority(v: &Observation, a: &Offer) -> i8 {
    let Some(s) = v.servers.iter().find(|s| Some(&s.id) == a.server.as_ref()) else {
        return -1;
    };
    if s.root
        .iter()
        .any(|p| p.id.is_some_and(|id| id.card().kind == Kind::Agenda))
    {
        7
    } else if s
        .root
        .iter()
        .any(|p| p.id.is_none() && p.counters.advancement > 0)
    {
        6
    } else if s.id == "rd" || s.id == "hq" && v.corp.hand_size > 0 {
        4
    } else if s.root.iter().any(|p| p.id.is_none()) {
        3
    } else {
        0
    }
}

fn candidates(v: &Observation, first: usize, scores: &[f64], width: usize) -> Vec<usize> {
    use std::cmp::Reverse;
    let mut out = vec![first];
    if v.offers[first].kind == OfferKind::Score || width < 2 {
        return out;
    }
    let mut ranked: Vec<_> = v
        .offers
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let allowed = match v.side {
                Side::Corp => matches!(
                    a.kind,
                    OfferKind::Play
                        | OfferKind::Advance
                        | OfferKind::Draw
                        | OfferKind::Credit
                        | OfferKind::Rez
                        | OfferKind::Ability
                ),
                Side::Runner => matches!(
                    a.kind,
                    OfferKind::Run
                        | OfferKind::Play
                        | OfferKind::Credit
                        | OfferKind::Draw
                        | OfferKind::Ability
                        | OfferKind::RemoveTag
                ),
            };
            (i != first && allowed && !a.secondary && !a.play_warning && scores[i] > -50.)
                .then_some(i)
        })
        .collect();
    ranked.sort_by(|&i, &j| {
        scores[j]
            .total_cmp(&scores[i])
            .then_with(|| trace7_ai::compare_offers(v, &v.offers[i], &v.offers[j]))
    });
    if v.side == Side::Corp {
        out.extend(ranked.into_iter().take(width - 1));
        return out;
    }
    let identity = |i: usize| {
        let a = &v.offers[i];
        (a.kind, a.server.as_deref(), a.id, a.ability_mode)
    };
    let run = ranked
        .iter()
        .copied()
        .filter(|&i| v.offers[i].kind == OfferKind::Run)
        .min_by_key(|&i| Reverse(priority(v, &v.offers[i])));
    let other = ranked
        .iter()
        .copied()
        .find(|&i| v.offers[i].kind != OfferKind::Run);
    for i in run.into_iter().chain(other).chain(ranked) {
        if out.len() == width {
            break;
        }
        if !out.iter().any(|&j| identity(j) == identity(i)) {
            out.push(i);
        }
    }
    out
}

fn context(own: Option<&List>) -> Context<'_> {
    Context {
        level: 2,
        practice: true,
        own,
        ..Default::default()
    }
}

fn trials(v: &Observation, memory: &Memory, w: &World, options: &[usize]) -> Option<Vec<f64>> {
    let start = w.decision(v)?;
    let initial = memory.in_branch(v, &start.view, &start.addresses)?;
    let run = |point: DecisionPoint, index| {
        let committed = memory_after(
            &start.view,
            &initial,
            context(Some(w.registration(v.side))),
            index,
        )
        .ok()?;
        trial(v, w, point.play(index).ok()?, committed)
    };

    // Every shortlisted offer was checked when validating the complete
    // window. Fork only the siblings and consume the original on the last.
    let (&last, siblings) = options.split_last()?;
    let mut scores = Vec::with_capacity(options.len());
    for &i in siblings {
        let index = start.resolve(&v.offers[i])?;
        scores.push(run(start.game.clone(), index).unwrap_or(f64::NAN));
    }
    let index = start.resolve(&v.offers[last])?;
    scores.push(run(start.game, index).unwrap_or(f64::NAN));
    Some(scores)
}

fn trial(v: &Observation, w: &World, mut point: DecisionPoint, committed: Memory) -> Option<f64> {
    let mut memories: [Memory; 2] = Default::default();
    memories[v.side as usize] = committed;
    for _ in 0..270 {
        point = crate::refine::next(point)?;
        if let Some(result) = point.game().result() {
            return Some(
                result
                    .winning_side()
                    .map_or(0.5, |s| if s == v.side { 1. } else { 0. }),
            );
        }
        let view = point.observation().ok()?;
        let seat = view.side;
        if seat == v.side && view.active == seat && view.turn > v.turn && view.phase == "action" {
            return Some(models::value(&view));
        }
        let m = &mut memories[seat as usize];
        let decision = trace7_ai::decide_owned(
            &view,
            std::mem::take(m),
            context(Some(w.registration(seat))),
        )
        .ok()?;
        *m = decision.memory;
        point = point.play(decision.index).ok()?;
    }
    None
}

fn compare(
    v: &Observation,
    options: &[usize],
    config: Config,
    mut values: impl FnMut(u32) -> Option<Vec<f64>>,
) -> Report {
    let mut report = Report::default();
    let mut wins = vec![0u32; options.len()];
    let mut total = vec![0.; options.len()];
    for i in 0..config.worlds {
        let Some(scores) = values(i) else {
            report.incomplete += 1;
            continue;
        };
        report.branches += options.len();
        if scores.len() != options.len() || scores.iter().any(|s| !s.is_finite()) {
            report.incomplete += 1;
            continue;
        }
        report.valid += 1;
        for (j, &value) in scores.iter().enumerate() {
            total[j] += value;
            wins[j] += u32::from(value > scores[0] + 0.002);
        }
        let left = config.worlds - i - 1;
        if !config.explain
            && left > 0
            && wins
                .iter()
                .skip(1)
                .all(|&n| f64::from(n + left) < config.support * f64::from(report.valid + left))
        {
            return report;
        }
    }
    if 4 * u64::from(report.valid) < 3 * u64::from(config.worlds) {
        report.skipped = true;
        return report;
    }
    let n = f64::from(report.valid);
    for j in 1..options.len() {
        if f64::from(wins[j]) >= config.support * n
            && total[j] > total[report.selected]
            && total[j] - total[0] > config.margin * n
        {
            report.selected = j;
        }
    }
    if config.explain {
        report.choices = options
            .iter()
            .enumerate()
            .map(|(j, &i)| {
                let a = &v.offers[i];
                Estimate {
                    kind: a.kind.key(),
                    id: a.id,
                    server: a.server.clone(),
                    mode: a.ability_mode,
                    estimate: total[j] / n,
                    better: wins[j],
                }
            })
            .collect();
    }
    report
}

/// Retain one pilot per seat and per match. Its observation history is
/// independent from any hypothetical branch, including the selected one.
pub struct Pilot {
    seat: Side,
    config: Config,
    briefing: Briefing,
    initialized: bool,
    turn: Option<u32>,
    history: Option<models::History>,
}

impl Pilot {
    pub fn new(seat: Side, config: Config, briefing: Briefing) -> Self {
        Self {
            seat,
            config,
            briefing,
            initialized: false,
            turn: None,
            history: None,
        }
    }
    pub fn choose(
        &mut self,
        v: &Observation,
        saved: &Memory,
        own: Option<&List>,
    ) -> Result<(Decision, Report), String> {
        if self.seat != v.side {
            return Err("Search requires its own seat observation".into());
        }
        let cfg = self.config;
        if cfg.worlds == 0
            || cfg.width == 0
            || !(0. ..=1.).contains(&cfg.support)
            || !(0. ..=1.).contains(&cfg.margin)
        {
            return Err("Invalid search budget or threshold".into());
        }
        if !self.initialized {
            if v.side == Side::Corp && self.briefing.gear.is_empty() {
                self.briefing.gear = priors::visible_gear(v);
            }
            self.initialized = true;
        }
        let skip = || Report {
            skipped: true,
            ..Default::default()
        };
        let ctx = context(own);
        if v.phase != "action" || v.active != self.seat || self.turn == Some(v.turn) {
            return Ok((decide(v, saved, ctx)?, skip()));
        }
        let (base, scores) = ranked(v, saved, ctx)?;
        self.turn = Some(v.turn);
        let prev = self.history.take();
        if self.seat == Side::Runner {
            self.history = Some(models::History::snapshot(v, prev.as_ref()));
        }
        let options = candidates(v, base.index, &scores, cfg.width);
        let Some(own) = own.filter(|_| options.len() > 1) else {
            return Ok((base, skip()));
        };
        let worlds = propose(v, saved, own, &self.briefing, cfg.worlds, prev.as_ref());
        if worlds.is_empty() {
            return Ok((base, skip()));
        }
        let mut proposals = worlds.into_iter().peekable();
        let memory = saved.observed(v);
        let report = compare(v, &options, cfg, |i| {
            let (_, world) = proposals.next_if(|(index, _)| *index == i)?;
            // A proposed but invalid world counts as attempted branches.
            // A missing proposal above consumes no branch budget.
            Some(trials(v, &memory, &world, &options).unwrap_or_default())
        });
        if report.selected == 0 {
            return Ok((base, report));
        }
        let index = options[report.selected];
        let memory = memory_after(v, saved, ctx, index)?;
        Ok((Decision { index, memory }, report))
    }
}

#[cfg(test)]
mod tests;
