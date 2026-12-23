//! Score windows, central pressure and damage races from the Corp's seat.
use super::*;

impl Seat<'_> {
    pub(super) fn advance(&self, action: &Value) -> i64 {
        let target = cards(&self.view["servers"])
            .iter()
            .flat_map(|s| cards(&s["root"]))
            .find(|p| p["uid"] == action["card"]);
        let Some(p) = target else {
            return 155;
        };
        let left = number(&p["advancement"]) - counter(p, "advancement");
        let points = printed(p).and_then(|c| c.points).unwrap_or(0) as i64;
        let closes = left <= self.clicks.min(self.credits);
        let wins = near_win(&self.view["corp"], points);
        // Concentrate advances instead of splitting them across remotes.
        if closes && self.lethal_score(p) {
            308
        } else if closes && wins {
            300
        } else if closes {
            195 + points - left
        } else {
            152 + (points - left).clamp(-12, 10)
        }
    }

    pub(super) fn purge(&self) -> i64 {
        if self.level == APPRENTICE {
            return 0;
        }
        let viruses = self.rig().map(|p| counter(p, "virus")).sum::<i64>();
        if viruses >= 5 || viruses >= 3 && near_win(&self.view["runner"], 2) {
            102
        } else {
            0
        }
    }

    fn protected(&self, site: &Value, reserve: i64) -> bool {
        cards(&site["ice"]).iter().any(|p| {
            p["rezzed"] == true
                || printed(p)
                    .is_some_and(|c| i64::from(c.cost.unwrap_or(0)) <= self.credits - reserve)
        })
    }

    pub(super) fn corp_play(&self, action: &Value, face: &Card, d: &Definition) -> i64 {
        let name = text(&action["server"]);
        let target = self.server(name);
        let root = cards(&target["root"]);
        let ice = cards(&target["ice"]);
        let agendas = self.hand.iter().filter(|p| agenda(p)).count();
        let runner = &self.view["runner"];
        let grip = cards(&runner["hand"]).len() as i64;
        match face.kind {
            Kind::Operation => {
                let hit = self.strike(action, d, number(&runner["tags"]));
                if hit.damage > grip {
                    return 345;
                }
                if self.level == ARCHITECT
                    && hit.matters()
                    && self.damage_follow_up(action, grip, hit)
                {
                    return 332;
                }
                if let Some(amount) = d.play.iter().find_map(|e| match e {
                    Effect::AdvancePrevious(n) => Some(i64::from(*n)),
                    _ => None,
                }) {
                    let remaining = self.clicks - action["clickCost"].as_i64().unwrap_or(1);
                    let close = cards(&self.view["servers"])
                        .iter()
                        .flat_map(|s| cards(&s["root"]))
                        .any(|p| {
                            let left = number(&p["advancement"]) - counter(p, "advancement");
                            agenda(p)
                                && p["installedThisTurn"] != true
                                && left >= amount
                                && left - amount <= remaining.min(self.credits - cost(action))
                        });
                    if close {
                        return 241;
                    }
                }
                if hit.damage > 0 && (hit.damage >= 3 || grip - hit.damage < 2) {
                    return 143;
                }
                if hit.tags > 0 && (self.clicks > 1 || hit.tags > 1) {
                    return 111;
                }
                if hit.damage > 0 || d.ai.iter().any(|h| matches!(h, Hint::TagUnlessPay(_))) {
                    return 83;
                }
                if d.trace.is_some() && self.credits - cost(action) > number(&runner["credits"]) {
                    return 99;
                }
                if income(d) && self.credits < 5 { 93 } else { 0 }
            }
            Kind::Agenda
                if root
                    .iter()
                    .all(|q| printed(q).is_some_and(|c| c.kind == Kind::Upgrade)) =>
            {
                let points = i64::from(face.points.unwrap_or(0));
                let price = i64::from(face.advancement.unwrap_or(5));
                if price < self.clicks && price + cost(action) <= self.credits {
                    return if near_win(&self.view["corp"], points) {
                        290
                    } else {
                        168 + points
                    };
                }
                if self.protected(target, 1) {
                    // A 3/2 can wait safely in HQ until the protected lane is ready.
                    return 113 + points + ice.len().min(3) as i64;
                }
                if self.level == APPRENTICE {
                    return 83;
                }
                if !ice.is_empty() {
                    return 72;
                }
                if agendas >= 3 && self.clicks > 1 {
                    77
                } else {
                    0
                }
            }
            Kind::Ice => {
                let price = i64::from(face.cost.unwrap_or(0));
                let affordable = price + cost(action) <= self.credits;
                let live = root.iter().any(agenda);
                let runner_weak = number(&runner["credits"]) < 3;
                let score_lane = cards(&self.view["servers"]).iter().any(|s| {
                    text(&s["id"]).starts_with("remote")
                        && cards(&s["root"]).is_empty()
                        && !cards(&s["ice"]).is_empty()
                });
                let base = if ice.is_empty() {
                    if live {
                        146
                    } else if name == "hq" && agendas >= 2 {
                        125
                    } else if name == "new" && agendas > 0 && !score_lane {
                        115
                    } else if name == "rd" {
                        94
                    } else if name == "hq" {
                        91
                    } else if name == "new" && !score_lane && self.credits >= 5 {
                        76
                    } else {
                        0
                    }
                } else if self.level == ARCHITECT
                    && affordable
                    && ice.len() < 3
                    && self.credits >= 5
                {
                    if live {
                        93
                    } else if name == "rd" || name == "hq" && agendas > 0 {
                        76
                    } else {
                        0
                    }
                } else {
                    0
                };
                if base == 0 {
                    return 0;
                }
                // Place a cheap first layer when the runner can contest the
                // server now. Do not count a bluff as a funded second layer.
                let wall = d.ice.is_some_and(|ice| {
                    ice.subs
                        .iter()
                        .any(|s| matches!(s, trace7_live::manual::cards::Subroutine::EndRun))
                });
                base + if affordable { 5 } else { -17 } + i64::from(wall) * 3 - price.min(9)
                    + i64::from(runner_weak && live)
            }
            Kind::Asset if root.is_empty() && income(d) => {
                if name == "new" {
                    81
                } else if agendas == 0 {
                    80
                } else {
                    0
                }
            }
            Kind::Upgrade if !root.is_empty() && root.iter().any(agenda) && self.credits >= 5 => 78,
            _ => 0,
        }
    }

    pub(super) fn rez(&self, action: &Value) -> i64 {
        let Some(face) = printed(action) else {
            return 0;
        };
        let uid = &action["card"];
        let run = &self.view["run"];
        let site = self.server(text(&run["server"]));
        match face.kind {
            Kind::Ice if run["ice"] == *uid => {
                let threat =
                    cards(&site["root"]).iter().any(agenda) || near_win(&self.view["runner"], 2);
                if self.level == ARCHITECT
                    && !threat
                    && run["server"] == "archives"
                    && !cards(&self.view["corp"]["discard"]).iter().any(agenda)
                    && cost(action) >= self.credits
                {
                    0
                } else {
                    160
                }
            }
            Kind::Ice => 0,
            Kind::Asset if rules(action).is_some_and(income) => {
                if run.is_object() && self.credits - cost(action) < 3 && self.level > APPRENTICE {
                    0
                } else {
                    90
                }
            }
            Kind::Upgrade
                if cards(&site["root"]).iter().any(|q| q["uid"] == *uid)
                    && (cards(&site["root"]).iter().any(agenda)
                        || matches!(text(&run["server"]), "rd" | "hq")) =>
            {
                94
            }
            _ => 0,
        }
    }
}
