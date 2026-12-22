//! A deterministic opponent for the manual controller. Only a projected
//! acting-seat menu enters this module. In particular, a missing card ID
//! never gets resolved against a private server slot or a deck registration.
use serde_json::Value;
use trace7_live::manual::cards::{
    Class, Definition,
    ai::{Hint, Payout},
    definition,
};
use trace7_live::manual::{Card, Kind, PrintId, id};

fn cards(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn print(piece: &Value) -> Option<PrintId> {
    id(piece["id"].as_str()?).ok()
}

fn printed(piece: &Value) -> Option<&'static Card> {
    print(piece).map(PrintId::card)
}

fn agenda(piece: &Value) -> bool {
    printed(piece).is_some_and(|c| c.kind == Kind::Agenda)
}

fn deferred_income(d: &Definition) -> bool {
    d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome))
}

const APPRENTICE: u8 = 0;
const ARCHITECT: u8 = 2;

struct Seat<'a> {
    view: &'a Value,
    hand: &'a [Value],
    credits: i64,
    clicks: i64,
    level: u8,
}

impl Seat<'_> {
    fn server(&self, name: &str) -> &Value {
        cards(&self.view["servers"])
            .iter()
            .find(|s| s["id"] == name)
            .unwrap_or(&Value::Null)
    }

    fn installed(&self, id: &str) -> bool {
        cards(&self.view["rig"])
            .iter()
            .any(|piece| piece["id"] == id)
    }

    fn stored_credits(&self, uid: &str) -> i64 {
        cards(&self.view["rig"])
            .iter()
            .chain(
                cards(&self.view["servers"])
                    .iter()
                    .flat_map(|s| cards(&s["root"])),
            )
            .find(|p| p["uid"] == uid)
            .map_or(0, |p| number(&p["counters"]["credit"]))
    }

    fn profitable_ability(&self, action: &Value) -> bool {
        let Some(d) = print(action).and_then(definition) else {
            return false;
        };
        let Some(uid) = action["card"].as_str() else {
            return false;
        };
        d.ai.iter().any(|hint| {
            let Hint::EconomyAction { mode, payout } = *hint else {
                return false;
            };
            if mode != action["abilityMode"].as_str() {
                return false;
            }
            match payout {
                Payout::FromCounters(limit) => self.stored_credits(uid).min(i64::from(limit)) > 1,
                Payout::TakeAllPlus(extra) => self.stored_credits(uid) + i64::from(extra) > 1,
                // A repeatable payout must not crowd out every run.
                Payout::Fixed(n) => n > 1 && self.credits < 5,
            }
        })
    }

    fn has_breaker(&self, ice: &Card) -> bool {
        cards(&self.view["rig"])
            .iter()
            .filter_map(print)
            .filter_map(definition)
            .filter_map(|d| d.breaker)
            .any(|b| b.class.subtype().is_none_or(|s| ice.has_subtype(s)))
    }

    fn defend(&self, face: &Card, d: &Definition, name: &str) -> i64 {
        let target = self.server(name);
        let root = cards(&target["root"]);
        let depth = cards(&target["ice"]).len();
        match face.kind {
            // Score behind existing protection. Never replace an existing
            // root card or install an extra agenda instead of advancing.
            Kind::Agenda if root.is_empty() => {
                if depth > 0 {
                    112 + face.points.unwrap_or(0) as i64
                } else if self.level == ARCHITECT && self.clicks == 1 {
                    0
                } else {
                    82
                }
            }
            Kind::Ice if depth == 0 => {
                if root.iter().any(agenda) {
                    128
                } else if name == "new"
                    && self.level > APPRENTICE
                    && self.hand.iter().any(agenda)
                    && !cards(&self.view["servers"]).iter().any(|s| {
                        text(&s["id"]).starts_with("remote") && cards(&s["root"]).is_empty()
                    })
                {
                    110
                } else if matches!(name, "hq" | "rd") {
                    89
                } else {
                    0
                }
            }
            Kind::Asset if root.is_empty() && deferred_income(d) => 77,
            Kind::Operation
                if d.ai.iter().any(|h| matches!(h, Hint::FlexibleIncome)) && self.credits < 5 =>
            {
                92
            }
            _ => 0,
        }
    }

    fn play(&self, action: &Value, print: PrintId) -> i64 {
        let Some(d) = definition(print) else { return 0 };
        let face = print.card();
        let cost = number(&action["creditCost"]);
        if cost > self.credits {
            return 0;
        }
        for &hint in d.ai {
            match hint {
                // A run that pays out even when stopped can fund the next
                // approach. It still needs a legal destination.
                Hint::RunIncome { after, .. }
                    if i64::from(after) > cost && !cards(&action["runTargets"]).is_empty() =>
                {
                    return 112;
                }
                Hint::Refill {
                    credits,
                    lose_click: false,
                    ..
                } if i64::from(credits) > cost => return 124,
                Hint::Refill {
                    credits,
                    lose_click: true,
                    ..
                } if credits > 0 && (self.clicks == 1 || self.credits < 3) => {
                    return 121;
                }
                Hint::Refill {
                    draw,
                    lose_click: true,
                    ..
                } if draw > 0 && self.hand.len() <= 3 => return 95,
                _ => (),
            }
        }
        if face.side.is_corp() {
            return self.defend(face, d, text(&action["server"]));
        }
        if self.installed(print.name()) {
            return 0;
        }
        if d.ai.iter().any(|h| matches!(h, Hint::EconomyAction { .. })) {
            return 98;
        }
        if let Some(b) = d.breaker {
            let rig = &self.view["runner"];
            return if number(&rig["memory"]) + i64::from(face.memory.unwrap_or(0))
                > number(&rig["maxMemory"])
            {
                0
            } else if b.class == Class::Any {
                78
            } else {
                95 - cost
            };
        }
        if d.ai.iter().any(|h| {
            matches!(
                h,
                Hint::DeferredIncome | Hint::RunFunding | Hint::ExtraAccess | Hint::ExtraDraw
            )
        }) {
            return 74;
        }
        0
    }

    fn run(&self, name: &str) -> i64 {
        let target = self.server(name);
        // Rotate central targets as clicks are spent. A protected remote
        // can still be worth the risk once the Corp starts advancing it.
        let rd = (number(&self.view["turn"]) + self.clicks) % 2 == 0;
        let value = match name {
            "archives"
                if cards(&self.view["corp"]["discard"])
                    .iter()
                    .any(|p| p["id"].is_null()) =>
            {
                80
            }
            "archives" => 0,
            "hq" if cards(&self.view["corp"]["hand"]).is_empty() => 0,
            "rd" | "hq" if rd == (name == "rd") => 83,
            "rd" | "hq" => 74,
            _ => cards(&target["root"])
                .iter()
                .map(|p| {
                    if number(&p["counters"]["advancement"]) > 0 {
                        129
                    } else if p["id"].is_null() {
                        97
                    } else {
                        62
                    }
                })
                .max()
                .unwrap_or(0),
        };
        let risk: i64 = cards(&target["ice"])
            .iter()
            .map(|p| {
                if self.level == APPRENTICE {
                    8
                } else if self.level == ARCHITECT
                    && printed(p).is_some_and(|ice| !self.has_breaker(ice))
                {
                    60
                } else if self.credits < 4 {
                    35
                } else {
                    14
                }
            })
            .sum();
        value - risk
    }

    fn selection(&self, action: &Value) -> i64 {
        let purpose = text(&action["pickPurpose"]);
        let mode = text(&action["mode"]);
        // Completion and refusal outrank optional repeatable effects. The
        // breaker menu can target an unbroken subroutine before Done.
        if action["subIndex"].is_number() {
            return 104;
        }
        if matches!(mode, "decline" | "done") || action["answer"] == false {
            return 96;
        }
        if action["answer"] == true && matches!(purpose, "preventDamage" | "removeTags") {
            return 99;
        }
        if mode == "gain" || mode == "pay" {
            return 94;
        }
        if purpose == "discard" {
            let name = text(&action["id"]);
            return match printed(action) {
                Some(c) if c.kind == Kind::Agenda => 0,
                Some(_)
                    if self.installed(name)
                        || self.hand.iter().filter(|n| n["id"] == name).count() > 1 =>
                {
                    85
                }
                Some(c) if c.kind == Kind::Ice || c.has_subtype("icebreaker") => 28,
                _ => 54,
            };
        }
        if matches!(purpose, "advance" | "access") && agenda(action) {
            return 98;
        }
        30
    }

    // Only compare priorities within one menu. Passing wins over unknown
    // activations. Immediate scoring or stealing takes precedence over setup.
    fn rank(&self, action: &Value) -> i64 {
        let kind = text(&action["kind"]);
        match text(&action["access"]) {
            "steal" => return 300,
            "trash"
                if number(&action["creditCost"]) < self.credits || action["creditCost"] == 0 =>
            {
                return 90;
            }
            "leave" => return 75,
            _ => {}
        }
        match kind {
            "keep"
                if self.level > APPRENTICE
                    && self.hand.iter().filter(|c| agenda(c)).count() > 2 =>
            {
                0
            }
            "keep" => 100,
            "mulligan" => 50,
            "score" => 300,
            "advance" if agenda(action) => 155,
            "rez" => match printed(action) {
                Some(c) if c.kind == Kind::Ice => 160,
                Some(_)
                    if print(action)
                        .and_then(definition)
                        .is_some_and(deferred_income) =>
                {
                    90
                }
                _ => 0,
            },
            "dynamic-ability" if action["dynamic"] == "auto-pump-and-break" => {
                185 - number(&action["creditCost"])
            }
            "ability" if number(&action["breakCount"]) > 0 => 102,
            "ability" if self.view["phase"] == "action" && self.profitable_ability(action) => 103,
            "continue" | "end-turn" => 60,
            "credit" if self.credits < 3 => 101,
            "credit" => 46,
            "draw" if self.view["side"] == "runner" && self.hand.len() < 3 => 108,
            "draw" if self.view["side"] == "runner" && self.hand.len() < 5 && self.credits >= 4 => {
                72
            }
            "draw"
                if self.view["side"] == "corp"
                    && self.hand.len() < 4
                    && number(&self.view["corp"]["deck"]) > 6 =>
            {
                62
            }
            "play" => print(action).map_or(0, |face| self.play(action, face)),
            "run" => self.run(text(&action["server"])),
            "remove-tag" => 132,
            "trash-resource" if self.level > APPRENTICE => 104,
            "select" | "choice" => self.selection(action),
            // A free ability can leave the same priority menu open forever.
            // Prefer the explicit pass unless we know the action progresses.
            _ => 0,
        }
    }
}

pub(super) fn choose(board: &Value, level: u8) -> Result<usize, String> {
    let seat = match board["side"].as_str() {
        Some("corp") => &board["corp"],
        Some("runner") => &board["runner"],
        _ => return Err("Missing acting seat".into()),
    };
    let bot = Seat {
        view: board,
        hand: cards(&seat["hand"]),
        credits: number(&seat["credits"]),
        clicks: number(&seat["clicks"]),
        level,
    };
    // max_by_key keeps the last tie. Reverse once to preserve menu order.
    cards(&board["actions"])
        .iter()
        .enumerate()
        .rev()
        .max_by_key(|(_, a)| bot.rank(a))
        .map(|(i, _)| i)
        .ok_or_else(|| "Missing acting menu".into())
}

#[cfg(test)]
mod tests;
