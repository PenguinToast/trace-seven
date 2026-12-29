//! A selector distinguishes only the offers still tied after matching the
//! authored command, its copies, targets and total costs. Inputs are stable
//! rules terms. No table handles, action keys or positions in a menu.
use super::{Action, Command, Menu, Offer, RunChoice, Step, slot};
use serde_json::json;
use sha2::{Digest, Sha256};
use trace7_live::manual::observation::Alternative;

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
        let id = Sha256::new()
            .chain_update(b"puzzle/draw/v1")
            .chain_update(serde_json::to_vec(&(offer.id, event, draw)).ok()?)
            .finalize();
        Some(format!("{id:x}")[..32].to_owned())
    }

    pub(super) fn variant(&self, step: &Step, i: usize) -> Option<String> {
        self.draw_variant(i).or_else(|| self.offer_variant(step, i))
    }

    pub(super) fn offer_variant(&self, step: &Step, i: usize) -> Option<String> {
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
        let id = Sha256::new()
            .chain_update(b"puzzle/variant/v2")
            .chain_update(serde_json::to_vec(&terms).ok()?)
            .finalize();
        Some(format!("{id:x}")[..32].to_owned())
    }
}
