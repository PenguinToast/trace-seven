//! Vary only adjacent, equivalent plans after scoring the complete menu.
//! Roll is supplied by the policy caller, never drawn from game entropy.
use super::*;

fn speculative(v: &Observation, name: &str) -> bool {
    v.servers.iter().find(|s| s.id == name).is_some_and(|site| {
        site.root
            .iter()
            .all(|f| f.print().is_none() && f.counters.advancement == 0)
    })
}

fn comparable(v: &Observation, best: &Offer, other: &Offer) -> bool {
    let (Some(a), Some(b)) = (best.server.as_deref(), other.server.as_deref()) else {
        return false;
    };
    if v.side.is_corp() {
        if best.kind != OfferKind::Play || other.kind != OfferKind::Play {
            return false;
        }
        return match printed(best).map(|c| c.kind) {
            Some(Kind::Ice) => printed(other).is_some_and(|p| p.kind == Kind::Ice),
            Some(Kind::Asset) => best.id == other.id,
            _ => false,
        };
    }
    if a == b || best.kind != OfferKind::Run || other.kind != OfferKind::Run {
        return false;
    }
    let central = |name: &str| matches!(name, "hq" | "rd" | "archives");
    if central(a) || central(b) {
        return central(a) && central(b);
    }
    speculative(v, a) && speculative(v, b)
}

fn choose(v: &Observation, best: usize, score: impl Fn(usize) -> f64, roll: f64) -> usize {
    let preferred = &v.offers[best];
    // Preserve fractional points for close placements. The gap between
    // HQ and R&D can be smaller than one tenth of a policy point.
    let best_score = score(best);
    if !(2.0..=12.0).contains(&best_score)
        || !matches!(preferred.kind, OfferKind::Play | OfferKind::Run)
        || preferred.secondary
        || preferred.play_warning
    {
        return best;
    }
    let mut options = Vec::new();
    let mut total = 1.;
    let same = |i: usize, a: &Offer| {
        let b = &v.offers[i];
        a.id == b.id && a.server == b.server
    };
    for (i, a) in v.offers.iter().enumerate() {
        let weight = 1. - (best_score - score(i)) / 0.35;
        if weight <= 0.
            || a.secondary
            || a.play_warning
            || same(best, a)
            || !comparable(v, preferred, a)
            || options.iter().any(|&(j, _)| same(j, a))
        {
            continue;
        }
        total += weight;
        options.push((i, weight));
    }
    let mut draw = roll * total - 1.;
    if draw >= 0. {
        for (i, weight) in options {
            draw -= weight;
            if draw < 0. {
                return i;
            }
        }
    }
    best
}

impl Seat<'_> {
    pub(super) fn vary(&self, preferred: usize, ranks: &[i64]) -> usize {
        self.vary_scored(preferred, |i| ranks[i] as f64 / 10.)
    }

    pub(super) fn vary_scored(&self, preferred: usize, score: impl Fn(usize) -> f64) -> usize {
        let v = self.view;
        if self.practice
            && v.side == v.active
            && v.phase == "action"
            && v.run.is_none()
            && let Some(roll) = self.roll
        {
            choose(v, preferred, score, roll)
        } else {
            preferred
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_rules::{Side, id};

    fn offer(server: &str, print: Option<&str>) -> Offer {
        Offer {
            kind: if print.is_some() {
                OfferKind::Play
            } else {
                OfferKind::Run
            },
            id: print.map(|s| id(s).unwrap()),
            server: Some(server.into()),
            ..Offer::default()
        }
    }

    #[test]
    fn duplicates_do_not_buy_the_same_install_more_weight() {
        let mut v = crate::tests::position(Side::Corp, "action");
        v.offers = vec![
            offer("hq", Some("palisade")),
            offer("hq", Some("palisade")),
            offer("rd", Some("palisade")),
            offer("new", Some("offworld_office")),
            offer("archives", Some("tithe")),
        ];
        let ranks = |i: usize| [6., 6., 6., 6., 5.6][i];
        assert_eq!(choose(&v, 0, ranks, 0.49), 0);
        assert_eq!(choose(&v, 0, ranks, 0.51), 2);
        assert_eq!(choose(&v, 0, ranks, 0.99), 2);
        assert_eq!(choose(&v, 0, |_| 20., 0.99), 0);
    }

    #[test]
    fn speculative_runs_exclude_centrals_and_identified_or_advanced_roots() {
        let mut v = crate::tests::position(Side::Runner, "action");
        v.servers = ["remote1", "remote2"]
            .map(|name| Server {
                id: name.into(),
                root: vec![Seen::default()],
                ..Server::default()
            })
            .into();
        v.offers = vec![
            offer("remote1", None),
            offer("rd", None),
            offer("remote2", None),
        ];
        let pick = |v: &Observation, roll| choose(v, 0, |i| [5., 5., 4.8][i], roll);
        assert_eq!(pick(&v, 0.6), 0);
        assert_eq!(pick(&v, 0.99), 2);
        v.servers[0].root[0].seen_id = Some(id("offworld_office").unwrap());
        assert_eq!(pick(&v, 0.99), 0);
        v.servers[0].root[0].seen_id = None;
        v.servers[0].root[0].counters.advancement = 1;
        assert_eq!(pick(&v, 0.99), 0);
    }

    #[test]
    fn tied_closed_list_runs_vary_only_during_seeded_practice() {
        let mut p = crate::tests::pilot::Pilot::open(serde_json::json!({
            "side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8],"hand":vec!["sure_gamble";5]},
            "servers":[{"id":"remote1","root":["offworld_office"]},{"id":"remote2","root":["spin_doctor"]}]
        }));
        p.until_action();
        let mut v = p.observe();
        v.offers.retain(|a| {
            a.kind == OfferKind::Run && a.server.as_ref().is_some_and(|s| s.starts_with("remote"))
        });
        assert_eq!(v.offers.len(), 2);
        for turn in [1, 2] {
            v.turn = turn;
            for tier in [0., 0.5, 1., 1.5, 2.] {
                let level = planning_depth(tier, &v);
                let pick = |roll, practice| {
                    decide(
                        &v,
                        &Memory::default(),
                        Context {
                            level,
                            practice,
                            roll,
                            ..Default::default()
                        },
                    )
                    .unwrap()
                    .index
                };
                assert_ne!(
                    pick(Some(0.), true),
                    pick(Some(0.99), true),
                    "tier {tier} on turn {turn}"
                );
                assert_eq!(pick(None, true), pick(Some(0.), true));
                assert_eq!(pick(Some(0.), false), pick(Some(0.99), false));
            }
        }
    }

    #[test]
    fn reactions_keep_the_previous_runner_plan_until_the_runner_turn_begins() {
        let mut v = crate::tests::position(Side::Runner, "action");
        for (turn, active, expected) in [
            (1, Side::Runner, 1),
            (2, Side::Corp, 1),
            (2, Side::Runner, 2),
            (3, Side::Corp, 2),
        ] {
            v.turn = turn;
            v.active = active;
            assert_eq!(planning_depth(1.5, &v), expected);
            assert_eq!(planning_depth(0.5, &v), expected - 1);
        }
    }
}
