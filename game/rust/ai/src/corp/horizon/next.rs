//! Compare exposing the next agenda against banking or protecting a
//! central first. Follow identical calendar turns for all alternatives.
use super::*;
use crate::prizes::prize;
use reply::{Piles, Reply};
use trace7_rules::cards::{Event, effects};

#[derive(Clone, Copy)]
struct Cover<'a> {
    name: &'a str,
    card: &'a Seen,
    cost: i64,
}
#[derive(Clone, Copy)]
enum Preparation<'a> {
    Install,
    Income(i64),
    Defend(Cover<'a>),
    Rebuild(Cover<'a>),
}

struct Estimate {
    loss: f64,
    risk: f64,
    win: f64,
}
struct Window<'a> {
    room: &'a Server,
    agenda: &'a Seen,
    piles: Piles,
    points: i64,
    launches: Vec<&'a Seen>,
    rez: i64,
}

impl Window<'_> {
    fn forecast(&self, seat: &Seat<'_>, start: Preparation<'_>) -> Option<Estimate> {
        let target = self.agenda;
        let c = &seat.view.corp;
        let mut clicks = seat.clicks;
        let mut credits = seat.credits;
        let mut cover = None;
        let starts_with_install = match start {
            Preparation::Install => true,
            Preparation::Income(n) => {
                credits += n;
                clicks -= 1;
                false
            }
            Preparation::Defend(layer) => {
                credits -= layer.cost;
                clicks -= 1;
                cover = Some((layer, 0));
                false
            }
            Preparation::Rebuild(_) => true,
        };
        let moves = left(target) - self.launches.len() as i64;
        let advances = (moves - 3).max(0);
        let finish = moves - advances;
        let refund = seat.bank().refund;
        let payout = seat.start_income();
        let cost = self.rez + 1 + 2 * advances - if advances > 0 { refund } else { 0 };
        let bank = credits + clicks;
        let bill = 2 * finish
            - 3
            - if advances == 0 && finish > self.launches.len() as i64 {
                refund
            } else {
                0
            };
        let funded = clicks > advances && bank >= cost && bank - cost + payout >= bill;
        let install = usize::from(!funded && !starts_with_install);
        let score = if funded { 1 } else { 2 };
        let after = bank + payout + 3 * (score as i64 - 1) - cost - bill;
        if (install == 0 && (clicks <= advances || bank < cost)) || after < 0 {
            return None;
        }
        let unprobed = install == 0 && score == 2 && bank - cost + self.rez + payout >= bill;
        let (mut income, mut bonus) = (0, 0);
        for effect in effects(target.id?, Event::Scored) {
            if let Some(n) = effect.credit_gain() {
                income += i64::from(n);
            }
            if let Effect::GainClicks(n) = effect {
                bonus += i64::from(n);
            }
        }
        let spare = (3 - finish).min(after) + bonus;
        let mut cash = [bank, payout + 3, 3];
        cash[install] -= cost;
        cash[score] += income - bill + bonus - 3;
        cash[1] += cash[0];
        cash[2] += cash[1];
        if let Preparation::Rebuild(layer) = start {
            let rebuild = cash
                .iter()
                .enumerate()
                .position(|(i, n)| (i > score || i == score && spare > 0) && *n > layer.cost)?;
            cover = Some((layer, rebuild));
        }

        let mut risk = 0_f64;
        let mut win = 0_f64;
        let mut replies = Vec::with_capacity(3);
        for (turn, n) in cash.into_iter().enumerate() {
            let active = cover.and_then(|(layer, from)| (turn >= from).then_some(layer));
            let money = n - if let Preparation::Rebuild(_) = start {
                active.map_or(0, |l| l.cost + 1)
            } else {
                0
            };
            if install <= turn && turn < score {
                let r = seat.reveal_risk(
                    self.room,
                    Layer::Current,
                    money + self.rez,
                    turn as i64,
                    target,
                );
                let high = risk.max(r);
                risk = high + (1. - high) * risk.min(r) / 2.;
            }
            let mut hand: Vec<usize> = seat
                .hand
                .iter()
                .enumerate()
                .filter(|(_, p)| turn < install || p.uid != target.uid)
                .filter(|(_, p)| !active.is_some_and(|l| l.card.uid == p.uid))
                .filter(|(_, p)| turn < score || self.launches.iter().all(|l| l.uid != p.uid))
                .map(|(i, _)| i)
                .collect();
            hand.extend(self.piles.draws(turn));
            while hand.len() > c.limit.max(0) as usize {
                let Some(i) = hand
                    .iter()
                    .position(|&i| seat.hand.get(i).is_some_and(|p| !agenda(p)))
                else {
                    break;
                };
                hand.remove(i);
            }
            let defense = |name: &str| {
                let extra = active.filter(|l| l.name == name);
                seat.coverage_after(
                    seat.server(name),
                    money + extra.map_or(0, |l| l.cost),
                    extra.map(|l| l.card),
                )
            };
            let hq = defense("hq");
            let rd = defense("rd");
            let attacks = seat.attacks(hand.len(), hq, rd);
            if !hq.stop || !rd.stop {
                let odds = seat.central_risk(money, (turn >= install).then_some(target), turn > 0);
                win = win.max(odds.win);
            }
            replies.push(Reply {
                hand,
                top: turn,
                attacks,
            });
        }
        let delay = (score - 1) as f64 * self.points as f64 * if unprobed { 0.125 } else { 0.25 };
        let disclosed = advances > 0 || score - install > 1 && !unprobed;
        let remote = risk
            * (self.points as usize + prize(target.id?, false)?) as f64
            * if disclosed { 1. } else { 0.65 };
        let loss = self.piles.exposure(&replies).points + c.goal as f64 * win + delay + remote;
        Some(Estimate { loss, risk, win })
    }
}
impl Seat<'_> {
    pub(in crate::corp) fn next_window(&self, selected: usize) -> Option<usize> {
        let c = &self.view.corp;
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || self.own.is_none()
            || self.clicks <= 0
            || c.deck <= 3
            || !c.scored.iter().any(agenda)
            || !self.hand.iter().any(agenda)
            || self.view.servers.iter().flat_map(|s| &s.root).any(agenda)
        {
            return None;
        }
        let best = &self.view.offers[selected];
        if best.kind != OfferKind::Play || printed(best)?.kind != Kind::Agenda {
            return None;
        }
        let room = self.server(best.server.as_deref()?);
        if !remote(room)
            || room.ice.is_empty()
            || room
                .root
                .iter()
                .any(|p| printed(p).is_none_or(|f| f.kind != Kind::Upgrade))
        {
            return None;
        }
        let slot = self
            .hand
            .iter()
            .position(|p| Some(&p.uid) == best.card.as_ref())?;
        let target = &self.hand[slot];
        let points = i64::from(printed(target)?.points?);
        if !regular(target)
            || near_win(c, points)
            || schedule::mandatory_draw(target) > 0
            || tag_score(target)
        {
            return None;
        }
        let mut piles = Piles::known(self, self.memory.knowledge.prefix())?;
        if self.hand.iter().filter(agenda).count() == 1 {
            piles.reserve(slot, points);
        }
        let rez = self.guard(room, i64::MAX / 2).paid;
        if rez
            != room
                .ice
                .iter()
                .chain(&room.root)
                .map(defense::fee)
                .sum::<i64>()
        {
            return None;
        }
        let launches = self
            .hand
            .iter()
            .filter(|p| {
                rules(*p).is_some_and(|d| {
                    d.play
                        .iter()
                        .any(|e| matches!(e, Effect::AdvancePrevious(_)))
                })
            })
            .take(left(target) as usize / 2)
            .collect();
        let window = Window {
            room,
            agenda: target,
            piles,
            points,
            launches,
            rez,
        };
        let first = window.forecast(self, Preparation::Install)?;
        let mut limit = first.loss - 0.2;
        let mut pick = None;
        for (i, a) in self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a))
        {
            let step = if a.kind == OfferKind::Credit {
                Preparation::Income(1)
            } else if a.kind == OfferKind::Play
                && a.server
                    .as_deref()
                    .is_some_and(|n| matches!(n, "hq" | "rd"))
                && printed(a).is_some_and(|p| p.kind == Kind::Ice)
            {
                let Some(card) = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref()) else {
                    continue;
                };
                let cost = cost(a) + defense::fee(card);
                if cost > self.credits || !self.payable_layer(card, 0) {
                    continue;
                }
                Preparation::Defend(Cover {
                    name: a.server.as_deref()?,
                    card,
                    cost,
                })
            } else {
                continue;
            };
            let Some(line) = window.forecast(self, step) else {
                continue;
            };
            if line.loss >= limit
                || line.risk >= 0.99
                || line.win > first.win + 0.05
                || line.risk > first.risk + 0.1
            {
                continue;
            }
            if let Preparation::Defend(layer) = step
                && window
                    .forecast(self, Preparation::Rebuild(layer))
                    .is_some_and(|later| later.loss <= line.loss + 0.2)
            {
                continue;
            }
            limit = line.loss;
            pick = Some(i);
        }
        pick
    }
}
