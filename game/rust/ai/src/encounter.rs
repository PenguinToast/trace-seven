//! Evaluate projected consequences, never the localized text or row order.
use super::*;

impl Seat<'_> {
    fn ice(&self) -> Option<&Seen> {
        self.view.run.as_ref()?.ice.as_ref()
    }
    fn row_damage(&self, row: &Row) -> i64 {
        let risk = &row.effect;
        if row.broken || row.fired || risk.safe_to_fire {
            return 0;
        }
        risk.damage.unwrap_or_default()
            + if risk.damage_per_tag {
                self.view.runner.tags
            } else {
                0
            }
    }

    pub(super) fn unbroken_damage(&self, ice: &Seen) -> i64 {
        ice.subs.iter().map(|row| self.row_damage(row)).sum()
    }

    /// The current damage has already been applied. Emptying the grip is
    /// survivable if the last remaining hit leaves no further exposure.
    pub(super) fn escape_hit(&self) -> bool {
        self.ice().is_some_and(|ice| {
            let hit = self.unbroken_damage(ice);
            if self.practice
                && self.level == ARCHITECT
                && let Some(run) = &self.view.run
            {
                let after = self.hand.len() as i64 - hit;
                let site = self.server(&run.server);
                return hit > 0
                    && (after < i64::from(run.position > 1)
                        || after < self.known_access_damage(site)
                        || self.ambush_shortfall(site, after));
            }
            hit > 0
                && (hit >= self.hand.len() as i64
                    || self.level == ARCHITECT
                        && hit + 1 >= self.hand.len() as i64
                        && self.clicks == 0)
        })
    }

    pub(super) fn threat(&self, row: &Row) -> i64 {
        let risk = &row.effect;
        if row.broken || row.fired || risk.safe_to_fire {
            return 0;
        }
        let damage = self.row_damage(row);
        if damage > self.hand.len() as i64 {
            return 150;
        }
        if risk.end == Some("run") || risk.no_steal {
            return 90;
        }
        if risk.core || risk.trash {
            return 62;
        }
        if damage > 0 {
            return 28 + damage * 8;
        }
        if risk.tag {
            return if self.clicks == 0 { 56 } else { 31 };
        }
        if risk.end.is_some() || risk.no_spend {
            return 32;
        }
        if risk.credit {
            return 7 + risk.credit_loss.unwrap_or_default() * 4;
        }
        12
    }

    pub(super) fn ice_threat(&self, ice: &Seen) -> i64 {
        let rows = &ice.subs;
        if rows.is_empty() {
            return 13;
        }
        if self.unbroken_damage(ice) > self.hand.len() as i64 {
            return 150;
        }
        rows.iter().map(|s| self.threat(s)).max().unwrap_or(0)
    }

    pub(super) fn possible_inward_ice(&self) -> bool {
        let corp = &self.view.corp;
        let held = || self.memory.knowledge.known_hq().take(corp.hand_size);
        if held().any(|p| p.card().kind == Kind::Ice)
            || corp
                .discard
                .iter()
                .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Ice))
        {
            return true;
        }
        let hidden =
            held().count() < corp.hand_size || corp.discard.iter().any(|p| p.print().is_none());
        hidden
            && self.opponent.is_none_or(|list| {
                list.keys().any(|id| {
                    id.card().kind == Kind::Ice
                        && self.memory.knowledge.possible(Some(list), id.name()) > 0
                })
            })
    }

    /// Once the stopping rows are broken, preventing a new inward layer
    /// is optional. Keep enough money to pass ice already inside this one.
    fn inward_install(&self, cost: i64) -> Option<bool> {
        let run = self.view.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        let mut live = ice.subs.iter().filter(|r| !r.broken && !r.fired);
        let row = &live.next()?.effect;
        if live.next().is_some()
            || row.ice_only != Some("inward")
            || row.install_from.as_deref() != Some("hqArchives")
        {
            return None;
        }
        if !self.possible_inward_ice() {
            return Some(false);
        }
        let mut spare = self.credits + run.credits - cost;
        for p in self
            .server(&run.server)
            .ice
            .iter()
            .take_while(|p| p.uid != ice.uid)
        {
            if p.rezzed {
                let Some(price) = self.route_price(p) else {
                    return Some(false);
                };
                spare -= price;
            }
        }
        Some(spare >= 0)
    }

    pub(super) fn full_break(&self, action: &Offer) -> i64 {
        let price = cost(action);
        if self.practice
            && self.level != ARCHITECT
            && price > 0
            && let Some(cover) = self.inward_install(price)
        {
            return if cover { 210 - price.min(35) * 2 } else { 0 };
        }
        let risk = self.ice().map_or(90, |ice| self.ice_threat(ice));
        if self.level > APPRENTICE && (risk == 0 || price * 5 > risk && risk < 60) {
            return 0;
        }
        let counters = action.counters_spent;
        210 - price.min(35) * 2 - counters.min(12)
    }
    pub(super) fn partial_break(&self, action: &Offer) -> i64 {
        let risk = self.ice().map_or(90, |ice| self.ice_threat(ice));
        if risk == 0 {
            return 0;
        }
        let clicks = action.break_clicks;
        if self.practice
            && clicks > 0
            && let Some(cover) = self.inward_install(0)
        {
            return if cover && self.level == ARCHITECT {
                61
            } else {
                0
            };
        }
        if clicks > 0
            && self.practice
            && self.level != ARCHITECT
            && let Some(ice) = self.ice()
        {
            let stops = ice
                .subs
                .iter()
                .filter(|row| !row.broken && !row.fired && row.effect.end == Some("run"))
                .count() as i64;
            let capacity = (self.clicks / clicks) * action.break_count;
            // Save the clicks when they cannot cover all the mandatory
            // stops. A complete paid break is ranked separately.
            if stops > capacity
                && ice.subs.iter().all(|row| {
                    row.broken || row.fired || self.row_damage(row) == 0 && !row.effect.trash
                })
            {
                return 0;
            }
        }
        if self.level > APPRENTICE && risk < 30 && (clicks > 0 || cost(action) > 1) {
            return 0;
        }
        113 - cost(action).min(12) - clicks * 2 + action.break_count.min(6)
    }

    pub(super) fn jack_out(&self) -> i64 {
        if self.corp() || self.practice && self.level != ARCHITECT {
            return 0;
        }
        let Some(run) = &self.view.run else {
            return 0;
        };
        if run.no_access || run.no_steal {
            return 107;
        }
        let site = self.server(&run.server);
        let ahead = run.ice_ahead;
        let budget = self.credits + run.credits;
        let ice = &site.ice;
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

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_rules::{Side::Runner, observation::Run};

    #[test]
    fn surviving_the_last_row_is_enough_unless_more_ice_or_an_ambush_remains() {
        let mut v = crate::tests::position(Runner, "choice");
        v.hand.resize_with(2, Seen::default);
        let mut hit = Row::default();
        hit.effect.damage = Some(2);
        v.run = Some(Run {
            server: "hq".into(),
            position: 1,
            ice: Some(Seen {
                subs: vec![hit],
                ..Default::default()
            }),
            ..Default::default()
        });
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        let leave = |v: &Observation| {
            Seat::new(
                v,
                &Memory::default(),
                Context {
                    level: ARCHITECT,
                    practice: true,
                    ..Default::default()
                },
            )
            .escape_hit()
        };
        assert!(!leave(&v));
        v.run.as_mut().unwrap().position = 2;
        assert!(leave(&v));
        v.run.as_mut().unwrap().position = 1;
        v.run.as_mut().unwrap().server = "remote1".into();
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![Seen::default()],
            ..Default::default()
        });
        assert!(leave(&v));
        v.run.as_mut().unwrap().ice.as_mut().unwrap().subs[0].broken = true;
        assert!(!leave(&v));
    }

    #[test]
    fn an_inward_install_is_worth_covering_only_when_possible_and_affordable() {
        let mut v = crate::tests::position(Runner, "encounter-ice");
        v.runner.credits = 6;
        v.runner.clicks = 1;
        v.corp.hand_size = 1;
        let mut install = Row::default();
        install.effect.install_from = Some("hqArchives".into());
        install.effect.ice_only = Some("inward");
        let stopped = || Row {
            broken: true,
            ..Default::default()
        };
        v.run = Some(Run {
            server: "hq".into(),
            ice: Some(Seen {
                subs: vec![install, stopped(), stopped()],
                ..Default::default()
            }),
            ..Default::default()
        });
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                kind: "ability",
                break_clicks: 1,
                break_count: 1,
                ..Default::default()
            },
            Offer {
                kind: "continue",
                ..Default::default()
            },
        ];
        let pick = |v: &Observation, level| {
            crate::decide(
                v,
                &Memory::default(),
                Context {
                    level,
                    practice: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .index
        };
        assert_eq!(pick(&v, APPRENTICE), 1);
        assert_eq!(pick(&v, ARCHITECT), 0);
        v.corp.hand_size = 0;
        assert_eq!(pick(&v, ARCHITECT), 1);
        v.corp.hand_size = 1;
        v.offers.push(Offer {
            kind: "dynamic-ability",
            auto_break: true,
            credit_cost: 6,
            ..Default::default()
        });
        assert_eq!(pick(&v, 1), 2);
        v.corp.hand_size = 0;
        assert_eq!(pick(&v, 1), 1);
        v.corp.discard.push(Seen::default());
        assert_eq!(pick(&v, 1), 2);
        v.servers[0].ice.push(Seen {
            uid: "inside".into(),
            rezzed: true,
            ..Default::default()
        });
        assert_eq!(pick(&v, 1), 1);
    }
}
