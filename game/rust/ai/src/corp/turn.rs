//! Delay public asset rezzes until the last priority window that
//! earns a payout. Re-evaluate on each offer as earlier rezzes may
//! have committed another mandatory draw.
use super::*;
use trace7_rules::cards::{Event, effects};

fn draw_count(id: PrintId, event: Event) -> i64 {
    effects(id, event)
        .map(|e| match e {
            Effect::Draw(n) => i64::from(n),
            _ => 0,
        })
        .sum()
}

fn committed_draws(card: &Seen) -> i64 {
    let Some(id) = card.id else {
        return 0;
    };
    if !card.rezzed || card.suppressed {
        return 0;
    }
    let final_payout = effects(id, Event::TurnStarted)
        .any(|e| matches!(e,Effect::Take(n) if card.counters.credit<=i64::from(n)));
    draw_count(id, Event::TurnStarted)
        + if final_payout {
            draw_count(id, Event::Emptied)
        } else {
            0
        }
}

impl Seat<'_> {
    pub(super) fn use_damage_asset(&self, p: &Seen) -> Option<bool> {
        let per = rules(p)?.ai.iter().find_map(|h| match h {
            Hint::StartDamagePerAdvancement(n) => Some(i64::from(*n)),
            _ => None,
        })?;
        let amount = p.counters.advancement * per;
        Some(amount > self.view.runner.hand_size as i64 || amount >= 4)
    }

    pub(super) fn turn_asset(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        let d = definition(id)?;
        let active = self.view.active.is_corp();
        let before = active && self.view.window == Some("start-window");
        let triggered = |event| d.triggers.iter().any(|t| t.on == event);
        if !triggered(Event::TurnStarted) && !triggered(Event::TurnEnded) {
            return None;
        }
        let roots = || self.view.servers.iter().flat_map(|s| &s.root);
        let installed = roots().find(|p| Some(&p.uid) == a.card.as_ref())?;
        if matches!(
            d.order_rule,
            Some(trace7_rules::cards::orders::Rule::TrashOrReveal { .. })
        ) {
            let c = &self.view.corp;
            let cycle = c.deck > 1 && self.hand.iter().any(|p| !agenda(p));
            let advance = c.discard.iter().any(|p| p.facedown_in_archives)
                && roots().any(|p| agenda(p) || rules(p).is_some_and(|d| d.advanceable));
            return Some(if before && (cycle || advance) { 70 } else { 0 });
        }
        if let Some(credits) = d.ai.iter().find_map(|h| match h {
            Hint::StartIncome(n) => Some(i64::from(*n)),
            _ => None,
        }) {
            return Some(if before { 70 + 10 * credits } else { 0 });
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::MaxRunnerHandPerPower(n) if *n<0))
        {
            let r = &self.view.runner;
            if !active
                && self.view.window == Some("response")
                && r.clicks == 0
                && r.hand_size as i64 >= r.limit
            {
                return Some(90);
            }
            return Some(if before { 70 } else { 0 });
        }
        if d.ai.iter().any(|hint| matches!(hint, Hint::ActionPhaseRez)) {
            return Some(
                if active
                    && self.view.corp.clicks == 0
                    && (self.view.window == Some("response") || self.view.phase == "action")
                {
                    70
                } else {
                    0
                },
            );
        }
        if active && self.view.window == Some("end-window") && triggered(Event::TurnEnded) {
            return Some(80);
        }
        if let Some(useful) = self.use_damage_asset(installed) {
            return Some(if before && useful { 70 } else { 0 });
        }
        if campaign(a) {
            if !before {
                return Some(0);
            }
            let draws = draw_count(id, Event::TurnStarted);
            if draws > 0 && self.view.corp.deck <= draws + roots().map(committed_draws).sum::<i64>()
            {
                return Some(0);
            }
            return Some(90);
        }
        None
    }
}
