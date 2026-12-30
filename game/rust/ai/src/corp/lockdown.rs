//! Preserve a last-click lockdown and a contest bid for an exposed win.
//! Both the play and server picker score the same post-play position.
use super::*;
use crate::prizes::prize;
use trace7_rules::cards::psi::Stakes;

fn ends_run(id: PrintId) -> bool {
    id.card().has_subtype("lockdown")
        && definition(id)
            .and_then(|d| d.psi)
            .is_some_and(|p| matches!(p.stakes, Stakes::EndRun))
}

impl Seat<'_> {
    fn cover(&self, site: &Server, bank: i64, removed: Option<&Seen>) -> Option<i64> {
        let guard = self.guard(site, bank);
        let reserve = bank - guard.paid;
        let runner = &self.view.runner;
        if guard.stop || guard.tax > runner.credits as f64 + 2. || reserve < 1 {
            return None;
        }
        let corp = &self.view.corp;
        let mut finish = false;
        let draws = self.installed_accesses(&site.id) as usize;
        let (hit, win) = match site.id.as_str() {
            "hq" => self.hq_risk(removed, draws),
            "rd" => self.rd_risk(draws)?,
            name => {
                let archives = name == "archives";
                let cards = if archives { &corp.discard } else { &site.root };
                let mut value = 0;
                let mut hit = false;
                for card in cards {
                    let Some(points) = card.id.and_then(|p| prize(p, archives)) else {
                        continue;
                    };
                    hit = true;
                    value += points as i64;
                    if !archives
                        && corp.points + i64::from(card.id?.card().points?) >= corp.goal
                        && left(card) <= 3
                        && left(card) < reserve
                    {
                        finish = true;
                    }
                }
                (
                    f64::from(hit),
                    f64::from(value + runner.points >= runner.goal),
                )
            }
        };
        if hit == 0. || !finish && win < 0.25 {
            return None;
        }
        Some(
            (100. * (6. + 3. * win + 3. * f64::from(finish) - (guard.tax / 3.).min(2.))).round()
                as i64,
        )
    }

    pub(super) fn psi_cover(&self) -> Option<(usize, i64)> {
        if self.clicks != 1 || self.opponent.is_none() {
            return None;
        }
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if !legal(a) || a.kind != OfferKind::Play || !ends_run(a.id?) {
                return None;
            }
            let card = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
            let bank = self.credits - a.credit_cost;
            self.view
                .servers
                .iter()
                .filter_map(|s| self.cover(s, bank, Some(card)))
                .max()
                .map(|stake| (i, stake))
        })
    }

    pub(super) fn cover_target(&self, a: &Offer) -> Option<i64> {
        if self.opponent.is_none() || !ends_run(self.view.focus.as_ref()?.id?) {
            return None;
        }
        let target = a.server.as_deref().or(a.mode.as_deref())?;
        let site = self.view.servers.iter().find(|s| s.id == target)?;
        Some(self.cover(site, self.credits, None).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::pilot::Pilot;
    use serde_json::json;
    use trace7_rules::{
        Side::{Corp, Runner},
        id,
    };

    #[test]
    fn only_cover_exposed_game_points_with_a_bid_in_reserve() {
        for (hq, leader, bank, wall, expected) in [
            (true, Some(Runner), 6, false, true),
            (false, Some(Runner), 6, false, true),
            (false, Some(Corp), 6, false, true),
            (false, None, 6, false, false),
            (false, Some(Runner), 6, true, false),
            (true, Some(Runner), 0, false, false),
        ] {
            let mut hand = vec!["hyoubu_precog_manifold"];
            if hq {
                hand.push("offworld_office");
            }
            let sites = if hq {
                vec![]
            } else {
                vec![
                    json!({"id":"remote1","ice":if wall{vec!["palisade"]}else{vec![]},"root":[{"id":"offworld_office","counters":{"advancement":2}}]}),
                ]
            };
            let mut p = Pilot::open(json!({"side":"corp","clicks":1,
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":bank,"deck":vec!["hedge_fund";8],"hand":hand},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
                "servers":sites}));
            p.practice = true;
            p.roll = Some(0.);
            p.opponent = List::from([(id("sure_gamble").unwrap(), 3)]);
            p.until_action();
            match leader {
                Some(Corp) => p.game.corp.points = p.game.goal - 2,
                Some(Runner) => p.game.runner.points = p.game.goal - 2,
                None => {}
            }
            let source = p
                .game
                .corp
                .hand
                .iter()
                .find(|x| x.id.name() == "hyoubu_precog_manifold")
                .unwrap()
                .uid;
            let first = p.step();
            if first.kind == OfferKind::Play && first.id == id("hyoubu_precog_manifold").ok() {
                p.step();
            }
            let target = if hq { "hq" } else { "remote1" };
            assert_eq!(
                p.game.chosen_servers.contains(&(source, target.into())),
                expected,
                "{target} {leader:?} {bank} {wall} {first:?}"
            );
        }
    }
}
