//! Compare printed interfaces with disclosed ice and run funding.
use super::*;
use trace7_live::manual::{
    breaker,
    cards::{
        Breaker, Pump,
        ice::{BreakLimit, BreakPayment, PrintedBreak},
    },
};

#[derive(Clone, Copy)]
enum Interface {
    Program(Breaker),
    Clicks(u8, u8),
    Credits(i16),
    Grip,
}

#[derive(Clone, Copy)]
enum Origin {
    Basic,
    Alternate(Option<&'static str>),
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
    fn mixed_boost(&mut self, slot: &str, piece: &Value, fixed: Option<(i16, i16)>) {
        if self
            .menu()
            .iter()
            .any(|a| a["card"] == slot && a["dynamic"] == "pump")
        {
            return;
        }
        let Some(p) = self.game.rig.iter().find(|p| self.game.handle(p) == slot) else {
            return;
        };
        let required = fixed.map_or(1, |(price, _)| price as u64);
        let reason = if let Some(reason) = self.closed_ability() {
            reason
        } else if funding::stealth(self.game, p.uid) < 1 {
            msg("Requires a stealth credit.")
        } else if let Some(available) = self.ability_credits(piece)
            && available < required
        {
            short(credits(required), credits(available))
        } else {
            msg("Requires priority in a paid ability window.")
        };
        let mut detail = msg("Requires a stealth credit.");
        if self.phase != "encounter-ice" && self.view["run"]["phase"] != "encounter-ice" {
            let duration = msg(if self.game.pump_lasts(p.uid) {
                "this run"
            } else {
                "expires immediately"
            });
            detail = json!({"key":"@join","args":{"0":detail,"1":duration,"separator":" · "}});
        }
        let quoted = |n: i16| {
            if fixed.is_some() {
                json!(n)
            } else {
                json!("X")
            }
        };
        let (fee, gain) = fixed.unwrap_or_default();
        let terms = json!({
            "effect":{"key":"+{0} strength","args":{"0":quoted(gain)}},
            "cost":{"key":"{0}₡","args":{"0":quoted(fee)}},
            "detail":detail,
        });
        self.add(slot, "pump", terms, reason);
    }

    fn stealth_boost(&mut self, slot: &str, breaker: Breaker, amount: i16, order: Option<u8>) {
        if self
            .menu()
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
                let lasts = self
                    .game
                    .rig
                    .iter()
                    .any(|p| self.game.handle(p) == slot && self.game.pump_lasts(p.uid));
                terms["detail"] = msg(if lasts {
                    "this run"
                } else {
                    "expires immediately"
                });
            }
        }
        let reason = self.closed_ability().or(reason).unwrap_or_else(|| {
            if let Some(p) = self.game.rig.iter().find(|p| self.game.handle(p) == slot)
                && funding::stealth(self.game, p.uid) == 0
            {
                msg("Requires a stealth credit.")
            } else {
                msg("Requires priority in a paid ability window.")
            }
        });
        let hint = self.add(slot, "pump", terms, reason);
        if let Some(order) = order {
            hint["abilityOrder"] = order.into();
        }
    }

    pub(super) fn ice_ability(&mut self, ice: &Value) {
        if ice["rezzed"] == true
            && let Some((slot, print)) = printed(ice)
            && let Some(d) = definition(print)
        {
            match d.printed_break() {
                Some(PrintedBreak::Clicks { cost, count }) => {
                    self.break_offer(slot, ice, Interface::Clicks(cost, count))
                }
                Some(PrintedBreak::Credits { cost, .. }) => {
                    self.break_offer(slot, ice, Interface::Credits(cost))
                }
                None => (),
            }
            if d.modifiers.contains(&Modifier::BreakWithGrip) {
                self.break_offer(slot, ice, Interface::Grip);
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
        let Some(lock) = limits.source else {
            return Some(msg(reason));
        };
        Some(
            json!({"key":"@join","args":{"0":view::printed_title(lock.print),"1":msg(reason),"separator":"\n"}}),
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
        let Some(ice) = self.encountered_ice() else {
            return blocked(msg("Only while encountering ice."));
        };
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
            return blocked(msg(if matches!(ability, Interface::Grip) {
                "Breaking is prevented."
            } else {
                "Only while encountering this ice."
            }));
        }
        if !matches!(ability, Interface::Program(_))
            && let Some(target) = self
                .game
                .run
                .as_ref()
                .and_then(|r| r.ice)
                .and_then(|uid| self.game.piece(uid))
            && let Some((source, lock)) = self.game.printed_ability_lock(target)
        {
            return blocked(
                json!({"key":"@join","args":{"0":view::printed_title(source.print),"1":msg(lock.effect),"separator":"\n"}}),
            );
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
                return gap(json!({"key":key, "args":{"0":n}}));
            }
            if strength > breaker {
                // An unmatched observation can still explain the visible
                // threshold, but cannot borrow another copy's modifiers.
                if let Some((handle, id)) = printed(piece)
                    && let Some(tool) = self
                        .game
                        .rig
                        .iter()
                        .find(|p| p.id == id && self.game.handle(p) == handle)
                    && let Some(target) = self
                        .game
                        .run
                        .as_ref()
                        .and_then(|r| self.game.public_piece(r.ice?))
                    && self.game.handle(target) == slot
                {
                    return gap(view::strength_requirement(
                        self.game, target, tool, strength,
                    ));
                }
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
            Interface::Grip => {
                if self.game.runner.hand.is_empty() {
                    return gap(json!({"key":"{0} is empty.","args":{"0":msg("Grip")}}));
                }
                return (!self.priority)
                    .then(|| (msg("Requires priority in a paid ability window."), None));
            }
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
        self.interface_offer(slot, piece, ability, Origin::Basic);
    }

    fn interface_offer(&mut self, slot: &str, piece: &Value, ability: Interface, origin: Origin) {
        let requirement = match origin {
            Origin::Basic => None,
            Origin::Alternate(reason) => reason,
        };
        let activated = matches!(origin, Origin::Alternate(_))
            || matches!(ability, Interface::Program(b) if b.payment != BreakPayment::Credits);
        let Some((reason, encounter)) = (if activated {
            self.closed_ability()
        } else {
            None
        })
        .map(|reason| (reason, None))
        .or_else(|| self.break_reason(piece, ability, requirement)) else {
            return;
        };
        let count = match ability {
            Interface::Program(b) => b.break_count,
            Interface::Clicks(_, n) => BreakLimit::Fixed(usize::from(n)),
            _ => BreakLimit::Fixed(1),
        };
        let effect = match count {
            BreakLimit::Any => msg("Break any number"),
            BreakLimit::Fixed(n)
                if n > 1 && !matches!(ability, Interface::Program(b) if b.fixed_batch) =>
            {
                amount("Break up to {0}", n as u64)
            }
            BreakLimit::Fixed(n) => amount("Break {0}", n as u64),
        };
        let cost = match ability {
            Interface::Clicks(n, _) => clicks(n.into()),
            Interface::Grip => msg("Trash a card from the grip"),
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
        if let Interface::Program(b) = ability
            && let Some((_, id)) = printed(piece)
            && let Some(detail) = view::interface_detail(id, b.class)
        {
            terms["detail"] = detail;
        }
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
        if activated
            && let Some(mode) = printed(piece).and_then(|(_, id)| definition(id)?.break_mode)
        {
            if let Some(id) = mode.id {
                hint["abilityMode"] = id.into();
            }
            if let Some(order) = mode.order {
                hint["abilityOrder"] = order.into();
            }
        }
        if let Some(ice) = encounter {
            hint["encounterBreak"] = ice.into();
        }
    }

    fn manual_modes(&mut self, slot: &str, piece: &Value) {
        use trace7_live::manual::cards::ice::InterfaceCost;
        let Some(p) = self.game.rig.iter().find(|p| self.game.handle(p) == slot) else {
            return;
        };
        let (uid, print) = (p.uid, p.id);
        for pump in [false, true] {
            let Some(terms) = self.game.manual_interface(uid, pump) else {
                continue;
            };
            if self.menu().iter().any(|a| {
                a["card"] == slot
                    && if pump {
                        a["dynamic"] == "pump"
                    } else {
                        a["breakCount"].is_number()
                    }
            }) {
                continue;
            }
            let fee = self.game.interface_fee(terms, pump) as u64;
            let mut target = None;
            let reason = if let Some(reason) = self.closed_ability() {
                reason
            } else if !pump && self.phase != "encounter-ice" {
                msg("Only while encountering ice.")
            } else if !pump
                && let Some(ice) = self.encountered_ice()
                && breaker(self.game, print)
                    .and_then(|b| b.class.subtype())
                    .is_some_and(|kind| !has_type(ice, kind))
            {
                msg("Wrong ice subtype.")
            } else if !pump
                && self
                    .game
                    .interface_rows(uid, terms.end_run_only)
                    .next()
                    .is_none()
            {
                msg("No subroutines left to break.")
            } else if !pump
                && let Some(ice) = self.encountered_ice()
                && let (Some(strength), Some(required)) =
                    (piece["strength"].as_u64(), ice["strength"].as_u64())
                && strength < required
            {
                target = Some(ice["uid"].clone());
                amount("Requires strength {0}.", required)
            } else if let InterfaceCost::TrashGrip(n) = terms.cost
                && self.game.runner.hand.len() < usize::from(n)
            {
                if self.game.runner.hand.is_empty() {
                    json!({"key":"{0} is empty.","args":{"0":msg("Grip")}})
                } else {
                    amount("Trash {0} cards from your grip", n.into())
                }
            } else if !pump
                && let Some(ice) = self.encountered_ice()
                && let Some(reason) = self.break_restriction(piece, ice)
            {
                reason
            } else if let Some(available) = self.ability_credits(piece)
                && available < fee
            {
                short(credits(fee), credits(available))
            } else {
                msg("Requires priority in a paid ability window.")
            };
            let fields = view::interface_quote(self.game, terms, pump);
            let both = self.game.manual_interface(uid, !pump).is_some();
            let hint = self.add(slot, if pump { "pump" } else { "break" }, fields, reason);
            if let Some(ice) = target {
                hint["encounterBreak"] = ice;
            }
            if both {
                hint["abilityOrder"] = u8::from(pump).into();
            }
        }
    }

    pub(super) fn breaker(&mut self, slot: &str, piece: &Value, print: PrintId) {
        if definition(print).is_some_and(|d| {
            d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::ManualBreak(_) | Modifier::ManualPump(_)))
        }) {
            self.manual_modes(slot, piece);
            return;
        }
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
        // Custom paid abilities precede the basic break and boost actions.
        if boost == 0
            && let Some(d) = definition(print)
        {
            for modifier in d.modifiers {
                match *modifier {
                    Modifier::MixedStealthPump { fixed } => self.mixed_boost(slot, piece, fixed),
                    Modifier::StealthPump(change) => {
                        self.stealth_boost(slot, b, change, d.pump_order)
                    }
                    _ => (),
                }
            }
        }
        if let Some((alternate, requirement)) = self
            .game
            .rig
            .iter()
            .find(|p| p.id == print && self.game.handle(p) == slot)
            .and_then(|p| self.game.alternate_break(p))
        {
            self.interface_offer(
                slot,
                piece,
                Interface::Program(alternate),
                Origin::Alternate(requirement),
            );
        }
        if b.break_count != BreakLimit::Fixed(0) {
            self.break_offer(slot, piece, Interface::Program(b));
        }
        if boost == 0 {
            if let Some(fixed) = definition(print).and_then(|d| {
                d.modifiers.iter().find_map(|m| match *m {
                    Modifier::BoostAndBreak { fixed } => Some(fixed),
                    _ => None,
                })
            }) {
                if self
                    .menu()
                    .iter()
                    .any(|a| a["card"] == slot && a["kind"] == "ability")
                {
                    return;
                }
                let Some(p) = self.game.rig.iter().find(|p| self.game.handle(p) == slot) else {
                    return;
                };
                let (terms, n) = view::combined_pump_offer(self.game, p, fixed);
                let reason = if let Some(reason) = self.closed_ability() {
                    reason
                } else if self.phase != "encounter-ice" {
                    msg("Only while encountering ice.")
                } else if let Some(ice) = self.encountered_ice()
                    && b.class.subtype().is_some_and(|kind| !has_type(ice, kind))
                {
                    msg("Wrong ice subtype.")
                } else if let Some(available) = self.ability_credits(piece)
                    && available < n as u64
                {
                    short(credits(n as u64), credits(available))
                } else {
                    msg("Requires priority in a paid ability window.")
                };
                let target = self
                    .game
                    .combined_break_target(p.uid)
                    .map(|(uid, _, _)| self.game.uid(uid));
                let hint = self.add(slot, "pump", terms, reason);
                if let Some(ice) = target {
                    hint["encounterBreak"] = ice.into();
                }
                return;
            }
            return;
        }
        let menu = self.menu();
        if menu
            .iter()
            .any(|a| a["card"] == slot && a["dynamic"] == "pump")
        {
            return;
        }
        // "movement" also covers the separate decision to jack out.
        let closed = (matches!(self.phase, "choice" | "action" | "access")
            && self.paid_window().is_none())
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
            && let Some(reason) = self
                .game
                .rig
                .iter()
                .find(|p| p.id == print && self.game.handle(p) == slot)
                .and_then(|p| self.game.program_restriction(p))
        {
            msg(reason)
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
            let lasts = self
                .game
                .rig
                .iter()
                .any(|p| self.game.handle(p) == slot && self.game.pump_lasts(p.uid));
            terms["detail"] = msg(if lasts {
                "this run"
            } else {
                "expires immediately"
            });
        }
        self.add(slot, "pump", terms, reason);
    }
}
