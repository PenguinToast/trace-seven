//! A steal has one offer, but a saved payment may start partway through.
//! Only the outstanding components participate in affordability and debit.
use super::*;

#[derive(Default)]
pub struct Taxes {
    pub credits: i16,
    printed: i16,
    credit_sources: Vec<crate::Source>,
    pub clicks: u8,
    pub net: u8,
    pub grip: u8,
    grip_sources: Vec<crate::Source>,
    pub requires_copy: bool,
}

impl Taxes {
    pub(crate) fn fee(&self) -> i16 {
        self.printed.saturating_add(self.credits)
    }

    pub(crate) fn charging_cards(self, agenda: &Piece) -> Vec<crate::Source> {
        let mut cards = self.credit_sources;
        if self.printed > 0 {
            cards.insert(0, agenda.into());
        }
        cards
    }

    pub(super) fn credit_prints(&self) -> Vec<crate::PrintId> {
        self.credit_sources.iter().map(|card| card.print).collect()
    }

    pub fn grip_prints(&self) -> Vec<crate::PrintId> {
        self.grip_sources.iter().map(|card| card.print).collect()
    }

    fn add(&mut self, source: crate::Source) {
        let id = source.print;
        for m in definition(id).into_iter().flat_map(|d| d.modifiers) {
            match *m {
                Modifier::StealCreditsHere(n) => {
                    self.credits = self.credits.saturating_add(n);
                    self.credit_sources.push(source);
                }
                Modifier::StealClicksHere(n) => self.clicks = self.clicks.saturating_add(n),
                Modifier::StealNetHere(n) => self.net = self.net.saturating_add(n),
                Modifier::StealRequiresCopy => self.requires_copy = true,
                Modifier::StealGripHere(n) => {
                    self.grip = self.grip.saturating_add(n);
                    self.grip_sources.push(source);
                }
                _ => {}
            }
        }
    }
}

/// Only a permitted steal can be short of payment. A forbidden agenda
/// must not advertise otherwise private payment options.
pub enum StealBlock {
    Prohibited(Restriction),
    Cost {
        credits: bool,
        grip: bool,
        unpaid: Vec<UnpaidStealCost>,
    },
}

/// Additional requirements that cannot be paid. Keep the actual obligation
/// even when the printed text changes or a protecting upgrade leaves play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnpaidStealCost {
    Clicks { total: u8, additional: u8 },
    Net { total: u8, additional: u8 },
    PreventedNet,
    Card,
}

/// Permission and affordability belong to the access decision. A mandatory
/// free steal is different from a payable cost the Runner can decline.
pub struct StealQuote {
    pub due: StealCost,
    pub available: i16,
    pub block: Option<StealBlock>,
}

impl StealQuote {
    pub(in crate::run) fn may_decline(&self) -> bool {
        self.block.is_some() || self.due.has_price()
    }

    pub(in crate::run) fn payable(&self) -> bool {
        self.block.is_none()
    }

    pub(super) fn commit(self, g: &mut Game) -> Result<()> {
        if !self.payable() || g.accessed_card() != Some(self.due.agenda.uid) {
            return Err("Cannot steal this agenda");
        }
        prior::begin(g, self.due.agenda, None, self.due.fee());
        self.due.pay(g)
    }
}

impl Game {
    pub fn cannot_steal(&self, p: &Piece, taxes: &Taxes) -> bool {
        self.steal_restricted()
            || (self.steal_restricted_outside_archives()
                && !self.corp.discard.iter().any(|q| q.uid == p.uid))
            || self.protected_titles.contains(&(p.id, self.serial))
            || self
                .run
                .as_ref()
                .is_some_and(|r| r.locked || r.protected_prints.iter().any(|(id, _)| *id == p.id))
            || self
                .run
                .as_ref()
                .is_some_and(|r| r.prevent_steal && r.access == Some(p.uid))
            || self
                .runner_state
                .aside
                .as_ref()
                .is_some_and(|a| a.prevent_steal && a.current == Some(p.uid))
            || (taxes.requires_copy && !self.runner.scored.iter().any(|q| q.id == p.id))
    }

    /// The accessed card's actual origin determines its protections even
    /// during a single access redirected to a different central server.
    pub fn steal_taxes(&self, p: &Piece) -> Taxes {
        let mut taxes = Taxes::default();
        if !self.suppressed(p.uid) {
            taxes.printed = trace7_cards::steal_fee(p.id);
        }
        // A public set-aside card retains its origin even without a run.
        // Only lingering effects require an active run.
        let location = self.location_before_move(p.uid);
        if let Some(site) = location.origin(Side::Corp).and_then(|id| self.server(id)) {
            for source in &site.root {
                if source.rezzed && !self.suppressed(source.uid) {
                    taxes.add(source.into());
                }
            }
            if let Some(run) = &self.run {
                for (server, source) in &run.lingering {
                    if server == &site.id {
                        taxes.add(*source);
                    }
                }
            }
        }
        for (source, amount) in self.steal_modifiers(p.advancement) {
            taxes.credits = taxes.credits.saturating_add(amount);
            taxes.credit_sources.push(source.into());
        }
        taxes
    }

    // Read the printed price when quoting the decision. Older saves that
    // already paid the taxes still need to read the remaining instruction.
    fn printed_steal(&self, p: &Piece) -> Option<&'static trace7_cards::Definition> {
        if self.suppressed(p.uid) {
            return None;
        }
        definition(p.id)
    }

    pub fn steal_quote(&self, p: &Piece) -> StealQuote {
        let due = StealCost::full(self, p);
        let available = available(self);
        let block = if self.cannot_steal(p, &due.taxes) {
            Some(StealBlock::Prohibited(self.access_restriction(p)))
        } else {
            due.shortfall(self, available)
        };
        StealQuote {
            due,
            available,
            block,
        }
    }

    /// The same private quote drives the Runner's access hint and disabled
    /// steal action. Only quote the actual, already disclosed agenda.
    pub fn steal_shortfall(&self, print: crate::PrintId) -> Option<StealQuote> {
        if !self.access_decision() {
            return None;
        }
        let p = self.piece(self.accessed_card()?)?;
        if p.id != print || p.id.card().kind != Kind::Agenda {
            return None;
        }
        let quote = self.steal_quote(p);
        matches!(quote.block, Some(StealBlock::Cost { .. })).then_some(quote)
    }
}

/// Credits (including the printed fee) and supplemental taxes are paid
/// before the printed non-credit balance. Do not store totals separately
/// from the components that authorize the actual payments.
pub struct StealCost {
    agenda: crate::Source,
    pub taxes: Taxes,
    pub printed_clicks: u8,
    printed: Option<StealPart>,
}

impl StealCost {
    fn full(g: &Game, p: &Piece) -> Self {
        Self {
            taxes: g.steal_taxes(p),
            ..Self::printed_balance(g, p)
        }
    }

    fn printed_balance(g: &Game, p: &Piece) -> Self {
        let text = g.printed_steal(p);
        Self {
            agenda: p.into(),
            taxes: Taxes::default(),
            printed_clicks: text.map_or(0, |d| d.steal_clicks),
            printed: text.and_then(|d| StealPart::printed(p.uid, d)),
        }
    }

    pub fn fee(&self) -> i16 {
        self.taxes.fee()
    }

    pub fn clicks(&self) -> u8 {
        self.printed_clicks.saturating_add(self.taxes.clicks)
    }

    pub fn printed_net(&self) -> u8 {
        match self.printed {
            Some(StealPart::Net(n)) => n,
            _ => 0,
        }
    }

    pub fn net(&self) -> u8 {
        self.printed_net().saturating_add(self.taxes.net)
    }

    pub fn has_card_cost(&self) -> bool {
        matches!(
            self.printed,
            Some(StealPart::Shuffle { .. } | StealPart::Trash(_))
        )
    }

    pub fn card_cost(&self) -> Option<&'static str> {
        match self.printed {
            Some(StealPart::Shuffle { .. }) => {
                Some(definition(self.agenda.print)?.steal_shuffle?.1)
            }
            Some(StealPart::Trash(_)) => Some(definition(self.agenda.print)?.steal_trash?.0),
            Some(StealPart::Net(_)) | None => None,
        }
    }

    fn trash_from_grip(&self) -> bool {
        matches!(self.printed, Some(StealPart::Trash(_)))
            && crate::corp_extra::selection::grip_cost(self.agenda.print)
    }

    pub(crate) fn required_grip(&self) -> usize {
        usize::from(self.taxes.grip) + usize::from(self.net()) + usize::from(self.trash_from_grip())
    }

    fn has_price(&self) -> bool {
        self.fee() > 0
            || self.clicks() > 0
            || self.taxes.net > 0
            || self.taxes.grip > 0
            || self.printed.is_some()
    }

    fn shortfall(&self, g: &Game, available: i16) -> Option<StealBlock> {
        let mut unpaid = Vec::new();
        let hand = g.runner.hand.len();
        let credits = self.fee() > available;
        let grip = usize::from(self.taxes.grip) > hand;
        if self.clicks() > g.runner.clicks {
            unpaid.push(UnpaidStealCost::Clicks {
                total: self.clicks(),
                additional: self.taxes.clicks,
            });
        }
        if self.net() > 0 {
            if g.net_damage_cost_blocked() {
                unpaid.push(UnpaidStealCost::PreventedNet);
            } else if usize::from(self.taxes.grip) + usize::from(self.net()) > hand {
                unpaid.push(UnpaidStealCost::Net {
                    total: self.net(),
                    additional: self.taxes.net,
                });
            }
        }
        let missing = match self.printed {
            Some(StealPart::Shuffle { count, .. }) => g.rig.len() < usize::from(count),
            Some(StealPart::Trash(_)) if self.trash_from_grip() => self.required_grip() > hand,
            Some(StealPart::Trash(uid)) => !g
                .piece(uid)
                .is_some_and(|p| crate::corp_extra::selection::has_target(g, p)),
            Some(StealPart::Net(_)) | None => false,
        };
        if missing {
            unpaid.push(UnpaidStealCost::Card);
        }
        (credits || grip || !unpaid.is_empty()).then_some(StealBlock::Cost {
            credits,
            grip,
            unpaid,
        })
    }

    fn pay(self, g: &mut Game) -> Result<()> {
        use crate::resolution::cost::optional;
        let uid = self.agenda.uid;
        if !self.has_price() {
            return complete_steal(g, uid);
        }
        let fee = self.fee();
        let clicks = self.clicks();
        let purpose = crate::PaymentReason::Steal {
            card: self.agenda,
            public: access_visible(g, Side::Corp),
        };
        let taxes = self.taxes;
        // CR 1.16.10b. Debit the chosen credit split before a spent click
        // can drain the pool. All components share one cost checkpoint.
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        optional((taxes.grip > 0).then_some(taxes.grip), |g, n| {
            g.pay_grip_cost(n, taxes.grip_sources)
        })
        .and(optional((fee > 0).then_some(fee), |g, fee| {
            crate::pay::steal(g, fee, purpose, taxes.printed > 0, taxes.credit_sources)
        }))
        .and(optional((clicks > 0).then_some(clicks), |g, n| {
            g.spend(Side::Runner, n)
        }))
        .and(crate::resolution::cost::steal_parts(
            taxes.net,
            self.printed,
        ))
        .settle(g)
    }
}

/// The remaining printed instruction, if any. An interrupt can change
/// eligible cards, but cannot change the agreed price or charge it again.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum StealPart {
    Net(u8),
    Shuffle { agenda: Uid, count: u8 },
    Trash(Uid),
}

impl StealPart {
    fn printed(agenda: Uid, text: &trace7_cards::Definition) -> Option<Self> {
        if let Some((count, _)) = text.steal_shuffle {
            Some(Self::Shuffle { agenda, count })
        } else if text.steal_trash.is_some() {
            Some(Self::Trash(agenda))
        } else {
            (text.steal_net > 0).then_some(Self::Net(text.steal_net))
        }
    }

    pub(crate) fn resume(self, g: &mut Game) -> Result<()> {
        use trace7_cards::{CorpEffect, Selection, behavior::Damage};
        let (agenda, selection) = match self {
            Self::Net(n) => return g.damage_cost(usize::from(n), Damage::Net),
            Self::Shuffle { agenda, count } => {
                if g.rig.len() < usize::from(count) {
                    return Err("Not enough installed cards");
                }
                (agenda, CorpEffect::ShuffleInstalledForSteal(count))
            }
            Self::Trash(agenda) => (agenda, CorpEffect::SelectCards(Selection::PayTrash)),
        };
        g.ask(Side::Runner, Side::Corp, agenda, Effect::Corp(selection))
    }
}

/// Earlier saves have already paid all credits and supplemental costs.
/// Their original permission and receipt still stand. A spending reaction
/// can make the remaining cost impossible, without creating a refusal.
pub(crate) fn pay_printed(g: &mut Game, uid: Uid) -> Result<()> {
    if g.accessed_card() != Some(uid) {
        prior::averted(g, uid);
        return Ok(());
    }
    let p = g.piece(uid).ok_or("Missing agenda")?;
    let due = StealCost::printed_balance(g, p);
    if due.shortfall(g, available(g)).is_some() {
        prior::averted(g, uid);
        return leave_access(g, uid, None);
    }
    due.pay(g)
}
