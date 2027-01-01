//! The opponent receives only an acting seat's projection. All tactical
//! estimates derive from this menu, public board facts and visible prints.
//! A missing id never gets resolved against a deck, a private slot or a log.
mod accounts;
mod choices;
mod draw;
mod income;
mod intent;
mod knowledge;
pub use knowledge::{Model, RunnerKnowledge, remote_features};
mod order;
mod plans;
pub use order::compare_offers;
mod printed;
mod prizes;
mod psi;
pub mod replies;
mod runs;
#[cfg(test)]
mod tests;
mod variation;
mod visits;
pub use visits::LoopGuard;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use trace7_rules::cards::economy::{Economy, Payout};

/// Only registered quantities, never draw order, hidden slots, or RNG state.
pub type List = BTreeMap<PrintId, u16>;

/// Private to one AI seat on the active branch. A caller commits a candidate
/// only together with the move that produced it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// Opaque branch state for an optional external opponent.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub external: String,
    bluff: corp::Bluff,
    last_purge: Option<u32>,
    arranged_top: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    title_rewards: Vec<(u32, String)>,
    runs: runs::Runs,
    knowledge: knowledge::Knowledge,
    intent: intent::Intent,
    visits: LoopGuard,
    psi: psi::History,
}

#[derive(Clone, Copy, Default)]
pub struct Context<'a> {
    pub level: u8,
    pub practice: bool,
    pub own: Option<&'a List>,
    pub opponent: Option<&'a List>,
    /// A single sample derived outside the policy. No access to the seed.
    pub roll: Option<f64>,
}

#[derive(Debug)]
pub struct Decision {
    pub index: usize,
    pub memory: Memory,
}

mod corp;
mod encounter;
mod opening;
mod optional;
mod runner;
pub use runner::matches_class;
mod style;
mod tactics;
mod tolls;
mod trace;

use trace7_rules::cards::{Class, Definition, Effect, Modifier, ai::Hint, definition};
use trace7_rules::observation::{
    AccessKind, AccessScope, Card as Seen, Observation, Offer, OfferKind, PickPurpose, Player, Row,
    RowAction, Server,
};
use trace7_rules::runner::{InstallFrom, InstallWindow};
use trace7_rules::{Card, Kind, PrintId};

const APPRENTICE: u8 = 0;
const ARCHITECT: u8 = 2;

trait Visible {
    /// The physical card determines its price, type and subtypes.
    fn print(&self) -> Option<PrintId>;

    /// Borrowing changes the text alone. The visible owner retains the
    /// counters, usage, suppression and handle that pay for that text.
    fn ability_print(&self) -> Option<PrintId> {
        self.print()
    }
}
impl Visible for PrintId {
    fn print(&self) -> Option<PrintId> {
        Some(*self)
    }
}
impl Visible for Offer {
    fn print(&self) -> Option<PrintId> {
        self.id
    }

    fn ability_print(&self) -> Option<PrintId> {
        self.copied_ability.map(|(id, _)| id).or(self.id)
    }
}
impl Visible for Seen {
    fn print(&self) -> Option<PrintId> {
        self.id.or(self.seen_id)
    }

    fn ability_print(&self) -> Option<PrintId> {
        Seen::ability_print(self)
    }
}
impl<T: Visible> Visible for &T {
    fn print(&self) -> Option<PrintId> {
        T::print(*self)
    }

    fn ability_print(&self) -> Option<PrintId> {
        T::ability_print(*self)
    }
}

fn printed(piece: &impl Visible) -> Option<&'static Card> {
    piece.print().map(PrintId::card)
}
fn rules(piece: &impl Visible) -> Option<&'static Definition> {
    piece.ability_print().and_then(definition)
}

/// One visible owner of identity text. A hosted identity does not add
/// a second source to the rig and never supplies its own turn limits.
#[derive(Clone, Copy)]
struct IdentityText<'a> {
    uid: &'a str,
    print: PrintId,
    used: &'a [bool],
    counters: &'a trace7_rules::observation::Counters,
}

impl<'a> IdentityText<'a> {
    fn main(player: &'a Player) -> Option<Self> {
        Some(Self {
            uid: &player.identity_handle,
            print: player.active_identity?,
            used: &player.identity_used,
            counters: &player.identity_counters,
        })
    }

    fn granted(p: &'a Seen) -> Option<Self> {
        let print = p.borrowed_print?;
        (!p.suppressed && print.card().kind == Kind::Identity).then_some(Self {
            uid: &p.uid,
            print,
            used: &p.used,
            counters: &p.counters,
        })
    }
}
fn play_clicks(id: PrintId) -> i64 {
    i64::from(trace7_rules::printed_play_clicks(id))
}
fn agenda(piece: &impl Visible) -> bool {
    printed(piece).is_some_and(|p| p.kind == Kind::Agenda)
}
/// Action-phase basics and ordinary installations have an implicit
/// click. The offer quotes the full price of runs, played events and
/// abilities, including activations that legitimately cost no click.
fn action_clicks(a: &Offer) -> i64 {
    let implicit = matches!(
        a.kind,
        OfferKind::Credit
            | OfferKind::Draw
            | OfferKind::RemoveTag
            | OfferKind::Advance
            | OfferKind::TrashResource
    ) || a.kind == OfferKind::Play
        && printed(a).is_some_and(|c| !matches!(c.kind, Kind::Operation | Kind::Event));
    a.click_cost.max(i64::from(implicit))
}
fn cost(action: &Offer) -> i64 {
    action.credit_cost
}
fn income(d: &Definition) -> bool {
    d.income_abilities().next().is_some()
        || d.refill().is_some_and(|terms| terms.credits > 0)
        || d.advancement_cash_out(1).is_some_and(|n| n > 0)
        || d.ai
            .iter()
            .any(|h| matches!(h, Hint::DeferredIncome | Hint::FlexibleIncome))
}
fn near_win(player: &Player, points: i64) -> bool {
    player.point_goal().wins(player.points + points)
}

/// Forecasts include signed costs and gains. Return to the card rules'
/// counter range without wrapping at either end.
fn card_tags(total: i64) -> u16 {
    total.clamp(0, i64::from(u16::MAX)) as u16
}

/// Lazily scored for exactly one observed decision. A tactical plan can
/// finish without scoring the ordinary action menu. Expert search can
/// still request that menu without rescoring it or changing the pilot.
#[derive(Default)]
struct Menu {
    corp: std::cell::OnceCell<Vec<f64>>,
    runner: runner::Scores,
    turn: std::cell::OnceCell<(runner::RunnerChoice, Option<intent::Parameter>)>,
}

/// The ordinary faceup rig is a contiguous slice. Index only exceptions
/// (hosted, removed or projected tools), keeping physical copies and order.
#[derive(Default)]
struct Rig {
    prefix: usize,
    rest: Vec<(RigSource, Box<[usize]>)>,
}

#[derive(Clone, Copy)]
enum RigSource {
    Installed(usize),
    Projected,
    Server(usize, usize),
}

struct Seat<'a> {
    view: &'a Observation,
    memory: &'a Memory,
    own: Option<&'a List>,
    opponent: Option<&'a List>,
    practice: bool,
    roll: Option<f64>,
    hand: &'a [Seen],
    retired: Option<&'a Seen>,
    spent_rig: &'a [&'a str],
    /// Run-scoped prohibitions, including a proposed lock when comparing defenses.
    break_locks: &'a [String],
    /// A projection for a later attack must drop the current run's locks.
    access_scope: AccessScope,
    projected_install: Option<&'a Seen>,
    /// Debits already made by this hypothetical line, before the next decision.
    restricted_spend: Option<&'a accounts::InstallSpend>,
    credits: i64,
    clicks: i64,
    level: u8,
    // Forecasts are scoped to one immutable decision. Every hypothetical
    // hand, budget or board must construct a fresh set.
    estimates: corp::Estimates,
    /// A new remote has no installed defenses yet.
    new_server: Server,
}

/// Removing an installation also removes every installed descendant.
/// An unnamed projection never matches a different anonymous tool.
fn leaves_with(host: &Seen, card: &Seen) -> bool {
    std::ptr::eq(host, card)
        || !card.uid.is_empty() && host.uid == card.uid
        || host.hosted.iter().any(|child| leaves_with(child, card))
}

impl Seat<'_> {
    fn corp(&self) -> bool {
        self.view.side.is_corp()
    }
    fn server(&self, name: &str) -> &Server {
        self.view
            .servers
            .iter()
            .find(|s| s.id == name)
            .unwrap_or(&self.new_server)
    }
    /// Evaluate a printed installed-target predicate from the same public
    /// facts for an operation, an on-score choice or a theft payment.
    fn rig_candidate(&self, p: &Seen) -> Option<trace7_rules::cards::selection::Candidate<'_>> {
        let r = &self.view.runner;
        Some(trace7_rules::cards::selection::Candidate {
            card: printed(p)?,
            rezzed: p.rezzed,
            attacked: false,
            source: false,
            same_print: false,
            advanceable: false,
            advancement: p.counters.advancement as i16,
            can_score: false,
            power: p.counters.power as i16,
            faceup: true,
            runner_faction: r.identity.map_or("", |id| &id.card().faction),
            margin: 0,
            tags: card_tags(r.effective_tags()),
        })
    }

    fn retains(&self, p: &Seen) -> bool {
        self.retired.is_none_or(|gone| p.uid != gone.uid)
            && !self.spent_rig.contains(&p.uid.as_str())
    }

    fn visible_rig(&self) -> Rig {
        // A seat provides installed descendants in hosted. Held cards are
        // outside the rig even if that seat sees their faces and counters.
        fn collect(
            seat: &Seat<'_>,
            rig: &mut Rig,
            source: RigSource,
            p: &Seen,
            path: &mut Vec<usize>,
        ) {
            if !seat.retains(p) {
                return;
            }
            if p.faceup_runner_install() {
                if path.is_empty()
                    && rig.rest.is_empty()
                    && matches!(source, RigSource::Installed(i) if i == rig.prefix)
                {
                    rig.prefix += 1;
                } else {
                    rig.rest.push((source, path.clone().into_boxed_slice()));
                }
            }
            for (i, child) in p.hosted.iter().enumerate() {
                path.push(i);
                collect(seat, rig, source, child, path);
                path.pop();
            }
        }
        let mut rig = Rig::default();
        let mut path = Vec::new();
        for (i, p) in self.view.rig.iter().enumerate() {
            collect(self, &mut rig, RigSource::Installed(i), p, &mut path);
        }
        if let Some(p) = self.projected_install {
            collect(self, &mut rig, RigSource::Projected, p, &mut path);
        }
        for (s, site) in self.view.servers.iter().enumerate() {
            for (i, card) in site
                .rows()
                .enumerate()
                .filter(|(_, p)| !p.hosted.is_empty())
            {
                collect(self, &mut rig, RigSource::Server(s, i), card, &mut path);
            }
        }
        rig
    }

    fn rig(&self) -> impl Iterator<Item = &Seen> + Clone {
        let rig = self.estimates.rig.get_or_init(|| self.visible_rig());
        self.view.rig[..rig.prefix]
            .iter()
            .chain(rig.rest.iter().map(|(source, path)| {
                let host = match *source {
                    RigSource::Installed(i) => &self.view.rig[i],
                    RigSource::Projected => self.projected_install.unwrap(),
                    RigSource::Server(s, i) => self.view.servers[s].rows().nth(i).unwrap(),
                };
                path.iter().fold(host, |parent, &i| &parent.hosted[i])
            }))
    }
    fn identities(&self) -> impl Iterator<Item = IdentityText<'_>> {
        IdentityText::main(&self.view.runner)
            .into_iter()
            .chain(self.rig().filter_map(IdentityText::granted))
    }

    fn identity_rules(&self) -> impl Iterator<Item = &'static Definition> {
        self.identities()
            .filter_map(|source| definition(source.print))
    }

    /// Include each installation once. Its guest is already represented
    /// by its effective text. This is for the rig and the main identity.
    fn runner_texts(&self) -> impl Iterator<Item = PrintId> + '_ {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(Visible::ability_print)
            .chain(self.view.runner.active_identity)
    }

    fn installed(&self, id: &str) -> bool {
        self.rig()
            .any(|p| p.id.is_some_and(|print| print.name() == id))
    }

    fn profitable_ability(&self, action: &Offer) -> bool {
        let Some(ability) = action.direct_ability() else {
            return false;
        };
        let Some(payout) = ability.payout else {
            return false;
        };
        let Some(uid) = action.card.as_deref() else {
            return false;
        };
        let balance = || {
            self.rig()
                .chain(
                    self.view
                        .servers
                        .iter()
                        .flat_map(Server::corp_installations),
                )
                .find(|p| p.uid == uid)
                .map_or(0, |p| p.counters.credit)
        };
        if payout.amount(balance()) <= 1 {
            return false;
        }
        // A source installed during discard has no earlier paid menu.
        // Collect own-turn income before it closes for the opposing turn.
        if self.view.phase == "end-window" {
            use trace7_rules::cards::ability::Requirement;
            return action.click_cost == 0
                && matches!(ability.requirement, Some(Requirement::OwnTurn));
        }
        !matches!(payout, Payout::Fixed(_))
            || self.credits < 5
            || action.click_cost == 0 && self.view.phase == "response"
    }

    fn quote_income(&self, mut terms: Economy, price: i64) -> Economy {
        if let Some(rule) = terms.variable.take() {
            terms.credits += rule.archive_bonus(|| {
                trace7_rules::cards::economy::archive_counts(
                    self.view
                        .corp
                        .discard
                        .iter()
                        .filter(|p| !p.facedown_in_archives)
                        .filter_map(|p| p.id),
                )
            });
            terms.credits += rule.runner_agenda_bonus(self.view.runner.scored.len());
            terms.credits += rule.adjustment(
                self.view.runner.hand_size as i64,
                self.credits - price + terms.credits,
                || {
                    trace7_rules::cards::economy::distinct_titles(
                        self.view.corp.scored.iter().filter_map(|p| p.id),
                    ) as i64
                },
            );
        }
        terms
    }

    fn play(&self, action: &Offer) -> i64 {
        if action.secondary || action.play_warning {
            return 0;
        }
        let Some(face) = printed(action) else {
            return 0;
        };
        let Some(d) = rules(action) else {
            return 0;
        };
        if let Some(points) = self.play_points(action) {
            return 155 + 25 * points;
        }
        let price = cost(action);
        // The menu already accounts for restricted funds. Never assume
        // that the credits used to install a card can also pay for a run.
        let corp = face.side.is_corp();
        if !corp && let Some(value) = self.shared_draw(d) {
            return value;
        }
        if !corp
            && !face.has_subtype("run")
            && !self.central_payoff(d)
            && self.risks_last_defense(action, d)
        {
            return -10;
        }
        let deck = if corp {
            self.view.corp.deck
        } else {
            self.view.runner.deck
        };
        if !corp && d.play.iter().any(|e| matches!(e,
            Effect::DamageCost(_, n) | Effect::CyberneticDamage(_, n) if usize::from(*n) >= self.hand.len()
        )) {
            return 0;
        }
        let terms = if corp {
            self.quote_income(d.play_economy(), price)
        } else if let Some(terms) = self.conditional_refill(d, action) {
            // A double that cannot outperform basic draws is usually
            // worth keeping until the grip is depleted.
            if terms.draw <= action.click_cost.max(1) && terms.credits <= price {
                return 0;
            }
            terms
        } else if let Some((credits, cards)) = d.runner_gain_or_draw() {
            self.choose_refill(credits, cards, Some(price))
        } else {
            self.runner_income(action.id, d.play_economy())
        };
        if deck < terms.draw || corp && terms.draw > 0 && deck <= terms.net_draw() {
            return 0;
        }
        if !corp && let Some(score) = self.event_priority(d) {
            return score;
        }
        if !corp
            && d.pay_extra
                .iter()
                .any(|e| matches!(e, Effect::TrashAsCost(Kind::Program)))
        {
            // The same sale will be mandatory on the ensuing pick.
            return self
                .rig()
                .filter_map(|p| self.program_sale(p))
                .max()
                .unwrap_or(-1);
        }
        let profit = terms.credits - price;
        if profit > 1 && (!terms.lose_click || self.clicks == 1 || self.credits < 3) {
            if !corp && terms.cash_only() {
                // A small free payout can wait when spending now would
                // strand a larger transaction already payable from grip.
                return Self::cash_bid(profit);
            }
            return 114 + profit.min(10);
        }
        if terms.draw >= 2 && self.hand.len() <= 3 && (!corp || deck > 7) {
            return 99;
        }
        if !corp
            && terms.draw >= 3
            && let Some(score) = self.draw_into_purchase(action, d)
        {
            return score;
        }
        if corp {
            self.corp_play(action, face, d)
        } else {
            self.runner_play(action, face, d)
        }
    }

    fn rank(&self, action: &Offer) -> i64 {
        self.rank_with_run(action, || {
            self.offered_route(action, action.server.as_deref().unwrap_or_default())
        })
    }

    fn rank_with_run(&self, action: &Offer, run: impl FnOnce() -> i64) -> i64 {
        if self.winning_activation(action) {
            return 400;
        }
        if self.corp()
            && action.kind == OfferKind::Ability
            && !action.early_answer
            && let Some(rank) = self.top_install_priority(action)
        {
            return rank;
        }
        if !self.corp() && self.sacrifices_access(action) {
            return -1;
        }
        // Prefer the actual timing decision over an early answer, which
        // can change if the other seat activates a paid ability first.
        if action.early_answer {
            return -1;
        }
        if let Some(value) = self.savings_choice(action) {
            return value;
        }
        if self.corp()
            && let Some(value) = self
                .mission_defense(action)
                .or_else(|| self.stop_by_trashing(action))
        {
            return value;
        }
        if !self.corp()
            && self.view.phase == "action"
            && let Some(value) = self.mission_preparation(action)
        {
            return value;
        }
        if self.corp()
            && self.view.phase != "action"
            && action.kind == OfferKind::Ability
            && let Some(value) = self.support_action(action)
        {
            return value;
        }
        if let Some(value) = self
            .combined_break(action)
            .or_else(|| self.breaker_pick(action))
            .or_else(|| self.choice(action))
            .or_else(|| self.recovery_value(action))
        {
            return value;
        }
        match action.kind {
            OfferKind::Keep if self.redraw() => 0,
            OfferKind::Keep => 100,
            OfferKind::Mulligan => 50,
            OfferKind::Score if self.draw_reserve(action).is_some() => -1,
            OfferKind::Score if self.lethal_score(action) => 425,
            OfferKind::Score => 400,
            OfferKind::Advance if agenda(action) => self.advance(action),
            OfferKind::Rez => self.rez(action),
            OfferKind::DynamicAbility if action.auto_break => self.full_break(action),
            OfferKind::Ability | OfferKind::RunnerAbility if action.direct_break().is_some() => {
                self.partial_break(action)
            }
            OfferKind::Ability if action.pump_strength > 0 && self.pump_to_survive(action) => 183,
            OfferKind::Ability if !self.corp() && self.preserve_charge(action) => -10,
            OfferKind::Ability if !self.corp() && self.local_virus_income(action) => 150,
            OfferKind::Ability if !self.corp() && self.open_reserve(action) => 145,
            OfferKind::Ability
                if !self.corp()
                    && (self.run_trojan(action).is_some()
                        || self.search_during_encounter(action)) =>
            {
                106
            }
            OfferKind::Ability if self.view.phase == "action" && !self.corp() => {
                self.runner_click(action)
            }
            OfferKind::Ability
                if matches!(self.view.phase, "action" | "response" | "end-window")
                    && self.profitable_ability(action) =>
            {
                103
            }
            OfferKind::Continue => 60,
            OfferKind::EndTurn => 40,
            OfferKind::Credit | OfferKind::Draw if !self.corp() => {
                self.basic_priority(action.kind == OfferKind::Draw)
            }
            OfferKind::Credit if self.credits < 3 => 101,
            OfferKind::Credit if self.credits < 5 => 73,
            OfferKind::Credit => 49,
            OfferKind::Draw if self.corp() && self.hand.len() < 4 && self.view.corp.deck > 6 => 67,
            OfferKind::Play => self.play(action),
            OfferKind::Run => run(),
            OfferKind::JackOut => self.jack_out(),
            OfferKind::RemoveTag => self.tag_priority(),
            OfferKind::TrashResource
                if self.level > APPRENTICE
                    && self.hand.iter().filter(|p| !agenda(*p)).count() >= action.trash_from_hq =>
            {
                104
            }
            OfferKind::Purge => self.purge(),
            // Unknown/free actions may leave the same paid window open.
            _ => 0,
        }
    }
}

impl<'a> Seat<'a> {
    fn new(view: &'a Observation, memory: &'a Memory, ctx: Context<'a>) -> Self {
        let actor = if view.side.is_corp() {
            &view.corp
        } else {
            &view.runner
        };
        let practice = ctx.practice && view.heist.is_none() && view.mission.is_none();
        Self {
            view,
            memory,
            practice,
            own: ctx.own,
            opponent: ctx.opponent.filter(|_| practice && ctx.level == ARCHITECT),
            roll: ctx
                .roll
                .filter(|roll| practice && (0.0..1.0).contains(roll)),
            hand: &view.hand,
            retired: None,
            spent_rig: &[],
            break_locks: view.run.as_ref().map_or(&[], |r| &r.break_locks),
            access_scope: AccessScope::Run,
            projected_install: None,
            restricted_spend: None,
            credits: actor.credits,
            clicks: actor.clicks,
            level: ctx.level,
            estimates: Default::default(),
            new_server: Server::default(),
        }
    }

    #[cfg(test)]
    fn preferred(&self) -> Option<usize> {
        self.preferred_with(&Menu::default())
    }

    /// Only an actual play authorizes an immediate score. A held card can
    /// require a sequence of successful runs or scoring an older install.
    fn play_points(&self, a: &Offer) -> Option<i64> {
        if a.kind != OfferKind::Play || a.play_warning || a.secondary {
            return None;
        }
        rules(a)?
            .score_on(trace7_rules::cards::Event::Played, self.view.side)
            .filter(|n| *n > 0)
            .map(i64::from)
    }

    /// An activation can consume the entire turn. Only a guaranteed win
    /// puts it ahead of development, income and protection.
    fn winning_activation(&self, a: &Offer) -> bool {
        a.kind == OfferKind::Ability
            && self.corp()
            && !a.early_answer
            && !a.secondary
            && !a.play_warning
            && self
                .activation_points(a)
                .is_some_and(|n| n > 0 && near_win(&self.view.corp, n))
    }

    /// Count only the payout of this legal activation. A different mode
    /// or another copy in the score area can pay nothing.
    fn activation_points(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::{Cost, Event, behavior::Scoring};

        let ability = a.direct_ability()?;
        if !matches!(ability.effects(), [Effect::Resolve(Event::Activated)])
            || !matches!(ability.cost, Cost::Click(_) | Cost::ClickAdvance(_))
            || ability.extra.is_some()
        {
            return None;
        }
        let side = self.view.side;
        let d = rules(a)?;
        if let Some(points) = d.score_on(Event::Activated, side) {
            return Some(i64::from(points));
        }
        let gain = d.corp_agenda_counters_on(Event::Activated)?;
        let id = a.id?;
        let uid = a.card.as_deref()?;
        let source = self
            .view
            .corp
            .scored
            .iter()
            .find(|p| p.uid == uid && p.id == a.id)?;
        let before = i16::try_from(source.counters.agenda).ok()?;
        let base = source.score_value.or(id.card().points)?;
        let rule = Scoring::for_print(id);
        let value = |n| i64::from(rule.value(side, n, base));
        Some(value(before.checked_add(gain)?) - value(before))
    }

    fn preferred_with(&self, menu: &Menu) -> Option<usize> {
        // There is no alternative to rank. The caller still observes this
        // decision, updates memory, and computes explicitly requested scores.
        if self.view.offers.len() == 1 {
            return Some(0);
        }
        if self.practice
            && self.view.psi.is_some()
            && let Some(i) = self.psi_bid()
        {
            return Some(i);
        }
        if let Some(i) = self.memory.intent.follow(self.view, self.level) {
            return Some(i);
        }
        if self.corp()
            && let Some(i) = self.corp_plan(menu)
        {
            return Some(i);
        }
        if !self.corp()
            && let Some(i) = self.runner_plan(menu)
        {
            return Some(i);
        }
        let ranks = self
            .view
            .offers
            .iter()
            .map(|a| self.rank(a))
            .collect::<Vec<_>>();
        // Match the first legal action on ties before applying variation.
        let preferred = (0..ranks.len()).rev().max_by_key(|i| ranks[*i])?;
        Some(if self.roll.is_some() {
            self.vary(preferred, &ranks)
        } else {
            preferred
        })
    }
}

/// Intermediate tiers alternate whole turns of adjacent planning depths.
/// A Runner reacting during the Corp's turn is still using the preceding
/// Runner plan. Access to a registered opposing list depends on the
/// configured tier, never the effective depth of this particular turn.
pub fn planning_depth(tier: f64, view: &Observation) -> u8 {
    let reacting = !view.side.is_corp() && view.active.is_corp();
    let turn = view.turn.saturating_sub(u32::from(reacting));
    let depth = if turn % 2 == 1 {
        tier.floor()
    } else {
        tier.ceil()
    };
    depth.clamp(0., f64::from(ARCHITECT)) as u8
}

pub fn decide(view: &Observation, saved: &Memory, ctx: Context<'_>) -> Result<Decision, String> {
    decide_owned(view, saved.clone(), ctx)
}

/// Consume a single-use branch's memory. Live callers that may reject the
/// proposed move retain their prior memory via `decide` instead.
pub fn decide_owned(
    view: &Observation,
    saved: Memory,
    ctx: Context<'_>,
) -> Result<Decision, String> {
    order::choose(view, saved, ctx, None, None)
}

/// An offline search can challenge the same recommendation using the
/// component rankings for this observation. Live decisions avoid this
/// extra work when a plan has already identified the next action.
pub fn ranked(
    view: &Observation,
    saved: &Memory,
    ctx: Context<'_>,
) -> Result<(Decision, Vec<f64>), String> {
    let mut ranks = Vec::new();
    let decision = order::choose(view, saved.clone(), ctx, None, Some(&mut ranks))?;
    Ok((decision, ranks))
}

/// Advance one seat's observations and intent after a recorded legal
/// action. Replay uses the chosen offer even if this policy would have
/// selected another, including when avoiding an optional loop.
pub fn memory_after(
    view: &Observation,
    saved: &Memory,
    ctx: Context<'_>,
    index: usize,
) -> Result<Memory, String> {
    order::choose(view, saved.clone(), ctx, Some(index), None).map(|d| d.memory)
}

fn ordered_choice(
    view: &Observation,
    mut memory: Memory,
    ctx: Context<'_>,
    replay: Option<usize>,
    ranks: Option<&mut Vec<f64>>,
) -> Result<Decision, String> {
    let level = ctx.level;
    let practice = ctx.practice && view.heist.is_none() && view.mission.is_none();
    let listed = practice && level == ARCHITECT && ctx.opponent.is_some();
    memory.bluff.observe(view);
    memory.runs.observe(view, level);
    memory.knowledge.observe(view, level, listed);
    if listed {
        memory.psi.observe(view, level);
    }
    memory.intent.observe(view, level);
    let seat = Seat::new(view, &memory, ctx);
    let planning = listed && !seat.corp() && view.run.is_none() && view.phase == "action";
    let moving = listed && !seat.corp() && view.run.is_some() && view.phase == "movement";
    // A recorded choice may have changed the ordinary pilot's recommendation.
    // Recover that intention only when the recorded action starts the plan.
    let menu = Menu::default();
    let pilot = match replay {
        Some(i) if !planning => i,
        _ => match ranks {
            Some(out) => {
                let pilot = seat.preferred_with(&menu);
                *out = if seat.corp() && view.phase != "action" {
                    // A response has its own timing and scoring rules even
                    // when a rez would also appear in a combined action menu.
                    view.offers
                        .iter()
                        .map(|a| seat.rank(a) as f64 / 10.)
                        .collect()
                } else if seat.corp() {
                    menu.corp
                        .into_inner()
                        .unwrap_or_else(|| seat.development_scores())
                } else {
                    seat.menu_scores(&menu)
                        .iter()
                        .map(|&cents| cents as f64 / 100.)
                        .collect()
                };
                pilot
            }
            None => seat.preferred_with(&menu),
        }
        .ok_or("Missing acting menu")?,
    };
    let turn = menu.turn.get().map(|(p, _)| p);
    let pilot = if replay.is_none() && seat.corp() && !seat.compare_corp_plans() {
        let pilot = seat.fund_corp_action(pilot).unwrap_or(pilot);
        seat.asset_setup(pilot).unwrap_or(pilot)
    } else {
        pilot
    };
    let exit = moving.then(|| seat.visit_plan(pilot)).flatten();
    let score_win = || {
        let player = if seat.corp() {
            &view.corp
        } else {
            &view.runner
        };
        view.offers.iter().position(|a| {
            seat.play_points(a).is_some_and(|n| near_win(player, n)) || seat.winning_activation(a)
        })
    };
    let preferred = replay.or_else(score_win).unwrap_or(pilot);
    // Scripted moves are authoritative. Unscripted copies, exchanges
    // and paid windows can cycle at every tier. Only practice uses
    // the generic heuristic for optional yes/no questions.
    let index = if replay.is_some()
        || !practice
            && view
                .offers
                .get(preferred)
                .is_some_and(|a| a.pick_purpose == Some(PickPurpose::Optional))
    {
        memory.visits.record(view, preferred);
        preferred
    } else {
        memory.visits.choose(view, preferred)
    };
    let selected = view.offers.get(index).ok_or("Invalid selected offer")?;
    if view.side.is_corp() {
        if view.phase == "action" {
            memory.arranged_top = Seat::new(view, &memory, ctx)
                .arranged_for_operations(selected)
                .then_some(view.turn);
        }
        memory.title_rewards.retain(|(turn, _)| *turn == view.turn);
        if selected.kind == OfferKind::Play
            && let Some(id) = selected.id
            && trace7_rules::cards::effects(id, trace7_rules::cards::Event::FirstPlayOfTitle)
                .next()
                .is_some()
            && !memory
                .title_rewards
                .iter()
                .any(|(_, title)| *title == id.card().title)
        {
            memory
                .title_rewards
                .push((view.turn, id.card().title.clone()));
        }
        memory.bluff.remember(selected, ctx.own);
        if practice && selected.kind == OfferKind::Purge {
            memory.last_purge = Some(view.turn);
        }
    }
    if planning {
        memory.runs.deferred = turn
            .filter(|p| p.index == index)
            .and_then(|p| p.deferred)
            .and_then(|i| view.offers[i].card.clone());
    }
    if planning || moving && selected.kind == OfferKind::JackOut {
        memory.runs.goal = turn
            .filter(|p| p.index == index)
            .and_then(|p| p.goal)
            .or_else(|| exit.filter(|p| p.index == index).map(|p| p.goal));
    } else if listed
        && !view.side.is_corp()
        && view.window == Some("start-window")
        && selected.kind == OfferKind::Continue
        && memory.runs.goal.is_none()
    {
        memory.runs.goal = Seat::new(view, &memory, ctx).start_visit_goal();
    } else if listed && !view.side.is_corp() && view.phase == "access" {
        memory.runs.after_steal(view, selected);
    }
    let mut intent = std::mem::take(&mut memory.intent);
    intent.remember_for(&Seat::new(view, &memory, ctx), selected);
    if let Some(site) = turn
        .filter(|p| p.index == index)
        .and_then(|p| p.destination)
    {
        intent.bind_run(selected, &view.servers[site].id);
    }
    if let Some((p, Some(parameter))) = menu.turn.get()
        && p.index == index
    {
        intent.bind_install(selected, parameter);
    }
    memory.intent = intent;
    memory.knowledge.remember(view, level, selected);
    memory.runs.remember(view, level, selected);
    if listed {
        memory.psi.remember(view, level, selected);
    }
    Ok(Decision { index, memory })
}

/// A single non-practice choice, including a scripted solution fallback.
pub fn choose(board: &Observation, level: u8) -> Result<usize, String> {
    decide(
        board,
        &Memory::default(),
        Context {
            level,
            ..Default::default()
        },
    )
    .map(|d| d.index)
}
