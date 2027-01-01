//! A hypothetical install pays from the surviving rig, then moves one
//! copy to it. Strength and counters see the resulting position.
use super::*;
use trace7_rules::cards::{Event, effects, ice::Strength};
use trace7_rules::observation::StrengthQuote;
use trace7_rules::runner::memory::Allocation;

#[derive(Clone, Copy)]
enum Origin<'a> {
    Grip(Option<&'a str>),
    Heap(&'a str),
    // A searched title or a held card changes neither pile.
    Other,
}

/// Earlier layers of the same approach. The initial install can itself
/// be the tutor that is retired to make the next purchase.
#[derive(Clone, Copy, Default)]
struct Earlier<'a> {
    initial: Option<&'a Seen>,
    tools: &'a [Seen],
    spent: &'a [&'a str],
}

#[derive(Clone, Copy)]
pub(crate) struct InstallMove<'a> {
    seat: &'a Seat<'a>,
    pub(crate) id: PrintId,
    origin: Origin<'a>,
    pub(crate) retired: Option<&'a Seen>,
    earlier: Earlier<'a>,
}

impl Seat<'_> {
    pub(crate) fn projected_memory(&self) -> Allocation {
        self.before_install(false)
    }

    fn before_install(&self, from_grip: bool) -> Allocation {
        *self.estimates.memory[usize::from(from_grip)].get_or_init(|| {
            self.view
                .allocate_memory(self.projected_grip() - i16::from(from_grip), self.rig())
        })
    }

    fn projected_grip(&self) -> i16 {
        let grip = if self.corp() {
            self.view.runner.hand_size
        } else {
            self.hand.len()
        };
        let moved = self.projected_install.is_some_and(|tool| {
            !self.corp() && !tool.uid.is_empty() && self.hand.iter().any(|p| p.uid == tool.uid)
        });
        grip as i16 - i16::from(moved)
    }

    /// Reserve successive grip installs in order, including earlier grants.
    /// The caller knows the grip after any draw or search.
    pub(crate) fn programs_fit(
        &self,
        mut grip: i16,
        ids: impl IntoIterator<Item = PrintId>,
    ) -> bool {
        let mut bought = Vec::<Seen>::new();
        for id in ids {
            grip -= 1;
            let room = self.view.allocate_memory(grip, self.rig().chain(&bought));
            if room.accepting(id).free() < 0 {
                return false;
            }
            grip -= self.install_damage(id) as i16;
            bought.push(Seen {
                id: Some(id),
                ..Default::default()
            });
        }
        true
    }

    pub(crate) fn new_install(&self, id: PrintId) -> InstallMove<'_> {
        InstallMove {
            seat: self,
            id,
            origin: Origin::Other,
            retired: None,
            earlier: Earlier::default(),
        }
    }

    pub(crate) fn grip_install(&self, id: PrintId) -> InstallMove<'_> {
        InstallMove {
            origin: Origin::Grip(None),
            ..self.new_install(id)
        }
    }

    pub(crate) fn held_as_hand(host: &Seen) -> bool {
        host.live_text()
            .is_some_and(|d| d.modifiers.contains(&Modifier::HeldAsHand))
    }

    /// Before a picker exists, a Runner may consider a visible held copy
    /// only while its host lets it stand in for a card in the grip. Never
    /// add these to the hand used to pay costs or survive damage.
    pub(crate) fn grip_install_candidates(&self) -> impl Iterator<Item = (&Seen, InstallMove<'_>)> {
        let held = self
            .rig()
            .filter(|host| Self::held_as_hand(host))
            .flat_map(|host| &host.held)
            .filter(|p| p.hosted_condition.is_none());
        self.hand
            .iter()
            .chain(held)
            .filter(|p| {
                !self.corp()
                    && self.retains(p)
                    && self.projected_install.is_none_or(|tool| tool.uid != p.uid)
            })
            .filter_map(|p| Some((p, self.visible_install(p.id?, Some(&p.uid)))))
    }

    /// Once a picker exists, its offers already describe the legal copies.
    pub(in crate::runner) fn offered_install<'a>(
        &'a self,
        a: &'a Offer,
    ) -> Option<InstallMove<'a>> {
        if a.pick_purpose != Some(PickPurpose::Install) || a.play_warning || a.unselect {
            return None;
        }
        Some(self.visible_install(a.id?, Some(a.card.as_deref()?)))
    }

    pub(crate) fn remaining_heap(&self) -> impl DoubleEndedIterator<Item = &Seen> {
        self.view.runner.discard.iter().filter(|p| {
            !self.spent_rig.contains(&p.uid.as_str())
                && self.projected_install.is_none_or(|tool| tool.uid != p.uid)
        })
    }

    pub(crate) fn heap_install<'a>(&'a self, card: &'a Seen) -> Option<InstallMove<'a>> {
        Some(InstallMove {
            origin: Origin::Heap(&card.uid),
            ..self.new_install(card.id?)
        })
    }

    /// Keep the same physical source when a prepared install is re-evaluated
    /// for a different server or for its effect on another installed program.
    pub(in crate::runner) fn visible_install<'a>(
        &'a self,
        id: PrintId,
        uid: Option<&'a str>,
    ) -> InstallMove<'a> {
        let origin = match uid.filter(|name| !name.is_empty()) {
            Some(uid) if self.remaining_heap().any(|p| p.uid == uid) => Origin::Heap(uid),
            Some(uid) if !self.corp() && self.hand.iter().any(|p| p.uid == uid) => {
                Origin::Grip(Some(uid))
            }
            _ => Origin::Other,
        };
        InstallMove {
            origin,
            ..self.new_install(id)
        }
    }
}

impl<'a> InstallMove<'a> {
    pub(crate) fn retiring(mut self, retired: Option<&'a Seen>) -> Self {
        self.retired = retired;
        self
    }

    pub(in crate::runner) fn after_layers(
        mut self,
        initial: Option<&'a Seen>,
        tools: &'a [Seen],
        spent: &'a [&'a str],
    ) -> Self {
        self.earlier = Earlier {
            initial,
            tools,
            spent,
        };
        self
    }

    fn leaving(&self, p: &Seen) -> bool {
        self.retired.is_some_and(|gone| crate::leaves_with(gone, p))
            || !self.earlier.spent.is_empty()
                && self.seat.rig().chain(self.earlier.initial).any(|gone| {
                    self.earlier.spent.contains(&gone.uid.as_str()) && crate::leaves_with(gone, p)
                })
    }

    pub(super) fn rig(&self) -> impl Iterator<Item = &'a Seen> + Clone + '_ {
        self.seat
            .rig()
            .chain(self.earlier.initial)
            .filter(move |p| !self.leaving(p))
            .chain(self.earlier.tools)
    }

    pub(in crate::runner) fn source(&self, discount: i64) -> InstallFrom {
        match self.origin {
            Origin::Heap(_) => InstallFrom::Heap(discount),
            _ => InstallFrom::Standard(discount),
        }
    }

    pub(crate) fn charge(
        &self,
        discount: i64,
        after_program: bool,
    ) -> Option<crate::accounts::InstallCharge> {
        self.seat
            .install_charge_on(self.id, self.source(discount), after_program, self.rig())
    }

    pub(crate) fn price(
        &self,
        discount: i64,
        previous: Option<&crate::accounts::InstallSpend>,
    ) -> Option<(i64, crate::accounts::InstallSpend)> {
        self.seat
            .install_price_on(self.id, self.source(discount), previous, self.rig())
    }

    /// The incoming program must fit before its own grants or counters
    /// become active. Installed strength observes the second, settled rig.
    pub(crate) fn space(&self) -> i64 {
        let room = if self.retired.is_none()
            && self.earlier.initial.is_none()
            && self.earlier.tools.is_empty()
            && self.earlier.spent.is_empty()
        {
            self.seat.before_install(self.uses_grip())
        } else {
            self.seat
                .view
                .allocate_memory(self.entry_grip(), self.rig())
        };
        room.accepting(self.id).free()
    }

    pub(in crate::runner) fn unused(&self) -> i64 {
        self.installed_memory(&Seen {
            id: Some(self.id),
            ..Default::default()
        })
        .unused()
    }
    fn installed_memory(&self, tool: &Seen) -> Allocation {
        self.seat
            .view
            .allocate_memory(self.grip(), self.rig().chain([tool]))
    }

    pub(crate) fn heap_uid(&self) -> Option<&'a str> {
        match self.origin {
            Origin::Heap(uid) => Some(uid),
            _ => None,
        }
    }

    fn heap_subtype(&self, subtype: &str) -> i16 {
        let s = self.seat;
        let moved = |p: &Seen| {
            self.heap_uid() == Some(p.uid.as_str())
                || self.earlier.spent.contains(&p.uid.as_str())
                || self.earlier.initial.is_some_and(|tool| tool.uid == p.uid)
        };
        s.remaining_heap()
            .filter(|p| !moved(p))
            .chain(s.view.faceup_rig(None).filter(|p| {
                (!s.retains(p) || self.leaving(p)) && self.heap_uid() != Some(p.uid.as_str())
            }))
            .filter_map(|p| p.id)
            .filter(|id| id.card().has_subtype(subtype))
            .count() as i16
    }

    pub(in crate::runner) fn entry_grip(&self) -> i16 {
        let s = self.seat;
        let n = s.projected_grip();
        let initial = self
            .earlier
            .initial
            .is_some_and(|tool| !s.corp() && s.hand.iter().any(|p| p.uid == tool.uid));
        n - i16::from(initial) - i16::from(self.uses_grip())
    }

    pub(in crate::runner) fn uses_grip(&self) -> bool {
        matches!(self.origin, Origin::Grip(_))
    }

    pub(in crate::runner) fn grip(&self) -> i16 {
        self.entry_grip() - self.seat.install_damage(self.id) as i16
    }

    pub(crate) fn program(&self, target: &Server) -> Seen {
        self.program_with_power(target, None)
    }

    /// A purchased counter is an input to the printed strength formula.
    pub(in crate::runner) fn program_with_power(
        &self,
        target: &Server,
        power: Option<i64>,
    ) -> Seen {
        let id = self.id;
        let mut tool = Seen {
            id: Some(id),
            installed_this_turn: true,
            ..Default::default()
        };
        if let Origin::Grip(Some(uid)) | Origin::Heap(uid) = self.origin {
            tool.uid = uid.to_owned();
        }
        tool.stealth = self.seat.stealth_in(id, Some(&target.id), self.rig());
        tool.counters.power =
            rig::counted_power(id, || self.installed_memory(&tool).unused()).unwrap_or_default();
        self.seat.install_counters(&mut tool, id, self.rig());
        tool.counters.power += power.unwrap_or_default();
        let bonus = definition(id).and_then(|d| d.strength).map_or(0, |f| {
            f(&Installation {
                change: Some((*self, &tool)),
                viruses: self.seat.counted_viruses_in(&tool, false, self.rig()),
                ..Installation::new(self.seat.view, id, target, &tool)
            })
        });
        tool.strength = Some(i64::from(id.card().strength.unwrap_or_default()) + i64::from(bonus));
        tool
    }
}

struct Installation<'a> {
    board: &'a Observation,
    id: PrintId,
    target: &'a Server,
    piece: &'a Seen,
    corp_credits: i64,
    viruses: i64,
    change: Option<(InstallMove<'a>, &'a Seen)>,
}

impl<'a> Installation<'a> {
    fn new(board: &'a Observation, id: PrintId, target: &'a Server, piece: &'a Seen) -> Self {
        Self {
            board,
            id,
            target,
            piece,
            corp_credits: board.corp.credits,
            viruses: piece.counters.virus,
            change: None,
        }
    }

    fn count(&self, test: impl Fn(PrintId) -> bool) -> i16 {
        if let Some((change, _)) = self.change {
            change
                .rig()
                .filter_map(|p| p.id)
                .chain([change.id])
                .filter(|id| test(*id))
                .count() as i16
        } else {
            self.board
                .faceup_rig(None)
                .filter_map(|p| p.id)
                .filter(|id| test(*id))
                .count() as i16
        }
    }
}
impl Strength for Installation<'_> {
    fn core(&self) -> i16 {
        i16::from(self.board.runner.core)
            + self
                .change
                .map_or(0, |(m, _)| m.seat.install_injury(m.id).1)
    }
    fn grip(&self) -> i16 {
        self.change
            .map_or(self.board.runner.hand_size as i16, |(m, _)| m.grip().max(0))
    }
    fn installed_this_turn(&self) -> bool {
        true
    }
    fn used_this_turn(&self) -> bool {
        // A prospective rez resolves mandatory rez effects before the
        // encounter. A live layer already includes its current bonus.
        self.id.card().kind == Kind::Ice
            && !self.piece.rezzed
            && !self.piece.suppressed
            && effects(self.id, Event::Rezzed).any(|e| matches!(e, Effect::MarkUsed))
    }
    fn attacked_ice(&self) -> i16 {
        self.target.ice.len() as i16
    }
    fn programs(&self) -> i16 {
        self.count(|id| id.card().kind == Kind::Program)
    }
    fn heap_subtype(&self, subtype: &str) -> i16 {
        if let Some((change, _)) = self.change {
            return change.heap_subtype(subtype);
        }
        self.board
            .runner
            .discard
            .iter()
            .filter_map(|p| p.id)
            .filter(|id| id.card().has_subtype(subtype))
            .count() as i16
    }
    fn installed_subtype(&self, subtype: &str) -> i16 {
        self.count(|id| id.card().has_subtype(subtype))
    }
    fn icebreakers(&self) -> i16 {
        self.installed_subtype("icebreaker")
    }
    fn unused_memory(&self) -> i16 {
        self.change
            .map_or_else(
                || self.board.unused_memory(),
                |(m, added)| m.installed_memory(added).unused(),
            )
            .max(0) as i16
    }
    fn tags(&self) -> u16 {
        card_tags(self.board.runner.effective_tags())
    }
    fn tagged(&self) -> bool {
        self.board.runner.tagged()
    }
    fn hand(&self) -> usize {
        let moved = self.id.card().kind == Kind::Ice
            && self.board.hand.iter().any(|p| p.uid == self.piece.uid);
        self.board.corp.hand_size.saturating_sub(usize::from(moved))
    }
    fn threat(&self) -> i16 {
        self.board.runner.points.max(self.board.corp.points) as i16
    }
    fn corp_points(&self) -> i16 {
        self.board.corp.points as i16
    }
    fn corp_credits(&self) -> i16 {
        self.corp_credits as i16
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
            + i16::from(self.id.card().kind == Kind::Ice && self.id.card().has_subtype(subtype))
    }
    // Counters, run effects and the protected server belong to different
    // contexts from this unhosted, freshly installed program.
    fn printed_x(&self) -> i16 {
        0
    }
    fn power(&self) -> i16 {
        let initial = self.piece.counters.power as i16;
        if self.id.card().kind != Kind::Ice {
            return initial;
        }
        let loaded: i16 = effects(self.id, Event::Rezzed)
            .filter_map(|effect| match effect {
                Effect::Corp(trace7_rules::cards::CorpEffect::LoadPower(n)) => Some(n),
                _ => None,
            })
            .sum();
        initial.saturating_add(loaded)
    }
    fn viruses(&self) -> i16 {
        self.viruses.min(i64::from(i16::MAX)) as i16
    }
    fn advancement(&self) -> i16 {
        self.piece.ice_advancement()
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
        self.id.card().kind == Kind::Ice
            && !self
                .target
                .ice
                .iter()
                .rev()
                .skip(1)
                .any(|p| p.uid == self.piece.uid)
    }
    fn only_ice(&self) -> bool {
        self.protecting_count() == 1
    }
    fn server_name(&self) -> Option<&str> {
        (self.id.card().kind == Kind::Ice).then_some(self.target.id.as_str())
    }
    fn protecting_count(&self) -> usize {
        // An ice in HQ is being proposed as a new outer layer.
        if self.id.card().kind != Kind::Ice {
            return 0;
        }
        self.target.ice.len()
            + usize::from(!self.target.ice.iter().any(|p| p.uid == self.piece.uid))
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
            let installed = Installation::new(&board, id, &target, &guard);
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
        Some(self.guard_quote(ice, site)?.current)
    }

    pub(crate) fn guard_quote(&self, ice: &Seen, site: &Server) -> Option<StrengthQuote> {
        let fee = if ice.rezzed {
            0
        } else {
            horizon::layers::defense::fee(ice)
        };
        self.guard_strength_at(ice, site, self.view.corp.credits - fee)
    }

    pub(in crate::runner) fn guard_strength_at(
        &self,
        ice: &Seen,
        site: &Server,
        remaining: i64,
    ) -> Option<StrengthQuote> {
        let id = ice.print()?;
        self.view
            .ice_strength_at(ice, site, self.rig(), remaining, |corp_credits| {
                Installation {
                    corp_credits,
                    ..Installation::new(self.view, id, site, ice)
                }
            })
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
        let shared = original
            .virus_donor(self.rig())
            .map_or(0, |p| p.counters.virus);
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
                viruses: guard.counters.virus + donor,
                ..Installation::new(self.view, id, target, guard)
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
        let donor = tool.virus_donor(rig);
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
        let n = count(&Installation::new(self.view, p.id?, target, p));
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
    pub(in crate::runner) fn install_counters<'a>(
        &self,
        tool: &mut Seen,
        id: PrintId,
        rig: impl Iterator<Item = &'a Seen> + Clone,
    ) {
        // Refill before installation triggers add counters, as in PaidInstall::place.
        if let Some(d) = definition(id)
            && let Some(b) = d.bonuses.recurring
        {
            tool.counters.credit = self.recurring_target(tool, b.amount, rig.clone());
        }
        for effect in effects(id, Event::Installed) {
            match effect {
                Effect::Runner(RunnerEffect::Power(n)) => tool.counters.power += i64::from(n),
                Effect::AddVirus(n) => tool.counters.virus += i64::from(n),
                Effect::Load(n) => tool.counters.credit += i64::from(n),
                _ => {}
            }
        }
        tool.counters.virus += Self::virus_bonus_in(id, rig);
    }

    /// Installing one program can also change a different breaker's
    /// strength. Keep its observed modifiers and apply only the change
    /// in its printed bonus from the rig and remaining memory.
    pub(in crate::runner) fn companion_after_install(
        &self,
        original: &Seen,
        added: &Seen,
        retired: Option<&Seen>,
        target: &Server,
    ) -> Option<Seen> {
        let id = original.id?;
        let bonus = definition(id)?.strength?;
        let old = original.strength?;
        let mut context = Installation {
            viruses: self.counted_viruses(original, false),
            ..Installation::new(self.view, id, target, original)
        };
        let before = bonus(&context);
        let change = self
            .visible_install(added.id?, Some(&added.uid))
            .retiring(retired);
        context.viruses = self.counted_viruses_in(original, false, change.rig().chain([added]));
        context.change = Some((change, added));
        let change = bonus(&context) - before;
        (change != 0).then(|| Seen {
            strength: Some(old + i64::from(change)),
            ..original.clone()
        })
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
                d.steal_requirement.trash_target().is_some() && self.steal_rig_shortfall(d) > 0
            }) && prizes::prize(id, true).is_some_and(|p| near_win(&v.runner, p as i64))
        })?;
        let launch = v.offers.iter().position(|a| {
            a.kind == OfferKind::Run && a.server.as_deref() == Some("archives") && !a.early_answer
        })?;
        let search = v.offers.iter().position(horizon::tutor);
        let r = &v.runner;
        let goal = Prize::single(self.quote_agenda(
            site,
            prize::Agenda::pile(prize, site),
            prizes::SiteTax::forecast(site, self.view.corp.credits),
            true,
        )?);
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
                v.offers.iter().position(|a| {
                    a.kind == OfferKind::Play && a.card.as_ref() == Some(&self.hand[slot].uid)
                })
            });
            let seeking = tool.held.is_none();
            let Some(action) = (if seeking { search } else { install }) else {
                continue;
            };
            let a = &v.offers[action];
            // The search event or the held program leaves grip.
            let change = self.grip_install(tool.id);
            let grip = change.grip();
            if grip < 0 {
                continue;
            }
            let program = change.program(site);
            let Some(travel) = self.with_payment(&tool.committed, |seat| {
                seat.route_cost(&trip, Some(&program), false)
            }) else {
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
                    .position(|a| a.kind == OfferKind::Credit && !a.early_answer)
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
