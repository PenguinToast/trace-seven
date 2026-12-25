//! Fold one guarded room's ordinary scoring windows until the actual
//! goal or deck deadline. Hidden draws, additional acceleration and
//! new Runner answers are unknown. Use a finish only to settle a tie
//! in immediate points and projected replies.
use super::*;
use crate::plans::{Position, chain};

fn reusable(ice: &Seen) -> bool {
    let Some(id) = ice.id else { return false };
    let Some(d) = definition(id) else {
        return false;
    };
    d.ice.is_some_and(|i| i.lose_rows.is_none())
        && !ice.forecast_rows(None).iter().any(|r| r.effect.self_trash)
        && !d.triggers.iter().any(|trigger| {
            trace7_rules::cards::effects(id, trigger.on)
                .any(|e| matches!(e, Effect::DerezSelf | Effect::TrashSelf))
        })
}

impl Seat<'_> {
    pub(super) fn compare_score_finishes(&self, lines: &mut [(Line<'_>, Award, schedule::Bank)]) {
        let (leader, base, _) = &lines[0];
        let price = |a: Award| a.position(0).value().immediate(0.);
        let comparable = |(l, a, _): &(Line<'_>, Award, schedule::Bank)| {
            l.quality.0 == leader.quality.0 && price(*a) == price(*base)
        };
        if !lines[1..].iter().any(comparable)
            || self.view.corp.deck < 1
            || self.view.runner.tagged()
                && self
                    .rig()
                    .any(|p| !p.suppressed && rules(p).is_some_and(Self::tagged_mill))
        {
            return;
        }
        let hand: Vec<_> = self
            .hand
            .iter()
            .filter(|p| !p.cannot_score && schedule::regular(p))
            .filter_map(|p| Some((p, i64::from(printed(p)?.points?))))
            .filter(|&(_, points)| points > 0)
            .take(7)
            .collect();
        let goal = self.view.corp.goal;
        if self.view.corp.points + leader.quality.0 + hand.iter().map(|x| x.1).sum::<i64>() < goal {
            return;
        }

        // Do not reuse a spend-once stop, a vanishing row, or a tax
        // affordable after more clicks. Quote each room once, including
        // known deployable breakers. Every subsequent window must fit
        // the same room. Ignore unknown future installs and discounts.
        let rooms: Vec<_> = self
            .view
            .servers
            .iter()
            .filter(|s| remote(s) && !s.ice.is_empty())
            .filter(|s| s.ice.iter().all(reusable) && s.ice.iter().any(defense::stop))
            .filter(|s| {
                hand.iter().all(|(p, _)| {
                    self.view.offers.iter().any(|a| {
                        a.kind == "play"
                            && legal(a)
                            && a.card.as_ref() == Some(&p.uid)
                            && a.server.as_deref() == Some(s.id.as_str())
                            && cost(a) == 0
                            && a.click_cost <= 1
                    })
                })
            })
            .filter_map(|s| {
                let reserve = s.ice.iter().map(defense::fee).sum();
                let wall = self.coverage_after(s, reserve, None);
                wall.stop.then_some((s, wall.paid))
            })
            .collect();
        if rooms.is_empty() {
            return;
        }
        let mut best = None;
        for (index, (line, _, bank)) in lines.iter().enumerate().filter(|(_, l)| comparable(l)) {
            let bank = *bank;
            let cards: Vec<_> = hand
                .iter()
                .filter(|(p, _)| p.uid != line.target)
                .take(6)
                .copied()
                .collect();
            if cards.len() > line.hq.unwrap_or_default()
                || cards.len() as i64 > self.view.corp.limit
            {
                continue;
            }
            let prizes: Vec<_> = cards.iter().map(|x| x.1).collect();
            let Some(rez) = rooms
                .iter()
                .filter(|(s, _)| install::vacant(s) || s.root.iter().any(|p| p.uid == line.target))
                .map(|x| x.1)
                .min()
            else {
                continue;
            };
            let position = |b: schedule::Bank, turn| Position {
                cash: b.credits,
                clicks: b.clicks,
                points: b.points,
                turn,
                state: b.deck,
            };
            let finish = chain(position(bank, 0), goal, &prizes, |at, taken, i| {
                let from = schedule::Bank {
                    credits: at.cash,
                    clicks: at.clicks,
                    deck: at.state,
                    points: at.points,
                    ..bank
                };
                let (paid, window) = from.window(
                    cards[i].0,
                    if taken == 0 { rez } else { 0 },
                    at.turn as i64,
                    bank.deck,
                )?;
                Some(position(paid, window.score as usize))
            });
            if let Some(f) = finish
                && best.is_none_or(|(_, old)| f > old)
            {
                best = Some((index, f));
            }
        }
        if let Some((index, finish)) = best {
            // Hold the budget tiebreak constant inside this equal-risk
            // group. Never change its utility relative to other plans,
            // or promote a conditional finish to a verified win.
            lines[index].1 = lines[index].1.position(leader.quality.1).follow(finish);
            lines[..=index].rotate_right(1);
        }
    }
}
