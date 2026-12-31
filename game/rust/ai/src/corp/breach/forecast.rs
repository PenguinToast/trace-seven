//! A central attack has one turn, one source per run and one shared bank.
//! Compare mutually exclusive routes, then weight only genuine improvements
//! by the probability of the strongest available answer in the hidden grip.
use super::*;
use defense::Guard;
use tools::{Entry, Tools};
use trace7_rules::cards::{AlternativeBreach, selection::ToGrip};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(in crate::corp) struct Exposure {
    pub distinct: f64,
    pub hit: f64,
    pub win: f64,
}
impl Exposure {
    fn consider(&mut self, line: Self) {
        self.distinct = self.distinct.max(line.distinct);
        self.hit = self.hit.max(line.hit);
        self.win = self.win.max(line.win);
    }

    fn expect(&mut self, possible: &[(usize, Self)], hand: usize, deck: usize) {
        let mix = |get: fn(&Self) -> f64| strongest(get(self), possible, hand, deck, get);
        *self = Self {
            distinct: mix(|e| e.distinct),
            hit: mix(|e| e.hit),
            win: mix(|e| e.win),
        };
    }
}

/// An unknown grip can contain several options. Count the strongest
/// available one once, with the same draw odds across all destinations.
pub(super) fn best_available(
    floor: f64,
    possible: &[(usize, f64)],
    hand: usize,
    deck: usize,
) -> f64 {
    strongest(floor, possible, hand, deck, |v| *v)
}

fn strongest<T>(
    floor: f64,
    possible: &[(usize, T)],
    hand: usize,
    deck: usize,
    get: fn(&T) -> f64,
) -> f64 {
    if hand == 0 || possible.is_empty() {
        return floor;
    }
    let mut choices: Vec<_> = possible
        .iter()
        .filter(|(_, entry)| get(entry) > floor)
        .collect();
    choices.sort_by(|a, b| get(&b.1).total_cmp(&get(&a.1)));
    let mut value = floor;
    let mut miss = 1.;
    let mut pool = hand + deck;
    for &(n, ref row) in choices {
        let prev = miss;
        for _ in 0..n.min(pool) {
            miss *= pool.saturating_sub(hand) as f64 / pool as f64;
            pool -= 1;
        }
        value += (get(row) - floor) * (prev - miss);
        if miss == 0. {
            break;
        }
    }
    value
}

#[derive(Default, Clone, Copy)]
pub(super) struct Setup {
    /// Installing during an encounter can be clickless but still spends a card.
    pub(super) cards: usize,
    pub(super) price: i64,
    pub(super) shared: i64,
    pub(super) clicks: usize,
    pub(super) gift: i64,
    pub(super) event: Option<(PrintId, usize)>,
    pub(super) once: bool,
    pub(super) retired: Option<usize>,
}

impl Setup {
    pub(super) fn entry(
        self,
        wall: Guard,
        path: Entry<'_>,
        visits: usize,
        first: bool,
        basic: bool,
    ) -> crate::plans::budget::Spend {
        let mut cost = wall.entry.visits(
            visits as i64,
            first,
            basic && path.basic() && (self.event.is_none() || visits > 1),
        );
        if let Some((id, _)) = self.event {
            // Identity blanking expires with the event. Repeated basic
            // attempts still pay that identity's charge.
            cost.credits -= wall.entry.identity - wall.entry.via(id).identity;
        }
        cost
    }
}

/// Filter once per possible title before repricing every site and bank.
/// Keep other cards in the unknown pool, where they still dilute draw odds.
pub(super) fn candidates(x: &Seat<'_>, mut visit: impl FnMut(PrintId, bool, usize)) -> usize {
    let known = x.memory.known_hand();
    let unknown = x.view.runner.hand_size.saturating_sub(known.len());
    if x.view.runner.hand_size > 0 {
        // A revealed play remains an answer with closed lists. Draw
        // odds only apply to copies in an authorized opponent list.
        let revealed = known
            .iter()
            .filter(|id| x.opponent.is_none_or(|list| !list.contains_key(id)));
        for &id in x
            .opponent
            .into_iter()
            .flat_map(|list| list.keys())
            .chain(revealed)
        {
            let Some(d) = definition(id) else { continue };
            // A successful arrival is an upper bound. The actual destination
            // can still turn off its bonus or disallow the event entirely.
            if run_setup(x, id, d, None).is_none() {
                match install(d) {
                    None => continue,
                    Some(Install::Direct) if id.card().unique && x.installed(id.name()) => continue,
                    Some(Install::Direct) => (),
                    Some(_) if x.view.runner.deck == 0 => continue,
                    Some(_) => (),
                }
            }
            let held = known.contains(&id);
            let copies = usize::from(x.memory.knowledge.copies(x.opponent, id));
            if held || unknown > 0 && copies > 0 {
                visit(id, held, copies);
            }
        }
    }
    unknown
}

fn run_setup(
    x: &Seat<'_>,
    id: PrintId,
    d: &Definition,
    route: Option<&Routes<'_, '_>>,
) -> Option<Setup> {
    let run = d.play_runs().next()?.run;
    if route.is_some_and(|r| !r.allows(run.target)) {
        return None;
    }
    let success = route.is_none_or(|r| x.arrival_succeeds(&r.target.id));
    let extra = run
        .extra_access
        .on_arrival(success)
        .count(x.projected_memory().unused(), 0) as usize;
    let once = d.run_notes.automatic.is_some() || !d.run_notes.bypasses.is_empty();
    (extra > 0 || run.credits != 0 || once).then_some(Setup {
        event: Some((id, extra)),
        gift: i64::from(run.credits),
        once,
        ..Default::default()
    })
}

enum Install {
    Direct,
    Search(i16),
    ToGrip,
    Temporary,
}

fn install(d: &Definition) -> Option<Install> {
    if d.breaker.is_some() || crate::runner::manual_answer(d) {
        Some(Install::Direct)
    } else if let Some(fee) = d.program_search_fee() {
        Some(Install::Search(fee))
    } else if matches!(d.play, [Effect::ToGrip(ToGrip::Breaker)]) {
        Some(Install::ToGrip)
    } else if matches!(
        d.play,
        [Effect::Runner(RunnerEffect::SearchTemporaryProgram)]
    ) {
        Some(Install::Temporary)
    } else {
        None
    }
}

struct Routes<'a, 'v> {
    bank: i64,
    seat: &'a Seat<'v>,
    target: &'a Server,
    placed: Option<Placement<'a>>,
}

struct Attack<'a, 'v> {
    routes: Routes<'a, 'v>,
    drawn: usize,
    rig: Tools,
    cleared: std::cell::OnceCell<Tools>,
    size: usize,
    prizes: Vec<usize>,
    cataloguer: Option<(usize, usize)>,
}

impl Attack<'_, '_> {
    fn sample(&self, k: usize) -> Option<Exposure> {
        let k = k.min(self.size);
        let (hit, win) = if self.routes.target.id == "rd" {
            self.routes.seat.rd_risk_after(self.drawn, k, |_| true)?
        } else {
            sample(self.size, k, &self.prizes, self.routes.seat.needed())
        };
        Some(Exposure {
            distinct: k as f64,
            hit,
            win,
        })
    }

    fn breach(
        &self,
        rig: &Tools,
        path: Entry<'_>,
        stock: usize,
        runs: usize,
        event: Option<usize>,
    ) -> Option<Exposure> {
        let width = match event {
            Some(n) => rig.event_width(self.routes.target, path, runs, stock, n),
            None => rig.width(self.routes.target, path, runs, stock),
        };
        if runs <= 1 || self.routes.target.id == "rd" || width >= self.size {
            return self.sample(width);
        }
        let mut line = Exposure::default();
        for (k, p) in rig
            .sample_hq(self.size, width, runs, stock)
            .into_iter()
            .enumerate()
        {
            if p == 0. {
                continue;
            }
            let row = self.sample(k)?;
            line.distinct += p * row.distinct;
            line.hit += p * row.hit;
            line.win += p * row.win;
        }
        Some(line)
    }

    fn line(&self, path: Entry<'_>, wall: Guard, setup: Setup) -> Option<Exposure> {
        let x = self.routes.seat;
        let mut best = Exposure::default();
        // This is a ceiling on central exposure. The full response
        // comparison also charges cards lost on approach and theft.
        if wall.stop {
            return Some(best);
        }
        let rig = if wall.purged {
            self.cleared.get_or_init(|| Tools::project(x, true))
        } else {
            &self.rig
        };
        let clicks = self.rig.clicks.saturating_sub(setup.clicks);
        let funded = x.funds_after_setup(path.site, setup.retired.and_then(|i| x.view.rig.get(i)))
            - setup.shared;
        let bad = x.view.corp.bad_pub as f64;
        let (fee, gates) = wall.gate.unwrap_or_default();
        // A crew can remove one defender permanently. The removal is not
        // a toll to pay on every subsequent visit to that same server.
        let outer = self.routes.proposed(path.site);
        let removal = match (outer, path.site.ice.as_slice()) {
            (Some(ice), []) | (None, [ice]) => x.removal_price(ice, path.site).unwrap_or(0) as f64,
            _ => 0.,
        };
        for (spent, tax) in wall.passages() {
            let per = path.clicks + spent as usize;
            let repeat = (tax - removal).max(0.);
            let max = if setup.once || path.stealth || !self.rig.grows(self.routes.target) {
                1
            } else {
                clicks / per
            };
            for runs in (1..=max).rev() {
                let entry = setup.entry(wall, path, runs, true, true);
                for pay_click in 0..=if gates > 0 { runs } else { 0 } {
                    let Some(spare) = clicks.checked_sub(
                        per * runs + pay_click * gates as usize + entry.clicks as usize,
                    ) else {
                        break;
                    };
                    let bank = x.contest_bank(spare as i64) - entry.credits;
                    if bank < setup.price {
                        continue;
                    }
                    let first = repeat + if pay_click < runs { fee as f64 } else { 0. };
                    let first_tax = first + removal;
                    let toll = pay_click as f64 * (repeat - bad).max(0.)
                        + (runs - pay_click) as f64 * (repeat + fee as f64 - bad).max(0.)
                        + (first_tax - bad).max(0.)
                        - (first - bad).max(0.);
                    let paid = (setup.gift as f64).min((first_tax - bad).max(0.));
                    if ((bank + funded - setup.price) as f64) + paid < toll {
                        continue;
                    }
                    let charged =
                        self.rig.charge && (path.stealth || funded > 0 && first_tax > bad + paid);
                    let stock = self.rig.power + usize::from(charged);
                    best.consider(self.breach(
                        rig,
                        path,
                        stock,
                        runs,
                        setup.event.map(|(_, extra)| extra),
                    )?);
                    if runs == 1
                        && path.direct
                        && setup.event.is_none()
                        && let Some((n, power)) = self.cataloguer
                    {
                        let picks = power.min(spare);
                        if picks > 0 {
                            let mut line = self.sample(n)?;
                            if picks == 1 {
                                line.win = x
                                    .rd_risk_after(self.drawn, n, |id| {
                                        prize(id, false).is_some_and(|n| n >= x.needed())
                                    })?
                                    .1;
                            }
                            best.consider(line);
                        }
                    }
                    break;
                }
            }
        }
        Some(best)
    }
}

/// The setup has already been applied to the visible board. Enumerate
/// alternative uses of one card, leaving payment and payoff to the caller.
pub(super) fn answers(
    x: &Seat<'_>,
    target: &Server,
    path: Entry<'_>,
    wall: Guard,
    bank: i64,
    id: PrintId,
    mut emit: impl FnMut(Guard, Setup),
) {
    let routes = Routes {
        seat: x,
        target,
        bank,
        placed: None,
    };
    if let Some((guard, setup)) = routes.event(path, wall, id) {
        emit(guard, setup);
    }
    let _ = routes.breakers(path, wall, id, |guard, setup| {
        emit(guard, setup);
        Some(())
    });
}

impl Routes<'_, '_> {
    fn proposed(&self, site: &Server) -> Option<&Seen> {
        self.placed.filter(|p| p.site.id == site.id).map(|p| p.ice)
    }

    fn allows(&self, target: Target) -> bool {
        let site = self.target;
        let layer = self
            .placed
            .map_or(defense::Layer::Current, |p| p.change(site));
        match target {
            Target::Any => true,
            Target::Remote => remote(site),
            Target::Archives => site.id == "archives",
            // This event initiates the first attack of the projected turn.
            Target::Central | Target::UnrunCentral => !remote(site),
            Target::Protected => layer.layers(site).next().is_some(),
            Target::WithUnrezzedIce => layer.layers(site).any(|ice| !ice.rezzed),
            target => attacks(target, &site.id),
        }
    }

    fn event(&self, path: Entry<'_>, wall: Guard, id: PrintId) -> Option<(Guard, Setup)> {
        if !path.direct {
            return None;
        }
        let mut setup = run_setup(self.seat, id, definition(id)?, Some(self))?;
        let event = self
            .seat
            .view
            .opening_event(id, self.placed.map(|p| p.site.id.as_str()))?;
        // A direct entry already pays for the click starting the run.
        setup.clicks = usize::from(event.clicks.saturating_sub(1));
        setup.price = event.debit.pool;
        setup.shared = event.debit.shared;
        setup.cards = event.cards;
        let wall = if setup.once {
            self.seat.guard_for_run_after(
                path.site,
                self.bank,
                id,
                self.proposed(path.site),
                (self.seat.view.runner.hand_size - event.cards) as i64,
            )
        } else {
            wall
        };
        Some((wall, setup))
    }

    fn breakers(
        &self,
        path: Entry<'_>,
        wall: Guard,
        id: PrintId,
        mut emit: impl FnMut(Guard, Setup) -> Option<()>,
    ) -> Option<()> {
        if !wall.stop && wall.forced_clicks <= 0 {
            return None;
        }
        let source = install(definition(id)?)?;
        let x = self.seat;
        let r = &x.view.runner;
        let midrun = x.can_install_program_during_run(if x.view.active.is_corp() {
            InstallWindow::NextTurn
        } else {
            InstallWindow::Current
        });
        let direct = matches!(source, Install::Direct);
        let (clicks, paid_target, search_fee, play) = match source {
            Install::Direct => (1, true, None, None),
            Install::Search(fee) => (usize::from(!midrun), true, Some(fee), None),
            Install::ToGrip | Install::Temporary => {
                let event = x
                    .view
                    .opening_event(id, self.placed.map(|p| p.site.id.as_str()))?;
                let to_grip = matches!(source, Install::ToGrip);
                (
                    usize::from(event.clicks) + usize::from(to_grip),
                    to_grip,
                    None,
                    Some(event),
                )
            }
        };
        let targets = x
            .opponent
            .into_iter()
            .filter(|_| !direct)
            .flat_map(|list| list.keys().copied());
        for target in direct.then_some(id).into_iter().chain(targets) {
            if !direct
                && !definition(target).is_some_and(|d| {
                    d.breaker.is_some()
                        || search_fee.is_some()
                            && target.card().kind == Kind::Program
                            && crate::runner::manual_answer(d)
                })
            {
                continue;
            }
            if !direct
                && (r.deck == 0
                    || x.memory.knowledge.copies(x.opponent, target) as usize
                        <= x.memory
                            .known_hand()
                            .iter()
                            .filter(|&&p| p == target)
                            .count())
            {
                continue;
            }
            if target.card().unique && x.installed(target.name()) {
                continue;
            }
            let install = x.grip_install(target);
            let spare = if install.space() >= 0 {
                None
            } else {
                let Some(i) = x.view.rig.iter().position(|p| {
                    install.retiring(Some(p)).space() >= 0
                        && rules(p).is_some_and(|d| d.bonuses.recurring.is_some())
                }) else {
                    continue;
                };
                Some(i)
            };
            let old = spare.map(|i| &x.view.rig[i]);
            let (mut cost, mut used) = if direct {
                (0, None)
            } else if let Some(fee) = search_fee {
                let (tutor, used) = x.opening_install_price(id, old, None)?;
                (tutor + i64::from(fee), Some(used))
            } else {
                (play?.debit.pool, None)
            };
            if paid_target {
                let (due, paid) = x.opening_install_price(target, old, used.as_ref())?;
                cost += due;
                used = Some(paid);
            }
            let tool = install.retiring(old).program(path.site);
            let tools = old.map_or(defense::Tools::Install(&tool), |spare| {
                defense::Tools::Swap { tool: &tool, spare }
            });
            let change = self
                .placed
                .map_or(defense::Layer::Current, |p| p.change(path.site));
            let paid = used.unwrap_or_default();
            let guard = x.with_payment(&paid, |seat| {
                seat.prepared_defense(path.site, self.bank, change, tools, 0)
            });
            let setup = Setup {
                cards: play.map_or(1, |e| e.cards),
                shared: play.map_or(0, |e| e.debit.shared),
                price: cost,
                clicks,
                retired: spare,
                ..Default::default()
            };
            emit(guard, setup)?;
            if direct && midrun {
                emit(
                    guard,
                    Setup {
                        clicks: 0,
                        once: true,
                        ..setup
                    },
                )?;
            }
        }
        Some(())
    }
}

impl Seat<'_> {
    pub(in crate::corp) fn central_turn_exposure(
        &self,
        target: &Server,
        wall: Guard,
        removed: Option<&Seen>,
    ) -> Option<Exposure> {
        let placed = removed
            .filter(|p| printed(*p).is_some_and(|f| f.kind == Kind::Ice))
            .map(|ice| Placement { site: target, ice });
        self.central_after(target, wall, removed, None, placed)
    }

    pub(super) fn exposure_after_placement(
        &self,
        target: &Server,
        placed: Placement<'_>,
    ) -> Option<Exposure> {
        let wall = self.price_defense(
            target,
            self.credits - placed.price(),
            placed.change(target),
            None,
        );
        self.central_after(target, wall, Some(placed.ice), None, Some(placed))
    }

    /// Compare the same known agenda in HQ and R&D. Forecasts use only
    /// the Corp's known prefix and the publicly inferred Runner tools.
    pub(in crate::corp) fn move_top_agenda(&self, space: bool) -> Option<i64> {
        let top = self.memory.knowledge.top()?;
        if top.card().kind != Kind::Agenda || self.opponent.is_none() {
            return None;
        }
        // On the last click a sure losing breach warrants a discard
        // even for a small chance of survival. Count only a fixed hand
        // limit with room for every prize. Otherwise moving this card
        // can expose Archives or misprice the surviving hand.
        let emergency = self.clicks == 1
            && self.compare_corp_plans()
            && !self.bank_hq()
            && (self.hand.iter().filter(agenda).count() as i64) < self.view.corp.limit
            && prize(top, false).is_some_and(|n| {
                let rd = self.server("rd");
                near_win(&self.view.runner, n as i64 - self.steal_taxes(rd).points)
                    && matches!(self.attack_stake(rd, top), Some((0, _)))
            })
            && !near_win(&self.view.runner, self.archive_points(None));
        if !space && !emergency {
            return None;
        }
        let mut relief = [0_f64; 2];
        for name in ["hq", "rd"] {
            let site = self.server(name);
            let wall = self.guard(site, self.credits);
            for (danger, drawn) in relief.iter_mut().zip([None, Some(top)]) {
                *danger = danger.max(self.central_after(site, wall, None, drawn, None)?.win);
            }
        }
        let [before, after] = relief;
        if emergency && before == 1. && after < before {
            return Some(130);
        }
        if !space {
            return None;
        }
        if before - after >= 0.15 {
            Some(130)
        } else if after - before >= 0.15 && self.clicks == 1 {
            Some(-1000)
        } else {
            None
        }
    }

    fn central_after(
        &self,
        target: &Server,
        wall: Guard,
        removed: Option<&Seen>,
        draw: Option<PrintId>,
        placed: Option<Placement<'_>>,
    ) -> Option<Exposure> {
        self.forecast_central(
            target,
            wall,
            [removed, None],
            draw,
            placed,
            self.credits - placed.map_or(0, Placement::price),
        )
    }

    pub(in crate::corp) fn funded_central_win(
        &self,
        target: &Server,
        wall: Guard,
        bank: i64,
        outer: Option<&Seen>,
        played: Option<&Seen>,
    ) -> Option<f64> {
        let placed = outer.map(|ice| Placement { site: target, ice });
        let played = played.filter(|p| outer.is_none_or(|ice| ice.uid != p.uid));
        self.forecast_central(target, wall, [outer, played], None, placed, bank)
            .map(|risk| risk.win)
    }

    fn forecast_central(
        &self,
        target: &Server,
        wall: Guard,
        removed: [Option<&Seen>; 2],
        draw: Option<PrintId>,
        placed: Option<Placement<'_>>,
        bank: i64,
    ) -> Option<Exposure> {
        let rd = target.id == "rd";
        let drawn = usize::from(draw.is_some());
        let size = if rd {
            (self.view.corp.deck as usize).checked_sub(drawn)?
        } else {
            self.hand
                .len()
                .saturating_sub(removed.iter().flatten().count())
                + drawn
        };
        let size = if rd { size } else { self.reply_hq_size(size) };
        if size == 0 {
            return Some(Exposure::default());
        }
        let prizes = if rd {
            Vec::new()
        } else {
            self.hand
                .iter()
                .filter(|p| !removed.iter().flatten().any(|r| r.uid == p.uid))
                .filter_map(|p| prize(p.id?, false))
                .chain(draw.and_then(|id| prize(id, false)))
                .collect()
        };
        let cataloguer = if rd {
            self.rig().filter(|p| !p.suppressed).find_map(|p| {
                match rules(p)?.alternative_breach? {
                    AlternativeBreach::OrderTop { power, count } => Some((
                        count as usize,
                        (p.counters.power as usize).saturating_sub(power as usize),
                    )),
                    _ => None,
                }
            })
        } else {
            None
        };
        let attack = Attack {
            routes: Routes {
                seat: self,
                bank,
                target,
                placed,
            },
            drawn,
            size,
            prizes,
            rig: Tools::new(self),
            cleared: Default::default(),
            cataloguer,
        };
        let entries = self.entries(target);
        let paths = entries
            .into_iter()
            .map(|p| {
                (
                    p,
                    if p.direct {
                        wall
                    } else if let Some(placed) = placed {
                        self.price_defense(p.site, bank, placed.change(p.site), None)
                    } else {
                        self.guard(p.site, bank)
                    },
                )
            })
            .collect::<Vec<_>>();
        let mut best = Exposure::default();
        for &(path, defense) in &paths {
            best.consider(attack.line(path, defense, Setup::default())?)
        }
        let mut possible = Vec::new();
        let unknown = candidates(self, |id, held, copies| {
            let mut line = Exposure::default();
            for &(path, defense) in &paths {
                if let Some((guard, setup)) = attack.routes.event(path, defense, id)
                    && let Some(run) = attack.line(path, guard, setup)
                {
                    line.consider(run);
                }
                let mut best_breaker = Exposure::default();
                if attack
                    .routes
                    .breakers(path, defense, id, |guard, setup| {
                        best_breaker.consider(attack.line(path, guard, setup)?);
                        Some(())
                    })
                    .is_some()
                {
                    line.consider(best_breaker);
                }
            }
            if held {
                best.consider(line)
            } else if line != Exposure::default() {
                possible.push((copies, line))
            }
        });
        best.expect(&possible, unknown, self.view.runner.deck as usize);
        Some(best)
    }
}
