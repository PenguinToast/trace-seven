//! Compare a single setup click with running immediately. Only the
//! first action must be in the current menu. Replan after seeing its
//! actual outcome, including the identity of any card drawn.
use super::*;
use trace7_rules::cards::Target;

#[derive(Clone, Copy, Default)]
pub(super) struct Step<'a> {
    pub income: i64,
    pub draw: i64,
    pub used: Option<&'a Seen>,
    pub install: Option<&'a Seen>,
}

impl Seat<'_> {
    pub(super) fn step(&self, a: &Offer) -> Option<Step<'_>> {
        if a.early_answer || a.secondary || a.play_warning || a.click_cost > 1 {
            return None;
        }
        let mut step = Step::default();
        match a.kind {
            "credit" => step.income = 1,
            "draw" if self.view.runner.deck > 0 => step.draw = 1,
            "ability" => {
                let p = self.rig().find(|p| a.card.as_deref() == Some(&p.uid))?;
                step.income = rules(p)?.ai.iter().find_map(|hint| match *hint {
                    Hint::EconomyAction { mode, payout } if mode == a.ability_mode => {
                        match payout {
                            Payout::FromCounters(n) => Some(p.counters.credit.min(i64::from(n))),
                            Payout::TakeAllPlus(n) => Some(p.counters.credit + i64::from(n)),
                            Payout::Fixed(n) => Some(i64::from(n)),
                        }
                    }
                    _ => None,
                })? - cost(a);
            }
            "play" => {
                let p = self
                    .hand
                    .iter()
                    .find(|p| a.card.as_deref() == Some(&p.uid))?;
                let d = rules(p)?;
                let print = printed(p)?;
                // A route cannot depend on both a new breaker and a
                // sacrificed program, or a card lost to a damage cost.
                if !d.pay_extra.is_empty() {
                    return None;
                }
                step.used = Some(p);
                step.income = -cost(a);
                if d.breaker.is_some() {
                    let r = &self.view.runner;
                    if self.installed(&print.id)
                        || r.memory + i64::from(print.memory.unwrap_or(0)) > r.max_memory
                    {
                        return None;
                    }
                    step.install = Some(p);
                } else if let [Effect::Gain(n)] = d.play {
                    step.income += i64::from(*n);
                } else {
                    return None;
                }
            }
            _ => return None,
        }
        Some(step)
    }

    pub(super) fn prepare_remote(&self, mut score: i64) -> Option<usize> {
        if self.level == APPRENTICE || self.clicks < 2 || self.view.phase != "action" {
            return None;
        }
        let mut best = None;
        for a in &self.view.offers {
            let Some(name) = a
                .server
                .as_deref()
                .filter(|_| a.kind == "run" && !a.early_answer)
            else {
                continue;
            };
            let site = self.server(name);
            if matches!(name, "hq" | "rd" | "archives")
                || !site.root.iter().any(|p| {
                    p.print()
                        .or_else(|| self.memory.knowledge.known_root(&p.uid))
                        .is_none_or(|id| id.card().kind == Kind::Agenda)
                })
            {
                continue;
            }
            for (i, action) in self.view.offers.iter().enumerate() {
                let Some(step) = self.step(action) else {
                    continue;
                };
                let tax = if step.income > 1 { 55 } else { 95 };
                let next = Launch::Prepared(step);
                let mut line = self.route_cents(name, None, cost(a), 2, None, next);
                for face in self.hand {
                    let Some(id) = face.id else { continue };
                    let Some(d) = definition(id) else { continue };
                    let [Effect::StartRun(plan)] = d.play else {
                        continue;
                    };
                    let price = i64::from(id.card().cost.unwrap_or_default());
                    if price > self.credits + step.income
                        || !d.requires.is_empty()
                        || !d.pay_extra.is_empty()
                        || d.extra_play_clicks > 0
                        || id.card().has_subtype("priority")
                        || step.used.is_some_and(|p| std::ptr::eq(p, face))
                        || plan.credits <= 0 && plan.rez_tax <= 0 && plan.gain_after == 0
                    {
                        continue;
                    }
                    match plan.target {
                        Target::Any | Target::Remote => (),
                        Target::Protected if !site.ice.is_empty() => (),
                        Target::WithUnrezzedIce if site.ice.iter().any(|p| !p.rezzed) => (),
                        _ => continue,
                    }
                    line = line.max(self.route_cents(name, Some(id), price, 2, Some(plan), next));
                }
                if line - tax > score {
                    score = line - tax;
                    best = Some(i);
                }
            }
        }
        best
    }
}
