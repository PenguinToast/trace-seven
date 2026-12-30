//! Shared point valuation and sampling without replacement.
use super::{Kind, Modifier, PrintId, Server, StealScope, Visible, definition};
use trace7_rules::cards::combat::AccessSite;
use trace7_rules::{
    Side,
    cards::behavior::{ScoreEntry, Scoring},
};

/// A route can consume the same finite prevention available at access.
#[derive(Clone, Copy, Default)]
pub(crate) struct ContestGrip {
    raw: i64,
    saved: i64,
}

impl ContestGrip {
    pub(crate) fn required(self, shield_used: bool) -> i64 {
        self.raw - if shield_used { 0 } else { self.saved }
    }
}

#[derive(Default)]
pub(crate) struct Taxes {
    pub(crate) pool: i64,
    pub(crate) clicks: i64,
    pub(crate) grip: i64,
    pub(crate) points: i64,
    pub(crate) advancement: i64,
}

impl Taxes {
    /// Printed costs apply only to active text. Global and local taxes
    /// still apply to the physical card and its actual advancements.
    pub(crate) fn steal_cost(
        &self,
        advancement: i64,
        text: Option<&super::Definition>,
    ) -> crate::plans::budget::Spend {
        crate::plans::budget::Spend {
            credits: (self.pool
                + self.advancement * advancement
                + text.map_or(0, |d| i64::from(d.steal_fee)))
            .max(0),
            clicks: self.clicks + text.map_or(0, |d| i64::from(d.steal_clicks)),
            cards: self.grip + text.map_or(0, steal_cards),
        }
    }

    /// Forecast a fresh agenda from public information. At the actual
    /// decision the rules quote the physical copy, including its counters.
    pub(crate) fn steal_points(&self, id: PrintId, origin: AccessSite, suppressed: bool) -> i64 {
        let points = entry_points(
            id,
            trace7_rules::Side::Runner,
            origin == AccessSite::Archives,
            suppressed,
        );
        i64::from(points) - self.points
    }
}

impl super::Seat<'_> {
    /// Estimates are reusable only within the same effective rules. Current
    /// access locks are never applied to every remaining card in a sample.
    pub(crate) fn with_steal_scope<T>(
        &self,
        scope: StealScope,
        evaluate: impl FnOnce(&super::Seat<'_>) -> T,
    ) -> T {
        if self.steal_window() == self.view.runner.steal_limits.at(scope) {
            return evaluate(self);
        }
        evaluate(&super::Seat {
            steal_scope: scope,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        })
    }

    pub(crate) fn steal_window(&self) -> trace7_rules::run::StealWindow<'_> {
        self.view.runner.steal_limits.at(self.steal_scope)
    }

    pub(crate) fn steal_taxes(&self, site: &Server) -> Taxes {
        self.taxes_with_local(SiteTax::active(site))
    }

    pub(crate) fn taxes_with_local(&self, local: SiteTax) -> Taxes {
        let mut tax = Taxes {
            pool: local.credits,
            clicks: local.clicks,
            grip: local.grip + local.net,
            ..Default::default()
        };
        let cards = self
            .view
            .servers
            .iter()
            .flat_map(|site| site.root.iter().filter(|p| p.rezzed))
            .chain(&self.view.corp.scored)
            .chain(self.rig())
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .chain(self.view.corp.active_current)
            .chain(self.view.active_lockdown)
            .chain(self.view.runner.active_current);
        for text in cards.filter_map(definition) {
            let fee = text.global_steal_fee();
            tax.pool += i64::from(fee.base);
            tax.advancement += i64::from(fee.per_advancement);
            for &modifier in text.modifiers {
                if let Modifier::RunnerPointTax(n) = modifier {
                    tax.points += i64::from(n);
                }
            }
        }
        tax
    }

    pub(crate) fn root_entry_fee(&self, site: &Server) -> i64 {
        if matches!(site.id.as_str(), "hq" | "rd" | "archives") {
            return 0;
        }
        self.view
            .corp
            .active_identity
            .and_then(definition)
            .map_or(0, |d| i64::from(d.remote_access_fee()))
    }

    /// From the Corp's side, allow visible protection against the access
    /// hit. The actual steal payment (including net damage) is compulsory.
    pub(crate) fn entry_grip(
        &self,
        site: &Server,
        d: &super::Definition,
        bank: i64,
        n: i64,
    ) -> i64 {
        self.contest_grip(site, None, d, bank, n).required(false)
    }

    /// A scoring forecast must cover both the theft payment and any
    /// subsequent damage. A winning steal ends before retaliation.
    /// No spare click or cash for optional avoidance is guaranteed.
    pub(crate) fn contest_grip(
        &self,
        site: &Server,
        id: Option<PrintId>,
        d: &super::Definition,
        bank: i64,
        advancement: i64,
    ) -> ContestGrip {
        use trace7_rules::cards::{Event, behavior::Damage, effects};
        if self.flatline_blocked() {
            return ContestGrip {
                raw: steal_cards(d),
                saved: 0,
            };
        }
        let origin = match site.id.as_str() {
            "hq" | "rd" | "archives" => AccessSite::pile(&site.id),
            _ => AccessSite::Installed,
        };
        let raw = entry_cards(d, origin, bank, advancement);
        let access = raw - steal_cards(d);
        let saved = if access > 0 {
            self.access_shield(Damage::Net, access)
                .max(self.net_guard(access))
                .min(access)
        } else {
            0
        };
        let mut grip = ContestGrip { raw, saved };
        if let Some(id) = id.filter(|id| {
            id.card().kind == Kind::Agenda
                && !super::near_win(
                    &self.view.runner,
                    self.steal_taxes(site).steal_points(*id, origin, false),
                )
        }) {
            let hit = self.theft_hit(id, true, &mut 0, &mut 0);
            grip.raw += hit;
            // On a plain net hit with no earlier access damage,
            // protection can be saved for the stolen card itself.
            if hit > 0
                && access == 0
                && effects(id, Event::Stolen).any(
                    |e| matches!(e, super::Effect::Damage(Damage::Net, n) if i64::from(n) == hit),
                )
            {
                grip.saved = hit - self.pass_loss(hit, &mut false);
            }
        }
        grip
    }

    /// Cost to reach and steal one prize, excluding other local taxes.
    pub(crate) fn access_and_steal(&self, site: &Server, d: &super::Definition) -> i64 {
        self.root_entry_fee(site) + i64::from(d.steal_fee)
    }

    /// A faceup program can pay a trash cost even when hosted. A
    /// shuffle uses the rig itself. Both seats see these installations.
    pub(crate) fn steal_rig_shortfall(&self, d: &super::Definition) -> i64 {
        if steal_target(d).is_some() && !self.rig().any(|p| self.steal_accepts(d, p)) {
            return 1;
        }
        self.shuffle_shortfall(d)
    }

    /// Check the actual predicate for an installed or proposed payment.
    pub(crate) fn steal_accepts(&self, d: &super::Definition, p: &super::Seen) -> bool {
        if let Some(target) = steal_target(d) {
            return self.rig_candidate(p).is_some_and(target.eligible);
        }
        d.steal_shuffle.is_some()
    }

    /// Shuffle-for-steal selects from the rig itself. Hosted cards are
    /// not extra choices, and a program already retired is unavailable.
    pub(crate) fn shuffle_shortfall(&self, d: &super::Definition) -> i64 {
        let Some((count, _)) = d.steal_shuffle else {
            return 0;
        };
        let installed = self
            .view
            .rig
            .iter()
            .chain(self.projected_install)
            .filter(|p| self.retains(p))
            .count();
        usize::from(count).saturating_sub(installed) as i64
    }
}

/// A public agenda can expose a point even when the Corp has no
/// recovery operation. The printed cost may require a removable tag.
pub(super) fn returnable(p: &super::Seen) -> Option<(usize, trace7_rules::cards::Cost)> {
    use trace7_rules::cards::{Cost, ai::Hint};
    let id = p.print()?;
    let d = definition(id)?;
    if p.suppressed
        || !d
            .ai
            .iter()
            .any(|h| matches!(h, Hint::ShuffleFromRunnerScore))
    {
        return None;
    }
    let [ability] = d.abilities else { return None };
    if !matches!(ability.cost, Cost::ClickRemoveTag | Cost::Click(1)) {
        return None;
    }
    Some((prize(id, false).filter(|&n| n > 0)?, ability.cost))
}

/// The steal prompt's text is for display. As in the live steal quote,
/// the target rule determines which zone pays. The installed target in
/// the current pool is a faceup program.
pub(crate) fn steal_target(
    d: &super::Definition,
) -> Option<&trace7_rules::cards::selection::Target> {
    d.steal_trash?;
    match d.order_rule? {
        trace7_rules::cards::orders::Rule::Target(target) => Some(target),
        _ => None,
    }
}

/// Cards needed after entry damage, excluding taxes from other cards.
/// Discard is a cost even when net damage cannot be suffered.
pub(crate) fn steal_cards(d: &super::Definition) -> i64 {
    i64::from(d.steal_net)
        + i64::from(
            d.steal_trash.is_some()
                && matches!(
                    d.order_rule,
                    Some(trace7_rules::cards::orders::Rule::TrashFromGrip)
                ),
        )
}

/// A winning steal still requires surviving access and paying the cost.
/// This quote excludes other cards' taxes and any prevention shared by hits.
pub(crate) fn entry_cards(
    d: &super::Definition,
    site: trace7_rules::cards::combat::AccessSite,
    bank: i64,
    advancement: i64,
) -> i64 {
    d.access_damage(site, bank, advancement) + steal_cards(d)
}

pub(super) fn prize(id: PrintId, from_archives: bool) -> Option<usize> {
    award(id, Side::Runner, from_archives)
}

pub(crate) fn award(id: PrintId, side: Side, from_archives: bool) -> Option<usize> {
    if id.card().kind != Kind::Agenda {
        return None;
    }
    let value = entry_points(id, side, from_archives, false);
    Some(value.max(0) as usize)
}

pub(super) fn entry_points(id: PrintId, side: Side, from_archives: bool, suppressed: bool) -> i16 {
    let rule = Scoring::for_print(id);
    let counters = if suppressed {
        0
    } else {
        (rule.added_counters)(ScoreEntry {
            side,
            from_archives,
        })
    };
    rule.value(side, counters, id.card().points.unwrap_or_default())
}

pub(super) fn combinations(size: usize, draws: usize) -> f64 {
    if draws > size {
        return 0.;
    }
    (1..=draws.min(size - draws)).fold(1., |ways, i| ways * (size + 1 - i) as f64 / i as f64)
}

/// Sampling without replacement. The target can be a prize, a
/// purchase above a threshold, or a card surviving random damage.
pub(super) fn all_miss(size: usize, misses: usize, draws: usize) -> f64 {
    debug_assert!(misses <= size);
    if draws > misses {
        return 0.;
    }
    (0..draws)
        .map(|i| (misses - i) as f64 / (size - i) as f64)
        .product()
}

/// Only rules attached to this server. Global modifiers leave play as
/// soon as their source does, even during the same breach.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(crate) struct SiteTax {
    pub credits: i64,
    pub clicks: i64,
    pub net: i64,
    pub grip: i64,
    pub copy: bool,
}

impl SiteTax {
    /// A bid can unlock a steal only if independent restrictions allow it.
    /// Suppression blanks a printed net cost, never a server's extra cost.
    /// Preventing the cost is different from surviving an access hit.
    pub(super) fn permits(
        self,
        seat: &super::Seat<'_>,
        id: PrintId,
        archives: bool,
        text: Option<&super::Definition>,
    ) -> bool {
        let runner = &seat.view.runner;
        let window = seat.steal_window();
        window.permits(
            id,
            archives,
            self.copy,
            runner.scored.iter().filter_map(|p| p.id),
        ) && !((self.net > 0 || text.is_some_and(|d| d.steal_net > 0))
            && window.net_cost_blocked(seat.rig().filter(|p| !p.suppressed).filter_map(|p| p.id)))
    }

    pub(super) fn from_print(id: PrintId) -> Self {
        let mut tax = Self::default();
        tax.add(id);
        tax
    }

    pub(super) fn installed(site: &Server) -> Self {
        let mut taxes = Self::default();
        for id in site
            .root
            .iter()
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(Visible::print)
        {
            taxes.add(id);
        }
        taxes
    }

    pub fn active(site: &Server) -> Self {
        let mut taxes = Self::installed(site);
        for &id in &site.lingering {
            taxes.add(id);
        }
        taxes
    }

    /// Include only the upgrades the Runner has already seen. Do not
    /// identify a hidden defender from a deck list or another server.
    pub fn forecast(site: &Server, mut bank: i64) -> Self {
        let mut tax = Self::active(site);
        for face in site.root.iter().filter(|f| !f.rezzed && !f.suppressed) {
            let Some(id) = face.seen_id else { continue };
            let price = face.rez_cost.or_else(|| id.card().cost.map(i64::from));
            if let Some(fee) = price.filter(|&n| n <= bank) {
                let before = tax;
                tax.add(id);
                if before != tax {
                    bank -= fee;
                }
            }
        }
        tax
    }

    pub(super) fn add(&mut self, id: PrintId) {
        let Some(text) = definition(id) else { return };
        let tax = text.server_steal_tax();
        self.credits += i64::from(tax.credits);
        self.clicks += i64::from(tax.clicks);
        self.net += i64::from(tax.net);
        self.grip += i64::from(tax.grip);
        self.copy |= tax.requires_copy;
    }
}
