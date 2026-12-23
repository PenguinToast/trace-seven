//! Finance a concrete goal with the actions currently offered. Project
//! only amounts and remaining balances. Draws supply grip, never new plays.
use super::*;

#[derive(Clone, Copy)]
enum Supply {
    Credit,
    Draw,
    Event(Income),
    Reset(i64),
    Package { copies: i64, event: Income },
    Ability(Income),
    Withdrawal(i64),
    ClickGain(i64),
}

pub(in crate::runner) struct Source {
    pub action: usize,
    effect: Supply,
    cost: i64,
    clicks: i64,
}

#[derive(Clone)]
pub(in crate::runner) struct Bank {
    pub credits: i64,
    pub clicks: i64,
    pub grip: i64,
    pub remaining: Vec<i64>,
    pub(super) drawn: i64,
    basic: usize,
}

impl Bank {
    fn ready(&self, target: Spend) -> bool {
        self.credits >= target.credits && self.clicks >= target.clicks && self.grip >= target.cards
    }
    pub(in crate::runner) fn pay(
        &mut self,
        seat: &Seat<'_>,
        source: &Source,
        slot: usize,
    ) -> Option<()> {
        let left = &mut self.remaining[slot];
        let (clicks, cost) = match source.effect {
            Supply::Package { copies, event } if *left <= copies => (event.clicks, event.cost),
            _ => (source.clicks, source.cost),
        };
        if *left == 0 || self.clicks < clicks || self.credits < cost {
            return None;
        }
        self.clicks -= clicks;
        self.credits -= cost;
        let mut draw = 0;
        let mut used = 1;
        match source.effect {
            Supply::Credit => self.credits += 1,
            Supply::Draw => {
                self.credits += seat
                    .view
                    .runner
                    .basic_draw_rewards
                    .get(self.basic)
                    .copied()
                    .unwrap_or_default();
                draw =
                    seat.basic_cards(self.basic as i64 + 1) - seat.basic_cards(self.basic as i64);
                self.basic += 1;
            }
            Supply::Reset(amount) => {
                self.credits = amount;
                self.grip -= 1;
            }
            Supply::Package { copies, event } => {
                // The first action creates a known set of plays. Each is
                // optional and uses the generated card's printed terms.
                if *left > copies {
                    self.grip += copies - 1;
                } else {
                    self.credits += event.credits;
                    draw = event.draw;
                    self.grip -= 1;
                }
            }
            Supply::Event(income) | Supply::Ability(income) => {
                self.credits += income.credits;
                self.grip -= i64::from(matches!(source.effect, Supply::Event(_)));
                draw = income.draw;
            }
            Supply::ClickGain(clicks) => self.clicks += clicks,
            Supply::Withdrawal(amount) => {
                used = (*left).min(amount);
                self.credits += used;
            }
        }
        let drawn = draw.min(seat.view.runner.deck - self.drawn);
        self.grip += drawn;
        self.drawn += drawn;
        *left -= used;
        Some(())
    }
}

impl Seat<'_> {
    fn supply(&self, a: &Offer) -> Option<(Supply, i64)> {
        if a.early_answer || a.secondary || a.play_warning {
            return None;
        }
        match a.kind {
            "credit" => return Some((Supply::Credit, i64::MAX)),
            "draw" => return Some((Supply::Draw, i64::MAX)),
            "play" => {
                use trace7_rules::cards::economy::Income as Instruction;
                let d = rules(a)?;
                let mut steps = d.play_income();
                if let (Some(step), None) = (steps.next(), steps.next()) {
                    match step {
                        Instruction::ResetPool {
                            side: trace7_rules::Side::Runner,
                            credits,
                        } => return Some((Supply::Reset(i64::from(credits)), 1)),
                        Instruction::CreateEvents { print, copies } => {
                            let event = Income::from_print(trace7_rules::id(print).ok()?, None)?;
                            let copies = i64::from(copies);
                            return Some((Supply::Package { copies, event }, 1 + copies));
                        }
                        _ => {}
                    }
                }
                return Some((Supply::Event(Income::from_offer(a)?), 1));
            }
            "ability" => {}
            _ => return None,
        }
        let source = self
            .rig()
            .find(|p| Some(&p.uid) == a.card.as_ref() && !p.suppressed)?;
        let mut abilities = rules(source)?.abilities.iter().filter(|ability| {
            ability.mode.and_then(|m| m.id) == a.ability_mode
                && ability.mode.and_then(|m| m.order) == a.ability_order
        });
        let ability = abilities.next()?;
        if abilities.next().is_some() {
            return None;
        }
        let uses = if ability.once { 1 } else { i64::MAX };
        if let Some(income) = self.paid_draw(a) {
            return Some((Supply::Ability(income), uses));
        }
        let balance = source.counters.credit;
        match (ability.cost, ability.effects()) {
            (Cost::ClickAndTrash(_), [Effect::GainClicks(n)]) => {
                Some((Supply::ClickGain(i64::from(*n)), 1))
            }
            (Cost::Click(_), [Effect::TakeAll]) => Some((Supply::Withdrawal(balance), balance)),
            (Cost::Click(_), [Effect::Take(n)]) => {
                let amount = i64::from(*n);
                Some((
                    Supply::Withdrawal(amount),
                    balance.min(uses.saturating_mul(amount)),
                ))
            }
            _ => None,
        }
    }

    pub(in crate::runner) fn setup_actions(&self) -> (Vec<Source>, Bank) {
        let mut bank = Bank {
            credits: self.credits,
            clicks: self.clicks,
            grip: self.hand.len() as i64,
            remaining: vec![],
            drawn: 0,
            basic: 0,
        };
        let sources = self
            .view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(action, a)| {
                let (effect, remaining) = self.supply(a)?;
                bank.remaining.push(remaining);
                Some(Source {
                    action,
                    effect,
                    cost: cost(a),
                    clicks: a.click_cost.max(1),
                })
            })
            .collect();
        (sources, bank)
    }

    /// Search only when a concrete line falls short. Stop at the
    /// shortest funding prefix and commit its first authorized action.
    pub(in crate::runner) fn earn(&self, target: Spend) -> Option<(i64, usize)> {
        let (sources, opening) = self.setup_actions();
        if opening.ready(target) {
            return None;
        }
        let mut states = vec![(opening, None)];
        let mut visits = 0;
        for _ in 0..4 {
            let mut next = Vec::new();
            for (state, first) in states {
                for (slot, source) in sources.iter().enumerate() {
                    if state.remaining[slot] <= 0 {
                        continue;
                    }
                    match source.effect {
                        Supply::Draw if state.grip >= target.cards && state.basic >= 2 => continue,
                        Supply::Credit | Supply::Withdrawal(_)
                            if state.credits >= target.credits =>
                        {
                            continue;
                        }
                        _ => {}
                    }
                    let mut bank = state.clone();
                    if bank.pay(self, source, slot).is_none() {
                        continue;
                    }
                    let action = first.unwrap_or(source.action);
                    if bank.ready(target) {
                        return Some((self.clicks - bank.clicks + target.clicks, action));
                    }
                    visits += 1;
                    if visits > 256 {
                        return None;
                    }
                    if bank.clicks > 0 {
                        next.push((bank, Some(action)));
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            states = next;
        }
        None
    }
}
