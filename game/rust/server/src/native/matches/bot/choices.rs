//! Settlement, access and paid choices. Never rely on the printed position
//! of an answer, or infer a hidden bid from the stored game.
use super::*;

impl Seat<'_> {
    fn contest(&self, a: &Value) -> Option<i64> {
        let bid = a["mode"].as_i64()?;
        if let Some(trace) = self.view.get("traceBid") {
            let base = number(&trace["base"]);
            let link = number(&trace["link"]);
            let needed = if self.corp() {
                // The Corp must exceed link. On the first bid, guarantee
                // success against the visible bank if the stake warrants it.
                let bank =
                    number(&self.view["runner"]["credits"]) + number(&self.view["run"]["credits"]);
                let defense = trace["runner"].as_i64().unwrap_or(bank);
                link + defense + 1 - base
            } else {
                let attack = trace["corp"]
                    .as_i64()
                    .unwrap_or_else(|| number(&self.view["corp"]["credits"]));
                base + attack - link
            }
            .max(0);
            // If all bids lose, keep the bank. A tie evades the trace.
            let stake = if self.level == APPRENTICE {
                2
            } else if self.level == ARCHITECT {
                8
            } else {
                5
            };
            return Some(if bid == needed && bid <= stake {
                120
            } else {
                60 - bid
            });
        }
        if let Some(psi) = self.view.get("psiBid") {
            let own = if self.corp() { "corp" } else { "runner" };
            let other = if self.corp() { "runner" } else { "corp" };
            let available = &psi["available"];
            let cap = number(&available[own]).min(psi["limit"].as_i64().unwrap_or(2));
            let target = if cap == 0 || self.level == APPRENTICE {
                0
            } else if number(&available[other]) == 0 {
                i64::from(self.corp())
            } else {
                (number(&self.view["turn"]) + self.credits + i64::from(self.corp())) % (cap + 1)
            };
            return Some(100 - (bid - target).abs());
        }
        let suggested = cards(&self.view["funding"]["sources"])
            .iter()
            .find_map(|s| s["suggested"].as_i64())?;
        Some(100 - (bid - suggested).abs())
    }

    fn access(&self, a: &Value) -> i64 {
        let accessed = &self.view["accessing"];
        match text(&a["access"]) {
            "steal" => 400,
            "leave" => 75,
            "trash" => {
                let price = cost(a);
                let threat = rules(accessed).is_some_and(income)
                    || printed(accessed).is_some_and(|c| c.kind == Kind::Upgrade);
                if a["accessSource"].is_string() && !threat {
                    return 46;
                }
                if !threat && price >= self.credits && price > 0 {
                    return 45;
                }
                if threat { 118 - price } else { 95 - price * 4 }
            }
            _ => 0,
        }
    }

    fn discard(&self, a: &Value) -> i64 {
        if agenda(a) {
            return 0;
        }
        let name = text(&a["id"]);
        if self.installed(name) || self.hand.iter().filter(|n| n["id"] == name).count() > 1 {
            return 87;
        }
        if rules(a).is_some_and(income) && self.credits < 5 {
            return 14;
        }
        if printed(a).is_some_and(|p| p.kind == Kind::Ice || p.has_subtype("icebreaker")) {
            return 27;
        }
        54
    }

    pub(super) fn choice(&self, a: &Value) -> Option<i64> {
        if a["access"].is_string() {
            return Some(self.access(a));
        }
        if !matches!(text(&a["kind"]), "choice" | "select" | "discard") {
            return None;
        }
        if let Some(bid) = self.contest(a) {
            return Some(bid);
        }
        let purpose = text(&a["pickPurpose"]);
        let mode = text(&a["mode"]);
        if self.corp()
            && !mode.is_empty()
            && let Some(d) = rules(&self.view["focus"])
            && d.ai
                .iter()
                .any(|h| matches!(h,Hint::DamagePerTag {mode:id,..} if mode==*id))
        {
            let hit = self.strike(&self.view["focus"], d, number(&self.view["runner"]["tags"]));
            return Some(
                if hit.damage > cards(&self.view["runner"]["hand"]).len() as i64 || hit.damage >= 3
                {
                    133
                } else {
                    0
                },
            );
        }
        if a["subIndex"].is_number() {
            let danger = self.threat(a);
            return Some(if danger > 0 { 102 + danger } else { 0 });
        }
        if purpose == "jackOut" && a["answer"] == true && self.escape_hit() {
            return Some(225);
        }
        if purpose == "preventDamage" {
            let amount = a["mode"]
                .as_i64()
                .unwrap_or_else(|| i64::from(a["answer"] == true));
            return Some(100 + amount);
        }
        if purpose == "discard" || a["kind"] == "discard" {
            return Some(self.discard(a));
        }
        if purpose == "run" && mode != "decline" && !mode.is_empty() {
            return Some(self.run(mode, 0));
        }
        if a["answer"] == true && matches!(purpose, "removeTags" | "preventTags") {
            return Some(124);
        }
        if a["answer"] == false || matches!(mode, "decline" | "done") {
            return Some(96);
        }
        if matches!(purpose, "advance" | "access") && agenda(a) {
            return Some(128);
        }
        if purpose == "install" && self.corp() && agenda(a) {
            return Some(117);
        }
        if matches!(purpose, "recover" | "install" | "search") && rules(a).is_some_and(income) {
            return Some(110);
        }
        if mode == "gain" || mode == "pay" {
            return Some(94);
        }
        if mode == "draw" && self.hand.len() < 3 {
            return Some(95);
        }
        Some(30)
    }
}
