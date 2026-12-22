//! A deterministic opponent for the manual controller. Only a projected
//! acting-seat menu enters this module. In particular, a missing card ID
//! never gets resolved against a private server slot or a deck registration.
use serde_json::Value;
use trace7_live::manual::{Card, Kind, card, id};

fn cards(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn printed(name: &Value) -> Option<&'static Card> {
    id(name.as_str()?).ok().map(card)
}

fn subtype(card: &Card, kind: &str) -> bool {
    card.subtypes.iter().any(|s| s == kind)
}

fn agenda(id: &Value) -> bool {
    printed(id).is_some_and(|p| p.kind == Kind::Agenda)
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

    fn has_breaker(&self, ice: &Card) -> bool {
        cards(&self.view["rig"])
            .iter()
            .filter_map(|p| printed(&p["id"]))
            .any(|p| {
                subtype(p, "icebreaker")
                    && (subtype(p, "ai")
                        || [
                            ("sentry", "killer"),
                            ("code gate", "decoder"),
                            ("barrier", "fracter"),
                        ]
                        .iter()
                        .any(|&(t, b)| subtype(ice, t) && subtype(p, b)))
            })
    }

    fn defend(&self, face: &Card, name: &str) -> i64 {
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
                if root.iter().any(|piece| agenda(&piece["id"])) {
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
            Kind::Asset
                if root.is_empty()
                    && matches!(
                        face.id.as_str(),
                        "regolith_mining_license" | "nico_campaign"
                    ) =>
            {
                77
            }
            Kind::Operation if face.id == "predictive_planogram" && self.credits < 5 => 92,
            _ => 0,
        }
    }

    fn play(&self, action: &Value, face: &Card) -> i64 {
        let cost = number(&action["creditCost"]);
        if face.side.is_corp() && cost > self.credits {
            return 0;
        }
        match face.id.as_str() {
            "hedge_fund" | "government_subsidy" | "sure_gamble" => 124,
            "creative_commission" if self.clicks == 1 || self.credits < 3 => 121,
            _ if face.side.is_corp() => self.defend(face, text(&action["server"])),
            _ if self.installed(&face.id) => 0,
            "telework_contract" | "daily_casts" => 98,
            "pennyshaver" | "docklands_pass" | "verbal_plasticity" => 74,
            "vrcation" if self.hand.len() <= 3 => 95,
            _ if subtype(face, "icebreaker") => {
                // Manual installs can require trashing an existing program.
                let rig = &self.view["runner"];
                if number(&rig["memory"]) + i64::from(face.memory.unwrap_or(0))
                    > number(&rig["maxMemory"])
                {
                    0
                } else if subtype(face, "ai") {
                    78
                } else {
                    95 - cost
                }
            }
            _ => 0,
        }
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
                    .any(Value::is_null) =>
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
                    && printed(&p["id"]).is_some_and(|ice| !self.has_breaker(ice))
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
            return match printed(&action["id"]) {
                Some(c) if c.kind == Kind::Agenda => 0,
                Some(_)
                    if self.installed(name)
                        || self.hand.iter().filter(|n| **n == name).count() > 1 =>
                {
                    85
                }
                Some(c) if c.kind == Kind::Ice || subtype(c, "icebreaker") => 28,
                _ => 54,
            };
        }
        if matches!(purpose, "advance" | "access") && agenda(&action["id"]) {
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
            "advance" if agenda(&action["id"]) => 155,
            "rez" => match printed(&action["id"]) {
                Some(c) if c.kind == Kind::Ice => 160,
                Some(c) if matches!(c.id.as_str(), "regolith_mining_license" | "nico_campaign") => {
                    90
                }
                _ => 0,
            },
            "dynamic-ability" if action["dynamic"] == "auto-pump-and-break" => {
                185 - number(&action["creditCost"])
            }
            "ability" if number(&action["breakCount"]) > 0 => 102,
            "ability"
                if self.view["phase"] == "action"
                    && matches!(
                        text(&action["id"]),
                        "regolith_mining_license" | "telework_contract"
                    ) =>
            {
                103
            }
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
            "play" => printed(&action["id"]).map_or(0, |face| self.play(action, face)),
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
mod tests {
    use super::*;
    use trace7_live::manual::{ManualMatch, registered};

    #[test]
    fn never_repeat_a_free_ability_when_the_window_can_close() {
        use serde_json::json;
        let mut board = json!({
            "side":"runner", "phase":"movement",
            "actions":[{"kind":"ability"},{"kind":"continue"}]
        });
        assert_eq!(choose(&board, ARCHITECT), Ok(1));
        board["actions"] = json!([
            {"kind":"choice","pickPurpose":"optional","answer":true},
            {"kind":"choice","pickPurpose":"optional","answer":false}
        ]);
        assert_eq!(choose(&board, ARCHITECT), Ok(1));
    }

    #[test]
    fn both_seats_finish_registered_games_from_their_own_views() {
        for (corp, runner, level) in [
            ("starter-corp", "starter-runner", 0),
            ("boosted-corp", "boosted-runner", 1),
            ("built", "conduit", 2),
            ("mirror", "docklands", 2),
        ] {
            let mut game = ManualMatch::new(
                "native-solo",
                registered(corp).unwrap(),
                registered(runner).unwrap(),
            )
            .unwrap();
            let mut runs = 0;
            for _ in 0..1500 {
                let actor = game.trusted_game().side;
                let Some(board) = game.view(actor) else { break };
                let choice = choose(&board, level).unwrap();
                runs += usize::from(board["actions"][choice]["kind"] == "run");
                game.apply(actor, game.revision(), choice)
                    .unwrap_or_else(|e| {
                        panic!(
                            "{corp} rev {} {}: {e}",
                            game.revision(),
                            board["actions"][choice]
                        )
                    });
            }
            assert!(runs > 0);
            assert!(
                game.trusted_game().winner.is_some(),
                "{corp} stalled at turn {}",
                game.trusted_game().turn
            );
        }
    }
}
