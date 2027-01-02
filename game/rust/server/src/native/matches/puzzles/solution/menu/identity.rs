//! A selector binds an exact subject (draw or row), or distinguishes
//! offers still tied after matching the command, its copies and costs.
//! Use stable rules terms, never table handles, action keys or menu order.
use super::super::bundle::{CopyRef, Selection};
use super::{Action, Command, Menu, Offer, RunChoice, Step, slot};
use serde_json::json;
use sha2::{Digest, Sha256};
use trace7_live::manual::observation::Alternative;

fn selector(domain: &[u8], terms: impl serde::Serialize) -> Option<String> {
    let id = Sha256::new()
        .chain_update(domain)
        .chain_update(serde_json::to_vec(&terms).ok()?)
        .finalize();
    Some(format!("{id:x}")[..32].to_owned())
}

/// The actor can see a top-card position, or only the occurrence among
/// indistinguishable prints in a search. These are different coordinates.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PrivateSlot {
    Top(usize),
    Copy(usize),
    HistoricalPick(usize),
}

impl PrivateSlot {
    pub(super) fn read(path: &str) -> Option<Self> {
        let (kind, n) = path.split_once('.')?;
        let index = slot(n)?;
        match kind {
            "top" => Some(Self::Top(index)),
            "copy" => Some(Self::Copy(index)),
            "pick" => Some(Self::HistoricalPick(index)),
            _ => None,
        }
    }

    fn offered(o: &Offer) -> Option<Self> {
        if let Some(n) = o.deck_position {
            return Some(Self::Top(n.checked_sub(1)?));
        }
        match o.alternative.as_deref()? {
            Alternative::PrintCopy(n) => Some(Self::Copy(*n)),
            _ => None,
        }
    }

    pub(super) fn matches(self, menu: &Menu<'_>, i: usize) -> bool {
        let offer = &menu.seat.offers[i];
        match self {
            Self::HistoricalPick(n) => {
                offer.deck_position.is_none() && menu.historical_pick(i) == Some(n)
            }
            _ => Self::offered(offer) == Some(self),
        }
    }
}

impl Step {
    /// A standalone instruction, a batched activation and a grip-funded
    /// follow-up can all specify exact rows. Older authored positions with
    /// no variant remain positional.
    pub(super) fn rows(&self) -> Option<&[usize]> {
        match &self.command {
            Command::Subroutine { index, .. } => Some(std::slice::from_ref(index)),
            Command::Break { subroutines, .. } => Some(subroutines),
            _ => match self.bundle.as_ref()? {
                Selection::BreakPlan { subs, .. }
                | Selection::GripBreak {
                    ice: Some(_), subs, ..
                } => Some(subs),
                _ => None,
            },
        }
    }
}

impl Menu<'_> {
    pub(in super::super) fn pick_slot(&self, i: usize) -> Option<String> {
        match PrivateSlot::offered(&self.seat.offers[i])? {
            PrivateSlot::Top(n) => Some(format!("top.{}", n + 1)),
            PrivateSlot::Copy(n) => Some(format!("copy.{}", n + 1)),
            PrivateSlot::HistoricalPick(_) => None,
        }
    }

    fn activation(&self, action: &Action) -> Option<serde_json::Value> {
        let g = self.game.trusted_game();
        let quote = g.action_terms(action).breaks?;
        // The command already checks the recipient and the total debit.
        // Preserve the exact activation, including its own payment and any
        // granting copy. A full shortcut and its row selection share this.
        let kind = match action {
            Action::Ability { index, .. } => json!(["ability", index]),
            Action::Answer(true) => json!("accept"),
            Action::Encounter(choice) => match choice {
                RunChoice::Break { .. } => json!("break"),
                RunChoice::Alternate { .. } => json!("alternate"),
                RunChoice::Pump { cost, amount, .. } => json!(["pump", cost, amount]),
                RunChoice::Interface(_) => json!("interface"),
                RunChoice::PerRow { index, .. } => json!(["perRow", index]),
                RunChoice::Granted { from, grant, .. } => {
                    json!(["granted", self.visible_print(&g.uid(*from))?, grant])
                }
                RunChoice::ClickBreak(_) => json!("click"),
                RunChoice::CreditBreak(_) => json!("credits"),
                RunChoice::GripBreak => json!("grip"),
                _ => return None,
            },
            _ => return None,
        };
        Some(json!([kind, quote.rate]))
    }

    // A private subject may be identified by the author, never by the
    // other seat. Keep the draw, like every collision key, off the tape.
    pub(super) fn draw_variant(&self, i: usize) -> Option<String> {
        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        let draw = g.draw_subject(self.actions(), action)?;
        let offer = &self.seat.offers[i];
        let event = offer.trigger_part?.0;
        selector(b"puzzle/draw/v1", (offer.id, event, draw))
    }

    // A row selector survives rebuilding a puzzle with different private
    // IDs. It cannot silently select a new instruction that moved into a
    // recorded position. Keep this variant on the script, off the tape.
    fn row_variant(&self, step: &Step, i: usize, indices: &[usize]) -> Option<String> {
        use trace7_live::manual::RowOperation;

        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        let visible = |uid| self.visible_print(&g.uid(uid));
        let (ice, intent) = if let Some(row) = g.row_choice(action) {
            let Command::Subroutine { effect, .. } = &step.command else {
                return None;
            };
            if effect != row.operation.key() {
                // Only a historical line may have called a copy a fire.
                return None;
            }
            let breaker = match row.operation {
                RowOperation::Keep(uid) => Some(visible(uid)?),
                _ => None,
            };
            (row.ice, json!([row.operation.key(), breaker]))
        } else {
            let terms = g.action_terms(action);
            let (quote, grip) = if matches!(step.bundle, Some(Selection::GripBreak { .. })) {
                let pump = terms.grip_pump?;
                let combo = pump.combo?;
                (combo.selection, Some((pump.amount, combo.cards)))
            } else if let Some(full) = terms.full_break {
                (g.action_terms(full.activation()).breaks?, None)
            } else {
                (terms.breaks?, None)
            };
            let cost = quote.cost(indices)?;
            // The old activation discriminator already unifies a full
            // shortcut with its direct offer. Include the components the
            // wire format intentionally omits from its credit total.
            (
                quote.ice?,
                json!([
                    self.offer_terms(step, i)?,
                    visible(quote.source)?,
                    grip,
                    quote.rate,
                    quote.rate.additional,
                    cost,
                    cost.card
                ]),
            )
        };
        let rows = g.portable_rows(ice, indices, visible)?;
        selector(b"puzzle/rows/v1", (intent, rows))
    }

    pub(in super::super) fn bind_subject(&self, step: &mut Step, i: usize) -> Option<()> {
        if let Some(variant) = self.resolve_subject(step, i).ok()? {
            step.variant = Some(variant);
        } else if step.rows().is_some() || self.requires_instruction(step, i) {
            // An invisible grant or unresolved row cannot be substituted
            // with a weaker historical instruction.
            return None;
        }
        Some(())
    }

    pub(super) fn subject(&self, step: &Step, i: usize) -> Option<String> {
        self.resolve_subject(step, i).ok().flatten()
    }

    fn resolve_subject(&self, step: &Step, i: usize) -> Result<Option<String>, &'static str> {
        let previous = self.base_subject(step, i);
        if step.variant.is_some() && step.variant == previous {
            return Ok(previous);
        }
        // Retain the command's operands and rebind the instruction through
        // this seat's locations only. Never save a table handle in a script.
        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        let Some(instruction) =
            g.recorded_instruction(action, |uid| self.visible_print(&g.uid(uid)))?
        else {
            return Ok(previous);
        };
        if previous.is_none() && (self.requires_instruction(step, i) || step.rows().is_some()) {
            return Err("Missing base instruction");
        }
        let price = self.script_price(i, step);
        if (step.credits, step.clicks) != (price.credits, price.clicks) {
            return Err("Changed selection price");
        }
        selector(b"puzzle/instruction/v3", (previous, instruction))
            .map(Some)
            .ok_or("Missing instruction selector")
    }

    fn base_subject(&self, step: &Step, i: usize) -> Option<String> {
        let previous = self.previous_subject(step, i);
        // A script written with a narrower subject keeps that scope. A
        // newer selector cannot fall back to it when the effect changes.
        if step.variant.is_some() && step.variant == previous {
            return previous;
        }
        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        if self.seat.side == super::Side::Runner
            && matches!(step.command, Command::Install { .. })
            // A review request and an ice destination accompany the
            // incoming quote. Rig hosting and completed replacement
            // lists have their own placement price and selector.
            && !matches!(
                step.bundle,
                Some(Selection::RigHost(_) | Selection::TrashInstalled(_))
            )
            && let Some(quote) = trace7_live::manual::install_quote(g, action)
        {
            // A proposal and a final price can display the same number.
            // Only the latter can authorize a charge, even when it is zero.
            let charge = quote.charge();
            if step.credits != charge.map(|(_, n)| n) || step.clicks.is_some() {
                return None;
            }
            return selector(b"puzzle/runner-install/v2", (quote.quoted(), charge));
        }
        if let Some(activation) = g.recorded_activation(action) {
            let contract = activation.portable(|uid| self.visible_print(&g.uid(uid)))?;
            return selector(b"puzzle/activation/v2", (previous?, contract));
        }
        previous
    }

    fn previous_subject(&self, step: &Step, i: usize) -> Option<String> {
        if let Some(site) = super::central(self.game.trusted_game(), &self.actions()[i]) {
            return selector(b"puzzle/central/v1", site);
        }
        if let Some(placement) = self.placement_variant(step, i) {
            return Some(placement);
        }
        match step.rows() {
            Some(rows) => self.row_variant(step, i, rows),
            None => self
                .draw_variant(i)
                .or_else(|| self.access_variant(step, i))
                .or_else(|| self.instruction_variant(step, i)),
        }
    }

    fn requires_instruction(&self, step: &Step, i: usize) -> bool {
        let action = &self.actions()[i];
        match step.command {
            Command::Ability { .. }
            | Command::Expend { .. }
            | Command::Choice { .. }
            | Command::Select { .. } => true,
            Command::Trash { .. } => matches!(action, Action::Trash { .. }),
            Command::Run { .. } => !matches!(action, Action::Run(_)),
            Command::Install { .. } => step.credits.is_none(),
            _ => false,
        }
    }

    /// The physical source and the print supplying its ability can differ.
    /// A single visible button still names a particular printed instruction.
    /// The same applies to a choice with no current price. Adding a charge
    /// must not turn an earlier answer into consent to pay.
    fn instruction_variant(&self, step: &Step, i: usize) -> Option<String> {
        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        let counters = self.seat.offers[i].counters_spent;
        let legacy = self.instruction_v1(step, i, counters)?;
        // A loss used to occupy the price field. Only that spelling
        // reads the frozen branch used for earlier live signatures.
        let answer = if step.clicks.is_some() {
            g.signed_answer_branch(action)
        } else {
            g.answer_branch(action)
        };
        let Some(answer) = answer else {
            // A trace consequence has no answer branch to bind its
            // quantity. Keep the old quantity in the price on readback.
            if let Action::Encounter(RunChoice::Spend(n)) = action
                && step.clicks.is_none()
                && g.encounter_click_loss(*n)
            {
                return selector(b"puzzle/encounter-loss/v1", (legacy, n));
            }
            return Some(legacy);
        };
        if step.variant.as_ref() == Some(&legacy) {
            return Some(legacy);
        }
        // Earlier optional branches exposed the power debit only as an
        // instruction, so their selector omitted the counter amount.
        if counters > 0 && answer.price.power > 0 {
            let old = self.instruction_v1(step, i, 0)?;
            if step.variant.as_ref() == Some(&old) {
                return Some(old);
            }
        }
        let contract =
            answer.portable_contract(self.seat.side, |uid| self.visible_print(&g.uid(uid)))?;
        selector(b"puzzle/answer/v2", (legacy, contract))
    }

    pub(super) fn instruction_v1(&self, step: &Step, i: usize, counters: i64) -> Option<String> {
        if !self.requires_instruction(step, i) {
            return None;
        }
        let action = &self.actions()[i];
        let o = &self.seat.offers[i];
        let mut price = self.script_price(i, step);
        if (step.credits, step.clicks) != (price.credits, price.clicks) {
            // Only a matching old digest may omit a grant's fixed price.
            // An exact recording also checks the current price above.
            price = self.legacy_grant_price(i)?;
        }
        if step.credits != price.credits || step.clicks != price.clicks {
            return None;
        }
        // A proposed program move can advertise an amount before
        // choosing its target. Only the selection that pays binds it.
        let activation = self
            .game
            .trusted_game()
            .action_terms(action)
            .ability_cost()
            .filter(|cost| cost.credits().is_none() || price.credits.is_some());
        selector(
            b"puzzle/instruction/v1",
            (
                o.copied_ability,
                activation,
                o.prevention_cost,
                // The original selector called both an actual spend and
                // an ensuing loss "Spend". The branch retains the amount.
                match o.toll {
                    Some(trace7_live::manual::observation::Toll::LoseClicks(_)) => {
                        Some(trace7_live::manual::observation::Toll::Spend)
                    }
                    other => other,
                },
                o.breach,
                o.trash_from_hq,
                self.ordinary_terms(i, price.credits, price.clicks, counters)?,
            ),
        )
    }

    /// Selecting a rig host can change the displayed base install price.
    /// Keep the offered placement separate from any later choice of
    /// discounts, replacements, X or funding.
    pub(in super::super) fn rig_price(
        &self,
        action: &Action,
        host: &CopyRef,
    ) -> Option<(super::PrintId, i16)> {
        let Action::Install {
            uid, server: None, ..
        } = action
        else {
            return None;
        };
        let g = self.game.trusted_game();
        let incoming = g.piece(*uid)?;
        let target = host.resolve(self)?;
        let (_, cost) = g
            .rig_placement(incoming, true)
            .rig_hosts
            .into_iter()
            .find(|(id, _)| g.uid(*id) == target)?;
        Some((incoming.id, cost))
    }

    fn review_variant(&self, action: &Action, cards: &[CopyRef]) -> Option<String> {
        let g = self.game.trusted_game();
        if self.seat.side == super::Side::Corp {
            let review = g.server_quote(action, cards.len())?;
            return selector(b"puzzle/server-review/v1", (cards, review.credits));
        }
        // A rig slot can be a nested program. Resolve every copy on the
        // original board. The rules own lost discounts and memory checks.
        let incoming = g.program_under_review()?;
        let removed = cards
            .iter()
            .map(|copy| {
                let key = copy.resolve(self)?;
                Some(g.rig.iter().find(|p| g.handle(p) == key)?.uid)
            })
            .collect::<Option<Vec<_>>>()?;
        let price = g.program_replacement_price(&removed).map(|(_, fee)| fee);
        selector(b"puzzle/program-review/v1", (incoming.id, cards, price))
    }

    fn placement_variant(&self, step: &Step, i: usize) -> Option<String> {
        use trace7_live::manual::{RunnerChoice as R, RunnerPending, install_price};
        let action = &self.actions()[i];
        if let Some(Selection::RigHost(host)) = &step.bundle {
            return selector(b"puzzle/rig-host/v1", (host, self.rig_price(action, host)?));
        }
        let g = self.game.trusted_game();
        if let Some(Selection::TrashInstalled(cards)) = &step.bundle {
            return self.review_variant(action, cards);
        }
        if self.seat.side == super::Side::Corp
            && let Command::Install { server, .. } = &step.command
            && !matches!(action, Action::Install { .. })
        {
            let placement = g.fixed_install(action).map(|(_, site, fee)| (site, fee));
            if server.as_deref() != placement.map(|(site, _)| site)
                || step.credits != placement.map(|(_, fee)| fee)
            {
                return None;
            }
            return selector(b"puzzle/install-pick/v1", placement);
        }
        if g.program_under_review().is_some()
            && matches!(action, Action::Runner(R::Keep | R::Replace(_)))
        {
            // An individual selection can still leave the review open.
            return selector(b"puzzle/program-choice/v1", install_price(g, action)?);
        }
        let Some(RunnerPending::Host { incoming }) = &g.runner_pending else {
            return None;
        };
        let target = match action {
            Action::Runner(R::Host(uid)) => Some(self.slot_of(&g.uid(*uid))?),
            Action::Runner(R::Decline) => None,
            _ => return None,
        };
        let price = install_price(g, action).map(|(_, fee)| fee);
        selector(b"puzzle/host/v1", (incoming.id, target, price))
    }

    // An old line with no click price or surcharge left it unspecified.
    // A new one commits to the absence of those costs too. Use the existing
    // private selector to distinguish the two without inventing a payment.
    pub(super) fn access_variant(&self, step: &Step, i: usize) -> Option<String> {
        let cost = match &step.command {
            Command::Steal { access_cost, .. } | Command::Trash { access_cost, .. } => access_cost,
            _ => return None,
        };
        let price = super::Access::capture(self.game.trusted_game(), &self.actions()[i])?.price;
        if step.credits != price.credits
            || step.clicks != price.clicks
            || *cost != price.access_cost
        {
            return None;
        }
        // The recorded wire spelling can be older than the current writer.
        // Reuse it only after verifying every term against the live quote.
        selector(
            b"puzzle/access/v1",
            super::Price {
                access_cost: cost.clone(),
                ..price
            },
        )
    }

    pub(super) fn variant(&self, step: &Step, i: usize) -> Option<String> {
        self.resolve_subject(step, i)
            .ok()?
            .or_else(|| self.offer_variant(step, i))
    }

    pub(in super::super) fn offer_variant(&self, step: &Step, i: usize) -> Option<String> {
        selector(b"puzzle/variant/v2", self.offer_terms(step, i)?)
    }

    fn offer_terms(&self, step: &Step, i: usize) -> Option<serde_json::Value> {
        let action = &self.actions()[i];
        let o = &self.seat.offers[i];
        if matches!(step.command, Command::Break { .. }) {
            let full = self.game.trusted_game().action_terms(action).full_break;
            let activation = full.as_ref().map_or(action, |q| q.activation());
            return self.activation(activation);
        }
        // Original collision and row selectors use the quoted display
        // amounts, including estimates. Preserve their exact encoding.
        self.ordinary_terms(i, o.credit_cost, o.click_impact(), o.counters_spent)
    }

    fn ordinary_terms(
        &self,
        i: usize,
        credits: impl serde::Serialize,
        clicks: impl serde::Serialize,
        counters: i64,
    ) -> Option<serde_json::Value> {
        let action = &self.actions()[i];
        let o = &self.seat.offers[i];
        // Handle-bearing alternatives must be translated before encoding.
        let alternative = match o.alternative.as_deref() {
            Some(Alternative::AccessTool { source, virus }) => {
                json!(["accessTool", self.visible_print(source)?, virus])
            }
            Some(Alternative::DeclineCopies { source, .. }) => {
                json!(["declineCopies", self.visible_print(source.as_ref()?)?])
            }
            other => json!(other),
        };
        let grant = match o.granted_by.as_deref() {
            Some((source, id)) => Some((self.visible_print(source)?, id)),
            None => None,
        };
        Some(json!([
            o.id,
            o.ability_id,
            o.ability_mode,
            o.dynamic_ability,
            grant,
            o.trigger_part,
            alternative,
            self.activation(action),
            credits,
            clicks,
            counters,
            o.pump_strength
        ]))
    }
}
