//! Conditional agenda opportunities over this and two more Runner turns.
//! A tool can serve multiple sites. Their attacks share the same clock,
//! bank and need for recovery. The live bid still prices the first action.
mod quotes;
mod schedule;
use super::*;
use crate::accounts::RunFunds;
use crate::plans::window::Chances;

#[derive(Clone, Copy, PartialEq)]
enum Aim {
    Pressure,
    Preserve(usize),
    WithoutSetup,
}

struct Guard {
    ice: Seen,
    copies: usize,
    by: [Option<(bool, usize)>; 3],
    installed: Option<i64>,
}

struct Tool {
    id: PrintId,
    install: i64,
    debit: i64,
    grip: i64,
    stack: usize,
    allowance: RunFunds,
}

#[derive(PartialEq)]
struct Lane {
    width: usize,
    entry: i64,
    passage: i64,
    grant: i64,
    actions: i64,
    income: i64,
    // One-time bonuses and virus growth before the next purge.
    growth: central::ReturnAccess,
    refresh: usize,
    tagged: usize,
    tolls: Vec<([i64; 3], [f64; 3])>,
}

struct Path {
    tool: Option<Tool>,
    lanes: Vec<Option<Lane>>,
    now: RunFunds,
    renewed: RunFunds,
}

/// Fee and expected stake per fresh card (per root in a remote).
/// A known HQ prize is counted in the held sample this turn only.
struct Band {
    spend: planning::Spend,
    rate: f64,
    exact: f64,
    now: f64,
    later: f64,
}

struct Contest {
    name: String,
    width: usize,
    until: usize,
    concealed: bool,
    // A single identified guard can remain dark after the opening
    // attack. Never infer an installed guard from the hidden board.
    rez: Option<i64>,
    known_prize: bool,
    wins_score: bool,
    bands: Vec<Band>,
}

pub(crate) struct Pressure {
    paths: Vec<Path>,
    sites: Vec<Contest>,
    stack: usize,
    fresh: Vec<bool>,
    reserve: i64,
    draw_cap: i64,
    first: (i64, i64),
    renewed: (i64, i64),
    before: f64,
    // Tactical hit value per printed agenda point in this matchup.
    rate: f64,
}

impl Pressure {
    fn quote(s: &Seat<'_>) -> Option<Self> {
        let v = s.view;
        let list = s.opponent?;
        let r = &v.runner;
        let during = match v.phase {
            "access" => Some(v.access_server.as_deref()?),
            "action" => None,
            _ => return None,
        };
        // These lanes can claim two non-Archives prizes in one
        // turn. Defer to the capped breach quote under a steal lock.
        if v.corp.deck < 2 || s.steal_once(false) || !prizes::SiteTax::may_steal(r, false) {
            return None;
        }
        let k = &s.memory.knowledge;
        let stack = s.remaining_stack()?;
        let held = v.corp.hand_size.checked_sub(k.known_hq().count())?;
        let mut hidden = Vec::new();
        let mut pool = 0;
        for &id in list.keys() {
            let copies = k.unlocated(list, id)?;
            pool += copies;
            hidden.push((id, copies));
        }
        if pool + k.rd_sample(usize::MAX).count() < held + v.corp.deck as usize {
            return None;
        }

        // A hidden guard cannot be an agenda. Each advancing singleton
        // reserves a share of the same face-down agenda population used
        // to price HQ and R&D; it cannot also be stolen from a pile.
        let stock = quotes::Stock::remainder(s, &hidden, pool, held)?;
        let mut sites = Vec::new();
        let mut layers = Vec::new();
        let mut room = None;
        for site in &v.servers {
            if site.ice.len() > 2
                || site.ice.len() > 1 && site.ice.iter().any(|p| !p.rezzed)
                || s.breach_reward(&site.id).is_some()
                || during == Some(site.id.as_str())
                || during.is_none()
                    && !v
                        .offers
                        .iter()
                        .any(|a| a.kind == "run" && a.server.as_ref() == Some(&site.id))
            {
                continue;
            }
            let Some(prize) = Contest::quote(s, site, &hidden, &stock, held) else {
                continue;
            };
            if site.id.starts_with("remote") {
                // Only one staged score competes with the central attacks.
                // The exact race and finish searches handle multiple rooms.
                let priority = prize.bands.last()?.now / prize.until as f64;
                if room.as_ref().is_some_and(|(p, _)| *p >= priority) {
                    continue;
                }
                room = Some((priority, prize));
            } else if let Some(guards) = quotes::guards(s, site, &hidden, held) {
                sites.push(prize);
                layers.push(guards);
            }
        }
        if let Some((_, prize)) = room
            && let Some(guards) = quotes::guards(s, s.server(&prize.name), &hidden, held)
        {
            sites.push(prize);
            layers.push(guards);
        }
        if sites.is_empty() || sites.len() > 3 {
            return None;
        }

        for (site, guards) in sites.iter_mut().zip(&layers) {
            site.rez = guards.iter().find_map(|g| g.installed);
        }
        let path = |s: &Seat<'_>, tool: Option<Tool>| {
            let (now, renewed) = s.run_funds(s.rig());
            Path {
                now,
                renewed,
                tool,
                lanes: sites
                    .iter()
                    .zip(&layers)
                    .map(|(target, g)| Lane::quote(s, s.server(&target.name), g, pool))
                    .collect(),
            }
        };
        let mut paths = vec![path(s, None)];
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
            ) || d.breaker.is_none()
                && runs::breach_width(d, "rd", false) == 0
                && runs::breach_width(d, "hq", true) == 0
                && !RunFunds::eligible(d)
                && d.tagged_central_access().is_none()
                && !central::grows_on_return(id, "rd")
                && !central::grows_on_return(id, "hq")
                && central::access_limit(id, true) == 0
                || d.has_play_restrictions()
                || !d.pay_extra.is_empty()
                || crate::intent::site_bound(id)
                || d.modifiers.contains(&Modifier::HostIce)
                || s.installed(id.name())
                || r.memory + s.install_memory(id) > r.max_memory
            {
                continue;
            }
            tools.push(id);
            let copy = s.project_install(id, s.server("rd"), None);
            // A prior projected purchase can consume first-install
            // discounts. Do not ignore a larger live surcharge either.
            let printed = i64::from(id.card().cost.unwrap_or_default());
            let install = v
                .offers
                .iter()
                .find(|a| a.kind == "play" && a.id == Some(id) && !a.secondary)
                .map_or(printed, |a| cost(a).max(printed));
            let tool = Tool {
                id,
                install,
                debit: s.install_payment(id, install, None, 0).0,
                allowance: s.run_funds(std::iter::once(&copy)).0,
                grip: 1 + s.install_damage(id),
                stack: usize::from(*stack.get(&id).unwrap_or(&0)),
            };
            let proposal = s.with_rig(s.balances(), &[], Some(&copy), |next| {
                path(next, Some(tool))
            });
            if proposal.lanes != paths[0].lanes || proposal.now != paths[0].now {
                paths.push(proposal);
            }
            if tools.len() == 5 {
                break;
            }
        }
        if paths.iter().all(|p| p.lanes.iter().all(Option::is_none)) {
            return None;
        }
        let fresh = (0..v.corp.deck.min(6) as usize)
            .map(|i| k.depths().get(i).is_none_or(Option::is_none))
            .collect();
        // Do not pledge buyout money to a later installation. Use the
        // grip-only line; when that is impossible defer to the tactical
        // payment and reply forecast instead of adding a strategic price.
        let threat = v.corp.points.max(r.points);
        let reserve = s.with_defense_bank(0, |s| {
            let root = s.root_reply_reserve(s.grip_after_draws(r.hand_size as i64, r.clicks));
            (root..=r.limit.min(12)).find(|&grip| {
                !s.net_exposed(grip, true) && !s.response_risk(grip - s.turn_end_hit(), 0, threat)
            })
        })?;
        // Repeatable initiation costs belong to a site. A current's
        // first run and first *basic* run are turn-wide payments.
        let mut first = (0, 0);
        for c in &r.passage.charges {
            first.0 = first.0.max(c.first_run);
            first.1 = first.1.max(c.first_basic);
        }
        let mut renewed = first;
        if let Some(d) = v.corp.active_current.and_then(definition) {
            for m in d.modifiers {
                match *m {
                    Modifier::FirstRunnerTurnRunTax(n) => renewed.0 = i64::from(n),
                    Modifier::FirstBasicRunClicks(n) => renewed.1 = i64::from(n),
                    _ => (),
                }
            }
        }
        let (points, agendas) = list
            .iter()
            .filter(|(id, _)| id.card().kind == Kind::Agenda)
            .filter_map(|(id, &n)| id.card().points.map(|pts| (f64::from(pts), f64::from(n))))
            .fold((0., 0.), |(points, cards), (p, n)| {
                (points + p * n, cards + n)
            });
        let mut p = Self {
            rate: agendas / points.max(1.),
            first,
            renewed,
            paths,
            sites,
            stack: r.deck as usize,
            fresh,
            reserve,
            draw_cap: v
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .filter(|p| p.rezzed && !p.suppressed)
                .filter_map(rules)
                .filter_map(crate::income::draw_cap)
                .min()
                .unwrap_or(i64::MAX),
            before: 0.,
        };
        p.before = p.reach(s, s.balances(), 0, None, Aim::Pressure);
        Some(p)
    }
}
impl Seat<'_> {
    fn portfolio(&self) -> Option<&Pressure> {
        self.estimates
            .runner_pressure
            .get_or_init(|| Pressure::quote(self))
            .as_ref()
    }

    /// A refill consumes a real action even if it leaves the purchase
    /// affordable. Reprice the same funded visits after the refill.
    /// A possible new upgrade contributes only in proportion to the
    /// remaining copies, as in any other draw in the schedule.
    pub(in crate::runner) fn preserves_schedule(
        &self,
        next: &Seat<'_>,
        uid: &str,
        after: Wallet,
        drawn: Wallet,
        cards: i64,
    ) -> bool {
        let Some(p) = self.portfolio() else {
            return true;
        };
        let reach = |seat: &Seat<'_>, w, n| p.reach(seat, w, n, None, Aim::Pressure);
        let before = reach(next, after, 0);
        if before <= 0. {
            return true;
        }
        let left = reach(next, drawn, cards as usize);
        if left >= before {
            return true;
        }
        // Preserve urgent contests outright. For a routine play,
        // distinguish an attack the purchase enables from a speculative
        // use of the click that was already available. The latter must
        // still beat drawing in the ordinary action comparison.
        if p.sites.iter().any(|s| s.until == 1 && s.known_prize) {
            return false;
        }
        let mut without = after;
        without.cash = without.cash.min(self.credits);
        self.with_rig(without, &[uid], None, |base| {
            reach(base, without, 0) >= before
        })
    }

    /// During access neither the optional payment nor its denial value
    /// buys another visit to this same site. Price only what the pool
    /// debit forecloses elsewhere, using the rig and hand now visible.
    pub(crate) fn trash_opportunity(&self, cash: i64, fee: i64) -> f64 {
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || self.view.phase != "access"
            || fee <= 0
            || cash < fee
            || cash != self.view.runner.credits
        {
            return 0.;
        }
        let Some(p) = self.portfolio() else { return 0. };
        let mut paid = self.balances();
        paid.cash -= fee;
        (p.before - p.reach(self, paid, 0, None, Aim::Pressure)).max(0.)
    }

    pub(in crate::runner) fn durable_option(&self, id: PrintId) -> bool {
        self.level == ARCHITECT
            && self.opponent.is_some()
            && self.portfolio().is_some_and(|p| {
                p.paths
                    .iter()
                    .skip(1)
                    .any(|path| path.tool.as_ref().is_some_and(|t| t.id == id))
            })
    }

    /// Reuse the original passage prices only while the sold or
    /// depleted source cannot also answer a later encounter.
    fn preserves_passage(&self, p: &Seen) -> bool {
        if self.retains(p) {
            return true;
        }
        let Some(d) = rules(p) else { return false };
        if p.hosted.is_empty()
            && d.breaker.is_none()
            && d.bypass.is_none()
            && d.modifiers.is_empty()
            && d.triggers.is_empty()
            && !d.abilities.is_empty()
            && d.abilities
                .iter()
                .all(|a| a.cost == Cost::ClickAndTrash(1) && a.payout.is_some())
        {
            return true;
        }
        let [ability] = d.abilities else { return false };
        let survival = self.projected_install.is_some_and(|q| q.id == p.id);
        p.hosted.is_empty()
            && d.breaker.is_none()
            && d.bypass.is_none()
            && d.modifiers
                .iter()
                .all(|m| survival && matches!(m, Modifier::Memory(_)))
            && (setup::draw_charge(ability)
                || matches!(
                    ability.payout,
                    Some(Payout::FromCounters(_) | Payout::TakeAllPlus(_))
                )
                || dedicated_power(d).is_some()
                || crate::income::virus_sale_rate(ability).is_some())
    }

    pub(super) fn portfolio_delta(
        &self,
        next: &Seat<'_>,
        after: Wallet,
        drawn: i64,
        visit: Option<(&Arrival, bool)>,
        race: f64,
        ordinary: bool,
    ) -> f64 {
        // A priced score deadline is already a loss or gain in this
        // set of competing contests. Never charge it a second time.
        let deadline = 1.16 * race;
        let may_restore =
            visit.is_some_and(|(v, _)| v.succeeds && v.certain && !v.site.starts_with("remote"));
        if race > 0. || race < 0. && !may_restore {
            return deadline;
        }
        if self.level != ARCHITECT
            || after.grip < 0
            || after.clicks < 0
            || self.opponent.is_none()
            || !next.spent_rig.is_empty() && self.rig().any(|p| !next.preserves_passage(p))
        {
            return deadline;
        }
        let Some(baseline) = self.portfolio() else {
            return deadline;
        };
        // A changed counter position can alter every approach. Keep the
        // original benchmark, but price future lanes from their new stock.
        let p = if std::ptr::eq(self.view, next.view) {
            baseline
        } else if let Some(repriced) = next.portfolio() {
            repriced
        } else {
            return deadline;
        };
        // The static deadline sees the balances on the board before
        // success. A deposit can restore a single known forfeited room
        // only if the withdrawal and passage fit *this* turn.
        let required = if race < 0. {
            let rooms = self
                .view
                .servers
                .iter()
                .filter(|q| q.id.starts_with("remote") && !q.root.is_empty())
                .count();
            let Some(i) = p
                .sites
                .iter()
                .position(|q| rooms == 1 && q.known_prize && q.until == 1 && !q.concealed)
            else {
                return deadline;
            };
            Some(i)
        } else {
            None
        };
        let drawn = drawn.max(0) as usize;
        let aim = required.map_or(Aim::Pressure, Aim::Preserve);
        let future = p.reach(next, after, drawn, visit, aim);
        if !future.is_finite() {
            return deadline;
        }
        let delta = (future - baseline.before).clamp(-1., 1.);
        // Compare the best *remaining* schedule with the identical
        // first payment, sampled cards and remaining clock but without
        // its new deposits, access growth or lost rez money. An income
        // or a second run that fits either way earns no setup premium.
        // A specialist sequence may already price its second step.
        if !ordinary || required.is_some() || after.clicks <= 0 {
            return delta;
        }
        let Some((v, _)) = visit else { return delta };
        let bank = self.view.corp.credits;
        let opens = after.corp < bank
            && (v.certain || v.stopped.is_some())
            && p.sites
                .iter()
                .any(|s| s.name != v.site && s.rez.is_some_and(|n| after.corp < n && n <= bank));
        let grows = v.certain
            && v.succeeds
            && v.access.is_some()
            && p.sites
                .iter()
                .position(|s| s.name == v.site)
                .and_then(|i| p.paths[0].lanes[i].as_ref())
                .is_some_and(|l| l.growth.grows());
        let deposits = v.succeeds && v.certain && {
            let time = next.runner_timeline(after.cash, after.clicks);
            time.success(time.start()) != time.start()
        };
        if !opens && !grows && !deposits {
            return delta;
        }
        let without = p.reach(next, after, drawn, visit, Aim::WithoutSetup);
        let gain = (future - without).max(0.);
        if gain == 0. {
            return delta;
        }
        // Convert incremental agenda stakes into the same single-hit
        // units as central_sample, capped at one further breach. Do
        // not buy the same improvement once as growth and again here.
        let priced = if grows {
            self.growth_value(&v.site, self.memory.runs.visits(&v.site) > 0)
                + 150 * i64::from(v.site == "hq" && self.loads_rd())
        } else {
            0
        };
        let hit = (gain * p.rate).min(1.);
        let extra = (closing::PAYABLE_HIT * hit - priced as f64).max(0.) / 100.;
        delta.max(extra + delta.min(0.))
    }
}
