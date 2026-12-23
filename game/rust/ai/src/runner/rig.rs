//! Quote the printed breaker interface on visible ice. Keep installation
//! and tutoring comparisons on the same target restrictions as a live
//! approach without exposing the rules engine to the policy.
use super::*;
use trace7_rules::cards::BreakTarget;

struct Layer<'a> {
    site: &'a Server,
    ice: &'a Seen,
    tool: &'a Seen,
}

impl BreakTarget for Layer<'_> {
    fn central(&self) -> bool {
        matches!(self.site.id.as_str(), "hq" | "rd" | "archives")
    }
    fn outermost(&self) -> bool {
        self.site.ice.last().is_some_and(|i| i.uid == self.ice.uid)
    }
    fn innermost(&self) -> bool {
        self.site.ice.first().is_some_and(|i| i.uid == self.ice.uid)
    }
    fn marked(&self) -> bool {
        self.site.marked
    }
    fn protects_host_server(&self) -> bool {
        self.site
            .ice
            .iter()
            .any(|i| i.hosted.iter().any(|t| t.uid == self.tool.uid))
    }
    fn on_host(&self) -> bool {
        self.ice.hosted.iter().any(|t| t.uid == self.tool.uid)
    }
    fn hosts(&self, kind: &str) -> bool {
        self.ice
            .hosted
            .iter()
            .any(|p| printed(p).is_some_and(|t| t.has_subtype(kind)))
    }
    fn printed_cost(&self) -> i16 {
        printed(self.ice).and_then(|p| p.cost).unwrap_or(0)
    }
    fn virus_counters(&self) -> i16 {
        self.ice.counters.virus as i16
    }
    fn subroutine_count(&self) -> usize {
        self.ice.subs.len()
    }
    fn subtype_count(&self) -> usize {
        let Some(print) = printed(self.ice) else {
            return 0;
        };
        let Some(current) = &self.ice.ice_types else {
            return print.subtypes.len();
        };
        let unchanged = print
            .subtypes
            .iter()
            .filter(|s| !matches!(s.as_str(), "barrier" | "code gate" | "sentry"))
            .count();
        unchanged + current.len()
    }
    fn broke_other_ice(&self) -> bool {
        // An approach estimate starts before any activation. In the
        // actual encounter, the live offers decide what can still break.
        false
    }
}

impl Seat<'_> {
    /// An offered activation includes run-wide effects and the exact
    /// price pinned to the recording. Outside this encounter only local,
    /// publicly active server taxes are known.
    pub(super) fn combined_fee(&self, tool: &Seen, ice: &Seen, minimum: i64) -> i64 {
        use trace7_rules::observation::Interaction;
        if self
            .view
            .run
            .as_ref()
            .and_then(|r| r.ice.as_ref())
            .is_some_and(|p| p.uid == ice.uid)
            && let Some(cost) = self.view.offers.iter().find_map(|a| {
                if a.kind == "ability"
                    && a.card.as_deref() == Some(&tool.uid)
                    && a.credit_cost >= minimum
                {
                    return Some(a.credit_cost - minimum);
                }
                if let Some(Interaction::CombinedPump { fee }) = &a.interaction
                    && self.view.focus.as_ref().is_some_and(|p| p.uid == tool.uid)
                {
                    return Some(i64::from(*fee));
                }
                None
            })
        {
            return cost;
        }
        self.view
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|p| p.uid == ice.uid))
            .into_iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
            .filter_map(|m| match m {
                Modifier::BreakFeeHere(fee) => Some(i64::from(*fee)),
                _ => None,
            })
            .sum()
    }
    pub(super) fn supports_layer(&self, tool: &Seen, ice: &Seen, d: &Definition) -> bool {
        if let Some(restrict) = d.breaker_target {
            let Some(site) = self
                .view
                .servers
                .iter()
                .find(|s| s.ice.iter().any(|p| p.uid == ice.uid))
            else {
                return false;
            };
            if restrict(&Layer { site, ice, tool }).is_some() {
                return false;
            }
        }
        if ice.suppressed {
            return true;
        }
        let subtype = |kind: &str| printed(tool).is_some_and(|p| p.has_subtype(kind));
        !rules(ice)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .any(|modifier| match *modifier {
                Modifier::OnlyFracter => !subtype("fracter"),
                Modifier::NoAiBreak(n) => ice.counters.advancement >= i64::from(n) && subtype("ai"),
                Modifier::BreakRequiresInstalled(kind) => {
                    !subtype(kind)
                        && !self
                            .rig()
                            .any(|p| printed(p).is_some_and(|c| c.has_subtype(kind)))
                }
                _ => false,
            })
    }

    /// A registered list supplies frequencies, never an assignment to
    /// a hidden slot. Unaffordable ice stays in the denominator. It may
    /// be the facedown card, but it cannot stop this particular approach.
    pub(super) fn uncovered_share(
        &self,
        budget: i64,
        layer: Option<&Seen>,
        prospective: Option<Class>,
    ) -> Option<f64> {
        self.uncovered_after(budget, layer, prospective, None)
    }

    pub(super) fn uncovered_after(
        &self,
        budget: i64,
        layer: Option<&Seen>,
        prospective: Option<Class>,
        installed: Option<&Seen>,
    ) -> Option<f64> {
        let list = self.opponent?;
        let mut possible = Seen::default();
        if let Some(layer) = layer {
            possible.uid.clone_from(&layer.uid);
            possible.counters.virus = layer.counters.virus;
            possible.counters.advancement = layer.counters.advancement;
            possible.hosted.extend(layer.hosted.iter().map(|p| Seen {
                uid: p.uid.clone(),
                id: p.print(),
                ..Default::default()
            }));
        }
        let mut uncovered = 0u32;
        let mut total = 0u32;
        for (&id, &count) in list {
            let face = id.card();
            if count == 0 || face.kind != Kind::Ice {
                continue;
            }
            let remaining = u32::from(self.memory.knowledge.possible(self.opponent, id.name()));
            total += remaining;
            if remaining == 0 || i64::from(face.cost.unwrap_or(0)) > budget {
                continue;
            }
            possible.id = Some(id);
            if prospective.is_some_and(|class| !matches_class(&possible, class)) {
                continue;
            }
            // This is the reference's class coverage term. Affordability
            // is checked separately when pricing a concrete route.
            if self.route_price(&possible).is_none()
                && installed
                    .and_then(|p| self.breaker_price(p, &possible))
                    .is_none()
            {
                uncovered += remaining;
            }
        }
        Some(f64::from(uncovered) / f64::from(total.max(1)))
    }

    /// Predict a duplicate only when the existing tool covers the same
    /// actual ice. A decoder restricted to centrals still leaves a remote
    /// gap. A fixed-strength decoder does not solve every code gate.
    pub(super) fn breaker_install(&self, a: &Offer, breaker: trace7_rules::cards::Breaker) -> i64 {
        let candidate = Seen {
            id: a.id,
            ..Default::default()
        };
        let price = cost(a);
        let missing = self.layers().any(|ice| {
            ice.print().is_some()
                && self.route_price(ice).is_none()
                && self.breaker_price(&candidate, ice).is_some()
        });
        let duplicate = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .filter_map(|d| d.breaker)
            .any(|b| b.class == breaker.class);
        if !missing && duplicate {
            return 0;
        }
        if breaker.trash_after_run {
            return self.priced(if missing { 43 } else { 12 }, price);
        }
        if missing {
            return self.priced(
                if breaker.class == Class::Barrier {
                    80
                } else {
                    74
                },
                price,
            );
        }
        if let Some(share) = self.uncovered_share(i64::MAX, None, Some(breaker.class)) {
            return if share == 0.0 {
                0
            } else {
                self.priced(26 + (18.0 * share).round() as i64, price)
            };
        }
        if self.level != APPRENTICE
            && !self.memory.runs.successful()
            && rules(a).is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::SuccessfulRunDiscount(_)))
            })
        {
            return self.priced(24, price);
        }
        let base = if self.level == ARCHITECT { 26 } else { 42 };
        self.priced(
            base + if breaker.class == Class::Barrier {
                6
            } else {
                0
            },
            price,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn price_a_facedown_guard_by_the_fraction_the_corp_can_afford_and_the_runner_cannot_break() {
        let mut v = position(Runner, "action");
        v.runner.credits = 5;
        v.corp.credits = 3;
        v.corp.deck = 24;
        // Keep the grip above the separate damage-risk threshold.
        v.hand.resize_with(4, Seen::default);
        v.rig.push(Seen {
            id: Some(id("cleaver").unwrap()),
            ..Default::default()
        });
        v.servers.push(Server {
            id: "rd".into(),
            ice: vec![Seen {
                uid: "unknown".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let value = |v: &Observation, cards: &[(&str, u16)]| {
            let deck: List = cards
                .iter()
                .map(|&(name, n)| (id(name).unwrap(), n))
                .collect();
            let context = Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&deck),
                ..Default::default()
            };
            Seat::new(v, &Memory::default(), context).run("rd", 0)
        };
        let safe = value(&v, &[("palisade", 2)]);
        let mixed = value(&v, &[("palisade", 1), ("whitespace", 1)]);
        assert!(mixed < safe);
        assert!(value(&v, &[("palisade", 1), ("whitespace", 3)]) < mixed);
        let expensive = [("palisade", 1), ("karuna", 1)];
        assert_eq!(value(&v, &expensive), safe);
        v.corp.credits += 1;
        assert!(value(&v, &expensive) < safe);
        assert_eq!(v.servers[0].ice[0].print(), None);
    }

    #[test]
    fn a_central_only_decoder_leaves_a_visible_remote_gap() {
        let mut v = position(Runner, "action");
        v.rig.push(Seen {
            uid: "tool".into(),
            id: Some(id("passport").unwrap()),
            ..Default::default()
        });
        for name in ["hq", "remote1"] {
            let gate = Seen {
                uid: name.into(),
                id: Some(id("enigma").unwrap()),
                rezzed: true,
                ..Default::default()
            };
            v.servers.push(Server {
                id: name.into(),
                ice: vec![gate],
                ..Default::default()
            });
        }
        let memory = Memory::default();
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            ..Default::default()
        };
        let decoder = Offer {
            kind: "play",
            id: Some(id("buzzsaw").unwrap()),
            credit_cost: 4,
            ..Default::default()
        };
        let seat = Seat::new(&v, &memory, ctx);
        assert!(seat.route_price(&v.servers[0].ice[0]).is_some());
        assert!(seat.route_price(&v.servers[1].ice[0]).is_none());
        assert!(seat.rank(&decoder) > seat.basic_priority(false));

        v.servers.pop();
        assert_eq!(Seat::new(&v, &memory, ctx).rank(&decoder), 0);
    }
}
