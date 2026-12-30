//! Search short concrete lines to contest a likely score. A draw buys
//! damage cover only. Re-evaluate the actual hand before the next click.
use super::*;

#[derive(Clone, Copy, Default)]
struct Line<'a> {
    setup: Step<'a>,
    first: Option<usize>,
    next: usize,
    draws: i64,
    payout: bool,
}

impl<'a> Line<'a> {
    fn extend(mut self, seat: &Seat<'_>, i: usize, step: Step<'a>) -> Option<Self> {
        let action = &seat.view.offers[i];
        if cost(action) > seat.credits + self.setup.income {
            return None;
        }
        self.first.get_or_insert(i);
        if step.draw > 0 {
            self.draws += 1;
            let n = seat.basic_cards(self.draws);
            if n == self.setup.draw {
                return None;
            }
            self.setup.draw = n;
        }
        if step.install.is_some() && self.setup.install.is_some()
            || step.used.is_some() && self.setup.used.is_some()
        {
            return None;
        }
        self.setup.install = step.install.or(self.setup.install);
        self.setup.used = step.used.or(self.setup.used);
        if action.kind == OfferKind::Ability {
            if self.payout {
                return None;
            }
            self.payout = true;
            self.setup.drains_source = step.drains_source;
        }
        self.setup.income += step.income;
        Some(self)
    }

    fn cost(&self, clicks: i64) -> i64 {
        let spent = i64::from(self.setup.used.is_some()) + i64::from(self.setup.drains_source);
        100 * clicks + 50 * spent
    }
}

impl Seat<'_> {
    pub(super) fn discover_remote(
        &self,
        sites: &[(&Server, i64)],
        floor: i64,
    ) -> Option<(usize, i64)> {
        if sites.is_empty() {
            return None;
        }
        // At most one held cash event, one active payout and one tool.
        // Their prices are live offers. Income and basic draws commute
        // before the install, so price each combination only once.
        let mut moves: Vec<_> = self
            .view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| Some((i, self.step(a)?)))
            .collect();
        moves.sort_by_key(|&(i, step)| match self.view.offers[i].kind {
            OfferKind::Play if step.used.is_some() => 0,
            OfferKind::Credit => 1,
            OfferKind::Draw => 2,
            OfferKind::Ability => 3,
            _ => 4,
        });
        let mut frontier = vec![Line::default()];
        let mut winner = None;
        let mut best = floor;
        let mut estimates = 128;
        let basic = |i: usize| {
            matches!(
                self.view.offers[i].kind,
                OfferKind::Credit | OfferKind::Draw
            )
        };
        for clicks in 1..=3.min(self.clicks - 1) {
            let mut next = Vec::new();
            for before in frontier {
                for (j, &(i, step)) in moves.iter().enumerate().skip(before.next) {
                    let Some(mut line) = before.extend(self, i, step) else {
                        continue;
                    };
                    line.next = j + usize::from(!basic(i));
                    // One setup action, or a second basic click, has
                    // already been quoted with a lower opportunity cost.
                    if clicks == 1 || clicks == 2 && (basic(i) || before.first.is_some_and(basic)) {
                        next.push(line);
                        continue;
                    }
                    let mut goal = false;
                    for &(site, price) in sites {
                        if estimates == 0 {
                            return winner;
                        }
                        estimates -= 1;
                        let value = self.prepared_route(site, price, clicks + 1, line.setup)
                            - line.cost(clicks);
                        goal |= value > floor;
                        if value > best {
                            best = value;
                            winner = line.first.map(|i| (i, value));
                        }
                    }
                    if !goal {
                        next.push(line);
                    }
                }
            }
            frontier = next;
        }
        winner
    }
}
