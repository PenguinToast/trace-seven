//! A decisive agenda can wait in a safe HQ while the Corp pays for a
//! protected server. Budget the full rez once, even if a probe forces it
//! before the scoring turn.
use super::*;
use trace7_rules::cards::rez::Cost;

fn forfeit(p: &Seen) -> bool {
    !p.rezzed
        && rules(p)
            .and_then(|d| d.rez_cost)
            .is_some_and(Cost::requires_forfeit)
}

impl Seat<'_> {
    fn finish_turn(&self, start: Start<'_>, target: &Seen) -> Option<i64> {
        if start.first.is_some_and(|f| f.uid != target.uid) || start.layer.is_some_and(forfeit) {
            return None;
        }
        let change = start.layer.map_or(Layer::Current, Layer::Outside);
        let room = start.room;
        let guard = self.coverage_with(room, i64::MAX / 2, change);
        let total = room
            .ice
            .iter()
            .chain(&room.root)
            .chain(start.layer)
            .map(defense::fee)
            .sum::<i64>();
        // Selective rezzes and consumable defenses need a tactical decision.
        if guard.paid != total {
            return None;
        }

        let bank = start.bank;
        let launches = self.delayed_advances().min(left(target) / 2);
        let moves = left(target) - launches;
        let early = (moves - 3).max(0);
        let finish = moves - early;
        let cost = total + 1 + 2 * early - if early > 0 { bank.refund } else { 0 };
        let later = 2 * finish
            - 3
            - if early == 0 && finish > launches {
                bank.refund
            } else {
                0
            };
        let available = bank.credits + bank.clicks;
        let payout = self.start_income();
        let funded = bank.clicks > early && available >= cost && available - cost + payout >= later;
        // A winning target may face only one remote contest. Delay the
        // install when a forced full rez would take that score away.
        if !funded && start.first.is_some() || funded && early > 0 && available - early <= 1 {
            return None;
        }
        let wait = !funded;
        let turn = if funded { 1 } else { 2 };
        if bank.deck < turn
            || !wait && (bank.clicks <= early || available < cost)
            || available + payout + (turn - 1) * 3 < cost + later
        {
            return None;
        }
        if wait && !self.guard(self.server("hq"), available).stop {
            return None;
        }
        if self.reveal_risk(room, change, total, i64::from(wait), target) > 0. {
            return None;
        }
        let after = available + if wait { payout + 3 } else { 0 } - cost;
        if self.central_risk(after, Some(target), wait).win > 0. {
            return None;
        }
        Some(turn)
    }

    #[cfg(test)]
    pub(in crate::corp) fn secure_finish(&self) -> Option<usize> {
        self.finish_horizon().map(|(i, _)| i)
    }

    pub(in crate::corp) fn finish_horizon(&self) -> Option<(usize, i64)> {
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || self.own.is_none()
            || self.view.corp.deck == 0
            || self.clicks < 1
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root.iter().any(agenda) || s.ice.iter().any(forfeit))
        {
            return None;
        }
        let targets: Vec<_> = self
            .hand
            .iter()
            .filter(|p| {
                regular(p)
                    && printed(*p)
                        .and_then(|f| f.points)
                        .is_some_and(|n| near_win(&self.view.corp, i64::from(n)))
            })
            .collect();
        if targets.is_empty() {
            return None;
        }
        let mut starts = Vec::new();
        for (index, action) in self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a))
        {
            let mut rank = None;
            for start in self.starts(index) {
                if start
                    .first
                    .is_none_or(|p| targets.iter().any(|t| p.uid == t.uid))
                {
                    starts.push((start, *rank.get_or_insert_with(|| self.rank(action))));
                }
            }
        }
        starts.sort_by_key(|(s, rank)| std::cmp::Reverse((s.first.is_some(), *rank)));
        let mut staged = None;
        for (start, _) in starts.into_iter().take(12) {
            for target in &targets {
                match self.finish_turn(start, target) {
                    Some(1) => return Some((start.index, 1)),
                    Some(turn) => {
                        staged.get_or_insert((start.index, turn));
                    }
                    None => (),
                }
            }
        }
        staged
    }
}
