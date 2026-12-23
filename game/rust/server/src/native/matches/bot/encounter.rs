//! Evaluate projected consequences, never the localized text or row order.
use super::*;

impl Seat<'_> {
    fn ice(&self) -> Option<&Value> {
        let run = &self.view["run"];
        run.get("temporaryIce").or_else(|| {
            cards(&self.server(text(&run["server"]))["ice"])
                .iter()
                .find(|p| p["uid"] == run["ice"])
        })
    }

    fn row_damage(&self, row: &Value) -> i64 {
        let risk = &row["subEffect"];
        if row["broken"] == true || row["fired"] == true || risk["safeToFire"] == true {
            return 0;
        }
        number(&risk["damage"])
            + if risk["damagePerTag"] == true {
                number(&self.view["runner"]["tags"])
            } else {
                0
            }
    }

    pub(super) fn unbroken_damage(&self, ice: &Value) -> i64 {
        cards(&ice["subs"])
            .iter()
            .map(|row| self.row_damage(row))
            .sum()
    }

    /// An escape offered between rows is independent from movement after
    /// the ice. Only the remaining rows of THIS encounter are relevant.
    pub(super) fn escape_hit(&self) -> bool {
        self.ice().is_some_and(|ice| {
            let hit = self.unbroken_damage(ice);
            hit > 0
                && (hit >= self.hand.len() as i64
                    || self.level == ARCHITECT
                        && hit + 1 >= self.hand.len() as i64
                        && self.clicks == 0)
        })
    }

    pub(super) fn threat(&self, row: &Value) -> i64 {
        let risk = &row["subEffect"];
        if row["broken"] == true || row["fired"] == true || risk["safeToFire"] == true {
            return 0;
        }
        let damage = self.row_damage(row);
        if damage > self.hand.len() as i64 {
            return 150;
        }
        if risk["end"] == "run" || risk["noSteal"] == true {
            return 90;
        }
        if risk["core"] == true || risk["trash"] == true {
            return 62;
        }
        if damage > 0 {
            return 28 + damage * 8;
        }
        if risk["tag"] == true {
            return if self.clicks == 0 { 56 } else { 31 };
        }
        if risk["end"].is_string() || risk["noSpend"] == true {
            return 32;
        }
        if risk["credit"] == true {
            return 7 + number(&risk["creditLoss"]) * 4;
        }
        12
    }

    pub(super) fn ice_threat(&self, ice: &Value) -> i64 {
        let rows = cards(&ice["subs"]);
        if rows.is_empty() {
            return 13;
        }
        if self.unbroken_damage(ice) > self.hand.len() as i64 {
            return 150;
        }
        rows.iter().map(|s| self.threat(s)).max().unwrap_or(0)
    }

    pub(super) fn full_break(&self, action: &Value) -> i64 {
        let price = cost(action);
        let risk = self.ice().map_or(90, |ice| self.ice_threat(ice));
        if self.level > APPRENTICE && (risk == 0 || price * 5 > risk && risk < 60) {
            return 0;
        }
        let counters =
            number(&action["breakCounter"]["count"]) + number(&action["counterBoost"]["count"]);
        210 - price.min(35) * 2 - counters.min(12)
    }
    pub(super) fn partial_break(&self, action: &Value) -> i64 {
        let risk = self.ice().map_or(90, |ice| self.ice_threat(ice));
        if risk == 0 {
            return 0;
        }
        let clicks = number(&action["breakQuote"]["clicks"]);
        if self.level > APPRENTICE && risk < 30 && (clicks > 0 || cost(action) > 1) {
            return 0;
        }
        113 - cost(action).min(12) - clicks * 2 + number(&action["breakCount"]).min(6)
    }

    pub(super) fn jack_out(&self) -> i64 {
        if self.corp() {
            return 0;
        }
        let run = &self.view["run"];
        if run["noAccess"] == true || run["noSteal"] == true {
            return 107;
        }
        let site = self.server(text(&run["server"]));
        let ahead = number(&run["traversal"]["iceAhead"]).max(0) as usize;
        let budget = self.credits + number(&run["credits"]);
        let ice = cards(&site["ice"]);
        if self
            .passage(&ice[..ahead.min(ice.len())], budget, self.hand.len() as i64)
            .is_none()
        {
            119
        } else {
            0
        }
    }
}
