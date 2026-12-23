//! A card left in R&D can fund another scoring turn. Reserve forced
//! draws until a score wins before its own triggers resolve.
use super::*;

impl Seat<'_> {
    pub(crate) fn spends_last_turns(&self, draws: i64) -> bool {
        let c = &self.view.corp;
        let need = c.goal - c.points;
        if self.opponent.is_none() || c.deck >= need + draws + 3 {
            return false;
        }
        let mut forced = 0;
        let mut largest = 0;
        for p in self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| agenda(*p))
        {
            let value = i64::from(printed(p).and_then(|f| f.points).unwrap_or_default());
            largest = largest.max(value);
            if need > value {
                forced = forced.max(schedule::mandatory_draw(p));
            }
        }
        for p in self.hand.iter().filter(|p| agenda(*p)) {
            largest = largest.max(i64::from(
                printed(p).and_then(|f| f.points).unwrap_or_default(),
            ));
        }
        let turns = if largest > 0 {
            (need + largest - 1) / largest
        } else {
            1
        };
        c.deck - draws < forced + turns
    }

    /// A quoted free play still performs the operation's full draw.
    pub(super) fn operation_draw(&self, a: &Offer) -> Option<i64> {
        let name = a.id?.name();
        let c = &self.view.corp;
        let (priority, draws) = match name {
            "top_down_solutions" | "corporate_hospitality" | "sudden_commandment" => (93, 2),
            "mindscaping" if self.view.runner.effective_tags() > 0 => return Some(90),
            "sprint" | "mindscaping" => (90, 1),
            _ => {
                let (credits, draw) = rules(a)?.ai.iter().find_map(|h| match h {
                    Hint::Refill {
                        credits,
                        draw: n @ 1..,
                        lose_click: false,
                    } => Some((i64::from(*credits), i64::from(*n))),
                    _ => None,
                })?;
                if c.deck <= draw || self.spends_last_turns(draw) {
                    return Some(0);
                }
                let room = self.hand.len() as i64 <= c.limit;
                if credits == 0 {
                    return Some(if room { 60 } else { 0 });
                }
                // An operation that refills HQ is worth one more credit of
                // tempo only when the drawn card can usefully replace it.
                let net = credits - i64::from(printed(a)?.cost.unwrap_or(0)) + i64::from(room);
                return Some(self.net_income_priority(net));
            }
        };
        let peak = match name {
            "sprint" => 3,
            "mindscaping" => 2,
            _ => draws,
        };
        Some(
            if self.opponent.is_some() && (c.deck < peak || self.spends_last_turns(draws)) {
                0
            } else {
                priority
            },
        )
    }

    pub(crate) fn draw_reserve(&self, a: &Offer) -> Option<i64> {
        match a.kind {
            "play" => self.operation_draw(a),
            "ability"
                if a.id?.name() == "next_big_thing"
                    && self.opponent.is_some()
                    && self.view.corp.deck >= 4 =>
            {
                if self.hand.iter().filter(agenda).count() >= 2
                    || self.hq_risk(None, self.installed_accesses("hq") as usize).1 >= 0.25
                {
                    return Some(100);
                }
                (self.hand.len() as i64 + 2 <= self.view.corp.limit).then_some(80)
            }
            "ability" if a.id?.name() == "humanoid_resources" => {
                Some(if self.view.corp.deck <= 3 || self.spends_last_turns(3) {
                    0
                } else if self.level == ARCHITECT
                    && self.view.corp.deck > 5
                    && !self.view.servers.iter().any(|s| s.root.iter().any(agenda))
                {
                    180
                } else {
                    82
                })
            }
            "score" if self.opponent.is_some() => {
                let card = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                let wins = near_win(&self.view.corp, i64::from(printed(card)?.points?));
                (!wins && schedule::mandatory_draw(card) > self.view.corp.deck).then_some(-1)
            }
            _ => None,
        }
    }

    pub(super) fn last_window(&self, id: PrintId) -> bool {
        let c = &self.view.corp;
        let need = c.goal - c.points;
        if self.opponent.is_none() || c.deck <= 2 || c.deck > need * 2 {
            return false;
        }
        let Some(target) = self.hand.iter().find(|p| p.id == Some(id)) else {
            return false;
        };
        if schedule::mandatory_draw(target) > 0 {
            return false;
        }
        let value = i64::from(id.card().points.unwrap_or_default());
        let mut prizes: Vec<_> = self
            .hand
            .iter()
            .filter(|p| agenda(*p))
            .filter_map(|p| Some(i64::from(printed(p)?.points?)))
            .collect();
        prizes.sort_unstable_by(|a, b| b.cmp(a));
        let mut total = 0;
        for (i, points) in prizes.into_iter().enumerate() {
            total += points;
            if total >= need {
                return c.deck <= 2 * (i as i64 + 1) && total - points + value >= need;
            }
        }
        false
    }
}
