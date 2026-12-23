//! Plan one route at a time. A quote for a visible ice is an estimate for
//! planning only: encounter decisions use the engine's actual legal offers.
use super::*;
use trace7_live::manual::cards::{Pump, ice::BreakPayment};

fn matches_class(ice: &Value, class: Class) -> bool {
    class.subtype().is_none_or(|name| {
        if matches!(class, Class::Barrier | Class::CodeGate | Class::Sentry)
            && ice["iceTypes"].is_array()
        {
            cards(&ice["iceTypes"]).iter().any(|s| s == name)
        } else {
            printed(ice).is_some_and(|p| p.has_subtype(name))
        }
    })
}

impl Seat<'_> {
    fn layers(&self) -> impl Iterator<Item = &Value> {
        cards(&self.view["servers"])
            .iter()
            .flat_map(|s| cards(&s["ice"]))
    }

    fn breaker_price(&self, tool: &Value, ice: &Value) -> Option<i64> {
        let breaker = rules(tool)?.breaker?;
        if !matches_class(ice, breaker.class) || !tool["suppressed"].is_null() {
            return None;
        }
        let strength = |p: &Value| {
            p["strength"]
                .as_i64()
                .or_else(|| printed(p)?.strength.map(i64::from))
                .unwrap_or(0)
        };
        let defending = i16::try_from(strength(ice)).ok()?;
        let start = i16::try_from(strength(tool)).ok()?;
        let gap = (i64::from(defending) - i64::from(start)).max(0);
        let amount = match breaker.pump {
            Pump::Fixed(n) | Pump::Power(n) | Pump::Virus(n) => i64::from(n),
            Pump::Icebreakers => self
                .rig()
                .filter(|p| printed(p).is_some_and(|c| c.has_subtype("icebreaker")))
                .count() as i64,
        };
        if gap > 0 && amount <= 0 {
            return None;
        }
        let boosts = (gap + amount.max(1) - 1) / amount.max(1);
        let boosted = i16::try_from(i64::from(start) + boosts * amount).ok()?;
        if breaker
            .target_strength
            .restriction(defending, boosted)
            .is_some()
        {
            return None;
        }
        let rows = cards(&ice["subs"]).len().max(1);
        let batches = rows.div_ceil(usize::from(breaker.break_count.max(1))) as i64;
        if batches > 1
            && matches!(
                breaker.payment,
                BreakPayment::OncePerEncounter | BreakPayment::TrashSelf
            )
        {
            return None;
        }
        for key in ["power", "virus"] {
            let pump = if breaker.pump.counter() == Some(key) {
                boosts
            } else {
                0
            };
            let cost = breaker
                .payment
                .counter()
                .filter(|(k, _)| *k == key)
                .map_or(0, |(_, n)| batches * i64::from(n));
            if cost + pump > counter(tool, key) {
                return None;
            }
        }
        Some(boosts * i64::from(breaker.pump_cost) + batches * i64::from(breaker.break_cost))
    }

    pub(super) fn route_price(&self, ice: &Value) -> Option<i64> {
        self.rig().filter_map(|p| self.breaker_price(p, ice)).min()
    }

    fn reward(&self, name: &str, site: &Value) -> i64 {
        let central = cards(&self.view["centralRuns"]);
        let corp = &self.view["corp"];
        let threat = near_win(corp, 2) || near_win(&self.view["runner"], 2);
        let root = cards(&site["root"])
            .iter()
            .map(|p| {
                if agenda(p) {
                    return if threat { 210 } else { 139 };
                }
                if printed(p).is_none() {
                    if counter(p, "advancement") > 0 {
                        return if threat { 170 } else { 129 };
                    }
                    return 95;
                }
                if rules(p).is_some_and(income) { 82 } else { 57 }
            })
            .max()
            .unwrap_or(0);
        let fresh = !central.iter().any(|s| s == name);
        let central_reward = match name {
            "archives" if cards(&corp["discard"]).iter().any(agenda) => 160,
            "archives" if cards(&corp["discard"]).iter().any(|p| p["id"].is_null()) => 82,
            "rd" if number(&corp["deck"]) > 0 => {
                if fresh {
                    90
                } else {
                    39
                }
            }
            "hq" if !cards(&corp["hand"]).is_empty() => {
                let n = cards(&corp["hand"]).len() as i64;
                if fresh {
                    81 + n.min(6)
                } else if n == 1 {
                    39
                } else {
                    60 + n.min(6)
                }
            }
            _ => 0,
        };
        root.max(central_reward)
    }

    /// Layer costs share one bank. A sequence of survivable hits can
    /// flatline the Runner even though no single subroutine would do so.
    pub(super) fn passage(&self, layers: &[Value], mut budget: i64, mut grip: i64) -> Option<i64> {
        let mut penalty = 0;
        for ice in layers.iter().rev() {
            if ice["rezzed"] != true {
                let bank = number(&self.view["corp"]["credits"]);
                if printed(ice).is_some_and(|p| i64::from(p.cost.unwrap_or_default()) > bank) {
                    continue;
                }
                // Keep some reserve for unrezzed ice without assigning a
                // secret type or strength to it.
                penalty += if self.level == APPRENTICE || bank == 0 {
                    8
                } else if budget < 3 {
                    28
                } else {
                    11
                };
                if self.level > APPRENTICE && bank > 0 {
                    budget -= 2;
                }
                continue;
            }
            let risk = self.ice_threat(ice);
            if risk == 0 {
                continue;
            }
            if let Some(price) = self.route_price(ice).filter(|price| *price <= budget) {
                penalty += price.min(12) * 4;
                budget -= price;
            } else {
                let damage = self.unbroken_damage(ice);
                grip -= damage;
                if grip < 0 || risk >= 75 {
                    return None;
                }
                penalty += if self.level == APPRENTICE {
                    risk / 2
                } else {
                    risk
                };
                if damage > 0 && grip == 0 {
                    penalty += 25;
                }
            }
        }
        Some(penalty)
    }

    pub(super) fn run(&self, name: &str, fee: i64) -> i64 {
        self.route(name, fee, 0, false)
    }

    fn route(&self, name: &str, fee: i64, temporary: i64, event: bool) -> i64 {
        let target = self.server(name);
        let value = self.reward(name, target);
        if value <= 0 {
            return 0;
        }
        let budget = self.credits + number(&self.view["corp"]["badPub"]) + temporary - fee;
        let grip = self.hand.len() as i64 - i64::from(event);
        let Some(risk) = self.passage(cards(&target["ice"]), budget, grip) else {
            return 0;
        };
        value - risk - fee * 3
    }

    // Limit elective actions to their own printed mode and a real click
    // commitment. Free paid-window abilities can otherwise reoffer forever.
    pub(super) fn runner_click(&self, action: &Value) -> i64 {
        use trace7_live::manual::cards::{Access, Target};
        let Some(d) = rules(action) else {
            return 0;
        };
        let mut options = d.abilities.iter().filter(|ability| {
            let mode = ability.mode.and_then(|x| x.id);
            let order = ability.mode.and_then(|x| x.order).map(u64::from);
            mode == action["abilityMode"].as_str() && order == action["abilityOrder"].as_u64()
        });
        let Some(ability) = options.next() else {
            return 0;
        };
        if options.next().is_some() || !matches!(ability.cost.clicks(), Some(1..)) {
            return 0;
        }
        let mut best = 0;
        for effect in ability.effects() {
            match effect {
                Effect::StartRun(plan) => {
                    let site = match plan.target {
                        Target::Hq => "hq",
                        Target::Rd => "rd",
                        Target::Archives => "archives",
                        _ => continue,
                    };
                    let route = self.route(site, cost(action), i64::from(plan.credits), false);
                    if route <= 0 {
                        continue;
                    }
                    let extra = match plan.extra_access {
                        Access::Extra(n) => i64::from(n),
                        Access::Virus => self
                            .rig()
                            .find(|p| p["uid"] == action["card"])
                            .map_or(0, |p| counter(p, "virus")),
                        _ => 0,
                    };
                    if extra > 0
                        || plan.gain_after_success > 0
                        || plan.draw_on_success > 0
                        || plan.credits > 0
                    {
                        best = best.max(route + extra.min(4) * 8 + 4);
                    }
                }
                Effect::Draw(n) if *n >= 2 && self.hand.len() < 4 => best = best.max(109),
                Effect::Gain(n) if i64::from(*n) - cost(action) > 1 && self.credits < 6 => {
                    best = best.max(104)
                }
                _ => (),
            }
        }
        best
    }

    pub(super) fn runner_play(&self, action: &Value, face: &Card, d: &Definition) -> i64 {
        let price = cost(action);
        let targets = cards(&action["runTargets"]);
        if !targets.is_empty() {
            let plan = d.play.iter().find_map(|e| match e {
                Effect::StartRun(plan) => Some(plan),
                _ => None,
            });
            let funds = plan.map_or(0, |plan| i64::from(plan.credits));
            return targets
                .iter()
                .filter_map(Value::as_str)
                .map(|name| {
                    let route = self.route(name, price, funds, true);
                    if route <= 0 {
                        return 0;
                    }
                    let depth = cards(&self.server(name)["ice"]).len() as i64;
                    let income =
                        d.ai.iter()
                            .filter_map(|h| match *h {
                                Hint::RunIncome { after, per_ice } => {
                                    Some(i64::from(after) + depth * i64::from(per_ice))
                                }
                                _ => None,
                            })
                            .max()
                            .unwrap_or_default();
                    let bonus = if income > price {
                        30
                    } else if plan.is_some_and(|p| {
                        p.draw_on_success > 0
                            || !matches!(p.extra_access, trace7_live::manual::cards::Access::None)
                    }) {
                        16
                    } else if funds > 0
                        && self.credits < 3
                        && (depth > 0 || !cards(&self.server(name)["root"]).is_empty())
                    {
                        9
                    } else if funds > 0 {
                        -3
                    } else {
                        6
                    };
                    route + bonus
                })
                .max()
                .unwrap_or(0);
        }
        if self.installed(&face.id) {
            return 0;
        }
        if face.kind == Kind::Program {
            let player = &self.view["runner"];
            if player["maxMemory"].is_number()
                && number(&player["memory"]) + i64::from(face.memory.unwrap_or_default())
                    > number(&player["maxMemory"])
            {
                return 0;
            }
        }
        if d.ai.iter().any(|h| matches!(h, Hint::EconomyAction { .. })) {
            return 98;
        }
        if let Some(b) = d.breaker {
            let missing = self
                .layers()
                .filter(|ice| ice["rezzed"] == true && matches_class(ice, b.class))
                .any(|ice| self.route_price(ice).is_none());
            if missing {
                return 120 - price;
            }
            let overlap = self
                .rig()
                .filter_map(rules)
                .filter_map(|d| d.breaker)
                .any(|tool| tool.class == b.class);
            if overlap {
                return 0;
            }
            return if b.class == Class::Any {
                79 - price
            } else {
                96 - price
            };
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::Memory(_) | Modifier::MemoryPerPoint))
            && self
                .hand
                .iter()
                .any(|p| rules(p).is_some_and(|d| d.breaker.is_some()))
            && number(&self.view["runner"]["memory"]) >= number(&self.view["runner"]["maxMemory"])
        {
            return 103;
        }
        if d.ai.iter().any(|h| {
            matches!(
                h,
                Hint::DeferredIncome | Hint::RunFunding | Hint::ExtraAccess | Hint::ExtraDraw
            )
        }) {
            return 87;
        }
        if d.prevention.is_some() && self.credits - price >= 2 {
            return 76;
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ExtraBreach(_, _) | Modifier::RunCredits))
        {
            return 91;
        }
        0
    }
}
