//! Follow a first-success replacement through retries. The chosen server is
//! public. Success consumes the assignment, even if a jack-out preceded it.
use super::*;
use trace7_rules::cards::{AlternativeBreach, Event, effects};

pub(super) fn denies_success(site: &Server) -> bool {
    site.root
        .iter()
        .any(|p| p.rezzed && !p.suppressed && crate::tolls::suppresses_success(p))
}

pub(super) fn virus_on_success(piece: &Seen, central: bool) -> i64 {
    piece
        .id
        .into_iter()
        .flat_map(|id| {
            effects(id, Event::SuccessfulRun)
                .chain(effects(id, Event::SuccessfulCentral).filter(move |_| central))
        })
        .filter_map(|e| match e {
            Effect::AddVirus(n) | Effect::OptionalVirus(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

pub(super) fn virus_on_central(piece: &Seen) -> i64 {
    virus_on_success(piece, true)
}

impl Seat<'_> {
    /// A setup or attack plan may select the ordinary click before
    /// comparing the run modes on installed tools. Preserve its exact
    /// destination if the same run refunds a click. An unsuccessful
    /// ability run can carry a tag, so keep the basic option for a
    /// facecheck or an approach we cannot fully price and fund.
    pub(crate) fn refunded_run(&self, proposed: usize) -> Option<usize> {
        use trace7_rules::cards::Run;
        let basic = self.view.offers.get(proposed)?;
        if basic.kind != OfferKind::Run || basic.id.is_some() {
            return None;
        }
        let room = basic.server.as_ref()?;
        let (slot, a) = self.view.offers.iter().enumerate().find(|(_, a)| {
            if a.kind != OfferKind::Ability
                || a.secondary
                || a.play_warning
                || a.early_answer
                || !a.run_targets.contains(room)
                || cost(a) > 0
                || runs::entry_clicks(a) >= runs::entry_clicks(basic).max(1)
            {
                return false;
            }
            let Some(ability) = a.direct_ability() else {
                return false;
            };
            let [Effect::GainClicks(1..), Effect::StartRun(run)] = ability.effects() else {
                return false;
            };
            matches!(ability.cost, Cost::Click(1))
                && ability.extra.is_none()
                && *run
                    == Run {
                        target: run.target,
                        ..Run::ANY
                    }
        })?;
        let site = self.server(room);
        if !self.arrival_succeeds(room)
            || site.ice.iter().any(|p| !p.rezzed)
            || self.offered_route(a, room) <= 0
        {
            return None;
        }
        let path = self.approach_cost(
            room,
            site.ice.iter(),
            self.credits - cost(basic),
            self.hand.len() as i64,
            0,
            None,
        )?;
        (site.ice.iter().all(|ice| self.row_price(ice).is_some())
            && path.grip >= self.hand.len() as i64
            && !path.pending_install)
            .then_some(slot)
    }

    pub(crate) fn success_blocked(&self, server: &str) -> bool {
        denies_success(self.server(server))
    }

    /// A pending run can carry a neutral outcome after its original
    /// blocker leaves. Forecasts of other approaches use the visible root.
    pub(crate) fn arrival_succeeds(&self, site: &str) -> bool {
        if self.view.run.as_ref().is_some_and(|r| r.server == site) {
            self.projected_success().is_some()
        } else {
            !self.success_blocked(site)
        }
    }

    /// The reached root can prevent a redirect. After a redirect, the
    /// destination decides success. Both neutral outcomes still allow access.
    pub(crate) fn projected_success(&self) -> Option<&str> {
        let run = self.view.run.as_ref()?;
        let reached = self
            .redirected(&run.server, run.source)
            .map_or(run.server.as_str(), |s| s.id());
        if run.prevent_success || self.success_blocked(reached) {
            return None;
        }
        if let Some(target) = run.instruction.and_then(|r| r.success_server) {
            return (!self.success_blocked(target.id())).then_some(target.id());
        }
        Some(reached)
    }

    pub(super) fn mark_breach(&self) -> Option<usize> {
        let f = self.view.focus.as_ref()?;
        if self.view.phase != "choice" || self.view.run.is_some() {
            return None;
        }
        let AlternativeBreach::GainFirstChosen(gain) = rules(f)?.alternative_breach? else {
            return None;
        };
        let mode = if self.profitable_assignment(i64::from(gain)) {
            "archives"
        } else {
            "skip"
        };
        self.view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Choice && a.mode.as_deref() == Some(mode))
    }

    /// Use the same route at install and assignment. A visible agenda
    /// needs a real breach and an uncertain layer can use up the payout.
    pub(super) fn profitable_assignment(&self, gain: i64) -> bool {
        !self.success_blocked("archives")
            && !self.view.corp.discard.iter().any(agenda)
            && self
                .server("archives")
                .ice
                .iter()
                .try_fold(0i64, |fee, ice| {
                    Some(
                        fee + if ice.rezzed {
                            self.layer_cost(ice).map(|q| q.total())?
                        } else {
                            2
                        },
                    )
                })
                .is_some_and(|fee| fee < gain)
    }

    pub(crate) fn breach_reward(&self, server: &str) -> Option<i64> {
        if !self.arrival_succeeds(server)
            || self.memory.runs.reached_server(server)
            || self.view.central_runs.iter().any(|s| s == server)
        {
            return None;
        }
        self.rig()
            .filter(|p| !p.suppressed && p.marked_server.as_deref() == Some(server))
            .filter_map(|p| match rules(p)?.alternative_breach? {
                AlternativeBreach::GainFirstChosen(amount) => Some(i64::from(amount)),
                _ => None,
            })
            .max()
    }

    /// A setup plan can ask for a basic credit even when a marked
    /// run pays more. Require a bare route with no extra toll or
    /// immediate hit, and keep a first success from enabling a lethal reply.
    pub(super) fn open_assignment(&self) -> Option<usize> {
        let v = self.view;
        let target = "archives"; // The assignment picker uses Archives.
        let gain = self.breach_reward(target).unwrap_or(0);
        let site = self.server(target);
        if gain + self.designated_income(target) <= 1
            // A payout still breaches. Keep unknown cards, damage
            // and steals with possible penalties in the contest planner.
            || gain==0 && v.corp.discard.iter().any(|p|
                p.id.is_none_or(|id|id.card().kind==Kind::Agenda ||
                  self.single_access_damage(id, AccessSite::Archives, 0)>0))
            || !site.ice.is_empty()
            || !site.root.is_empty()
            || self.scored_run_hit() > 0
            || self.after_success_tagged_hit(v.runner.tags) > 0
            || self.server_tolls(target, self.credits, self.clicks - 1) != Default::default()
            || self.net_exposed(self.hand.len() as i64, true)
            || !v.runner.successful_run && self.tag_damage_at(1, true) > self.hand.len() as i64
        {
            return None;
        }
        v.offers.iter().position(|a| {
            a.kind == OfferKind::Run
                && a.server.as_deref() == Some(target)
                && a.click_cost == 1
                && cost(a) == 0
                && !a.early_answer
                && !a.secondary
                && !a.play_warning
                && self.offered_route_cents(a, target) >= self.replacement_value(target, gain)
        })
    }

    /// Replacing access doesn't prevent a successful run. Keep the same
    /// benefits as a central with no prizes, including the value of adding
    /// virus counters and the higher value of income when short on cash.
    pub(super) fn replacement_value(&self, server: &str, gain: i64) -> i64 {
        let income = self.successful_run_income(server) + self.designated_income(server);
        let virus = matches!(server, "hq" | "rd" | "archives")
            && self.rig().any(|p| !p.suppressed && virus_on_central(p) > 0);
        240 * gain
            + 40 * i64::from(server == "archives")
            + 55 * i64::from(virus)
            + income * if self.credits < 10 { 135 } else { 65 }
    }

    pub(super) fn designated_income(&self, server: &str) -> i64 {
        if !self.arrival_succeeds(server) {
            return 0;
        }
        self.rig()
            .filter(|p| !p.suppressed && self.memory.runs.marked(&p.uid) == Some(server))
            .filter_map(|p| {
                effects(p.id?, Event::SuccessfulRun).find_map(|effect| match effect {
                    Effect::Take(amount) => {
                        // In the designation picker a hypothetical mark can
                        // precede the initial load of this physical copy.
                        let loading = self.view.phase == "choice"
                            && self
                                .view
                                .focus
                                .as_ref()
                                .is_some_and(|focus| focus.uid == p.uid)
                            && self
                                .view
                                .offers
                                .iter()
                                .any(|a| a.mode.as_deref() == Some(server));
                        let bank = if loading {
                            central::designated_balance(p.id?)
                                .map_or(p.counters.credit, |(load, _)| load)
                        } else {
                            p.counters.credit
                        };
                        Some(bank.min(i64::from(amount)))
                    }
                    _ => None,
                })
            })
            .sum()
    }
}

fn turn_run(d: &Definition) -> Option<trace7_rules::cards::Run> {
    let step = d.optional_choice(Event::TurnStarted, Default::default())?;
    if step.side != trace7_rules::Side::Runner
        || step.yes.price.credits != 0
        || step.yes.price.clicks != 0
        || !step.no.instructions()?.is_empty()
    {
        return None;
    }
    match step.yes.instructions()? {
        [Effect::StartRun(r)] if matches!(r.target, trace7_rules::cards::Target::Any) => Some(*r),
        _ => None,
    }
}

impl Seat<'_> {
    /// Evaluate a free offer using the same destination and account limits
    /// as the later picker. A temporary scoring opportunity is valid now
    /// but may be gone before a newly installed resource can start a run.
    pub(super) fn turn_attack(&self, id: PrintId, install: Option<i64>) -> Option<i64> {
        let plan = turn_run(definition(id)?)?;
        let value = self
            .view
            .servers
            .iter()
            .filter_map(|site| {
                if install.is_some() && !matches!(site.id.as_str(), "rd" | "hq") {
                    return None;
                }
                let (fee, clicks) = runs::entry_fees(self.view, site, true, false);
                if self.credits - install.unwrap_or(0) < fee || self.clicks < clicks {
                    return None;
                }
                let (fee, clicks) = if self.view.phase == "action" {
                    (0, 0)
                } else {
                    (fee, clicks)
                };
                Some(self.route(
                    &site.id,
                    Some(id),
                    fee,
                    clicks,
                    Some(&plan),
                    Launch::AfterCredits(-install.unwrap_or(0)),
                ))
            })
            .max()
            .unwrap_or(0);
        Some(match install {
            Some(cost) if value > 0 => self.priced((2 * value).min(85), cost),
            Some(_) => 0,
            None => value,
        })
    }

    pub(crate) fn optional_turn_attack(&self, a: &Offer) -> Option<i64> {
        let yes = a.answer?;
        if self.level != ARCHITECT
            || self.corp()
            || self.view.run.is_some()
            || self.view.pending_run.is_some()
        {
            return None;
        }
        let value = self.turn_attack(self.view.focus.as_ref()?.print()?, None)?;
        Some(if yes { value } else { 0 })
    }
}
