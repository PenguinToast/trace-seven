//! The opponent receives only an acting seat's projection. All tactical
//! estimates derive from this menu, public board facts and visible prints.
//! A missing id never gets resolved against a deck, a private slot or a log.
mod choices;
mod corp;
mod encounter;
mod runner;
mod tactics;

use serde_json::Value;
use trace7_live::manual::cards::{
    Class, Definition, Effect, Modifier,
    ai::{Hint, Payout},
    definition,
};
use trace7_live::manual::{Card, Kind, PrintId, id};

const APPRENTICE: u8 = 0;
const ARCHITECT: u8 = 2;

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
    // The rules expose seenId to the Runner for previously identified
    // facedown copies. It is forgotten when the handle is anonymized.
    id(piece["id"].as_str().or_else(|| piece["seenId"].as_str())?).ok()
}
fn printed(piece: &Value) -> Option<&'static Card> {
    print(piece).map(PrintId::card)
}
fn rules(piece: &Value) -> Option<&'static Definition> {
    print(piece).and_then(definition)
}
fn agenda(piece: &Value) -> bool {
    printed(piece).is_some_and(|c| c.kind == Kind::Agenda)
}
fn counter(piece: &Value, key: &str) -> i64 {
    number(&piece["counters"][key])
}
fn cost(action: &Value) -> i64 {
    number(&action["creditCost"])
}
fn income(d: &Definition) -> bool {
    d.ai.iter().any(|h| {
        matches!(
            h,
            Hint::DeferredIncome
                | Hint::EconomyAction { .. }
                | Hint::FlexibleIncome
                | Hint::Refill { credits: 1.., .. }
        )
    })
}
fn near_win(player: &Value, points: i64) -> bool {
    let goal = player["goal"].as_i64().unwrap_or(7);
    number(&player["points"]) + points >= goal
}

struct Seat<'a> {
    view: &'a Value,
    hand: &'a [Value],
    credits: i64,
    clicks: i64,
    level: u8,
}

impl Seat<'_> {
    fn corp(&self) -> bool {
        self.view["side"] == "corp"
    }

    fn server(&self, name: &str) -> &Value {
        cards(&self.view["servers"])
            .iter()
            .find(|s| s["id"] == name)
            .unwrap_or(&Value::Null)
    }

    fn rig(&self) -> impl Iterator<Item = &Value> {
        cards(&self.view["rig"])
            .iter()
            .chain(
                cards(&self.view["servers"])
                    .iter()
                    .flat_map(|s| cards(&s["ice"])),
            )
            .flat_map(|p| std::iter::once(p).chain(cards(&p["hosted"])))
            .filter(|p| p["hostedState"] != "held" && printed(p).is_some_and(|c| !c.side.is_corp()))
    }

    fn installed(&self, id: &str) -> bool {
        self.rig().any(|piece| piece["id"] == id)
    }

    fn profitable_ability(&self, action: &Value) -> bool {
        let Some(d) = rules(action) else { return false };
        let Some(uid) = action["card"].as_str() else {
            return false;
        };
        let balance = || {
            self.rig()
                .chain(
                    cards(&self.view["servers"])
                        .iter()
                        .flat_map(|s| cards(&s["root"])),
                )
                .find(|p| p["uid"] == uid)
                .map_or(0, |p| counter(p, "credit"))
        };
        d.ai.iter().any(|hint| {
            let Hint::EconomyAction { mode, payout } = *hint else {
                return false;
            };
            if mode != action["abilityMode"].as_str() {
                return false;
            }
            match payout {
                Payout::FromCounters(limit) => balance().min(i64::from(limit)) > 1,
                Payout::TakeAllPlus(extra) => balance() + i64::from(extra) > 1,
                Payout::Fixed(n) => n > 1 && self.credits < 5,
            }
        })
    }

    fn redraw(&self) -> bool {
        if self.level == APPRENTICE || self.hand.is_empty() {
            return false;
        }
        if self.corp() {
            let protected = cards(&self.view["servers"])
                .iter()
                .any(|s| !cards(&s["ice"]).is_empty());
            return self.hand.iter().filter(|p| agenda(p)).count() >= 3
                || !protected
                    && !self
                        .hand
                        .iter()
                        .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Ice));
        }
        !self.hand.iter().filter_map(rules).any(|d| {
            income(d)
                || d.ai.iter().any(|h| {
                    matches!(
                        h,
                        Hint::RunIncome { .. } | Hint::ExtraDraw | Hint::Refill { draw: 3.., .. }
                    )
                })
        })
    }

    fn play(&self, action: &Value) -> i64 {
        if action["secondary"] == true || action["playWarning"].is_string() {
            return 0;
        }
        let Some(face) = printed(action) else {
            return 0;
        };
        let Some(d) = rules(action) else {
            return 0;
        };
        let price = cost(action);
        // The menu already accounts for restricted funds. Never assume
        // that the credits used to install a card can also pay for a run.
        let corp = face.side.is_corp();
        let deck = &self.view[if corp { "corp" } else { "runner" }]["deck"];
        let mut draw = 0;
        let mut gain = 0;
        let mut lose_click = false;
        for effect in d.play {
            match effect {
                Effect::Gain(n) => gain += i64::from(*n),
                Effect::Draw(n) => draw += i64::from(*n),
                Effect::GainAndDraw { credits, cards } => {
                    draw += i64::from(*cards);
                    gain += i64::from(*credits);
                }
                Effect::DamageCost(_, n) | Effect::CyberneticDamage(_, n)
                    if !corp && usize::from(*n) >= self.hand.len() =>
                {
                    return 0;
                }
                Effect::LoseClick => lose_click = true,
                _ => (),
            }
        }
        for &hint in d.ai {
            if let Hint::Refill {
                credits,
                draw: n,
                lose_click: loses,
            } = hint
            {
                gain = gain.max(i64::from(credits));
                draw = draw.max(i64::from(n));
                lose_click |= loses;
            }
        }
        if draw > 0 && deck.as_i64().is_some_and(|n| n < draw + i64::from(corp)) {
            return 0;
        }
        let profit = gain - price;
        if profit > 1 && (!lose_click || self.clicks == 1 || self.credits < 3) {
            return 114 + profit.min(10);
        }
        if draw >= 2 && self.hand.len() <= 3 && (!corp || number(deck) > 7) {
            return 99;
        }
        if corp {
            self.corp_play(action, face, d)
        } else {
            self.runner_play(action, face, d)
        }
    }

    fn rank(&self, action: &Value) -> i64 {
        // Prefer the actual timing decision over an early answer, which
        // can change if the other seat activates a paid ability first.
        if action["earlyAnswer"] == true {
            return -1;
        }
        if let Some(value) = self.choice(action) {
            return value;
        }
        match text(&action["kind"]) {
            "keep" if self.redraw() => 0,
            "keep" => 100,
            "mulligan" => 50,
            "score" if self.lethal_score(action) => 425,
            "score" => 400,
            "advance" if agenda(action) => self.advance(action),
            "rez" => self.rez(action),
            "dynamic-ability" if action["dynamic"] == "auto-pump-and-break" => {
                self.full_break(action)
            }
            "ability" if number(&action["breakCount"]) > 0 => self.partial_break(action),
            "ability" if self.view["phase"] == "action" && self.profitable_ability(action) => 103,
            "ability" if !self.corp() && self.view["phase"] == "action" => {
                self.runner_click(action)
            }
            "continue"
            | "pass"
            | "start-turn"
            | "end-phase-12"
            | "unbroken-subroutines"
            | "start-next-phase" => 60,
            "end-turn" => 40,
            "credit" if self.credits < 3 => 101,
            "credit" if self.credits < 5 => 73,
            "credit" => 49,
            "draw" if !self.corp() && self.hand.len() < 3 => 108,
            "draw" if !self.corp() && self.hand.len() < 5 && self.credits >= 4 => 72,
            "draw"
                if self.corp() && self.hand.len() < 4 && number(&self.view["corp"]["deck"]) > 6 =>
            {
                67
            }
            "play" => self.play(action),
            "run" => self.run(text(&action["server"]), cost(action)),
            "jack-out" => self.jack_out(),
            "remove-tag" => 132,
            "trash-resource" if self.level > APPRENTICE => 104,
            "purge" if action["emptyPurge"] != true => self.purge(),
            "undo" | "concede" | "hold" => -1000,
            // Unknown/free actions may leave the same paid window open.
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
    // Preserve legal menu order on ties.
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
