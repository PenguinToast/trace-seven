//! A selector binds an exact subject (draw or row), or distinguishes
//! offers still tied after matching the command, its copies and costs.
//! Use stable rules terms, never table handles, action keys or menu order.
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
        use super::super::bundle::Selection;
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
        use super::super::bundle::Selection;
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

    pub(in super::super) fn bind_rows(&self, step: &mut Step, i: usize) -> Option<()> {
        if let Some(rows) = step.rows() {
            step.variant = Some(self.row_variant(step, i, rows)?);
        }
        Some(())
    }

    pub(super) fn subject(&self, step: &Step, i: usize) -> Option<String> {
        match step.rows() {
            Some(rows) => self.row_variant(step, i, rows),
            None => self.draw_variant(i),
        }
    }

    pub(super) fn variant(&self, step: &Step, i: usize) -> Option<String> {
        self.subject(step, i)
            .or_else(|| self.offer_variant(step, i))
    }

    pub(in super::super) fn offer_variant(&self, step: &Step, i: usize) -> Option<String> {
        selector(b"puzzle/variant/v2", self.offer_terms(step, i)?)
    }

    fn offer_terms(&self, step: &Step, i: usize) -> Option<serde_json::Value> {
        let action = &self.actions()[i];
        let o = &self.seat.offers[i];
        let terms = if matches!(step.command, Command::Break { .. }) {
            let full = self.game.trusted_game().action_terms(action).full_break;
            let activation = full.as_ref().map_or(action, |q| q.activation());
            self.activation(activation)?
        } else {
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
            json!([
                o.id,
                o.ability_id,
                o.ability_mode,
                o.dynamic_ability,
                grant,
                o.trigger_part,
                alternative,
                self.activation(action),
                o.credit_cost,
                o.click_cost,
                o.counters_spent,
                o.pump_strength
            ])
        };
        Some(terms)
    }
}
