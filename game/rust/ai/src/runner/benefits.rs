//! Public benefits of a play, kept separate from the costs of reaching the
//! breach. The forecast does not inspect the hidden deck or a future draw.
mod events;
mod grants;
use super::*;
use trace7_rules::cards::selection::breach::Outcome;
use trace7_rules::cards::{AlternativeBreach, Central, Event, effects, selection::Instead};

impl Seat<'_> {
    pub(super) fn known_rd_points(
        &self,
        site: &Server,
        access: impl Into<ProjectedAccess>,
        via: Option<PrintId>,
        cash: i64,
        clicks: i64,
        grip: i64,
    ) -> Option<i64> {
        if site.id != "rd" {
            return None;
        }
        let width = self.known_rd_width(access, via)?;
        let points = self.rd_line(
            self.memory.knowledge.prefix().take(width),
            access::Funding {
                cash,
                cards: grip,
                ..Default::default()
            },
            clicks,
            width,
        );
        (points > 0).then_some(points)
    }

    pub(super) fn program_replacement(&self, terms: Outcome) -> Option<i64> {
        let Outcome::InstallProgram { discount, tags } = terms else {
            return None;
        };
        let runner = &self.view.runner;
        let cost = i64::from(tags) * runner.basic_remove_tag_cost();
        if runner.deck == 0
            || self.clicks < i64::from(tags)
            || self
                .memory
                .knowledge
                .top()
                .is_some_and(|id| id.card().kind == Kind::Agenda)
        {
            return Some(0);
        }
        let candidates = self.remaining_stack();
        let evaluate = |id: PrintId| -> Option<i64> {
            let card = id.card();
            if card.kind != Kind::Program
                || self.installed(id.name())
                || self.new_install(id).space() < 0
            {
                return None;
            }
            let breaker = definition(id)?.breaker?;
            // Compare both purchases against the same sponsors. The grant
            // can exhaust the ordinary cost while a named fee remains due.
            let (due, _) =
                self.install_price(id, InstallFrom::Standard(discount.into()), None, None)?;
            if self.credits < cost + due {
                return None;
            }
            let (full, _) = self.install_price(id, InstallFrom::Standard(0), None, None)?;
            let value = self.breaker_install(
                &Offer {
                    id: Some(id),
                    kind: OfferKind::Select,
                    ..Default::default()
                },
                breaker,
            );
            (value >= 58).then_some(value + 10 * (full - due))
        };
        Some(
            candidates
                .as_ref()
                .or(self.own)?
                .iter()
                .filter(|(_, n)| **n > 0)
                .filter_map(|(&id, _)| evaluate(id))
                .max()
                .unwrap_or(0),
        )
    }

    pub(super) fn current_value(&self, d: &Definition) -> Option<i64> {
        let corp = &self.view.corp;
        d.modifiers.iter().find_map(|m| match m {
            Modifier::CorpHandPerBadPublicity(n) if *n < 0 => Some(if corp.bad_pub > 0 {
                60 + 10 * corp.bad_pub
            } else {
                0
            }),
            Modifier::RequirementPerCorpCopy(n) if *n > 0 => {
                let repeat = corp.scored.iter().filter_map(|p| p.id).any(|id| {
                    let copies = self
                        .opponent
                        .map_or(3, |list| list.get(&id).copied().unwrap_or_default());
                    corp.scored.iter().filter(|p| p.id == Some(id)).count() < usize::from(copies)
                });
                Some(if repeat { 70 } else { 0 })
            }
            _ => None,
        })
    }

    pub(super) fn hand_penalty_value(&self, d: &Definition) -> Option<i64> {
        if !d
            .ai
            .iter()
            .any(|h| matches!(h, Hint::IncomeWithHandPenalty))
        {
            return None;
        }
        let runner = &self.view.runner;
        let changes = d.bonuses.changes?(trace7_rules::cards::bonuses::Facts {
            grip: runner.hand_size.saturating_sub(1).try_into().ok()?,
            credits: runner.credits.try_into().ok()?,
            power: d.install_power()?,
        });
        Some(if runner.limit + i64::from(changes.hand) >= 2 {
            133
        } else {
            0
        })
    }

    fn pair_reward(&self, server: &str) -> Option<trace7_rules::cards::modes::Reward> {
        if !self.arrival_succeeds(server)
            || !Central::first_hq_or_rd_success(server, |site| {
                self.view.central_runs.iter().any(|s| s == site)
                    || self.memory.runs.reached_server(site)
            })
        {
            return None;
        }
        let owner = self.identities().find(|owner| {
            effects(owner.print, Event::FirstHqOrRdSuccess)
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::ChooseModes)))
        })?;
        definition(owner.print)?
            .modes?
            .next_power_reward(usize::try_from(owner.counters.power).ok()?)
    }

    pub(super) fn first_hq_income(&self) -> i64 {
        self.identities()
            .map(|owner| routes::gain_on(Some(owner.print), Event::FirstHqSuccess))
            .sum()
    }

    /// A single prospective attack can earn this turn's unused identity
    /// payout. Repeated-run projections must check their own prior successes.
    pub(super) fn identity_income(&self, server: &str) -> i64 {
        if !matches!(server, "hq" | "rd") || !self.arrival_succeeds(server) {
            return 0;
        }
        let hq = if server == "hq"
            && !self.memory.runs.reached_server(server)
            && !self.view.central_runs.iter().any(|s| s == server)
        {
            self.first_hq_income()
        } else {
            0
        };
        hq + match self.pair_reward(server) {
            Some(trace7_rules::cards::modes::Reward::Gain(n)) => i64::from(n),
            _ => 0,
        }
    }

    pub(super) fn damage_at_success(&self, server: &str, grip: i64) -> bool {
        use trace7_rules::cards::modes::Reward;
        let reward = self.pair_reward(server);
        let Some(Reward::Instructions(_, steps)) = reward else {
            return false;
        };
        steps
            .iter()
            .any(|step| matches!(step, Effect::Damage(_, n) if i64::from(*n) > grip))
    }

    /// An end-of-run cost can be ignored on a winning steal. Temporary
    /// credits can finance the approach but cannot pay to initiate a run.
    pub(super) fn paid_run_reserve(&self, id: PrintId) -> Option<i64> {
        effects(id, Event::OwnRunStarted)
            .any(|effect| {
                matches!(
                    effect,
                    Effect::Runner(RunnerEffect::StoreRunCreditsFromPower)
                )
            })
            .then(|| {
                self.rig()
                    .find(|p| p.id == Some(id))
                    .map_or(0, |p| p.counters.power)
            })
    }

    fn strengthen(&self) -> Option<usize> {
        let offers = &self.view.offers;
        offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.pick_purpose != Some(PickPurpose::Host) || a.kind != OfferKind::Select {
                    return None;
                }
                let tool = self.rig().find(|p| a.card.as_ref() == Some(&p.uid))?;
                let d = rules(tool)?;
                let breaker = self.break_conditions(EarlierBreaks::default()).quote(
                    d,
                    d.breaker?,
                    self.rig().filter_map(|p| p.id),
                    0,
                );
                let current = tool.strength?;
                self.layers()
                    .filter(|ice| ice.rezzed && matches_class(ice, breaker.class))
                    .filter(|ice| self.encounter_strength(ice) == current + 1)
                    .map(|_| (i64::from(breaker.pump_cost == 0), i))
                    .max()
            })
            .max()
            .map(|(_, i)| i)
    }

    pub(super) fn triggered_benefit(&self) -> Option<usize> {
        let v = self.view;
        let menu = &v.offers;
        if v.phase == "action"
            && let Some(i) = self.open_attack_layer()
        {
            return Some(i);
        }
        if v.phase == "action"
            && !self.view.runner.discard.is_empty()
            && self.identity_rules().any(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::HeapProgramFaction(_)))
            })
        {
            return menu.iter().position(|a| {
                a.kind == OfferKind::Play
                    && !a.secondary
                    && v.runner
                        .discard
                        .iter()
                        .any(|p| a.card.as_ref() == Some(&p.uid))
                    && rules(a).is_some_and(|d| {
                        d.triggers
                            .iter()
                            .any(|t| t.on == Event::InstalledSelfFromHeap)
                    })
            });
        }
        if v.phase != "choice" {
            return None;
        }
        // Only the replacement decision commits to this search and its
        // follow-up. A subsequent choice can still focus the same event.
        if let Some(value) = menu
            .iter()
            .find_map(|a| self.program_replacement(a.breach?.outcome))
        {
            return menu.iter().position(|a| a.answer == Some(value > 0));
        }
        if let Some(i) = self.stack_reward() {
            return Some(i);
        }
        let focus = v.focus.as_ref()?;
        let d = rules(focus)?;
        if d.modifiers.contains(&Modifier::AttachToBreaker) {
            return self.strengthen();
        }
        let answer = |b| menu.iter().position(|a| a.answer == Some(b));
        if matches!(
            d.alternative_breach,
            Some(AlternativeBreach::Install(Central::Archives))
        ) {
            return answer(!v.corp.discard.iter().any(agenda));
        }
        if d.decline_archives && v.run.as_ref().is_some_and(|r| r.server == "archives") {
            // Preserve limited removals for cards that actually hit
            // in Archives, as in the pre-breach damage forecast.
            let trap = |id| self.single_access_damage(id, AccessSite::Archives, 0) > 0;
            return answer(v.before_archive.is_some_and(|id| {
                id.card().kind != Kind::Agenda
                    && (trap(id) || !v.corp.discard.iter().filter_map(|p| p.id).any(trap))
            }));
        }
        if let Some(action) = self.event_followup(d) {
            return Some(action);
        }
        None
    }
}
