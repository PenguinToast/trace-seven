//! Rank only prints offered by an active inspection, or publicly in the
//! heap. Neither choice has access to an opponent's hidden hand or deck.
use super::*;
use crate::runner::matches_class;

const ARK: &str = "ark_lockdown";

impl Seat<'_> {
    fn selection_value(&self, print: PrintId, heap: bool) -> i64 {
        let id = print.name();
        if !heap {
            if id == "ive_had_worse" {
                return -1;
            }
            let follow = self.view.active.is_corp()
                && self.clicks > 0
                && self.credits > 0
                && self.hand.iter().any(|p| name(p) == ARK);
            if !follow && matches!(id, "paperclip" | "mkultra" | "black_orchestra") {
                return 0;
            }
        }
        if self.installed(id) {
            return 1;
        }
        if let Some(breaker) = definition(print).and_then(|d| d.breaker) {
            let missing = self.view.servers.iter().flat_map(|s| &s.ice).any(|ice| {
                matches_class(ice, breaker.class)
                    && !self
                        .rig()
                        .filter(|p| !p.suppressed)
                        .any(|p| self.breaker_price(p, ice).is_some())
            });
            let last = self.opponent.is_some()
                && self.memory.knowledge.possible(self.opponent, id) <= u16::from(!heap);
            return (if missing { 10 } else { 5 }) + 2 * i64::from(last);
        }
        if definition(print).is_some_and(Self::tagged_mill) {
            return 8;
        }
        match id {
            "medium" | "conduit" | "r_d_interface" | "hq_interface" | "the_turning_wheel"
            | "parasite" | "d4v1d" | "blackmail" | "stimhack" | "feedback_filter"
            | "clone_chip" | "simulchip" | "same_old_thing" => 8,
            "sure_gamble" | "account_siphon" => 6,
            _ => 2,
        }
    }
    pub(super) fn net_selection_plan(&self, finish: bool) -> Option<(usize, Value)> {
        let v = self.view;
        let menu = &v.offers;
        if let Some(i) = menu
            .iter()
            .position(|a| a.pick_purpose == Some("inspectGrip") && a.answer == Some(true))
        {
            return Some(neutral(i));
        }
        if let Some(i) = menu
            .iter()
            .enumerate()
            .filter(|(_, a)| a.pick_purpose == Some("damageTrash"))
            .max_by_key(|(_, a)| a.id.map(|id| self.selection_value(id, false)))
            .map(|(i, _)| i)
        {
            return Some(neutral(i));
        }
        if menu.iter().any(|a| a.pick_purpose == Some("nameHeap")) || self.operation(ARK).is_some()
        {
            let recover = |name| {
                self.installed(name)
                    || self.opponent.is_some()
                        && self.memory.knowledge.possible(self.opponent, name) > 0
            };
            let program = [
                "simulchip",
                "clone_chip",
                "test_run",
                "scavenge",
                "retrieval_run",
            ]
            .into_iter()
            .any(recover);
            let recycle = ["deja_vu", "levy_ar_lab_access", "labor_rights", "trope"]
                .into_iter()
                .any(recover);
            if let Some((score, best)) = v
                .runner
                .discard
                .iter()
                .filter_map(|p| {
                    let id = p.id?;
                    let usable = recycle
                        || program && id.card().kind == Kind::Program
                        || id.card().kind == Kind::Event && recover("same_old_thing")
                        || matches!(id.name(), "paperclip" | "mkultra" | "black_orchestra");
                    let value = self.selection_value(id, true);
                    Some((if usable { value } else { value / 3 }, id))
                })
                .max_by_key(|(value, _)| *value)
            {
                if let Some(i) = menu
                    .iter()
                    .position(|a| a.pick_purpose == Some("nameHeap") && a.id == Some(best))
                {
                    return Some(neutral(i));
                }
                if score >= 10 || score >= 8 && self.credits >= 6 {
                    let last = definition(best).is_some_and(|d| d.breaker.is_some())
                        && self.opponent.is_some()
                        && self.memory.knowledge.possible(self.opponent, best.name()) == 0;
                    return Some((
                        self.operation(ARK)?,
                        Value::new(if last { 0.9 } else { 0.8 }),
                    ));
                }
            }
        }
        let emp = self.operation(EMP)?;
        if finish {
            return None;
        }
        if !v.corp.net_selection_used
            && self.credits >= 7
            && v.runner.hand_size > 0
            && self.net_guard(1) == 0
        {
            // Removing the card they wanted costs more than a random refill.
            let recovery = if v.runner.hand_size > 1 { 2.25 } else { 1. };
            return Some((emp, Value::new(0.4 * recovery)));
        }
        if v.corp.net_selection_used {
            return menu.iter().position(|a| a.kind == "credit").map(neutral);
        }
        None
    }
}
