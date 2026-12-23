//! Compare printed interfaces with disclosed ice and run funding.
use super::*;
use trace7_live::manual::{
    breaker,
    cards::{Breaker, Pump, ice::BreakPayment},
};

#[derive(Clone, Copy)]
enum Interface {
    Program(Breaker),
    Clicks(u8, u8),
    Credits(i16),
}

fn counter(kind: &str, n: u8) -> Value {
    let key = match (kind, n) {
        ("virus", 1) => "{n} virus counter",
        ("virus", _) => "{n} virus counters",
        (_, 1) => "{n} power counter",
        _ => "{n} power counters",
    };
    json!({"key":key,"args":{"n":n}})
}

pub(super) fn has_type(ice: &Value, kind: &str) -> bool {
    rows(&ice["iceTypes"]).iter().any(|t| t == kind)
        || printed(ice).is_some_and(|(_, id)| id.card().has_subtype(kind))
}

impl Seat<'_> {
    fn stealth_boost(&mut self, slot: &str, breaker: Breaker, amount: i16) {
        if rows(&self.view["actions"])
            .iter()
            .any(|a| a["card"] == slot && a["dynamic"] == "pump")
        {
            return;
        }
        let mut terms = json!({"cost":{"key":"{n} stealth credit","args":{"n":1}}});
        let mut reason = None;
        if amount < 0 {
            terms["effect"] =
                json!({"key":"This ice gets −{0} strength this encounter","args":{"0":-amount}});
            terms["cue"] = "weaken".into();
            if self.phase != "encounter-ice" {
                reason = Some(msg("Only while encountering ice."));
            } else if let Some(ice) = self.encountered_ice()
                && breaker.class.subtype().is_some_and(|ty| !has_type(ice, ty))
            {
                reason = Some(msg("Wrong ice subtype."));
            }
        } else {
            terms["effect"] = json!({"key":"+{0} strength","args":{"0":amount}});
            if self.phase != "encounter-ice" && self.view["run"]["phase"] != "encounter-ice" {
                terms["detail"] = msg("expires immediately");
            }
        }
        let reason = reason.unwrap_or_else(|| {
            if let Some(p) = self.game.rig.iter().find(|p| self.game.handle(p) == slot)
                && funding::stealth(self.game, p.uid) == 0
            {
                msg("Requires a stealth credit.")
            } else {
                msg("Requires priority in a paid ability window.")
            }
        });
        self.add(slot, "pump", terms, reason);
    }

    pub(super) fn ice_ability(&mut self, ice: &Value) {
        if ice["rezzed"] == true
            && let Some((slot, print)) = printed(ice)
            && let Some(d) = definition(print)
        {
            if let Some(rule) = d.ice
                && rule.break_clicks > 0
            {
                self.break_offer(
                    slot,
                    ice,
                    Interface::Clicks(rule.break_clicks, rule.break_count),
                );
            }
            for m in d.modifiers {
                if let Modifier::BreakWithCredits(n) = m {
                    self.break_offer(slot, ice, Interface::Credits(*n));
                }
            }
        }
    }

    pub(super) fn encountered_ice(&self) -> Option<&Value> {
        let run = &self.view["run"];
        let server = rows(&self.view["servers"])
            .iter()
            .find(|s| s["id"] == run["server"])?;
        let position = run["position"].as_u64()?.checked_sub(1)?;
        let ice = rows(&server["ice"]).get(usize::try_from(position).ok()?)?;
        (ice["rezzed"] == true).then_some(ice)
    }

    pub(super) fn break_restriction(&self, piece: &Value, ice: &Value) -> Option<Value> {
        let subs = ice["subs"].as_array()?;
        if subs
            .iter()
            .all(|s| s["broken"] == true || s["fired"] == true)
        {
            return Some(msg("No subroutines left to break."));
        }
        let (_, print) = printed(ice)?;
        let (handle, _) = printed(piece)?;
        let ice = self.game.run.as_ref()?.ice?;
        let source = self
            .game
            .rig
            .iter()
            .chain(self.game.piece(ice))
            .find(|p| self.game.handle(p) == handle)?;
        let limits = self.game.break_limits(source.uid);
        let reason = limits.reason?;
        if !limits.cite_ice {
            return Some(msg(reason));
        }
        Some(
            json!({"key":"@join","args":{"0":{"key":"@card","args":{"0":print.card().title}},"1":msg(reason),"separator":"\n"}}),
        )
    }

    // The Runner may pay the ice directly. A program must match the
    // subtype and strength before its quoted credit cost matters.
    fn break_reason(
        &self,
        piece: &Value,
        ability: Interface,
        requirement: Option<&'static str>,
    ) -> Option<(Value, Option<String>)> {
        let blocked = |message| Some((message, None));
        if self.phase != "encounter-ice" {
            return blocked(if self.view["run"]["phase"] == "encounter-ice" {
                msg("Requires priority in a paid ability window.")
            } else {
                msg("Only while encountering ice.")
            });
        }
        let ice = self.encountered_ice()?;
        let (slot, _) = printed(ice)?;
        if let Interface::Program(target) = ability {
            if target.class.subtype().is_some_and(|s| !has_type(ice, s)) {
                return blocked(msg("Wrong ice subtype."));
            }
            if let Some((handle, id)) = printed(piece)
                && definition(id).is_some_and(|d| d.breaker_target.is_some())
                && let Some(program) = self
                    .game
                    .rig
                    .iter()
                    .find(|p| p.id == id && self.game.handle(p) == handle)
                && let Some(reason) = self.game.breaker_restriction(program)
            {
                return blocked(msg(reason));
            }
        } else if piece["uid"] != slot {
            return blocked(msg("Only while encountering this ice."));
        }
        if let Some(message) = self.break_restriction(piece, ice) {
            return blocked(message);
        }
        if let Some(reason) = requirement {
            return blocked(msg(reason));
        }
        let gap = |message| Some((message, self.priority.then(|| slot.to_owned())));
        if let Interface::Program(b) = ability {
            if let Some((kind, n)) = b.payment.counter()
                && piece["counters"][kind].as_u64().unwrap_or(0) < u64::from(n)
            {
                return gap(
                    json!({"key":"Requires {0} on this card.", "args":{"0":counter(kind, n)}}),
                );
            }
            let strength = ice["strength"].as_i64()? as i16;
            let breaker = piece["strength"].as_i64()? as i16;
            if let Some((key, n)) = b.target_strength.restriction(strength, breaker) {
                return blocked(json!({"key":key, "args":{"0":n}}));
            }
            if strength > breaker {
                return gap(json!({"key":"Requires strength {0}.", "args":{"0":strength}}));
            }
        }
        let (price, available, units) = match ability {
            Interface::Clicks(n, _) => (
                u64::from(n),
                self.player["clicks"].as_u64()?,
                clicks as fn(u64) -> Value,
            ),
            Interface::Program(Breaker { break_cost: n, .. }) => (
                u64::try_from(n).ok()?,
                self.ability_credits(piece)?,
                credits as fn(u64) -> Value,
            ),
            Interface::Credits(n) => (
                u64::try_from(n).ok()?,
                u64::try_from(funding::ordinary(self.game)).ok()?,
                credits as fn(u64) -> Value,
            ),
        };
        if available < price {
            return gap(short(units(price), units(available)));
        }
        (!self.priority).then(|| (msg("Requires priority in a paid ability window."), None))
    }

    fn break_offer(&mut self, slot: &str, piece: &Value, ability: Interface) {
        self.interface_offer(slot, piece, ability, None);
    }

    fn interface_offer(
        &mut self,
        slot: &str,
        piece: &Value,
        ability: Interface,
        requirement: Option<&'static str>,
    ) {
        let Some((reason, encounter)) = self.break_reason(piece, ability, requirement) else {
            return;
        };
        let count = match ability {
            Interface::Program(b) => u64::from(b.break_count),
            Interface::Clicks(_, n) => u64::from(n),
            _ => 1,
        };
        let effect = if count == u64::from(u8::MAX) {
            msg("Break any number")
        } else if count > 1 && !matches!(ability, Interface::Program(b) if b.fixed_batch) {
            amount("Break up to {0}", count)
        } else {
            amount("Break {0}", count)
        };
        let cost = match ability {
            Interface::Clicks(n, _) => clicks(n.into()),
            Interface::Program(Breaker {
                payment: BreakPayment::Power(n),
                ..
            }) => counter("power", n),
            Interface::Program(Breaker {
                payment: BreakPayment::Virus(n),
                ..
            }) => counter("virus", n),
            Interface::Program(Breaker {
                payment: BreakPayment::TrashSelf,
                ..
            }) => msg("Trash this card"),
            Interface::Credits(n) | Interface::Program(Breaker { break_cost: n, .. }) => {
                credits(n.max(0) as u64)
            }
        };
        let mut terms = json!({"effect":effect});
        let variable = self.phase != "encounter-ice"
            && printed(piece)
                .and_then(|(_, p)| definition(p))
                .is_some_and(|d| {
                    d.modifiers.iter().any(|m| {
                        matches!(
                            m,
                            Modifier::SuccessfulBreakDiscount(_)
                                | Modifier::BreakDiscountPerHardware(..)
                                | Modifier::OwnTrashDiscount { .. }
                        )
                    })
                });
        if !variable {
            terms["cost"] = cost;
        }
        let hint = self.add(slot, "break", terms, reason);
        if let Interface::Program(_) = ability
            && let Some(mode) = printed(piece).and_then(|(_, id)| definition(id)?.break_mode)
        {
            hint["abilityMode"] = mode.id.into();
            if let Some(order) = mode.order {
                hint["abilityOrder"] = order.into();
            }
        }
        if let Some(ice) = encounter {
            hint["encounterBreak"] = ice.into();
        }
    }

    pub(super) fn breaker(&mut self, slot: &str, piece: &Value, print: PrintId) {
        let Some(b) = breaker(self.game, print) else {
            return;
        };
        let price = b.pump_cost.max(0) as u64;
        let boost = match b.pump {
            Pump::Fixed(n) | Pump::Power(n) | Pump::Virus(n) => n.max(0) as u64,
            Pump::Icebreakers => rows(&self.view["rig"])
                .iter()
                .filter(|p| printed(p).is_some_and(|(_, id)| id.card().has_subtype("icebreaker")))
                .count() as u64,
        };
        if let Some((alternate, requirement)) = self
            .game
            .rig
            .iter()
            .find(|p| p.id == print && self.game.handle(p) == slot)
            .and_then(|p| self.game.alternate_break(p))
        {
            self.interface_offer(slot, piece, Interface::Program(alternate), requirement);
        }
        if b.break_count > 0 {
            self.break_offer(slot, piece, Interface::Program(b));
        }
        if boost == 0 {
            if let Some(change) = definition(print).and_then(|d| {
                d.modifiers.iter().find_map(|m| {
                    if let Modifier::StealthPump(n) = *m {
                        Some(n)
                    } else {
                        None
                    }
                })
            }) {
                self.stealth_boost(slot, b, change);
            }
            return;
        }
        let menu = rows(&self.view["actions"]);
        if menu
            .iter()
            .any(|a| a["card"] == slot && a["dynamic"] == "pump")
        {
            return;
        }
        // "movement" also covers the separate decision to jack out.
        let closed = matches!(self.phase, "choice" | "action" | "access")
            || self.phase == "movement" && menu.iter().any(|a| a["kind"] == "jack-out");
        let counter = b.pump.counter().map(|kind| {
            let key = if kind == "power" {
                "{n} power counter"
            } else {
                "{n} virus counter"
            };
            (kind, json!({"key":key,"args":{"n":1}}))
        });
        let reason = if let Some((kind, ref cost)) = counter
            && piece["counters"][kind].as_u64().unwrap_or(0) == 0
        {
            json!({"key":"Requires {0} on this card.", "args":{"0":cost}})
        } else if !closed
            && let Some(available) = self.ability_credits(piece)
            && available < price
        {
            short(credits(price), credits(available))
        } else if closed || !self.priority {
            msg("Requires priority in a paid ability window.")
        } else {
            return;
        };
        let mut terms = json!({"effect":amount("+{0} strength", boost),"cost":counter.map_or_else(||credits(price),|(_,c)|c)});
        if self.phase != "encounter-ice" && self.view["run"]["phase"] != "encounter-ice" {
            let lasts = !self.view["run"].is_null()
                && definition(print)
                    .is_some_and(|d| d.modifiers.contains(&Modifier::RunLongStrength));
            terms["detail"] = msg(if lasts {
                "this run"
            } else {
                "expires immediately"
            });
        }
        self.add(slot, "pump", terms, reason);
    }
}
