//! Printed click and paid abilities, including hosted programs.
use super::*;
use trace7_live::manual::{
    cards::{Ability, RunnerEffect, Target},
    view::ability_mode,
};

fn counter(piece: &Value, name: &str) -> i16 {
    piece["counters"][name]
        .as_i64()
        .and_then(|v| v.try_into().ok())
        .unwrap_or(0)
}

fn missing_counter(piece: &Value, cost: Cost) -> Option<Value> {
    let (name, key, n) = match cost {
        Cost::Virus(n) => (
            "virus",
            if n == 1 {
                "{n} virus counter"
            } else {
                "{n} virus counters"
            },
            n,
        ),
        Cost::Power(n) => (
            "power",
            if n == 1 {
                "{n} power counter"
            } else {
                "{n} power counters"
            },
            n,
        ),
        _ => return None,
    };
    (counter(piece, name) < i16::from(n)).then(|| {
        json!({
            "key":"Requires {0} on this card.","args":{"0":{"key":key,"args":{"n":n}}}
        })
    })
}

impl Seat<'_> {
    fn printed_requirement(
        &self,
        slot: &str,
        piece: &Value,
        a: &Ability,
        host: Option<&Value>,
    ) -> Option<Value> {
        if piece["facedown"] == true {
            return Some(msg("Abilities require this card to be rezzed."));
        }
        if let Cost::Click(n) | Cost::ClickAndTrash(n) = a.cost {
            if let Some(reason) = self.click_reason(None, n.into()) {
                return Some(reason);
            }
        } else if !self.view["window"].is_string() {
            return Some(msg("Requires priority in a paid ability window."));
        }
        if self.phase != "encounter-ice"
            && (matches!(a.cost, Cost::Virus(_) | Cost::Power(_) | Cost::TakeTags(_))
                || matches!(
                    a.effects,
                    [Effect::Runner(RunnerEffect::TrashEncounteredIce { .. })]
                ))
        {
            return Some(msg("Only while encountering ice."));
        }
        if a.once
            && self
                .game
                .installed()
                .any(|q| q.used == Some(self.game.serial) && self.game.handle(q) == slot)
        {
            return Some(msg("Already used this turn."));
        }
        match a.effects {
            [Effect::StartRun(spec)] if spec.target == Target::UnrunCentral => {
                ["hq", "rd", "archives"]
                    .iter()
                    .all(|s| self.game.ran.iter().any(|id| id == *s))
                    .then(|| msg("You have run every central server this turn."))
            }
            [Effect::Runner(RunnerEffect::BreakHost(_) | RunnerEffect::BreakAny(_))] => {
                if host.is_some_and(|h| self.view["run"]["ice"] != h["uid"]) {
                    return Some(msg("Only on the ice hosting this card."));
                }
                self.break_restriction(piece, self.encountered_ice()?)
            }
            [Effect::Runner(RunnerEffect::TrashEncounteredIce { maximum })] => {
                let threshold = i64::from(*maximum);
                if self.encountered_ice()?["strength"].as_i64()? > threshold {
                    return Some(
                        json!({"key":"Requires ice with strength {0} or less.","args":{"0":threshold}}),
                    );
                }
                None
            }
            [Effect::Corp(trace7_live::manual::cards::CorpEffect::RemoveTagAndEndRun)] => {
                let run = &self.view["run"];
                if run.is_null()
                    || rows(&self.view["servers"]).iter().any(|s| {
                        s["id"] == run["server"]
                            && rows(&s["root"]).iter().any(|p| p["uid"] == slot)
                    })
                {
                    return Some(msg("Only during a run on another server."));
                }
                (self.view["runner"]["tags"] == 0).then(|| msg("The Runner must be tagged."))
            }
            _ => None,
        }.or_else(|| {
            let (Cost::Pay(cost) | Cost::TrashAndPay(cost)) = a.cost else {
                return None;
            };
            let price = u64::try_from(cost).ok()?;
            let available = self.ability_credits(piece)?;
            (price > available).then(|| short(credits(price), credits(available)))
        })
    }

    pub(super) fn abilities(
        &mut self,
        slot: &str,
        piece: &Value,
        print: PrintId,
        host: Option<&Value>,
    ) {
        let Some(d) = definition(print) else { return };
        for a in d.abilities {
            if matches!(a.cost, Cost::Expend { .. }) {
                continue;
            }
            let mode = ability_mode(a);
            if rows(&self.view["actions"]).iter().any(|row| {
                row["card"] == slot
                    && row["kind"] == "ability"
                    && row["abilityMode"].as_str() == mode.map(|(name, _)| name)
            }) {
                continue;
            }
            let target = self.printed_requirement(slot, piece, a, host);
            let can_highlight = target.is_none() && self.priority && self.phase == "encounter-ice";
            let Some(reason) = target
                .or_else(|| missing_counter(piece, a.cost))
                .or_else(|| {
                    (!self.priority).then(|| msg("Requires priority in a paid ability window."))
                })
            else {
                continue;
            };
            let terms = ability_terms(a, counter(piece, "credit"), counter(piece, "virus"));
            if terms.is_null() {
                continue;
            }
            let is_break = matches!(
                a.effects,
                [Effect::Runner(
                    RunnerEffect::BreakHost(_) | RunnerEffect::BreakAny(_)
                )]
            );
            let ice = &self.view["run"]["ice"];
            let hint = self.add(slot, if is_break { "break" } else { "" }, terms, reason);
            if let Some((name, order)) = mode {
                hint["abilityMode"] = name.into();
                hint["abilityOrder"] = order.into();
            }
            if can_highlight && ice.is_string() {
                if is_break {
                    hint["encounterBreak"] = ice.clone();
                } else if matches!(a.cost, Cost::Virus(_)) {
                    hint["encounterAbility"] = ice.clone();
                }
            }
        }
    }
}
