//! Compare how much fresh R&D pressure survives the proposed first step.
//! Unknown cards contribute only via registered multiplicities. The price
//! is a difference in attainable pressure, never a claim about future draws.
mod schedule;
use super::*;
use crate::plans::window::Chances;

struct Guard {
    ice: Seen,
    copies: usize,
    by: [Option<(bool, usize)>; 3],
}

struct Tool {
    id: PrintId,
    install: i64,
    stack: usize,
}

struct Path {
    tool: Option<Tool>,
    width: usize,
    cost: i64,
    actions: i64,
    // Reserve nothing for another guard, or enough to cross any one
    // covered type. Each cap excludes affordable stronger responses.
    tolls: Vec<([i64; 3], [f64; 3])>,
}

pub(crate) struct Pressure {
    paths: Vec<Path>,
    prizes: Vec<(i64, f64)>,
    stack: usize,
    fresh: Vec<bool>,
    before: f64,
}

impl Pressure {
    fn quote(s: &Seat<'_>) -> Option<Self> {
        let v = s.view;
        let list = s.opponent?;
        let r = &v.runner;
        let rd = s.server("rd");
        if v.phase != "action"
            || v.corp.deck < 2
            || rd.ice.len() > 2
            || rd.ice.len() > 1 && rd.ice.iter().any(|p| !p.rezzed)
            || !rd.root.is_empty()
            || s.breach_reward("rd").is_some()
            || !prizes::SiteTax::may_steal(r, false)
            || !v
                .offers
                .iter()
                .any(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
        {
            return None;
        }

        let k = &s.memory.knowledge;
        let mut guards = Vec::new();
        let covered = rd.ice.iter().find(|ice| !ice.rezzed);
        if let Some(layer) = covered {
            // An installed guard was selected by the opponent, not
            // drawn at random from all remaining ice. Let the live risk
            // model handle ambiguous layouts until the guard is known.
            let id = if let Some(id) = layer.print() {
                id
            } else {
                let mut only = None;
                for &id in list.keys().filter(|id| id.card().kind == Kind::Ice) {
                    if k.unlocated(list, id)? > 0 && only.replace(id).is_some() {
                        return None;
                    }
                }
                only?
            };
            let ice = horizon::possible_layer(layer, id, "rd");
            let cost = passage::Route::launch(s, rd, None)?.estimate(layer, id)?;
            let by = std::array::from_fn(|t| {
                let time = 3 * t as i64;
                (s.corp_reply_at(v.corp.credits, time, t).bank(time) >= cost).then_some((true, 0))
            });
            guards.push(Guard { ice, copies: 0, by });
        }
        let stack = s.remaining_stack()?;
        let held = v.corp.hand_size.checked_sub(k.known_hq().count())?;
        let mut pool = 0_usize;
        let mut prizes = Vec::new();
        for &id in list.keys() {
            let count = k.unlocated(list, id)?;
            pool += count;
            if count > 0
                && id.card().kind == Kind::Agenda
                && let Some((fee, stake)) = s.attack_stake(rd, id)
            {
                prizes.push((fee, count as f64 * stake));
            }
            if covered.is_some() || id.card().kind != Kind::Ice {
                continue;
            }
            let known = k.known_hq().any(|p| p == id);
            if !known && count == 0 && !k.rd_sample(3).any(|p| p == id) {
                continue;
            }
            let ice = horizon::possible_layer(&Seen::default(), id, "rd");
            if !ice.subs.iter().any(|s| s.effect.end.is_some()) {
                continue;
            }
            let cost = rd.ice.len() as i64 + i64::from(id.card().cost.unwrap_or_default());
            let by = std::array::from_fn(|t| {
                if t == 0 {
                    return None;
                }
                let w = s.corp_reply_at(v.corp.credits, 3 * t as i64, t);
                // One installation, any needed income, at most one
                // speculative draw. Known top cards are not blind draws.
                let digs = w.draw_limit(cost, 1)?.min(1);
                let draws = (t + digs).min(v.corp.deck as usize);
                Some((
                    known || k.rd_sample(draws).any(|p| p == id),
                    held + draws - k.rd_sample(draws).count(),
                ))
            });
            guards.push(Guard {
                ice,
                copies: count,
                by,
            });
        }
        if covered.is_some_and(|p| p.print().is_none()) {
            pool = pool.checked_sub(1)?;
        }
        if prizes.is_empty() || pool + k.rd_sample(usize::MAX).count() < held + v.corp.deck as usize
        {
            return None;
        }
        // Reserve a single eligible steal fee on each attack. Two fee
        // bands keep expenditure and the eligible prizes coupled.
        let max = prizes.iter().map(|x| x.0).max()?;
        let mut bands = Vec::new();
        for fee in [0, max] {
            let pts = prizes
                .iter()
                .filter(|p| p.0 <= fee)
                .map(|p| p.1)
                .sum::<f64>();
            if pts > 0. {
                bands.push((fee, pts / pool as f64))
            }
            if max == 0 {
                break;
            }
        }
        let mut paths = Vec::new();
        if let Some(p) = Self::path(s, &guards, pool, None) {
            paths.push(p);
        }
        let mut tools = Vec::new();
        for id in s
            .hand
            .iter()
            .filter_map(Visible::print)
            .chain(stack.iter().filter_map(|(id, &n)| (n > 0).then_some(*id)))
        {
            if tools.contains(&id) {
                continue;
            }
            let Some(d) = definition(id) else { continue };
            if !matches!(
                id.card().kind,
                Kind::Program | Kind::Hardware | Kind::Resource
            ) || d.breaker.is_none() && runs::breach_width(d, "rd", false) == 0
                || d.has_play_restrictions()
                || !d.pay_extra.is_empty()
                || s.installed(id.name())
                || r.memory + s.install_memory(id) > r.max_memory
            {
                continue;
            }
            tools.push(id);
            let install = v
                .offers
                .iter()
                .find(|a| a.kind == "play" && a.id == Some(id) && !a.secondary)
                .map_or_else(|| i64::from(id.card().cost.unwrap_or_default()), cost);
            let copy = s.charged_tool(id, rd, None);
            let tool = Tool {
                id,
                install,
                stack: usize::from(*stack.get(&id).unwrap_or(&0)),
            };
            if let Some(p) = s.with_rig(s.balances(), &[], Some(&copy), |next| {
                Self::path(next, &guards, pool, Some(tool))
            }) {
                paths.push(p);
            }
            if tools.len() == 5 {
                break;
            }
        }
        if paths.is_empty() {
            return None;
        }
        let fresh = (0..v.corp.deck.min(6) as usize)
            .map(|i| k.depths().get(i).is_none_or(Option::is_none))
            .collect();
        let mut p = Self {
            paths,
            prizes: bands,
            stack: r.deck as usize,
            fresh,
            before: 0.,
        };
        p.before = p.reach(s, s.balances(), 0, None);
        Some(p)
    }

    fn path(s: &Seat<'_>, guards: &[Guard], pool: usize, tool: Option<Tool>) -> Option<Path> {
        let rd = s.server("rd");
        if s.variable_crossing() {
            return None;
        }
        let pass = if rd.ice.iter().any(|p| !p.rezzed) {
            // Single identified guard, priced on its rez deadline.
            planning::Spend {
                clicks: 1,
                ..Default::default()
            }
        } else {
            s.return_crossing(rd)?
        };
        if pass.cards != 0 {
            return None;
        }
        let (entry, extra) = runs::entry_fees(s.view, rd, true, true);
        let prices: Vec<_> = guards
            .iter()
            .map(|g| {
                s.repeatable_layer(&g.ice)
                    .filter(|p| p.cards == 0 && p.clicks == 0)
                    .map(|p| p.credits)
            })
            .collect();
        let max = prices.iter().flatten().max().copied().unwrap_or(0);
        let mut tolls = Vec::new();
        for cap in [0, max] {
            let mut clear = [1.; 3];
            let mut costs = [0; 3];
            for (i, prob) in clear.iter_mut().enumerate() {
                let mut chance = Chances::new(pool);
                for (g, price) in guards.iter().zip(&prices) {
                    if let Some((held, limit)) = g.by[i] {
                        if let Some(fee) = price.filter(|&fee| fee <= cap) {
                            costs[i] = costs[i].max(fee);
                            continue;
                        }
                        if held {
                            *prob = 0.;
                            break;
                        }
                        chance.add(g.copies, limit);
                    }
                }
                *prob *= 1. - chance.hit();
            }
            tolls.push((costs, clear));
            if max == 0 {
                break;
            }
        }
        // Only permanent width is reusable. Stored counters and a
        // disposable extra-access event cannot fund three breaches.
        let width = (1 + s.breach_bonus("rd", false)).clamp(1, 4) as usize;
        Some(Path {
            tool,
            width,
            cost: entry + (pass.credits - s.view.corp.bad_pub).max(0),
            actions: pass.clicks + extra,
            tolls,
        })
    }
}

impl Seat<'_> {
    pub(super) fn pressure_delta(
        &self,
        next: &Seat<'_>,
        after: Wallet,
        drawn: i64,
        visit: Option<&Arrival>,
    ) -> f64 {
        if self.level != ARCHITECT
            || after.grip < 0
            || after.clicks < 0
            || self.opponent.is_none()
            || visit.is_some_and(|v| {
                !v.spent.is_empty()
                    || v.site == "rd"
                        && v.access.is_some_and(|q| {
                            next.access_width(true, q, None) > 1 + next.breach_bonus("rd", false)
                        })
            })
            || !next.spent_rig.is_empty()
                && self.rig().any(|p| {
                    // A dedicated draw source may lose its final counter.
                    // Neither that source nor its charges buy passage.
                    !next.retains(p)
                        && !(p.hosted.is_empty()
                            && rules(p).is_some_and(|d| {
                                d.breaker.is_none()
                                    && d.modifiers.is_empty()
                                    && matches!(d.abilities,[one] if setup::draw_charge(one))
                            }))
                })
        {
            return 0.;
        }
        let Some(p) = self
            .estimates
            .runner_pressure
            .get_or_init(|| Pressure::quote(self))
        else {
            return 0.;
        };
        let reached = visit.filter(|v| {
            v.succeeds && v.site == "rd" && v.access.is_some_and(|a| a != Access::Bottom)
        });
        // A completed first attack retains its reserved depth. Its prize
        // is already in the immediate bid; extra event width earns no
        // separate strategic bonus. One agenda point bounds uncertainty.
        (p.reach(next, after, drawn.max(0) as usize, reached) - p.before).clamp(-1., 1.)
    }
}
