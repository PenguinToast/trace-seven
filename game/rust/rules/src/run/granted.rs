//! A granted ability retains both physical identities. The recipient pays,
//! activates and breaks. Only the grantor supplies the ability and price.
//! Its identity also distinguishes identical offers after saving the game.
use super::{
    Action, Choice, Game, Piece, Result, Uid, Window, breakers, current, definition, interface,
};
use crate::pay;
use serde::{Deserialize, Serialize};
use trace7_cards::{
    Ability, Cost, Modifier,
    ice::{BreakPayment, InterfaceCost},
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Grant {
    Ability(usize),
    Boost {
        cost: i16,
        amount: i16,
    },
    Break {
        cost: i16,
        count: trace7_cards::ice::BreakLimit,
    },
    Interface,
    PerRow {
        index: usize,
        cost: i16,
        count: usize,
    },
}

fn copies_breakers(p: &Piece) -> bool {
    definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::CopyHostedBreakers))
}

/// Resolve by the recipient, physical source and print-scoped ability ID.
/// An attachment on a copied program grants its host ability, whereas
/// the program itself contributes its printed abilities.
pub fn ability(g: &Game, uid: Uid, from: Uid, index: usize) -> Option<&'static Ability> {
    if uid == from {
        return definition(g.piece(uid)?.id)?.ability(index);
    }
    let installed = |id| g.rig.iter().find(|p| p.uid == id && p.faceup);
    let recipient = installed(uid)?;
    let source = installed(from)?;
    let d = definition(source.id)?;
    let host = source.host?;
    if host == uid {
        return if copies_breakers(recipient) && source.id.card().has_subtype("icebreaker") {
            d.ability(index)
        } else {
            d.granted_ability(index)
        };
    }
    let program = installed(host)?;
    if copies_breakers(recipient)
        && program.host == Some(uid)
        && program.id.card().has_subtype("icebreaker")
    {
        d.granted_ability(index)
    } else {
        None
    }
}

impl Grant {
    pub(crate) fn payment(self, g: &Game, uid: Uid, from: Uid) -> Option<(i16, bool)> {
        let payment = match self {
            Self::Ability(index) => {
                let a = ability(g, uid, from, index)?;
                if a.rehost_price().is_some() || a.swap_target().is_some() {
                    return None;
                }
                match g.break_ability_cost(a) {
                    Cost::Pay(n) | Cost::TrashAndPay(n) => (n, false),
                    Cost::Stealth(n) => (n, true),
                    _ => return None,
                }
            }
            Self::Boost { cost, amount } => {
                let act = Action::Encounter(Choice::Pump {
                    uid: from,
                    cost,
                    amount,
                });
                super::stealth_cost(g, &act).map_or((cost, false), |(_, n)| (n, true))
            }
            Self::PerRow { cost, .. } | Self::Break { cost, .. } => (cost, false),
            Self::Interface => {
                let terms = g.manual_interface(from, false)?;
                if !matches!(terms.cost, InterfaceCost::Credits(_)) {
                    return None;
                }
                (g.interface_fee(terms, false), false)
            }
        };
        (payment.0 > 0).then_some(payment)
    }
}

struct Binding<'a> {
    game: &'a Game,
    recipient: &'a Piece,
    target: Option<breakers::Target<'a>>,
    money: i16,
}

impl Binding<'_> {
    fn grant(&self, from: &Piece, grant: Grant) -> Action {
        Action::Encounter(Choice::Granted {
            uid: self.recipient.uid,
            from: from.uid,
            grant,
        })
    }

    fn abilities(&self, from: &Piece, attached: bool, out: &mut Vec<Action>) {
        let Some(d) = definition(from.id) else { return };
        let list = if attached { d.grants_host } else { d.abilities };
        if list.is_empty() {
            return;
        }
        let g = self.game;
        let p = self.recipient;
        let mut choices = Vec::new();
        if let Some(target) = &self.target {
            breakers::interactions(g, p, d, list, target, &mut choices);
        }
        for a in list {
            if a.encounter().is_none() && g.can_pay_ability(p, a) {
                choices.push(Action::Ability {
                    uid: p.uid,
                    index: a.id,
                });
            }
        }
        for action in choices {
            let grant = match action {
                Action::Ability { index, .. } => Grant::Ability(index),
                Action::Encounter(Choice::PerRow {
                    index, cost, count, ..
                }) => Grant::PerRow { index, cost, count },
                _ => continue,
            };
            out.push(self.grant(from, grant));
        }
    }

    fn program(&self, from: &Piece, out: &mut Vec<Action>) {
        let g = self.game;
        let p = self.recipient;
        self.abilities(from, false, out);
        for attachment in g
            .rig
            .iter()
            .filter(|q| q.faceup && q.host == Some(from.uid))
        {
            self.abilities(attachment, true, out);
        }
        let mut extra = Vec::new();
        breakers::bound_pumps(g, p, from, &mut extra);
        for activation in extra {
            if let Action::Encounter(Choice::Pump { cost, amount, .. }) = activation {
                out.push(self.grant(from, Grant::Boost { cost, amount }));
            }
        }
        let b = breakers::breaker(g, from.id);
        if let Some(terms) = g.manual_interface(from.uid, false)
            && let Some(target) = &self.target
            && target.can_activate(g, p, b, terms)
        {
            out.push(self.grant(from, Grant::Interface));
        }
        let Some(b) = b else { return };
        let amount = breakers::amount(g, b.pump);
        if amount > 0 && b.pump_cost <= self.money && breakers::pump_limit(p, b.pump) > 0 {
            out.push(self.grant(
                from,
                Grant::Boost {
                    cost: b.pump_cost,
                    amount,
                },
            ));
        }
        if let Some(target) = &self.target
            && let Some(plan) = target.plan(g, p, b, 0, self.money)
        {
            out.push(self.grant(
                from,
                Grant::Break {
                    cost: plan.price,
                    count: plan.per,
                },
            ));
        }
    }
}

pub(crate) fn offers(g: &Game, recipient: &Piece, out: &mut Vec<Action>) {
    if !recipient.id.card().has_subtype("icebreaker") {
        return;
    }
    let copy = copies_breakers(recipient);
    let mut binding = None;
    for from in g
        .rig
        .iter()
        .filter(|p| p.faceup && p.host == Some(recipient.uid))
    {
        let program = copy && from.id.card().has_subtype("icebreaker");
        if !program && !definition(from.id).is_some_and(|d| !d.grants_host.is_empty()) {
            continue;
        }
        let b = binding.get_or_insert_with(|| Binding {
            game: g,
            recipient,
            target: g.run.as_ref().and_then(|r| breakers::Target::new(g, r)),
            money: pay::ability(g, recipient.uid),
        });
        if program {
            b.program(from, out);
        } else {
            b.abilities(from, true, out);
        }
    }
}

pub(super) fn activate(g: &mut Game, uid: Uid, from: Uid, grant: Grant) -> Result<()> {
    g.passed = false;
    let print = g.piece(from).ok_or("Missing grantor")?.id;
    match grant {
        Grant::Ability(index) => {
            let a = ability(g, uid, from, index).ok_or("Missing granted activation")?;
            if a.encounter().is_some() {
                breakers::bound_ability(g, uid, from, index, a)
            } else {
                crate::runner::paid::resolve_bound(g, uid, index, a)
            }
        }
        Grant::Boost { cost, amount } => {
            let Some(d) = definition(print) else {
                return Err("Missing booster");
            };
            if d.breaker.is_none_or(|b| b.pump.counter().is_some())
                || d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        Modifier::StealthPump(_)
                            | Modifier::MixedStealthPump { .. }
                            | Modifier::ManualPump(_)
                            | Modifier::BoostAndBreak { .. }
                    )
                })
            {
                return breakers::bound_pump(g, uid, from, cost, amount);
            }
            pay::ability_pay(g, uid, cost)?;
            g.note_boost(uid);
            let retained = d.modifiers.contains(&Modifier::RunLongStrength) || g.pump_lasts(uid);
            if let Some(r) = &mut g.run {
                if retained {
                    r.breaks.strengthen(uid, amount)?;
                } else if r.phase == Window::EncounterIce {
                    r.breaks.encounter_bonus(uid, amount)?;
                }
            }
            Ok(())
        }
        Grant::Break { cost, count } => {
            let b = breakers::breaker(g, print).ok_or("Missing granted interface")?;
            pay::ability_pay(g, uid, cost)?;
            if let BreakPayment::Virus(n) = b.payment {
                return crate::runner::virus::spend(
                    g,
                    uid,
                    n,
                    crate::runner::virus::Then::Break(count),
                );
            }
            breakers::pay_interface(g, uid, b.payment)?;
            breakers::select(g, uid, count)?;
            if b.fixed_batch
                && let Some(s) = current(g)?.breaking.as_mut()
            {
                s.exact = true;
            }
            Ok(())
        }
        Grant::Interface => {
            let terms = g
                .manual_interface(from, false)
                .ok_or("Missing granted interface")?;
            interface::activate_with(g, uid, false, terms)
        }
        Grant::PerRow { index, cost, count } => breakers::per_row(g, uid, from, index, cost, count),
    }
}
