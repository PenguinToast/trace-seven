//! Quote the printed breaker interface on visible ice. Keep installation
//! and tutoring comparisons on the same target restrictions as a live
//! approach without exposing the rules engine to the policy.
use super::*;
use trace7_rules::cards::BreakTarget;

/// Counters can pay for strength or for the affected subroutines.
pub(super) fn spends_power(b: trace7_rules::cards::Breaker) -> bool {
    matches!(b.payment, BreakPayment::Power(_))
        || matches!(b.pump, trace7_rules::cards::ice::Pump::Power(_))
}

impl Seat<'_> {
    /// A second copy with a greater balance may cross a layer the rig
    /// cannot. The route still has to justify the extra purchase.
    pub(super) fn refills_breaker(&self, id: PrintId, d: &Definition) -> bool {
        self.level == ARCHITECT
            && !id.card().unique
            && d.breaker.is_some_and(spends_power)
            && d.install_power().is_some_and(|n| {
                self.rig()
                    .filter(|q| q.id == Some(id))
                    .all(|q| q.counters.power < i64::from(n))
            })
    }
}

/// Use capacity after installation (including any retired tutor).
pub(super) fn counted_power(id: PrintId, space: impl Fn() -> i64) -> Option<i64> {
    definition(id)?.ai.iter().find_map(|h| match h {
        Hint::InstallPowerBy(trace7_rules::cards::behavior::Count::UnusedMemory) => {
            Some(space().max(0))
        }
        _ => None,
    })
}

/// Price both parts of a manual interface from its printed amounts.
/// Do not assume an optional stealth bonus before funding is chosen.
pub(super) fn manual_cost(
    d: &Definition,
    gap: i64,
    rows: usize,
    surcharge: impl FnOnce() -> i64,
) -> Option<BreakCost> {
    use trace7_rules::cards::ice::InterfaceCost;
    let mut breaks = None;
    let mut pumps = None;
    for modifier in d.modifiers {
        match *modifier {
            Modifier::ManualBreak(t) if !t.end_run_only => breaks = Some(t),
            Modifier::ManualPump(t) => pumps = Some(t),
            _ => {}
        }
    }
    let (breaking, pumping) = (breaks?, pumps?);
    let batch = NonZeroUsize::new(usize::from(breaking.amount))?;
    let pump = NonZeroUsize::new(usize::from(pumping.amount))?;
    let activations = i64::try_from(rows.max(1).div_ceil(batch.get())).ok()?;
    let boosts = i64::try_from(usize::try_from(gap).ok()?.div_ceil(pump.get())).ok()?;
    let mut price = BreakCost::activation(activations * surcharge(), batch.get());
    price.increase = boosts * pump.get() as i64;
    for (terms, uses) in [(pumping, boosts), (breaking, activations)] {
        match terms.cost {
            InterfaceCost::TrashGrip(n) => price.grip += uses * i64::from(n),
            InterfaceCost::Credits(n) => price.credits += uses * i64::from(n),
            InterfaceCost::TrashInstalled => return None,
        }
    }
    Some(price)
}

struct Layer<'a> {
    installation_host: Option<&'a str>,
    site: &'a Server,
    ice: &'a Seen,
    tool: &'a Seen,
    used_elsewhere: bool,
    infect: bool,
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
            .has_installation(self.installation_host.unwrap_or(&self.tool.uid))
    }
    fn on_host(&self) -> bool {
        if let Some(host) = self.installation_host {
            return host == self.ice.uid;
        }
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
        if self.infect {
            return 1;
        }
        self.ice.counters.virus as i16
    }
    fn subroutine_count(&self) -> usize {
        self.ice.subs.len()
    }
    fn subtype_count(&self) -> usize {
        self.ice.current_ice_types().count()
    }
    fn broke_other_ice(&self) -> bool {
        self.used_elsewhere
    }
}

impl Seat<'_> {
    /// An offered activation includes run-wide effects and the exact
    /// price pinned to the recording. Later encounters use resolved
    /// taxes on this run and the public modifiers of the attacked server.
    pub(super) fn combined_fee(&self, tool: &Seen, ice: &Seen, minimum: i64, current: bool) -> i64 {
        use trace7_rules::observation::Interaction;
        if current
            && self
                .view
                .run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .is_some_and(|p| p.uid == ice.uid)
            && let Some(cost) = self.view.offers.iter().find_map(|a| {
                if a.kind == OfferKind::Ability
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
        i64::from(self.view.projected_breaker_tax(ice, current))
    }

    pub(super) fn supports_layer(
        &self,
        tool: &Seen,
        ice: &Seen,
        d: &Definition,
        used_elsewhere: bool,
        installation_host: Option<&str>,
    ) -> bool {
        if !tool.blocked_servers.is_empty()
            && self.view.servers.iter().any(|site| {
                site.ice.iter().any(|p| p.uid == ice.uid)
                    && tool.blocked_servers.contains(&match site.id.as_str() {
                        "rd" | "hq" | "archives" => site.id.as_str(),
                        _ => "remote",
                    })
            })
        {
            return false;
        }
        if let Some(mark) = &tool.marked_server
            && !self.server(mark).ice.iter().any(|p| p.uid == ice.uid)
        {
            return false;
        }
        if let Some(restrict) = d.breaker_target {
            let Some(site) = self
                .view
                .servers
                .iter()
                .find(|s| s.ice.iter().any(|p| p.uid == ice.uid))
            else {
                return false;
            };
            if restrict(&Layer {
                installation_host,
                site,
                ice,
                tool,
                used_elsewhere,
                infect: super::infection(d, ice).is_some(),
            })
            .is_some()
            {
                return false;
            }
        }
        self.permits_break_source(ice, Some(tool))
    }

    /// Ice restrictions apply even to a directive or an activation
    /// that needs neither a matching subtype nor a strength boost.
    pub(crate) fn permits_break_source(&self, ice: &Seen, tool: Option<&Seen>) -> bool {
        let subtype = |kind: &str| tool.and_then(printed).is_some_and(|p| p.has_subtype(kind));
        !ice.live_text()
            .into_iter()
            .flat_map(|d| d.modifiers)
            .any(|modifier| match *modifier {
                Modifier::OnlyFracter => !subtype("fracter"),
                Modifier::BreakRequiresInstalled(kind) => {
                    !subtype(kind)
                        && !self
                            .rig()
                            .any(|p| printed(p).is_some_and(|c| c.has_subtype(kind)))
                }
                _ => modifier.forbids_ai_break(|| ice.ice_advancement()) && subtype("ai"),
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
        self.uncovered_after(budget, layer, prospective, None, None)
    }

    pub(super) fn uncovered_after(
        &self,
        budget: i64,
        layer: Option<&Seen>,
        prospective: Option<Class>,
        installed: Option<&Seen>,
        arrival: Option<(&Server, i64)>,
    ) -> Option<f64> {
        let list = self.opponent?;
        let mut possible = Seen::default();
        if let Some(layer) = layer {
            possible.uid.clone_from(&layer.uid);
            possible.counters.virus = layer.counters.virus;
            possible.counters.advancement = layer.counters.advancement;
            possible.virtual_advancement = layer.virtual_advancement;
            possible.hosted.extend(layer.hosted.iter().map(|p| Seen {
                uid: p.uid.clone(),
                id: p.print(),
                ..Default::default()
            }));
        }
        // A bypass assigned to this guard can cover the matching
        // prints. Charge the passage from the arriving cash, including
        // any purchase above, never from a future success payment.
        let bypass = arrival.zip(layer).filter(|(_, ice)| {
            !ice.hosted.is_empty()
                || self.rig().chain(installed).any(|p| {
                    p.marked_ice.as_ref() == Some(&ice.uid)
                        && rules(p).is_some_and(|d| d.bypass.is_some())
                })
        });
        let mut uncovered = 0u32;
        let mut total = 0u32;
        for (&id, &count) in list {
            let face = id.card();
            if count == 0 || face.kind != Kind::Ice {
                continue;
            }
            let remaining = u32::from(self.memory.knowledge.copies(self.opponent, id));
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
            if self.row_price(&possible).is_none()
                && installed
                    .and_then(|p| self.breaker_price(p, &possible))
                    .is_none()
            {
                if let Some(((site, cash), slot)) = bypass {
                    let layer = self.rez_layer(slot, id, site);
                    if paid_bypass(
                        &layer,
                        site,
                        layer.subs.len(),
                        self.rig().chain(installed),
                        true,
                    )
                    .is_some_and(|fee| fee <= cash)
                    {
                        continue;
                    }
                }
                uncovered += remaining;
            }
        }
        Some(f64::from(uncovered) / f64::from(total.max(1)))
    }

    /// An uninstalled breaker has no live wallet. Project only the
    /// unspent balances whose printed purpose accepts this breaker or
    /// the upcoming run. In particular, a decoder discount cannot fund
    /// a killer. During an encounter the observed balance is authoritative.
    pub(super) fn projected_stealth(
        &self,
        id: PrintId,
        site: Option<&str>,
        retired: Option<&Seen>,
    ) -> i64 {
        self.stealth_in(
            id,
            site,
            self.rig()
                .filter(|p| retired.is_none_or(|old| !crate::leaves_with(old, p))),
        )
    }

    pub(crate) fn stealth_breaker(id: PrintId) -> bool {
        definition(id).is_some_and(|d| {
            d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::StealthPump(_) | Modifier::MixedStealthPump { .. }
                )
            }) || d.abilities.iter().any(|a| a.stealth_break().is_some())
        })
    }

    pub(super) fn stealth_in<'a>(
        &self,
        id: PrintId,
        site: Option<&str>,
        rig: impl Iterator<Item = &'a Seen>,
    ) -> i64 {
        use trace7_rules::cards::bonuses::Spend;
        if !Self::stealth_breaker(id) {
            return 0;
        }
        let usable = |p: &Seen| {
            if p.suppressed
                || p.counters.credit <= 0
                || !printed(p).is_some_and(|face| face.has_subtype("stealth"))
            {
                return None;
            }
            let d = rules(p)?;
            let permits = match d.bonuses.recurring.map(|r| r.accepts).or(d.hosted_credits) {
                Some(accepts) => {
                    let during = |lane: &str| {
                        accepts(Spend::Run {
                            central: matches!(lane, "hq" | "rd" | "archives"),
                            hq: lane == "hq",
                        })
                    };
                    accepts(Spend::Ability(id))
                        || site
                            .map_or_else(|| ["hq", "rd", "remote"].into_iter().all(during), during)
                }
                None => d.modifiers.contains(&Modifier::RunCredits),
            };
            permits.then_some(p.counters.credit)
        };
        rig.filter_map(usable).sum::<i64>()
            + self
                .identity_account()
                .as_ref()
                .and_then(usable)
                .unwrap_or_default()
    }

    /// A breaker that loads on access has to be installed *before*
    /// buying the trash. Value that investment without giving a fresh
    /// copy imaginary counters in the price of the next encounter.
    fn access_charged_breaker(&self, id: PrintId, price: i64) -> Option<i64> {
        use trace7_rules::cards::{Event, effects};
        let b = definition(id)?.breaker?;
        let BreakPayment::Virus(need) = b.payment else {
            return None;
        };
        if self.level != ARCHITECT
            || !effects(id, Event::AccessTrash)
                .any(|e| matches!(e, Effect::AddVirus(n) if i64::from(n) >= i64::from(need)))
        {
            return None;
        }
        let gap = self.layers().any(|ice| {
            ice.print().is_some() && matches_class(ice, b.class) && self.row_price(ice).is_none()
        }) || self
            .uncovered_share(i64::MAX, None, Some(b.class))
            .is_some_and(|v| v > 0.);
        if !gap {
            return None;
        }
        let cash = self.credits - price;
        let tool = self.rig().any(|p| {
            !p.suppressed
                && p.access_tool_grip
                    .is_some_and(|n| usize::from(n) < self.hand.len())
        }) || self
            .hand
            .iter()
            .any(|p| Self::free_run_trash(p.id).is_some());
        let visible = self.view.servers.iter().any(|s| {
            s.ice.is_empty()
                && s.root_contents().any(|p| {
                    !p.trash_blocked
                        && p.print().is_some_and(|id| {
                            self.trash_price(p, id, true)
                                .is_some_and(|fee| fee <= cash + self.trash_credits(id, true))
                        })
                })
        });
        if visible || tool {
            return Some(self.priced(86, price));
        }
        // Estimate one payable trash in the next three new central
        // cards. A sparse list or a low balance delays the first use.
        // Price this as an investment, never a counter on a live route.
        let list = self.opponent?;
        let (mut targets, mut total) = (0usize, 0usize);
        for &id in list.keys() {
            let n = usize::from(self.memory.knowledge.copies(Some(list), id));
            total += n;
            if self
                .pile_trash_price(id)
                .is_some_and(|fee| fee <= cash + self.trash_credits(id, false))
            {
                targets += n;
            }
        }
        if targets == 0 {
            return None;
        }
        let sample = total.min(3);
        let miss = crate::prizes::combinations(total - targets, sample)
            / crate::prizes::combinations(total, sample);
        Some(self.priced((86. - 60. * miss).round() as i64, price))
    }

    /// Predict a duplicate only when the existing tool covers the same
    /// actual ice. A decoder restricted to centrals still leaves a remote
    /// gap. A fixed-strength decoder does not solve every code gate.
    pub(super) fn breaker_install(&self, a: &Offer, breaker: trace7_rules::cards::Breaker) -> i64 {
        if let Some(score) = self.mobile_install(a) {
            return score;
        }
        let price = cost(a);
        let Some(id) = a.id else { return 0 };
        let change = self.visible_install(id, a.card.as_deref());
        if counted_power(id, || change.unused()) == Some(0) {
            return 0;
        }
        let power = matches!(
            breaker.target_strength,
            trace7_rules::cards::ice::StrengthRule::Exact
        )
        .then(|| crate::intent::installation_power(self.view, id, self.credits - price))
        .flatten();
        // Project once for each destination with an uncovered layer.
        // The activated program receives the same counters and strength
        // as a route quote, and the installed copy cannot pay a grip cost.
        let missing = self.view.servers.iter().any(|site| {
            let mut candidate = None;
            site.ice.iter().any(|ice| {
                if ice.print().is_none() || self.row_price(ice).is_some() {
                    return false;
                }
                let tool = candidate.get_or_insert_with(|| change.program_with_power(site, power));
                self.attack_break(tool, ice, i64::from(change.grip()), false)
                    .is_some()
            })
        });
        let duplicate = self
            .rig()
            .filter_map(|p| p.live_text())
            .filter_map(|d| d.breaker)
            .any(|b| b.class == breaker.class);
        if !missing && duplicate {
            return 0;
        }
        if let Some(score) = a.id.and_then(|id| self.access_charged_breaker(id, price)) {
            return score;
        }
        if breaker.trash_after_run() {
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

/// A declaration fixes the breaker class for this copy. Read the repeat
/// rate from the same ability the engine offers in the encounter.
pub(super) fn declared_breaker(
    d: &Definition,
    class: Class,
) -> Option<trace7_rules::cards::Breaker> {
    use trace7_rules::cards::{
        Breaker,
        ability::{BreakClasses, Encounter},
    };
    d.abilities.iter().find_map(|a| {
        let (
            Cost::Pay(credits),
            Encounter::BreakType {
                class: BreakClasses::Declared,
                count,
            },
        ) = (a.cost, a.encounter()?)
        else {
            return None;
        };
        Some(Breaker {
            class,
            payment: BreakPayment::Credits,
            break_cost: credits,
            break_count: BreakLimit::Fixed(usize::from(count)),
            fixed_batch: false,
            target_strength: Default::default(),
            pump_cost: 0,
            pump: Pump::Fixed(0),
            after_break: Default::default(),
        })
    })
}

impl Seat<'_> {
    /// A server assignment is binding before any hidden ice can be
    /// inspected. Price the support gained against the same public mix
    /// used for planning, excluding the copy currently being assigned.
    pub(crate) fn coverage_gain(
        &self,
        site: &Server,
        tool: &Seen,
        unassigned: Option<&str>,
    ) -> i64 {
        if site.ice.is_empty() {
            return 0;
        }
        let unseen = self.available_guards();
        let gain = |ice: &Seen| {
            let Some(cost) = self.breaker_price(tool, ice) else {
                return 0;
            };
            let prior = self
                .rig()
                .filter(|p| Some(p.uid.as_str()) != unassigned)
                .filter_map(|p| self.breaker_price(p, ice))
                .min()
                .unwrap_or(12);
            (prior.min(12) - cost).max(0)
        };
        site.ice
            .iter()
            .map(|ice| {
                if ice.rezzed {
                    return 100 * gain(ice);
                }
                if let Some(id) = ice.print() {
                    return 100 * gain(&self.rez_layer(ice, id, site));
                }
                let mut total = 0;
                let mut savings = 0;
                for (&id, &copies) in &unseen {
                    total += i64::from(copies);
                    if i64::from(id.card().cost.unwrap_or_default()) <= self.view.corp.credits {
                        savings += gain(&self.rez_layer(ice, id, site)) * i64::from(copies);
                    }
                }
                100 * savings / total.max(1)
            })
            .sum()
    }

    pub(super) fn declaration(&self, id: PrintId) -> Option<Class> {
        use trace7_rules::cards::{Event, effects};
        let classes = effects(id, Event::Installed).find_map(|fx| match fx {
            Effect::Runner(RunnerEffect::DeclareClass(types)) => Some(types),
            _ => None,
        })?;
        // Commit before the ice is revealed. A known gap on an urgent
        // agenda remote matters more than common subtypes elsewhere.
        classes.into_iter().rev().max_by_key(|&class| {
            let candidate = Seen {
                id: Some(id),
                declared: Some(class),
                ..Default::default()
            };
            let mut urgency = 0;
            let mut known = 0;
            for site in &self.view.servers {
                let opened = site
                    .ice
                    .iter()
                    .filter(|ice| {
                        ice.rezzed
                            && self.breaker_price(&candidate, ice).is_some()
                            && self.row_price(ice).is_none()
                    })
                    .count();
                known += opened;
                if opened > 0
                    && !site.root_slots().is_empty()
                    && !matches!(site.id.as_str(), "hq" | "rd" | "archives")
                {
                    let window = self.score_window(site);
                    urgency = urgency.max((window.wins * 2000. + window.points * 100.) as i64);
                }
            }
            let copies = self
                .opponent
                .into_iter()
                .flat_map(|list| list.iter())
                .filter(|(id, _)| class.subtype().is_some_and(|s| id.card().has_subtype(s)))
                .map(|(_, n)| u32::from(*n))
                .sum::<u32>();
            (urgency, known, copies)
        })
    }
    pub(super) fn choose_class(&self) -> Option<usize> {
        let class = self.declaration(self.view.focus.as_ref()?.id?)?;
        self.view
            .offers
            .iter()
            .position(|a| a.mode.as_deref() == class.subtype())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{
        Side::{Corp, Runner},
        id,
    };

    #[test]
    fn projected_breaks_and_strength_follow_a_program_on_hosted_ice() {
        let mut v = position(Runner, "action");
        let card = |name: &str| Seen {
            uid: name.into(),
            id: Some(id(name).unwrap()),
            ..Default::default()
        };
        let mut center = card("awakening_center");
        center.rezzed = true;
        let mut host = card("viktor_1_0");
        host.hosted = vec![card("living_mural"), card("monkeywrench")];
        center.hosted.push(host);
        for site in ["hq", "rd"] {
            let mut guard = card("tithe");
            guard.uid = format!("{site}-guard");
            v.servers.push(Server {
                id: site.into(),
                ice: vec![guard],
                ..Default::default()
            });
        }
        v.servers[0].root.push(center);
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, Context::default());
        let mural = seat.rig().find(|p| p.uid == "living_mural").unwrap();
        let rule = definition(mural.id.unwrap()).unwrap();
        for site in &v.servers {
            let ice = &site.ice[0];
            let local = site.id == "hq";
            for host in [None, Some("viktor_1_0")] {
                assert_eq!(seat.supports_layer(mural, ice, rule, false, host), local);
            }
            let base = i64::from(ice.id.unwrap().card().strength.unwrap());
            assert_eq!(
                seat.guard_strength_at(ice, site, 0).unwrap().current,
                base - i64::from(local)
            );
        }
    }

    #[test]
    fn information_overload_costs_one_orca_activation_even_above_255_tags() {
        for count in [255, 256, 1_001] {
            for side in [Corp, Runner] {
                let mut v = position(side, "action");
                v.runner.tags = count;
                let mut trash = Row::default();
                trash.effect.trash = true;
                let ice = Seen {
                    id: Some(id("information_overload").unwrap()),
                    rezzed: true,
                    subs: vec![trash; v.runner.tags as usize],
                    ..Default::default()
                };
                let memory = Memory::default();
                let seat = Seat::new(&v, &memory, Context::default());
                let price = |name| {
                    let tool = Seen {
                        id: Some(id(name).unwrap()),
                        ..Default::default()
                    };
                    seat.breaker_price(&tool, &ice)
                };
                // Both spend 2 credits to reach strength. Only Garrote pays per row.
                assert_eq!(price("orca"), Some(4));
                assert_eq!(price("garrote"), Some(2 + count));
            }
        }
    }

    #[test]
    fn stealth_funds_both_the_boost_and_one_unlimited_activation() {
        let ice = Seen {
            id: Some(id("information_overload").unwrap()),
            rezzed: true,
            ..Default::default()
        };
        for side in [Corp, Runner] {
            let v = position(side, "action");
            let memory = Memory::default();
            let seat = Seat::new(&v, &memory, Context::default());
            for (name, gap, needed, total) in [
                ("switchblade", 0, 1, 1),
                ("switchblade", 1, 2, 2),
                ("switchblade", 8, 3, 3),
                ("dai_v", 0, 2, 2),
                ("dai_v", 1, 2, 3),
            ] {
                let mut tool = Seen {
                    id: Some(id(name).unwrap()),
                    strength: Some(1),
                    ..Default::default()
                };
                for rows in [255, 256, 1_001] {
                    tool.stealth = needed - 1;
                    assert_eq!(
                        seat.breaker_price_at(&tool, &ice, 1 + gap, rows),
                        None,
                        "{name}"
                    );
                    tool.stealth = needed;
                    assert_eq!(
                        seat.breaker_price_at(&tool, &ice, 1 + gap, rows),
                        Some(total),
                        "{name}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_derez_does_not_break_rows_and_a_disabled_interface_never_breaks_for_free() {
        let mut v = position(Runner, "action");
        let mut ice = Seen {
            id: Some(id("gold_farmer").unwrap()),
            rezzed: true,
            strength: Some(3),
            subs: vec![Row::default(); 2],
            ..Default::default()
        };
        let memory = Memory::default();
        let tool = |name| Seen {
            id: Some(id(name).unwrap()),
            strength: Some(2),
            stealth: 2,
            ..Default::default()
        };
        // Each manual activation is separately paid. A base pump costs
        // two, then the first of two breaks causes a loss before the next.
        v.rig = vec![tool("blackat")];
        v.rig[0].stealth = 0;
        let seat = Seat::new(&v, &memory, Context::default());
        let price = seat.breaker_price(&v.rig[0], &ice);
        assert_eq!(price, Some(4));
        let loss = seat.encounter_funds(&ice, "hq", price);
        assert_eq!((loss.between, loss.after), (1, 1));

        v.rig = vec![tool("dai_v")];
        let seat = Seat::new(&v, &memory, Context::default());
        let price = seat.breaker_price(&v.rig[0], &ice);
        assert_eq!(price, Some(3));
        let loss = seat.encounter_funds(&ice, "hq", price);
        assert_eq!((loss.between, loss.after), (0, 2));

        // A subtype granted during the encounter lets a sentry-only
        // derez avoid both the subroutines and the on-break losses.
        ice.ice_types = Some(vec!["barrier", "sentry"]);
        v.rig = vec![tool("flashbang")];
        let seat = Seat::new(&v, &memory, Context::default());
        let price = seat.breaker_price(&v.rig[0], &ice);
        assert_eq!(price, Some(7));
        let loss = seat.encounter_funds(&ice, "hq", price);
        assert_eq!((loss.between, loss.after), (0, 0));
        assert_eq!(seat.breaker_price_at(&tool("matryoshka"), &ice, 2, 2), None);
    }

    // rebootRunnerPatches:24
    #[test]
    fn the_printed_discard_rate_reserves_cards_for_both_the_pump_and_the_break() {
        let wall = Seen {
            id: Some(id("ice_wall").unwrap()),
            ..Default::default()
        };
        for (name, needed) in [("faust", 2), ("reboot_faust", 4)] {
            let breaker = Seen {
                id: Some(id(name).unwrap()),
                strength: Some(2),
                ..Default::default()
            };
            assert_eq!(
                manual_cost(rules(&breaker).unwrap(), 2, 1, || 0).map(|price| price.grip),
                Some(needed)
            );
            let mut v = position(Runner, "action");
            for size in [needed - 1, needed] {
                v.runner.hand_size = size as _;
                let cost = Seat::new(&v, &Memory::default(), Context::default())
                    .breaker_price_at(&breaker, &wall, 4, 1);
                assert_eq!(cost, (size == needed).then_some(0), "{name}: {size}");
            }
        }
    }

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
            kind: OfferKind::Play,
            id: Some(id("buzzsaw").unwrap()),
            credit_cost: 4,
            ..Default::default()
        };
        let seat = Seat::new(&v, &memory, ctx);
        assert!(seat.row_price(&v.servers[0].ice[0]).is_some());
        assert!(seat.row_price(&v.servers[1].ice[0]).is_none());
        assert!(seat.rank(&decoder) > seat.basic_priority(false));

        v.servers.pop();
        assert_eq!(Seat::new(&v, &memory, ctx).rank(&decoder), 0);
    }
}
