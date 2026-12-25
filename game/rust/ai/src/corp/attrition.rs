//! Skirmish plans that price the whole damage or denial sequence. Only
//! offered actions can be chosen. The next decision reprices from scratch.
mod selection;
use super::*;
use crate::plans::Value;
use trace7_rules::cards::behavior::Damage;

fn neutral(i: usize) -> (usize, Value) {
    (i, Value::new(0.))
}

/// Recurring damage that requires a bare root. Keep disposable advanced
/// damage assets on their own release and payment plan.
pub(super) fn open_net(d: &Definition) -> Option<i64> {
    use trace7_rules::cards::{
        Event,
        combat::{Facts, Impact},
    };
    let amount = d.root_start_damage(0, true)?;
    (amount > 0
        && d.root_start_damage(0, false).is_none()
        && matches!(
            d.impact(Effect::Resolve(Event::TurnStarted), Facts::default()),
            Some(Impact::Damage(Damage::Net, _))
        ))
    .then_some(amount)
}

#[derive(Clone, Copy)]
struct Attack {
    first: usize,
    clicks: i64,
    price: i64,
    damage: i64,
}

fn finish(
    hits: &[Attack],
    grip: i64,
    clicks: i64,
    cash: i64,
    credit: Option<usize>,
    first: Option<usize>,
) -> Option<usize> {
    if clicks < 0 || cash + if credit.is_some() { clicks } else { 0 } < 0 {
        return None;
    }
    if grip < 0 {
        return if cash < 0 { credit } else { first };
    }
    if clicks == 0 {
        return None;
    }
    hits.iter().enumerate().find_map(|(i, h)| {
        finish(
            &hits[i + 1..],
            grip - h.damage,
            clicks - h.clicks,
            cash - h.price,
            credit,
            first.or(Some(h.first)),
        )
    })
}

impl Seat<'_> {
    pub(super) fn plays_attrition(&self) -> bool {
        self.practice && self.shared_policy() && self.view.heist.is_none()
    }

    pub(super) fn attrition_plan(&self) -> Option<(usize, Value)> {
        let v = self.view;
        if !self.plays_attrition() {
            return None;
        }
        let turn = v.phase == "action" && v.active.is_corp() && v.run.is_none();
        if turn && let Some(i) = self.net_finish() {
            return Some((i, Value::new(0.).win(true)));
        }
        if !turn {
            return (v.phase == "choice")
                .then(|| self.select_damage().or_else(|| self.heap_exclusion()))
                .flatten();
        }
        [
            self.select_damage(),
            self.heap_exclusion(),
            self.protected_mill(),
            self.develop_open_hit(),
        ]
        .into_iter()
        .flatten()
        .max_by_key(|&(i, value)| (value, std::cmp::Reverse(i)))
    }

    fn develop_open_hit(&self) -> Option<(usize, Value)> {
        let v = self.view;
        let (asset, amount) = v.offers.iter().enumerate().find_map(|(i, a)| {
            if a.kind != "play" || !legal(a) || a.id?.card().kind != Kind::Asset {
                return None;
            }
            let amount = open_net(rules(a)?)?;
            let s = self.server(a.server.as_deref()?);
            let after = self.credits - cost(a) - i64::from(a.id?.card().cost?);
            (s.ice.is_empty()
                && s.root.is_empty()
                && after >= 0
                && !self.breaks_reserve(after, None))
            .then_some((i, amount))
        })?;
        if !self.compare_corp_plans() && self.fast_score().is_some_and(|s| s.wins) {
            return None;
        }
        // Charge the public guard once across simultaneous start hits.
        // Two starts if ignored, otherwise a run and trash fee.
        let lost = self.extra_open_hit(amount);
        let mill = self.stack_loss_on_net() && v.runner.deck > 0;
        let ignored = lost as f64 * if mill { 2.25 } else { 2. };
        let a = &v.offers[asset];
        let room = self.server(a.server.as_deref()?);
        let clear = self
            .projected_trash_price(a.id?, Some(room))
            .map_or(ignored, |fee| 1. + (fee - v.corp.bad_pub).max(0) as f64);
        (lost > 0).then_some((asset, Value::new(0.4 * ignored.min(clear))))
    }

    pub(super) fn extra_open_hit(&self, amount: i64) -> i64 {
        let active = self
            .view
            .servers
            .iter()
            .filter(|s| s.ice.is_empty())
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(|p| open_net(rules(p)?))
            .sum::<i64>();
        let loss = |n| (n - self.net_guard(n)).max(0);
        (loss(active + amount) - loss(active)).clamp(0, amount)
    }

    /// A free shuffle can preserve an Archives hazard or replenish an
    /// engine. Only charge the trap's trigger cost on the pile it covers.
    pub(super) fn recycle_pressure(&self, id: PrintId) -> Option<i64> {
        if !self.plays_attrition() {
            return None;
        }
        let d = definition(id)?;
        if d.access_damage(AccessSite::Archives, self.credits, 0) > 0 {
            // In an empty R&D even this card buys a mandatory draw.
            return Some(if self.view.corp.deck == 0 { 100 } else { 0 });
        }
        let ready = self.credits >= i64::from(id.card().cost.unwrap_or_default());
        if ready
            && (open_net(d).is_some_and(|hit| self.extra_open_hit(hit) > 0)
                || Self::observer_trash_hit(id, true) > 0
                || self.draw_denial(d))
        {
            return Some(150);
        }
        (d.access_damage(AccessSite::Rd, self.credits, 0) > 0
            || ready && single_net_hit(d) && self.net_guard(1) == 0)
            .then_some(110)
    }

    /// Small shots normally wait for a lethal sequence. Spend one
    /// during its legal window if it also mills, or the next turn's
    /// stack and draw allowance cannot replace both this and recurring
    /// damage. Use the Runner's public prevention and pressure quotes.
    pub(super) fn net_pressure(&self, a: &Offer) -> i64 {
        let r = &self.view.runner;
        if self.net_guard(1) > 0 || self.breaks_reserve(self.credits - cost(a), None) {
            return 0;
        }
        let replacement = r.deck.min(r.draw_limit.map_or(r.deck, |n| n as i64));
        if replacement <= self.start_damage() {
            return 80;
        }
        if !self.stack_loss_on_net() {
            return 0;
        }
        // Let the lethal planner pool a hand of shots if a fresh turn's
        // clicks or bank may convert them into a flatline.
        let shots = self
            .hand
            .iter()
            .filter(|p| rules(*p).is_some_and(single_net_hit))
            .count();
        if shots > 1 && shots > r.hand_size as usize {
            return 0;
        }
        // Productive assets and strong income come first. A real attack
        // is preferable to repeatedly banking basic credits.
        70
    }

    /// A lost click can prevent a refill or an attack. Keep the bank
    /// needed to defend a scoring lane and prefer developing a lasting
    /// defense to trading clicks without pressure.
    pub(super) fn click_denial(&self, a: &Offer, n: u8) -> i64 {
        let cash = self.credits - cost(a);
        if n == 0 || self.breaks_reserve(cash, None) {
            return 0;
        }
        let r = &self.view.runner;
        let hit = self.start_damage();
        let recovery = hit > 0 && r.deck > 0 && r.hand_size as i64 <= hit + 1;
        let contested = self.view.servers.iter().any(|s| {
            let goal = match s.id.as_str() {
                "hq" => self.hand.iter().any(agenda),
                "rd" => self.installed_accesses("rd") > 1.,
                _ => s.root.iter().any(agenda),
            };
            goal && {
                let guard = self.guard(s, cash);
                !guard.stop && guard.tax <= (r.credits + 3) as f64
            }
        });
        let priority = if recovery || contested { 70 } else { 40 };
        (priority * i64::from(n) - 10 * cost(a)).max(0)
    }

    fn protected_mill(&self) -> Option<(usize, Value)> {
        let v = self.view;
        let active = || self.rig().filter(|p| !p.suppressed).filter_map(rules);
        let copies = active().filter(|d| Self::tagged_mill(d)).count() as i64;
        if copies == 0
            || !self.compare_corp_plans() && v.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return None;
        }
        let trash = |matches: fn(&Definition) -> bool| {
            v.offers
                .iter()
                .position(|a| a.kind == "trash-resource" && rules(a).is_some_and(matches))
        };
        let tag_source = |d: &Definition| d.modifiers.contains(&Modifier::AlwaysTagged);
        let disable =
            (copies > 1 && v.runner.tags == 0 && active().filter(|d| tag_source(d)).count() == 1)
                .then(|| trash(tag_source))
                .flatten()
                .filter(|&i| v.offers[i].trash_from_hq == 0);
        let mut first = disable.or_else(|| trash(Self::tagged_mill))?;
        let targets = if disable.is_some() { 1 } else { copies };
        let shields = active()
            .filter(|d| d.modifiers.contains(&Modifier::ProtectOtherResources))
            .count() as i64;
        let hits = targets + shields;
        let required = hits * cost(&v.offers[first]);
        let mut enough = self.clicks >= hits && self.credits >= required;
        if self.clicks > hits
            && self.credits < required
            && let Some((i, _)) = v
                .offers
                .iter()
                .enumerate()
                .map(|(i, a)| (i, self.cash_gain(a)))
                .filter(|(_, gain)| self.credits + gain >= required)
                .max_by_key(|(_, gain)| *gain)
        {
            first = i;
            enough = true;
        }
        // Price three activations followed by a breach, or four
        // activations to deny the Corp its mandatory next draw.
        let size = v.corp.deck.max(0) as usize;
        let remaining =
            (v.runner.goal - v.runner.points - self.archive_points(None)).max(1) as usize;
        let prizes = self.sample_rd(0, 3, remaining, |id| crate::prizes::prize(id, true));
        let stakes = prizes.map_or(0.4 * size.min(3) as f64, |r| {
            r.points + r.win * v.runner.goal as f64
        });
        let clock = 4. / size.max(1) as f64;
        let archives = self.guard(self.server("archives"), self.credits);
        let exposure = if archives.stop || archives.tax > v.runner.credits as f64 {
            stakes * 0.5 // delayed until the Runner clears the defense
        } else {
            stakes
        };
        let prevented = if (1..=4).contains(&size) {
            v.runner.goal as f64
        } else {
            exposure + clock
        };
        Some((
            first,
            Value::new(if enough {
                prevented
            } else {
                prevented.min(0.4)
            }),
        ))
    }

    fn staged_attacks(&self) -> impl Iterator<Item = Attack> + '_ {
        let menu = &self.view.offers;
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| !p.suppressed)
            .filter_map(|card| {
                rules(card)?.abilities.iter().find_map(|text| {
                    let hit = crate::tactics::Charged::hit(text, card.counters.advancement)?;
                    let option = |kind| {
                        menu.iter().position(|a| {
                            a.kind == kind
                                && legal(a)
                                && a.card.as_ref() == Some(&card.uid)
                                && (kind != "ability" || a.ability_id == Some(text.id))
                        })
                    };
                    let flip = if card.rezzed {
                        None
                    } else {
                        Some(option("rez")?)
                    };
                    let first = if hit.advances > 0 {
                        option("advance")?
                    } else {
                        flip.or_else(|| option("ability"))?
                    };
                    Some(Attack {
                        first,
                        price: hit.advances * cost(&menu[first])
                            + flip.map_or(0, |r| menu[r].rez_pool_cost()),
                        damage: hit.damage,
                        clicks: hit.clicks,
                    })
                })
            })
    }

    pub(super) fn develop_net(&self) -> Option<(usize, Value)> {
        if self.flatline_blocked() || self.clicks == 0 {
            return None;
        }
        self.staged_attacks()
            .filter_map(|hit| {
                // Count the remaining advances and the activation. Even
                // with the cash in hand a delayed hit risks a trash.
                if hit.clicks > self.clicks + 3
                    || hit.price > self.credits
                    || self.breaks_reserve(self.credits - hit.price, None)
                {
                    return None;
                }
                let damage = hit.damage - self.net_guard(hit.damage);
                if damage < 1 {
                    return None;
                }
                let cost = hit.clicks.max(1) + i64::from(hit.clicks > self.clicks);
                // As for recurring damage, price lost grip as refill
                // clicks. Spread the payoff over the remaining actions.
                let utility = 0.4 * damage as f64 / cost as f64;
                Some((hit.first, Value::new(utility)))
            })
            .max_by_key(|(_, value)| *value)
    }

    fn net_finish(&self) -> Option<usize> {
        let view = self.view;
        let mut hits: Vec<_> = self.staged_attacks().collect();
        let mut credit = None;
        for (index, a) in view.offers.iter().enumerate() {
            if a.kind == "credit" {
                credit = Some(index);
            }
            if a.kind == "play" && legal(a) && rules(a).is_some_and(single_net_hit) {
                hits.push(Attack {
                    first: index,
                    price: cost(a),
                    damage: 1,
                    clicks: a.click_cost.max(1),
                });
            }
        }
        if hits.is_empty() || self.flatline_blocked() {
            return None;
        }
        finish(
            &hits,
            view.runner.hand_size as i64 + self.net_guard(hits.iter().map(|h| h.damage).sum()),
            self.clicks,
            self.credits,
            credit,
            None,
        )
    }
}
