//! Fast scoring. A continuation can include a move which becomes legal
//! after an install or payment. The first step must have a live menu index.
//! No projected action or private target survives the next observation.
use super::*;
use trace7_rules::cards::{
    CorpEffect,
    ability::Cost,
    orders::{AmountHint, Orders, Placement, Rule},
};

pub(super) struct Line<'a> {
    pub action: usize,
    pub target: &'a str,
    pub installing: bool,
    pub wins: bool,
    quality: (i64, i64, i64, i64, i64),
}

fn amount(d: &Definition) -> bool {
    matches!(d.order_rule, Some(Rule::AmountHint(AmountHint::Advance)))
}

pub(super) fn placement(action: &Offer) -> bool {
    rules(action).is_some_and(|d| {
        amount(d)
            || d.play
                .iter()
                .chain(d.abilities.iter().flat_map(|a| a.effects()))
                .any(|e| {
                    matches!(
                        e,
                        Effect::AdvancePrevious(_)
                            | Effect::Corp(CorpEffect::Orders(Orders::PlaceOn { .. }))
                    )
                })
    })
}

fn placement_count(actions: &[Effect], older: bool) -> Option<i64> {
    actions.iter().find_map(|e| match e {
        Effect::AdvancePrevious(n) if older => Some(i64::from(*n)),
        Effect::Corp(CorpEffect::Orders(Orders::PlaceOn { count, target }))
            if match target {
                Placement::PreviouslyInstalled => older,
                Placement::AdvanceableIce => false,
                _ => true,
            } =>
        {
            Some(i64::from(*count))
        }
        _ => None,
    })
}

fn discount(card: &Seen) -> i64 {
    if card.suppressed {
        return 0;
    }
    rules(card)
        .and_then(|d| {
            d.modifiers.iter().find_map(|m| match m {
                Modifier::AdvancementHere(n) if *n < 0 => Some(-i64::from(*n)),
                _ => None,
            })
        })
        .unwrap_or_default()
}

#[derive(Clone, Copy)]
enum Move {
    Advance(i64),
    Place(i64),
    Tags,
    Boost(i64),
    Install,
    Discount(i64),
    Cash(i64),
    Tag(i64),
}

struct Step {
    index: Option<usize>,
    movement: Move,
    price: i64,
    clicks: i64,
    copies: i64,
}

#[derive(Clone, Copy)]
struct Progress {
    installed: bool,
    need: i64,
    credits: i64,
    clicks: i64,
    tags: i64,
    counters: i64,
    tools: i64,
    first: Option<usize>,
}

struct Search<'a> {
    target: &'a Seen,
    installing: bool,
    points: i64,
    goal: i64,
    refund: i64,
    lethal: bool,
    batch: Option<i64>,
    steps: Vec<Step>,
    best: Option<Line<'a>>,
    budget: u16,
}

impl Search<'_> {
    fn bonus(&self, n: i64) -> i64 {
        self.batch
            .map(|size| {
                let base = printed(self.target)
                    .and_then(|p| p.advancement)
                    .unwrap_or_default();
                (n - i64::from(base)).max(0) / size
            })
            .unwrap_or(0)
    }

    fn visit(&mut self, state: Progress, depth: u8) {
        if state.installed && state.need <= 0 {
            if let Some(index) = state.first {
                let points = self.points + self.bonus(state.counters);
                let wins = points >= self.goal || self.lethal;
                let quality = (
                    points.min(self.goal),
                    state.clicks,
                    -state.tools,
                    state.credits,
                    -i64::from(depth),
                );
                if self
                    .best
                    .as_ref()
                    .is_none_or(|l| (wins, quality) > (l.wins, l.quality))
                {
                    self.best = Some(Line {
                        action: index,
                        target: &self.target.uid,
                        installing: self.installing,
                        wins,
                        quality,
                    })
                }
            }
            return;
        }
        if depth >= 9 || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        for i in 0..self.steps.len() {
            let step = &self.steps[i];
            if step.copies <= 0 || step.clicks > state.clicks || step.price > state.credits {
                continue;
            }
            let mut next = Progress {
                credits: state.credits - step.price,
                clicks: state.clicks - step.clicks,
                first: state.first.or(step.index),
                ..state
            };
            if next.first.is_none() {
                continue;
            }
            let add = match step.movement {
                Move::Advance(income) if state.installed => {
                    next.credits += income + if state.counters == 0 { self.refund } else { 0 };
                    1
                }
                Move::Install if !state.installed => {
                    next.installed = true;
                    0
                }
                Move::Discount(n) if state.installed => {
                    next.need -= n;
                    0
                }
                Move::Boost(clicks) => {
                    next.clicks += clicks;
                    next.tools += 1;
                    0
                }
                Move::Cash(gain) => {
                    next.credits += gain;
                    0
                }
                Move::Place(n) if state.installed => {
                    next.tools += 1;
                    n
                }
                Move::Tag(n) if state.tags < state.need => {
                    next.tags += n;
                    next.tools += 1;
                    0
                }
                Move::Tags if state.installed => {
                    let limit = next.credits.min(state.tags);
                    if limit <= 0 {
                        continue;
                    }
                    let mut n = limit.min(state.need);
                    if n >= state.need
                        && let Some(k) = self.batch
                    {
                        let bonus = self
                            .bonus(state.counters + limit)
                            .min(self.goal - self.points);
                        if bonus > 0 {
                            let base = printed(self.target)
                                .and_then(|p| p.advancement)
                                .unwrap_or_default();
                            n = n.max(i64::from(base) + k * bonus - state.counters);
                        }
                    }
                    next.credits -= n;
                    next.tools += 1;
                    n
                }
                _ => continue,
            };
            next.need -= add;
            next.counters += add;
            self.steps[i].copies -= 1;
            self.visit(next, depth + 1);
            self.steps[i].copies += 1;
        }
    }
}

impl Seat<'_> {
    pub(super) fn offer(&self, kind: &str, p: &Seen) -> Option<usize> {
        self.view
            .offers
            .iter()
            .position(|a| a.kind == kind && a.card.as_deref() == Some(&p.uid) && legal(a))
    }

    /// An installed agenda already quotes its effective requirement.
    /// Only a new install inherits a second quote from the destination.
    fn install_room(&self, p: &Seen) -> Option<(usize, &Server, i64)> {
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if !legal(a) || a.card.as_deref() != Some(&p.uid) || a.kind != "play" {
                    return None;
                }
                let name = a.server.as_deref()?;
                let site = self.server(name);
                if site
                    .root
                    .iter()
                    .any(|c| printed(c).is_none_or(|c| c.kind != Kind::Upgrade))
                {
                    return None;
                }
                let live = site
                    .root
                    .iter()
                    .filter(|c| c.rezzed)
                    .map(discount)
                    .sum::<i64>();
                let waiting = site.root.iter().any(|c| !c.rezzed && discount(c) > 0);
                let priority = 4 * live + 2 * i64::from(waiting) + i64::from(name == "new");
                Some((priority, (i, site, live)))
            })
            .rev()
            .max_by_key(|x| x.0)
            .map(|x| x.1)
    }

    fn acceleration(&self, target: &Seen, site: &Server, installing: bool) -> Vec<Step> {
        let mut steps = Vec::new();
        let older = !target.installed_this_turn && !installing;
        let acts = &self.view.offers;
        let advance = self.offer("advance", target);
        let can_advance = !rules(target).is_some_and(|d| {
            d.modifiers.iter().any(
                |m| matches!(m,Modifier::AdvanceAtPoints(n) if self.view.corp.points<i64::from(*n)),
            )
        });
        if can_advance && (advance.is_some() || installing || self.credits == 0) {
            let extra = rules(target)
                .and_then(|d| {
                    d.ai.iter().find_map(|h| match *h {
                        Hint::AdvanceIncome(n) => Some(i64::from(n)),
                        _ => None,
                    })
                })
                .unwrap_or(0);
            steps.push(Step {
                index: advance,
                movement: Move::Advance(extra),
                price: advance.map_or(1, |i| cost(&acts[i])),
                clicks: 1,
                copies: left(target),
            })
        }
        for p in site.root.iter().filter(|p| !p.rezzed && discount(p) > 0) {
            let index = self.offer("rez", p);
            let price = index.map_or_else(|| defense::fee(p), |i| cost(&acts[i]));
            if index.is_some() || price > self.credits {
                steps.push(Step {
                    index,
                    movement: Move::Discount(discount(p)),
                    price,
                    clicks: 0,
                    copies: 1,
                })
            }
        }
        for p in self.hand {
            let Some(face) = printed(p).filter(|f| f.kind == Kind::Operation) else {
                continue;
            };
            let Some(d) = rules(p) else { continue };
            let movement = if let Some(n) = placement_count(d.play, older) {
                Move::Place(n)
            } else if amount(d) {
                Move::Tags
            } else if let [Effect::GainClicks(n)] = d.play {
                Move::Boost(i64::from(*n))
            } else {
                continue;
            };
            let index = self.offer("play", p);
            let price = index.map_or(i64::from(face.cost.unwrap_or_default()), |i| cost(&acts[i]));
            let clicks = index.map_or(if face.has_subtype("double") { 2 } else { 1 }, |i| {
                acts[i].click_cost.max(1)
            });
            if index.is_none()
                && (!d.requires.is_empty()
                    || price <= self.credits
                        && clicks <= self.clicks
                        && !matches!(movement, Move::Tags))
            {
                continue;
            }
            steps.push(Step {
                index,
                movement,
                price,
                clicks,
                copies: 1,
            })
        }
        for p in self
            .view
            .corp
            .scored
            .iter()
            .filter(|p| !p.suppressed && p.counters.agenda > 0)
        {
            let Some(d) = rules(p) else { continue };
            for ability in d.abilities {
                let Cost::Agenda(n) = ability.cost else {
                    continue;
                };
                let Some(count) = placement_count(ability.effects(), older) else {
                    continue;
                };
                let index = self.offer("ability", p);
                if index.is_none() && !installing {
                    continue;
                }
                let available = p.counters.agenda / i64::from(n.max(1));
                steps.push(Step {
                    index,
                    movement: Move::Place(count),
                    price: 0,
                    clicks: 0,
                    copies: available.min(if ability.once { 1 } else { 3 }),
                });
            }
        }
        if steps.iter().any(|s| matches!(s.movement, Move::Tags)) {
            for (index, copies, n) in self.stored_tags() {
                steps.push(Step {
                    index: Some(index),
                    movement: Move::Tag(n),
                    price: 0,
                    clicks: 0,
                    copies,
                })
            }
        }
        // Prefer an existing scoring window over spending the first click
        // on a basic advance. A placement must target an older install.
        if steps
            .first()
            .is_some_and(|s| matches!(s.movement, Move::Advance(_)))
        {
            steps.rotate_left(1);
        }
        steps
    }

    fn finish<'a>(&self, p: &'a Seen, source: Option<&Server>) -> Option<Line<'a>> {
        let face = printed(p)?;
        let d = rules(p)?;
        let points = i64::from(face.points?);
        let me = &self.view.corp;
        let fresh = source.is_none() || p.installed_this_turn;
        if p.cannot_score
            || fresh
                && (d.modifiers.contains(&Modifier::CannotScoreOnInstallTurn)
                    || self.rig().any(|c| {
                        !c.suppressed
                            && rules(c)
                                .is_some_and(|r| r.modifiers.contains(&Modifier::BlockFastScore))
                    }))
            || !near_win(me, points) && schedule::mandatory_draw(p) > me.deck
        {
            return None;
        }
        let lethal = self.lethal_score(p);
        if let Some(action) = self.offer("score", p) {
            return Some(Line {
                action,
                target: &p.uid,
                installing: false,
                wins: near_win(me, points) || lethal,
                quality: (points, self.clicks, 0, self.credits, 0),
            });
        }
        if source.is_some() && left(p) == 0 {
            return None;
        }
        let (install, site, discount) = if let Some(site) = source {
            (None, site, 0)
        } else {
            let (index, site, discount) = self.install_room(p)?;
            (Some(index), site, discount)
        };
        let mut steps = self.acceleration(p, site, install.is_some());
        if let Some(i) = install {
            steps.push(Step {
                index: Some(i),
                movement: Move::Install,
                price: cost(&self.view.offers[i]),
                clicks: 1,
                copies: 1,
            })
        }
        let need = left(p) - discount;
        let extra = steps
            .iter()
            .map(|s| match s.movement {
                Move::Tags => self.credits,
                Move::Place(n) | Move::Boost(n) | Move::Discount(n) => s.copies * n,
                _ => 0,
            })
            .sum::<i64>();
        if need + i64::from(install.is_some()) > self.clicks + extra {
            return None;
        }
        for (i, a) in self.view.offers.iter().enumerate() {
            let gain = self.cash_gain(a);
            if gain <= 0 || a.kind == "ability" && a.click_cost != 1 {
                continue;
            }
            let price = cost(a);
            steps.push(Step {
                index: Some(i),
                movement: Move::Cash(gain + price),
                price,
                clicks: 1,
                copies: if a.kind == "credit" { self.clicks } else { 1 },
            })
        }
        let mut search = Search {
            target: p,
            installing: install.is_some(),
            points,
            goal: me.goal - me.points,
            refund: self.bank().refund,
            lethal,
            batch: d
                .scoring
                .and_then(|s| s.overadvance)
                .filter(|&k| k > 0)
                .map(i64::from),
            steps,
            best: None,
            budget: 384,
        };
        search.visit(
            Progress {
                installed: install.is_none(),
                need,
                credits: self.credits,
                clicks: self.clicks,
                tags: self.view.runner.tags,
                counters: p.counters.advancement,
                tools: 0,
                first: None,
            },
            0,
        );
        search.best
    }

    pub(super) fn fast_score(&self) -> Option<Line<'_>> {
        self.view
            .servers
            .iter()
            .flat_map(|s| s.root.iter().filter(agenda).map(move |p| (p, Some(s))))
            .chain(self.hand.iter().filter(agenda).map(|p| (p, None)))
            .filter_map(|(p, s)| self.finish(p, s))
            .fold(None, |best, line| match best {
                Some(prior) if (prior.wins, prior.quality) >= (line.wins, line.quality) => {
                    Some(prior)
                }
                _ => Some(line),
            })
    }

    pub(super) fn stage_grid(&self) -> Option<usize> {
        if !self.hand.iter().any(|p| agenda(p) && left(p) == 3)
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root.iter().any(|p| discount(p) > 0))
        {
            return None;
        }
        let (i, offer) = self.view.offers.iter().enumerate().find(|(_, a)| {
            legal(a)
                && a.kind == "play"
                && a.server.as_deref() == Some("new")
                && self
                    .hand
                    .iter()
                    .any(|p| a.card.as_deref() == Some(&p.uid) && discount(p) > 0)
        })?;
        let bank = self.credits - cost(offer);
        let threshold = printed(offer)?.cost.map(i64::from)? + 2;
        if bank >= threshold {
            return Some(i);
        }
        if self.clicks < 2 {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .find(|(_, a)| {
                let gain = self.cash_gain(a);
                gain >= 3 && bank + gain + self.clicks - 2 >= threshold
            })
            .map(|(j, _)| j)
    }
}
