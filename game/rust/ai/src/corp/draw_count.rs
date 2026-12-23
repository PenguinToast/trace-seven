//! Price optional draws against hand density and the next mandatory draw.
//! A registered, accounted pool supplies counts only, never deck order.
use super::*;
impl Seat<'_> {
    pub(super) fn draw_count(&self, a: &Offer) -> Option<i64> {
        if a.pick_purpose != Some("draw") {
            return None;
        }
        let amount = a.amount?;
        let v = self.view;
        let c = &v.corp;
        let max = v.offers.iter().filter_map(|q| q.amount).max()?;
        let safe = (c.deck - 1).min(max).max(0);
        let score = |n: i64| Some(100 - (amount - n.clamp(0, safe)).abs());
        let room = c.limit - c.hand_size as i64;
        let pool = self.remaining_corp_deck();
        let bonus = v.focus.as_ref().and_then(rules).and_then(|d| {
            d.ai.iter().find_map(|h| match *h {
                Hint::DrawForAgenda(n) => Some(i64::from(n)),
                _ => None,
            })
        });
        if let Some(limit) = bonus {
            let eligible = |id: PrintId| {
                id.card()
                    .points
                    .map(i64::from)
                    .filter(|&n| n > 0 && n <= limit)
            };
            if let Some(n) = self.hand.iter().filter_map(|p| eligible(p.id?)).max() {
                return score(if c.points + n >= c.goal { 0 } else { room + 1 });
            }
            if pool
                .as_ref()
                .is_some_and(|list| list.keys().any(|&p| eligible(p).is_some()))
            {
                return score(if c.points + limit >= c.goal {
                    safe
                } else {
                    room + 1
                });
            }
        }
        let live = v.run.as_ref().is_some_and(|r| r.server == "hq");
        let pressure = || {
            let extra = |name: &str| {
                self.memory
                    .knowledge
                    .expected_extra_accesses(v, self.opponent, name)
            };
            self.installed_accesses("hq") > 1. || extra("hq") > extra("rd")
        };
        if let Some(pool) = pool
            && (live || room <= 1 && pressure())
        {
            let agendas = pool
                .iter()
                .filter(|(id, _)| id.card().kind == Kind::Agenda)
                .map(|(_, n)| i64::from(*n))
                .sum::<i64>();
            let held = self.hand.iter().filter(|c| agenda(*c)).count() as i64;
            let change = agendas * (c.hand_size as i64).max(1) - held * c.deck;
            if change > 0 {
                return score(0);
            }
            if change < 0 && live {
                return score(safe);
            }
        }
        score(room)
    }
}
