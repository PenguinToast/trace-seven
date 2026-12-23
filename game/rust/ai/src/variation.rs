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
        if best.kind != "play" || other.kind != "play" {
            return false;
        }
        return match printed(best).map(|c| c.kind) {
            Some(Kind::Ice) => printed(other).is_some_and(|p| p.kind == Kind::Ice),
            Some(Kind::Asset) => best.id == other.id,
            _ => false,
        };
    }
    if a == b || best.kind != "run" || other.kind != "run" {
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
        || !matches!(preferred.kind, "play" | "run")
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
            kind: if print.is_some() { "play" } else { "run" },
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
}
