//! Re-evaluate the legal host handles at the activation and at the pick.
//! A free install trigger may name a different program than its source.
use super::*;
use trace7_rules::cards::{Event, selection::GripInstall};
use trace7_rules::observation::Interaction;

pub(super) fn eligible(program: PrintId, ice: &Seen) -> bool {
    definition(program).is_some_and(|d| {
        d.modifiers.contains(&Modifier::HostIce)
            && (ice.rezzed || !d.modifiers.contains(&Modifier::HostRezzedIce))
    }) && accepts_program(ice)
}

/// Check the host at placement. A remembered face can inform an encounter
/// forecast, but cannot prohibit installing or moving onto unrezzed ice.
pub(crate) fn accepts_program(ice: &Seen) -> bool {
    !ice.rezzed_text()
        .is_some_and(|d| d.modifiers.contains(&Modifier::CannotHost))
}

fn pass_reward(id: PrintId, d: &Definition) -> i64 {
    let clicks = passage::click_refund(d).map_or(0, |(gain, _)| gain);
    3 * clicks + routes::gain_on(Some(id), Event::HostPassed)
}

pub(crate) fn alters_host(d: &Definition) -> bool {
    d.modifiers.contains(&Modifier::HostIce)
        && d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::HostGrantsSubtype(_) | Modifier::SuppressHost))
}

pub(super) const PRIMARY: [Class; 3] = [Class::Barrier, Class::CodeGate, Class::Sentry];

/// Adding a primary type keeps every original subtype and printed restriction.
pub(super) fn grant_class(layer: &mut Seen, name: &'static str) {
    if layer.ice_types.is_none() {
        layer.ice_types = Some(
            PRIMARY
                .into_iter()
                .filter(|&class| matches_class(layer, class))
                .filter_map(Class::subtype)
                .collect(),
        );
    }
    layer.ice_types.as_mut().unwrap().push(name);
}

/// Both seats forecast the same public layer. Change only the chosen
/// guard and keep its printed subroutines when its text is blanked.
pub(crate) fn altered_host(ice: &Seen, program: PrintId, server: &str) -> Option<Seen> {
    let d = definition(program)?;
    if !alters_host(d) {
        return None;
    }
    let face = ice.print()?;
    let blank = d.modifiers.contains(&Modifier::SuppressHost);
    if !accepts_program(ice)
        || !blank
            && ice
                .rezzed_text()
                .is_some_and(|d| d.modifiers.contains(&Modifier::SuppressHosted))
    {
        return None;
    }
    let mut layer = ice.clone();
    if blank && !ice.suppressed {
        layer.suppressed = true;
        layer.subs = trace7_rules::observation::row::printed_rows(face, None);
        // Remove the host's own protection bonus, preserving external
        // strength changes that don't come from this ice's text.
        if let (Some(old), Some(new)) = (
            projected_strength(face, server, ice),
            projected_strength(face, server, &layer),
        ) {
            layer.strength = Some(ice.strength.unwrap_or(old) + new - old);
        }
    }
    for modifier in d.modifiers {
        if let Modifier::HostGrantsSubtype(class) = modifier
            && let Some(name) = class.subtype()
            && !layer.ice_has_type(name)
        {
            grant_class(&mut layer, name);
        }
    }
    Some(layer)
}

impl Seat<'_> {
    /// A predicted mid-run install needs a usable physical owner. When
    /// estimating the Runner's next turn, its turn limit has refreshed.
    pub(crate) fn can_install_program_during_run(&self, window: InstallWindow) -> bool {
        self.identities().any(|source| {
            definition(source.print).is_some_and(|d| {
                d.abilities.iter().enumerate().any(|(i, ability)| {
                    (window.next_turn() || source.used.get(i) != Some(&true))
                        && matches!(ability.cost, Cost::Pay(0))
                        && matches!(
                            ability.effects(),
                            [Effect::Runner(RunnerEffect::DiscountInstall {
                                cards: GripInstall::ProgramsDuringRun,
                                ..
                            })]
                        )
                })
            })
        })
    }

    /// Keep a persistent payoff in grip until its route is known. Tools
    /// that have to be ready before launch keep their normal setup value.
    pub(super) fn save_trojan_click(&self, action: &Offer) -> bool {
        self.level == ARCHITECT
            && self.view.phase == "action"
            && action.kind == OfferKind::Play
            && action.card.is_some()
            && action.id.is_some_and(|id| {
                id.card().has_subtype("trojan")
                    && definition(id).is_some_and(|d| {
                        d.modifiers.contains(&Modifier::HostIce)
                            && (pass_reward(id, d) > 0
                                || routes::gain_on(Some(id), Event::SuccessfulRun) > 0)
                    })
            })
            && self.can_install_program_during_run(InstallWindow::Current)
    }

    /// Spend the once-per-turn install at the first useful layer. Defer
    /// success rewards until passage is settled, preserving the option to
    /// answer a newly rezzed guard on an inner layer.
    pub(super) fn trojan_host(
        &self,
        program: PrintId,
        site: &Server,
        ice: &Seen,
        bank: i64,
        paid: &crate::accounts::InstallSpend,
    ) -> Option<i64> {
        let run = self.view.run.as_ref()?;
        if bank < 0
            || !eligible(program, ice)
            || ice
                .rezzed_text()
                .is_some_and(|d| d.modifiers.contains(&Modifier::SuppressHosted))
        {
            return None;
        }
        if run.phase == "approach-server" {
            let gain = routes::gain_on(Some(program), Event::SuccessfulRun);
            return (gain > 0 && self.projected_success() == Some(site.id.as_str()))
                .then_some(gain);
        }
        if !matches!(run.phase, "approach-ice" | "encounter-ice")
            || run.ice.as_ref()?.uid != ice.uid
        {
            return None;
        }
        let pass = if !ice.rezzed || self.ice_threat(ice) == 0 {
            Some(0)
        } else {
            let held = self.funded_accounts(site, None, None, paid).program;
            self.row_bill(
                ice,
                self.hand.len().saturating_sub(1) as i64,
                BreakGoal::Pass,
                &held,
            )
            .map(|bill| bill.ordinary(&held))
        };
        let d = definition(program)?;
        let reward = pass_reward(program, d);
        if reward > 0
            && pass.is_some_and(|cost| cost <= bank)
            && !ice.hosted.iter().any(|p| p.id == Some(program))
        {
            return Some(reward);
        }
        if pass.is_some_and(|cost| cost <= bank)
            || self.host_break_capacity(program).is_none() && d.breaker.is_none()
        {
            return None;
        }
        let cost = self.installed_passage(self.grip_install(program), ice, site, paid)?;
        (cost <= bank).then_some(10)
    }

    fn host_prize(&self, site: &Server) -> bool {
        match site.id.as_str() {
            "hq" => self.view.corp.hand_size > 0,
            "rd" => self.view.corp.deck > 0,
            "archives" => self.view.corp.discard.iter().any(agenda),
            _ => !site.root.is_empty(),
        }
    }

    fn ice_host_value(&self, program: PrintId, server: &Server, ice: &Seen) -> Option<i64> {
        let rule = definition(program)?;
        if rule
            .ai
            .iter()
            .any(|h| matches!(h, Hint::MoveInwardOnSuccess))
        {
            // One successful run advances the program one layer. Prefer
            // the earliest promotion, including an already rezzed guard.
            return Some(70 / server.ice.len().max(1) as i64);
        }
        if let Some(change) = rule.modify_strength {
            let Some(id) = ice.print() else {
                return Some(1);
            };
            let reduction = change(trace7_rules::cards::ice::StrengthTarget {
                encountered: false,
                card: id.card(),
                host: true,
                hosted: false,
                protects_host_server: true,
                viruses: 0,
            });
            if reduction >= 0 {
                return Some(0);
            }
            let strength = ice.strength.or_else(|| id.card().strength.map(i64::from))?;
            let quote = |value| {
                self.rig()
                    .filter_map(|p| self.breaker_price_at(p, ice, value, self.breaks_needed(ice)))
                    .min()
            };
            let Some(after) = quote(strength + i64::from(reduction)) else {
                return Some(0);
            };
            let before = quote(strength);
            return Some(before.map_or(7, |n| (n - after).clamp(0, 7)));
        }
        if let Some(tax) = rule.modifiers.iter().find_map(|m| match m {
            Modifier::HostServerRezTax(n) => Some(i64::from(*n)),
            _ => None,
        }) {
            // A free move can tax empty HQ before the mandatory draw.
            // A paid installation still needs a current prize below.
            return Some(if server.id == "hq" || self.host_prize(server) {
                tax * server.ice.iter().filter(|ice| !ice.rezzed).count() as i64
            } else {
                0
            });
        }
        if let Some(breaker) = rule.breaker {
            if !ice.rezzed
                || !matches_class(ice, breaker.class)
                || self.row_price(ice).is_some()
                || self.ice_threat(ice) == 0
                || ice.strength? > i64::from(program.card().strength?)
            {
                return Some(0);
            }
            let contest = server
                .root
                .iter()
                .any(|p| agenda(p) || p.counters.advancement > 0);
            let central = matches!(server.id.as_str(), "rd" | "hq");
            let base = if contest {
                20
            } else if central {
                10
            } else {
                1
            };
            // Prefer a destination that opens the entire route now.
            let ready = self.mobile_passage(program, server, ice, self.credits);
            return Some(base + 30 * i64::from(ready));
        }
        None
    }

    /// A mobile breaker in the grip cannot break from the rig.
    /// Reserve the separate move unless installation triggers one, and
    /// test the same physical target as a live relocation.
    pub(super) fn mobile_install(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::{
            Event, RunnerEffect, effects,
            ice::{HostMove, Site},
        };
        let program = a.id?;
        let d = definition(program)?;
        let accepts = d.host_move?;
        let movement =
            d.abilities
                .iter()
                .find_map(|ability| match (&ability.cost, ability.effects()) {
                    (Cost::Click(n), [Effect::Runner(RunnerEffect::MoveHost)]) => {
                        Some(i64::from(*n))
                    }
                    _ => None,
                })?;
        let free = self.runner_texts().any(|id| {
            effects(id, Event::MobileProgramInstalled)
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::MoveInstalled)))
        });
        let spent = a.click_cost.max(1) + if free { 0 } else { movement };
        let price = cost(a);
        let bank = self.credits - price;
        let mut value = 0;
        for (server, site) in self.view.servers.iter().enumerate() {
            let central = matches!(site.id.as_str(), "hq" | "rd" | "archives");
            if !self.host_prize(site) {
                continue;
            }
            let toll = site_tolls(site).map(|(price, _)| price).sum::<i64>();
            for (index, ice) in site.ice.iter().enumerate() {
                let occupied = ice
                    .hosted
                    .iter()
                    .filter_map(printed)
                    .any(|p| p.has_subtype("caissa"));
                if !accepts(HostMove {
                    on_ice: false,
                    from: None,
                    to: Site {
                        server,
                        central,
                        index,
                        outermost: index + 1 == site.ice.len(),
                    },
                    occupied,
                }) {
                    continue;
                }
                let benefit = self.ice_host_value(program, site, ice).unwrap_or_default();
                // A server-wide rez tax works on facedown ice. Only a
                // breaker needs a specific active target and passage quote.
                let breaker = d.breaker.is_some();
                if benefit <= 0
                    || breaker
                        && (!ice.rezzed || !self.mobile_passage(program, site, ice, bank - toll))
                {
                    continue;
                }
                let score = if self.clicks <= spent {
                    65
                } else if !breaker {
                    80 + 8 * benefit.min(5)
                } else if !central && self.score_window(site).points >= 0.6 {
                    198
                } else {
                    120
                };
                value = value.max(score);
            }
        }
        Some(self.priced(value, price))
    }

    pub(super) fn move_program(&self) -> Option<usize> {
        if self.level == APPRENTICE {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let Interaction::MoveHost { program, targets } = a.interaction.as_ref()? else {
                    return None;
                };
                if a.kind == OfferKind::Ability
                    && (self.clicks <= a.click_cost || a.play_warning || a.secondary)
                {
                    return None;
                }
                // A paid move relocates coverage. Price both sites without
                // this copy so moving it can't look like gaining another.
                let rule = definition(*program)?;
                let tax = rule
                    .modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::HostServerRezTax(_)));
                let old = if a.kind == OfferKind::Ability && (rule.breaker.is_some() || tax) {
                    self.view.servers.iter().find_map(|site| {
                        site.ice.iter().find_map(|ice| {
                            ice.hosted
                                .iter()
                                .find(|p| Some(&p.uid) == a.card.as_ref())
                                .map(|tool| (site, ice, tool))
                        })
                    })
                } else {
                    None
                };
                let retired;
                let (seat, current) = if let Some((site, ice, tool)) = old {
                    retired = Seat {
                        retired: Some(tool),
                        estimates: Default::default(),
                        new_server: Server::default(),
                        ..*self
                    };
                    (
                        &retired,
                        retired
                            .ice_host_value(*program, site, ice)
                            .unwrap_or_default(),
                    )
                } else {
                    (self, 0)
                };
                let best = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| s.ice.iter().map(move |ice| (s, ice)))
                    .filter(|(_, ice)| targets.contains(&ice.uid))
                    .filter_map(|(s, ice)| seat.ice_host_value(*program, s, ice))
                    .max()?;
                (best > current).then_some((best - current, i))
            })
            .max_by_key(|&(value, i)| (value, std::cmp::Reverse(i)))
            .map(|(_, i)| i)
    }
}

impl Seat<'_> {
    /// Match a finite marked break to a live, otherwise uncovered
    /// layer. Bind that same ice handle at the subsequent mark prompt.
    pub(crate) fn break_mark(&self, id: PrintId) -> Option<(i64, &Seen)> {
        use trace7_rules::cards::ability::{Encounter, Requirement};
        let capacity = definition(id)?.abilities.iter().find_map(|a| {
            match (a.requirement, a.cost, a.encounter()) {
                (
                    Some(Requirement::MarkedIce(_)),
                    Cost::TrashAndPay(0),
                    Some(Encounter::Break { count, .. }),
                ) => Some(usize::from(count)),
                _ => None,
            }
        })?;
        self.view
            .servers
            .iter()
            .filter(|s| matches!(s.id.as_str(), "rd" | "hq") || !s.root.is_empty())
            .flat_map(|s| s.ice.iter().map(move |ice| (s, ice)))
            .filter(|(_, ice)| {
                !ice.live_text()
                    .is_some_and(|d| d.modifiers.contains(&Modifier::OnlyFracter))
            })
            .map(|(s, ice)| {
                let blocked = ice.rezzed
                    && (1..=capacity).contains(&self.breaks_needed(ice))
                    && self.row_price(ice).is_none();
                let score = if blocked { 75 } else { 32 };
                let contest = s
                    .root
                    .iter()
                    .any(|p| agenda(p) || p.counters.advancement > 0);
                ((score, contest, self.ice_threat(ice), ice.strength), ice)
            })
            .max_by_key(|(rank, _)| *rank)
            .map(|(rank, ice)| (rank.0, ice))
    }

    /// Buy a way through a visible guard only if the rest of that route
    /// is payable too. Reuse this choice at the subsequent host prompt.
    pub(in crate::runner) fn host_investment(
        &self,
        program: PrintId,
        bank: i64,
    ) -> Option<(i64, &Seen)> {
        if self.view.run.is_some() {
            return None;
        }
        self.retained_host(program, bank)
    }

    /// A grip payment can preserve an installation for after the run.
    /// During a run, require visible ice removed immediately on install
    /// and a cheaper, funded approach, never a way past this encounter.
    pub(in crate::runner) fn retained_host(
        &self,
        program: PrintId,
        bank: i64,
    ) -> Option<(i64, &Seen)> {
        let after_run = self.view.run.is_some();
        if !after_run {
            self.opponent?;
        }
        let d = definition(program)?;
        if bank < 0
            || !d.modifiers.contains(&Modifier::HostIce)
            || self.grip_install(program).space() < 0
        {
            return None;
        }
        // A click refund wants the cheapest repeatable route, not the
        // hardest guard. Bind to the outermost layer so an inner stop
        // cannot prevent the rebate. Value only usable central piles.
        if !after_run && let Some((gain, _)) = passage::click_refund(d) {
            return self
                .view
                .servers
                .iter()
                .filter_map(|s| {
                    let base = match s.id.as_str() {
                        "rd" if self.view.corp.deck > 0 => 72,
                        "hq" if self.view.corp.hand_size > 0 => 70,
                        _ => return None,
                    };
                    let outer = s.ice.last()?;
                    if s.ice
                        .iter()
                        .any(|ice| ice.hosted.iter().any(|p| p.id == Some(program)))
                    {
                        return None;
                    }
                    let grip = self.hand.len() as i64 - i64::from(self.view.phase == "action");
                    let route = self.approach_cost(&s.id, s.ice.iter(), bank, grip, 0, None)?;
                    let value = base * gain - route.risk / 30 - 3 * route.drained;
                    (value > 0).then_some((value, outer))
                })
                .max_by_key(|(bid, _)| *bid);
        }
        let breaks = d.breaker.is_some() || self.host_break_capacity(program).is_some();
        let removes = d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::TrashHostAtStrength(_) | Modifier::TrashHostAtViruses(_)
            )
        });
        if !removes && (after_run || !breaks && d.bypass.is_none() && !alters_host(d)) {
            return None;
        }

        let mut best = None;
        for site in self
            .view
            .servers
            .iter()
            .filter(|site| site.id != "archives")
        {
            let central = matches!(site.id.as_str(), "rd" | "hq");
            if after_run && !self.host_prize(site) {
                continue;
            }
            if !after_run
                && central
                && d.bypass.is_some()
                && self.host_prize(site)
                && let [ice] = site.ice.as_slice()
                && !ice.rezzed
                && !ice.hosted.iter().any(|p| p.id == Some(program))
            {
                let share = self.blind_host_gain(program, site, ice, bank);
                // Discount committing a card to a physical slot that
                // may never be worth crossing. Prefer a confirmed host.
                let bid = (112. * share).round() as i64;
                if bid > 0 && best.is_none_or(|(old, _)| bid > old) {
                    best = Some((bid, ice));
                }
            }
            for ice in site.ice.iter().filter(|ice| ice.rezzed) {
                if ice.hosted.iter().any(|p| p.id == Some(program))
                    || self.breaks_needed(ice) == 0
                    || self
                        .row_price_with_grip(ice, 0, BreakGoal::Pass)
                        .is_some_and(|price| price < 2)
                    || after_run && !self.removes_on_install(program, ice)
                    || breaks
                        && ice
                            .live_text()
                            .is_some_and(|d| d.modifiers.contains(&Modifier::OnlyFracter))
                {
                    continue;
                }
                let reaches = |turn| self.improves_host(program, site, ice, turn, bank);
                // Give priority to denying a score now. Time for counters
                // to accumulate is useful mainly for later breaches.
                let value = if reaches(0) {
                    if !central && self.clicks >= 2 && self.score_window(site).points >= 0.6 {
                        198
                    } else {
                        128
                    }
                } else if !after_run && reaches(if removes { 3 } else { 2 }) {
                    119
                } else {
                    continue;
                };
                let bid = value + 2 * i64::from(central);
                if best.is_none_or(|(old, _)| bid > old) {
                    best = Some((bid, ice));
                }
            }
        }
        best
    }
}

/// The mark follows a physical ice. A paid bypass on that target
/// remains available after a purge, and on later runs.
pub(crate) fn paid_bypass<'a>(
    ice: &Seen,
    site: &Server,
    rows: usize,
    rig: impl Iterator<Item = &'a Seen>,
    hosted: bool,
) -> Option<i64> {
    use trace7_rules::cards::ice::{BypassCost, BypassTarget};
    let cost = rig
        .filter(|p| p.marked_ice.as_ref() == Some(&ice.uid))
        .filter_map(|p| {
            let bypass = p.live_text()?.bypass?;
            match (bypass.target, bypass.cost) {
                (BypassTarget::HostExcept(_), _)
                    if hosted
                        && !ice
                            .live_text()
                            .is_some_and(|d| d.modifiers.contains(&Modifier::SuppressHosted)) =>
                {
                    hosted_bypass(ice, rows, Some(p))
                }
                (BypassTarget::ChosenIce, BypassCost::PerSubroutine(n))
                    if !bypass.once && bypass.subtypes.is_empty() =>
                {
                    Some(i64::from(n) * rows as i64)
                }
                _ => None,
            }
        })
        .chain(hosted.then(|| hosted_bypass(ice, rows, None)).flatten())
        .min()?;
    (!crate::runner::bypass_blocked(ice, site)).then_some(cost)
}

/// A Runner may pay a bypass on the host of an active trojan. Its
/// printed restriction and cost apply again at the next encounter.
pub(crate) fn hosted_bypass(ice: &Seen, rows: usize, extra: Option<&Seen>) -> Option<i64> {
    use trace7_rules::cards::ice::{BypassCost, BypassTarget};
    ice.hosted
        .iter()
        .chain(extra)
        .filter_map(|p| {
            let bypass = p.live_text()?.bypass?;
            match (bypass.target, bypass.cost) {
                (BypassTarget::HostExcept(class), BypassCost::PerSubroutine(n))
                    if !crate::runner::matches_class(ice, class) =>
                {
                    Some(i64::from(n) * rows as i64)
                }
                _ => None,
            }
        })
        .min()
}
