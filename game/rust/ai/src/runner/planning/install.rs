//! Known prize requiring a program sacrifice. Reuse the printed breaker
//! calculator after hypothetical installation, before the crossing.
use super::*;
use trace7_rules::cards::{Event, effects, ice::Strength};

/// A newly installed program or a guard after a hypothetical rez. No
/// paid boosts, per-run uses, encounters, or clicks spent breaking yet.
struct Installation<'a> {
    board: &'a Observation,
    id: PrintId,
    target: &'a Server,
    retired: Option<&'a Seen>,
    guard: Option<&'a Seen>,
    viruses: i64,
    added: Option<PrintId>,
    grip: i16,
    core: i16,
}
impl Installation<'_> {
    fn installed(&self) -> impl Iterator<Item = PrintId> + '_ {
        self.board
            .faceup_rig(self.retired.map(|p| p.uid.as_str()))
            .filter_map(|p| p.id)
            .chain(self.added)
    }
    fn program(mut self, seat: &Seat<'_>) -> Seen {
        let mut tool = Seen {
            id: Some(self.id),
            installed_this_turn: true,
            ..Default::default()
        };
        let released = self
            .retired
            .and_then(printed)
            .and_then(|p| p.memory)
            .map_or(0, i64::from);
        let space = self.board.runner.max_memory - self.board.runner.memory + released
            - i64::from(self.id.card().memory.unwrap_or_default());
        tool.stealth = seat.projected_stealth(self.id, Some(&self.target.id), self.retired);
        tool.counters.power = rig::counted_power(self.id, space).unwrap_or_default();
        seat.install_counters(&mut tool, self.id, self.retired);
        self.viruses = tool.counters.virus
            + Seat::virus_donor(
                &tool,
                seat.rig()
                    .filter(|p| self.retired.is_none_or(|gone| gone.uid != p.uid)),
            )
            .map_or(0, |donor| donor.counters.virus);
        let bonus = definition(self.id)
            .and_then(|d| d.strength)
            .map_or(0, |f| f(&self));
        tool.strength =
            Some(i64::from(self.id.card().strength.unwrap_or_default()) + i64::from(bonus));
        tool
    }
}
impl Strength for Installation<'_> {
    fn core(&self) -> i16 {
        self.core
    }
    fn grip(&self) -> i16 {
        self.grip
    }
    fn installed_this_turn(&self) -> bool {
        true
    }
    fn used_this_turn(&self) -> bool {
        false
    }
    fn attacked_ice(&self) -> i16 {
        self.target.ice.len() as i16
    }
    fn programs(&self) -> i16 {
        self.installed()
            .filter(|i| i.card().kind == Kind::Program)
            .count() as i16
    }
    fn heap_subtype(&self, subtype: &str) -> i16 {
        self.board
            .runner
            .discard
            .iter()
            .filter_map(|p| p.id)
            .filter(|id| id.card().has_subtype(subtype))
            .count() as i16
    }
    fn installed_subtype(&self, subtype: &str) -> i16 {
        self.installed()
            .filter(|id| id.card().has_subtype(subtype))
            .count() as i16
    }
    fn icebreakers(&self) -> i16 {
        self.installed_subtype("icebreaker")
    }
    fn unused_memory(&self) -> i16 {
        let r = &self.board.runner;
        (r.max_memory - r.memory
            + self
                .retired
                .and_then(printed)
                .and_then(|f| f.memory)
                .map_or(0, i64::from)
            - self
                .added
                .and_then(|id| id.card().memory)
                .map_or(0, i64::from))
        .max(0) as i16
    }
    fn tags(&self) -> u16 {
        card_tags(self.board.runner.effective_tags())
    }
    fn tagged(&self) -> bool {
        self.board.runner.tagged()
    }
    fn hand(&self) -> usize {
        let moved = self
            .guard
            .is_some_and(|guard| self.board.hand.iter().any(|p| p.uid == guard.uid));
        self.board.corp.hand_size.saturating_sub(usize::from(moved))
    }
    fn threat(&self) -> i16 {
        self.board.runner.points.max(self.board.corp.points) as i16
    }
    fn corp_points(&self) -> i16 {
        self.board.corp.points as i16
    }
    fn corp_credits(&self) -> i16 {
        self.board.corp.credits as i16
    }
    fn bad_publicity(&self) -> usize {
        self.board.corp.bad_pub as usize
    }
    fn faceup_archived_operations(&self, subtype: &str) -> usize {
        self.board
            .corp
            .discard
            .iter()
            .filter_map(|p| p.id)
            .filter(|id| id.card().kind == Kind::Operation && id.card().has_subtype(subtype))
            .count()
    }
    fn rezzed_assets(&self) -> usize {
        self.board
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && printed(*p).is_some_and(|c| c.kind == Kind::Asset))
            .count()
    }
    fn rezzed_subtype(&self, subtype: &str) -> i16 {
        self.board
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed && printed(*p).is_some_and(|c| c.has_subtype(subtype)))
            .count() as i16
            + i16::from(self.guard.is_some() && self.id.card().has_subtype(subtype))
    }
    // Counters, run effects and the protected server belong to different
    // contexts from this unhosted, freshly installed program.
    fn printed_x(&self) -> i16 {
        0
    }
    fn power(&self) -> i16 {
        let Some(ice) = self.guard else { return 0 };
        let loaded: i16 = effects(self.id, Event::Rezzed)
            .filter_map(|effect| match effect {
                Effect::Corp(trace7_rules::cards::CorpEffect::LoadPower(n)) => Some(n),
                _ => None,
            })
            .sum();
        (ice.counters.power as i16).saturating_add(loaded)
    }
    fn viruses(&self) -> i16 {
        self.viruses.min(i64::from(i16::MAX)) as i16
    }
    fn advancement(&self) -> i16 {
        self.guard.map_or(0, Seen::ice_advancement)
    }
    fn run_event(&self) -> bool {
        false
    }
    fn broke_with_clicks(&self) -> bool {
        false
    }
    fn lost_click(&self) -> bool {
        false
    }
    fn current_active(&self) -> bool {
        self.board
            .runner
            .other
            .iter()
            .chain(&self.board.corp.other)
            .any(|p| printed(p).is_some_and(|c| c.has_subtype("current")))
    }
    fn protecting_outermost(&self) -> bool {
        self.guard.is_some_and(|ice| {
            self.id.card().kind == Kind::Ice
                && !self
                    .target
                    .ice
                    .iter()
                    .rev()
                    .skip(1)
                    .any(|p| p.uid == ice.uid)
        })
    }
    fn only_ice(&self) -> bool {
        self.protecting_count() == 1
    }
    fn server_name(&self) -> Option<&str> {
        (self.guard.is_some() && self.id.card().kind == Kind::Ice)
            .then_some(self.target.id.as_str())
    }
    fn protecting_count(&self) -> usize {
        // An ice in HQ is being proposed as a new outer layer.
        self.guard
            .filter(|_| self.id.card().kind == Kind::Ice)
            .map_or(0, |ice| {
                self.target.ice.len()
                    + usize::from(!self.target.ice.iter().any(|p| p.uid == ice.uid))
            })
    }
    fn matching_stack(&self) -> u8 {
        0
    }
    fn other_unrezzed_ice(&self) -> i16 {
        0
    }
}

#[test]
fn forecast_guard_strength_distinguishes_tagged_status_from_tag_amounts() {
    use trace7_rules::{Side, id};

    let target = Server::default();
    for (always, extra, bonus, amount) in [(true, 0, 2, 0), (false, 1, 2, 1), (false, 0, 0, 0)] {
        let mut board = crate::tests::position(Side::Corp, "action");
        board.runner.always_tagged = always;
        board.runner.additional_tags = extra;
        let strength = |name| {
            let id = id(name).unwrap();
            let guard = Seen {
                id: Some(id),
                ..Default::default()
            };
            let installed = Installation {
                board: &board,
                id,
                target: &target,
                retired: None,
                added: None,
                guard: Some(&guard),
                viruses: 0,
                grip: 0,
                core: 0,
            };
            definition(id).unwrap().strength.unwrap()(&installed)
        };
        assert_eq!(strength("capacitor"), bonus);
        assert_eq!(strength("resistor"), amount);
    }
}

impl Seat<'_> {
    /// Prefer observed strength. For a known future rez, evaluate the
    /// printed formula at its intended destination from this seat's board.
    pub(crate) fn guard_strength(&self, ice: &Seen, site: &Server) -> Option<i64> {
        if ice.rezzed
            && let Some(strength) = ice.strength
        {
            return Some(strength);
        }
        let id = ice.print()?;
        let base = crate::runner::projected_strength(id, &site.id, ice)?;
        let Some(bonus) = definition(id)
            .filter(|_| !ice.suppressed)
            .and_then(|d| d.strength)
        else {
            return Some(base);
        };
        let context = Installation {
            board: self.view,
            id,
            target: site,
            retired: None,
            added: None,
            guard: Some(ice),
            viruses: ice.counters.virus,
            grip: self.view.runner.hand_size as i16,
            core: i16::from(self.view.runner.core),
        };
        Some(base + i64::from(bonus(&context)))
    }

    /// Reprice only the card's contribution. Observed strength already
    /// includes the server and other live modifiers.
    pub(in crate::runner) fn counter_strength(
        &self,
        original: &Seen,
        target: &Server,
        update: impl FnOnce(&mut Seen),
    ) -> Option<Seen> {
        definition(original.id?)?.strength?;
        original.strength?;
        let shared = Self::virus_donor(original, self.rig()).map_or(0, |p| p.counters.virus);
        let mut changed = original.clone();
        self.reprice_counters(&mut changed, target, (shared, shared), update);
        Some(changed)
    }

    pub(in crate::runner) fn reprice_counters(
        &self,
        card: &mut Seen,
        target: &Server,
        shared: (i64, i64),
        update: impl FnOnce(&mut Seen),
    ) {
        let boost = |guard: &Seen, donor| {
            let Some(id) = guard.id else { return 0 };
            let Some(strength) = definition(id)
                .and_then(|d| d.strength)
                .filter(|_| !guard.suppressed)
            else {
                return 0;
            };
            i64::from(strength(&Installation {
                board: self.view,
                id,
                target,
                added: None,
                guard: Some(guard),
                viruses: guard.counters.virus + donor,
                retired: None,
                grip: self.view.runner.hand_size as i16,
                core: i16::from(self.view.runner.core),
            }))
        };
        let old = boost(card, shared.0);
        update(card);
        card.strength = card.strength.map(|n| n + boost(card, shared.1) - old);
    }

    pub(crate) fn armored_after(&self, ice: &Seen, target: &Server, counters: i64) -> Option<Seen> {
        self.counter_strength(ice, target, |p| p.counters.advancement += counters)
            .filter(|p| p.strength > ice.strength)
    }

    /// Some program hosts protect part of the hosted copy's counters.
    /// Use the same remaining stock for payment, access and strength.
    pub(crate) fn virus_stock(&self, tool: &Seen, purged: bool) -> i64 {
        let count = tool.counters.virus;
        if !purged || count == 0 {
            return count;
        }
        if tool.hosted_side.is_none() {
            return 0;
        }
        let host = self
            .rig()
            .find(|parent| !parent.suppressed && parent.hosted.iter().any(|p| p.uid == tool.uid))
            .and_then(rules)
            .and_then(|d| d.program_host);
        trace7_rules::runner::retained_viruses(count, host)
    }

    pub(crate) fn virus_donor<'a>(
        tool: &Seen,
        rig: impl Iterator<Item = &'a Seen>,
    ) -> Option<&'a Seen> {
        trace7_rules::runner::virus_donor(
            tool.id?,
            rig.filter(|p| !p.suppressed && p.uid != tool.uid && p.counters.virus > 0)
                .filter_map(|p| Some((p.id?, p))),
        )
    }

    /// A shared balance counts for each eligible effect. It still belongs
    /// to just one holder when valuing income or the counters purged.
    pub(crate) fn counted_viruses(&self, tool: &Seen, purged: bool) -> i64 {
        self.counted_viruses_in(tool, purged, self.rig())
    }

    pub(crate) fn counted_viruses_in<'a>(
        &self,
        tool: &Seen,
        purged: bool,
        rig: impl Iterator<Item = &'a Seen>,
    ) -> i64 {
        let own = self.virus_stock(tool, purged);
        let donor = Self::virus_donor(tool, rig);
        own + donor.map_or(0, |p| self.virus_stock(p, purged))
    }

    /// Paid breaks can depend on virus counters without spending any.
    /// Before a later attack, allow a clean central breach or an expose
    /// each spare click. A purge during the approach leaves no such time.
    pub(crate) fn recovered_viruses(&self, tool: &Seen, recovery: i64) -> i64 {
        let left = self.virus_stock(tool, true);
        let Some(id) = tool.id.filter(|_| recovery > 0 && !tool.suppressed) else {
            return left;
        };
        let growth = |event| {
            effects(id, event)
                .filter_map(|e| match e {
                    Effect::AddVirus(n) | Effect::OptionalVirus(n) => Some(i64::from(n)),
                    _ => None,
                })
                .sum::<i64>()
        };
        let breach = growth(Event::CleanBreach) + crate::runner::boundary::virus_on_central(tool);
        let gain = recovery * breach.max(growth(Event::Exposed));
        let lost = self.counted_viruses(tool, false) - self.counted_viruses(tool, true);
        left + gain.min(lost)
    }

    /// Variable stop counts use the card's own formula. In particular, a
    /// subtype-counting guard includes itself only after its rez succeeds.
    pub(crate) fn forecast_stop_rows(&self, p: &Seen, target: &Server) -> Option<Seen> {
        use trace7_rules::cards::ice::{RowCount, Subroutine};
        use trace7_rules::observation::{Consequence, Row};

        if p.rezzed || p.suppressed {
            return None;
        }
        let ice = rules(p)?.ice?;
        let extra = ice.extra?;
        if !matches!(extra.instruction, Subroutine::EndRun) {
            return None;
        }
        let (RowCount::Before(count) | RowCount::After(count)) = extra.count;
        let n = count(&Installation {
            board: self.view,
            id: p.id?,
            target,
            retired: None,
            added: None,
            guard: Some(p),
            viruses: p.counters.virus,
            grip: self.view.runner.hand_size as i16,
            core: i16::from(self.view.runner.core),
        });
        if p.subs.len() == n + ice.subs.len() {
            return None;
        }
        let mut forecast = p.clone();
        let stops = std::iter::repeat_with(|| Row {
            displayed_end: true,
            effect: Consequence {
                end: Some("run"),
                ..Default::default()
            },
            ..Default::default()
        })
        .take(n);
        let id = p.id?;
        let printed = ice.subs.iter().enumerate().map(|(index, &instruction)| {
            let effect = trace7_rules::observation::row::consequence(
                id,
                trace7_rules::cards::ice::Row {
                    instruction,
                    label: trace7_rules::cards::ice::RowLabel::Printed(index),
                },
            )
            .unwrap_or_default();
            Row {
                displayed_end: effect.end.is_some(),
                effect,
                ..Default::default()
            }
        });
        forecast.subs = match extra.count {
            RowCount::Before(_) => stops.chain(printed).collect(),
            RowCount::After(_) => printed.chain(stops).collect(),
        };
        Some(forecast)
    }

    /// Starting power, virus and credit counters are shared by both seats.
    pub(in crate::runner) fn install_counters(
        &self,
        tool: &mut Seen,
        id: PrintId,
        retired: Option<&Seen>,
    ) {
        // Refill before installation triggers add counters, as in PaidInstall::place.
        if let Some(d) = definition(id)
            && crate::accounts::RunFunds::eligible(d)
            && let Some(b) = d.bonuses.recurring
        {
            tool.counters.credit = self.recurring_target(
                tool,
                b.amount,
                self.rig()
                    .filter(|p| retired.is_none_or(|gone| gone.uid != p.uid)),
            );
        }
        for effect in effects(id, Event::Installed) {
            match effect {
                Effect::Runner(RunnerEffect::Power(n)) => tool.counters.power += i64::from(n),
                Effect::AddVirus(n) => tool.counters.virus += i64::from(n),
                Effect::Load(n) => tool.counters.credit += i64::from(n),
                _ => {}
            }
        }
        tool.counters.virus += self.fresh_virus_bonus(id);
    }

    /// Installing one program can also change a different breaker's
    /// strength. Keep its observed modifiers and apply only the change
    /// in its printed bonus from the rig and remaining memory.
    pub(in crate::runner) fn companion_after_install(
        &self,
        original: &Seen,
        added: PrintId,
        retired: Option<&Seen>,
        target: &Server,
    ) -> Option<Seen> {
        let id = original.id?;
        let bonus = definition(id)?.strength?;
        let old = original.strength?;
        let mut context = Installation {
            board: self.view,
            id,
            target,
            retired: None,
            guard: Some(original),
            viruses: self.counted_viruses(original, false),
            added: None,
            grip: self.view.runner.hand_size as i16,
            core: i16::from(self.view.runner.core),
        };
        let before = bonus(&context);
        context.added = Some(added);
        context.retired = retired;
        let change = bonus(&context) - before;
        (change != 0).then(|| Seen {
            strength: Some(old + i64::from(change)),
            ..original.clone()
        })
    }

    /// Forecast from public Runner state after the search program has
    /// been trashed and the new tool receives its installation bonus.
    pub(crate) fn search_install(&self, id: PrintId, target: &Server, retired: &Seen) -> Seen {
        self.project_install(id, target, Some(retired))
    }

    pub(crate) fn project_install(
        &self,
        id: PrintId,
        target: &Server,
        retired: Option<&Seen>,
    ) -> Seen {
        Installation {
            board: self.view,
            id,
            target,
            retired,
            added: Some(id),
            guard: None,
            viruses: 0,
            grip: self.view.runner.hand_size as i16,
            core: i16::from(self.view.runner.core),
        }
        .program(self)
    }
    pub(in crate::runner) fn program_for_steal(&self) -> Option<(usize, PrintId)> {
        let v = self.view;
        if self.clicks < 2
            || self.own.is_none()
            || self.opponent.is_none()
            || v.phase != "action"
            || v.run.is_some()
        {
            return None;
        }
        let site = self.server("archives");
        let prize = v.corp.discard.iter().filter_map(|p| p.id).find(|&id| {
            definition(id).is_some_and(|d| {
                prizes::steal_target(d).is_some() && self.steal_rig_shortfall(d) > 0
            }) && prizes::prize(id, true).is_some_and(|p| near_win(&v.runner, p as i64))
        })?;
        let launch = v.offers.iter().position(|a| {
            a.kind == "run" && a.server.as_deref() == Some("archives") && !a.early_answer
        })?;
        let search = v.offers.iter().position(horizon::tutor);
        let r = &v.runner;
        let goal = self.price_with_rig(
            site,
            Some((prize, 0)),
            prizes::SiteTax::forecast(site, self.view.corp.credits),
            true,
        );
        if !near_win(r, goal.points) {
            return None;
        }
        let trip = Run {
            action: launch,
            server: site,
            prize: goal,
        };
        let mut choices = Vec::new();
        for tool in self.tools() {
            let install = tool.held.and_then(|slot| {
                v.offers
                    .iter()
                    .position(|a| a.kind == "play" && a.card.as_ref() == Some(&self.hand[slot].uid))
            });
            let seeking = tool.held.is_none();
            let Some(action) = (if seeking { search } else { install }) else {
                continue;
            };
            let a = &v.offers[action];
            let core = effects(tool.id, Event::Installed)
                .map(|eff| match eff {
                    Effect::Damage(trace7_rules::cards::behavior::Damage::Core, n) => {
                        i16::try_from(n).unwrap_or(i16::MAX)
                    }
                    _ => 0,
                })
                .sum::<i16>();
            let grip = self.hand.len() as i16 - 1 - core;
            if grip < 0 {
                continue;
            }
            let program = Installation {
                board: v,
                id: tool.id,
                target: site,
                retired: None,
                added: Some(tool.id),
                guard: None,
                viruses: 0,
                grip,
                core: i16::from(r.core) + core,
            }
            .program(self);
            let Some(travel) = self.route_cost(&trip, Some(&program), false) else {
                continue;
            };
            if travel.cards > i64::from(grip) {
                continue;
            }
            let price = tool.price + if seeking { cost(a) } else { 0 } + travel.credits;
            let deficit = (price - self.credits).max(0);
            let clicks = travel.clicks + deficit + a.click_cost.max(1) + i64::from(seeking);
            if clicks > self.clicks {
                continue;
            }
            let first = if deficit > 0 {
                let Some(credit) = v
                    .offers
                    .iter()
                    .position(|a| a.kind == "credit" && !a.early_answer)
                else {
                    continue;
                };
                credit
            } else {
                action
            };
            choices.push((clicks, price, first, tool.id));
        }
        choices
            .into_iter()
            .min_by_key(|(clicks, price, ..)| (*clicks, *price))
            .map(|(_, _, first, tool)| (first, tool))
    }
}
