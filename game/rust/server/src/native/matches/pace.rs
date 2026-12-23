//! A step ends after the opponent finishes a visible play. Private
//! selections and passes cannot by themselves disclose a new boundary.
use super::{Match, Point, Side};
use serde_json::{Value, json};

fn visible(view: &Value) -> bool {
    view["events"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|e| match e["kind"].as_str() {
            Some("turn" | "look" | "resolve" | "mulligan" | "order") => false,
            Some("draw") => e["cause"]["rule"] != "turn",
            Some("effect") => !matches!(
                e["type"].as_str(),
                Some("system" | "audit" | "handLimit" | "funding")
            ),
            _ => true,
        })
}

impl Match {
    pub(in crate::native::matches) fn paused_from(&self) -> Option<i32> {
        let played = self.option("opponentMove");
        if self.winner.is_some()
            || self.option("opponentSteps") != true
            || played["at"] != self.revision
            || played["pending"] == true
        {
            return None;
        }
        i32::try_from(played["from"].as_i64()?).ok()
    }

    pub(in crate::native::matches) fn pace(
        &mut self,
        actor: Side,
        preference: bool,
        previous: &Point,
        next: &Point,
    ) {
        if self.option("room").is_string() {
            return;
        }
        let bot = if self.owner(actor) == "AI" {
            actor
        } else {
            actor.other()
        };
        if self.owner(bot) != "AI" {
            return;
        }
        let human = bot.other() as usize;
        let prior = self
            .settings
            .remove("opponentMove")
            .filter(|p| p["at"] == self.revision - 1);
        let view = &next.views[human];
        if self.winner.is_some() || view["decision"] != bot.name() {
            return;
        }
        if preference {
            if let Some(mut moved) = prior {
                moved["at"] = self.revision.into();
                self.settings.insert("opponentMove".into(), moved);
            }
            return;
        }
        if bot != actor || previous.views[human]["phase"] == "mulligan" {
            return;
        }
        let from = if let Some(p) = prior.filter(|p| p["pending"] == true) {
            p["from"].clone()
        } else if visible(view) {
            next.parent.into()
        } else {
            return;
        };
        self.settings.insert(
            "opponentMove".into(),
            json!({"from":from,"at":self.revision,"pending":view["phase"]=="choice"}),
        );
    }
}
