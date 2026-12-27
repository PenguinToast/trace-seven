//! Conditional follow-up to a paid first step. Assume the known defenses
//! remain in place. No speculative draws, installs or second withdrawal
//! from a finite source fund the follow-up.
use super::*;
use crate::plans::{Finish, Position, chain};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Inventory {
    grip: i64,
    taken: i64,
}

impl Seat<'_> {
    /// Price only legal basic runs on distinct, observed singleton prizes.
    /// Crossing quotes require repeatable tools in the surviving rig.
    /// The turn boundary invalidates every prize already scorable there.
    pub(in crate::runner) fn known_finish(
        &self,
        after: Wallet,
        points: i64,
        opening: Option<(&Offer, &str, i64)>,
        intact_piles: bool,
    ) -> Option<Finish> {
        let r = &self.view.runner;
        if points >= r.goal || after.grip < 0 || self.level != ARCHITECT {
            return None;
        }
        let claimed = opening
            .filter(|&(_, _, taken)| taken > 0)
            .map(|(_, site, _)| site);
        // A paid ability can remove an Archives prize and shuffle R&D.
        // Neither leg of the forecast may assume that read survives.
        let can_move = |site| matches!(site, "rd" | "archives") && self.visible_recycler();
        if claimed.is_some_and(can_move) {
            return None;
        }
        let mut known = Vec::new();
        let mut available = points;
        for site in self
            .view
            .servers
            .iter()
            .filter(|s| s.id.starts_with("remote") && Some(s.id.as_str()) != claimed)
        {
            let Some((id, advancement)) = self.known_root_agenda(site) else {
                continue;
            };
            // A mixed root may change the price or deny a later access.
            let [p] = site.root.as_slice() else {
                return None;
            };
            let value = prizes::prize(id, false)? as i64;
            known.push((site, p, id, advancement, value));
            available += value;
        }
        // One known pile access may close the line before the Corp can
        // change it. Never buy a fresh top or sample an uncertain hand.
        let pile = Seen::default();
        if intact_piles {
            let c = &self.view.corp;
            let k = &self.memory.knowledge;
            let rd = k.top().filter(|id| {
                id.card().kind == Kind::Agenda && self.known_rd_width(Access::None, None).is_some()
            });
            let hq = (c.hand_size == 1).then(|| k.known_hq().next()).flatten();
            let archives = c
                .discard
                .iter()
                .filter_map(Visible::print)
                .find(|id| id.card().kind == Kind::Agenda);
            for (name, id) in [("rd", rd), ("hq", hq), ("archives", archives)] {
                let Some(id) = id else { continue };
                let Some(value) = prizes::prize(id, name == "archives") else {
                    continue;
                };
                let site = self.server(name);
                if opening.is_some_and(|(_, visited, _)| visited == name)
                    || !site.root.is_empty()
                    || can_move(name)
                    || self.changes_known_pile(site, None)
                    || self.pile_steal_bid(id) > 0
                {
                    continue;
                }
                known.push((site, &pile, id, 0, value as i64));
                available += value as i64;
            }
        }
        if available < r.goal || known.len() > 6 {
            return None;
        }
        // Access and reply quotes see the live prevention counters. Until
        // their expenditure can be carried across hits, omit those boards.
        if self.net_guard(1) > 0 || self.net_prevention(1, true) > 0 || self.meat_shield() > 0 {
            return None;
        }
        let variable_breaks = self.variable_crossing();
        let mut rooms = Vec::new();
        let mut awards = Vec::new();
        let mut urgent = 0u8;
        for (site, p, id, advancements, value) in known {
            let due_now =
                site.id.starts_with("remote") && self.score_time(site, p, id, after) == Some(1);
            let d = definition(id)?;
            let offer = self
                .view
                .offers
                .iter()
                .find(|a| a.kind == "run" && a.server.as_deref() == Some(site.id.as_str()));
            let price = offer.and_then(|a| {
                if value <= 0
                    || !site.ice.is_empty() && variable_breaks
                    || p.suppressed
                    || d.steal_shuffle.is_some()
                    || prizes::steal_target(d).is_some()
                    || self.breach_reward(&site.id).is_some()
                    || passage::installs_during_passage(site)
                    || self.faceup_tags(site) > 0
                    || effects(id, Event::Stolen).any(|e| matches!(e, Effect::Tag(_)))
                {
                    return None;
                }
                let mut pass = self.return_crossing(site)?;
                pass.cards += self.success_hit(site);
                let fee =
                    self.return_steal(site, (id, advancements), prizes::SiteTax::installed(site))?;
                Some((a, pass, fee))
            });
            if let Some((a, pass, fee)) = price {
                if due_now {
                    urgent |= 1 << rooms.len();
                }
                rooms.push((
                    site,
                    Seen {
                        id: Some(id),
                        ..p.clone()
                    },
                    a,
                    pass,
                    fee,
                ));
                awards.push(value);
            } else if due_now {
                // An unsupported score is not removed by any branch.
                urgent |= 1 << 7;
            }
        }
        let rate = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id.map(crate::income::repeatable_rate))
            .max()
            .unwrap_or(1);
        let start = Position {
            turn: 0,
            points,
            clicks: after.clicks,
            cash: after.cash,
            state: Inventory {
                grip: after.grip,
                taken: opening.map_or(0, |(_, _, n)| n),
            },
        };
        let mut future = None;
        chain(start, r.goal, &awards, |mut at, claimed, i| {
            let (site, card, offer, pass, fee) = &rooms[i];
            let installed = site.id.starts_with("remote");
            loop {
                if !installed && (at.turn != 0 || at.points + awards[i] < r.goal) {
                    return None;
                }
                let first = if at.turn == 0 {
                    claimed == 0 && opening.is_none()
                } else {
                    at.state.taken == 0
                };
                let basic = first
                    || at.turn == 0
                        && claimed == 0
                        && opening.is_some_and(|(a, _, _)| a.kind != "run");
                let (mut entry, mut extra) = runs::entry_fees(self.view, site, first, basic);
                if first {
                    entry = entry.max(cost(offer));
                    extra = extra.max(offer.click_cost - 1);
                }
                let cost = entry + pass.credits + fee.credits;
                let bank = ((cost - at.cash).max(0) + rate - 1) / rate;
                let clicks = at.clicks - bank - extra - pass.clicks;
                if clicks >= fee.clicks && at.state.grip >= pass.cards + fee.cards {
                    let funds = access::Funding {
                        cash: at.cash + bank * rate - entry - pass.credits,
                        cards: at.state.grip - pass.cards,
                        ..Default::default()
                    };
                    // The live breach ledger enforces steal limits, fees,
                    // and retaliation in order, stopping at match point.
                    let mut b = access::Breach::start(self, funds, clicks);
                    b.points = at.points;
                    b.taken = at.state.taken;
                    if b.visit(self, site, card, installed) == Some(access::Outcome::Steal)
                        && (installed || b.points >= r.goal)
                    {
                        return Some(Position {
                            turn: at.turn,
                            points: b.points,
                            cash: b.funds.cash,
                            clicks: b.clicks,
                            state: Inventory {
                                grip: b.funds.cards,
                                taken: b.taken,
                            },
                        });
                    }
                }
                if !installed || at.turn > 0 || urgent & !claimed != 0 || at.state.grip < after.grip
                {
                    return None;
                }
                // Check the intervening reply once at the highest nonwinning
                // threat. Do not pledge the same money for defense and theft
                // or assume any grip remains spendable after that reply.
                let clicks = (*future.get_or_insert_with(|| self.runner_window(after)))?;
                at.cash += at.clicks * rate;
                at.clicks = clicks;
                at.state = Inventory { grip: 0, taken: 0 };
                at.turn = 1;
            }
        })
    }

    fn runner_window(&self, w: Wallet) -> Option<i64> {
        let r = &self.view.runner;
        let grip = w.grip.min(r.limit);
        let threat = (r.goal - 1).max(self.view.corp.points);
        if self.view.corp.deck == 0
            || r.tagged_with(self.tags_at_corp_action(w.tags))
            || self.response_risk(grip - self.turn_end_hit(), 0, threat)
            || !self.reply_reachable(
                Wallet {
                    cash: 0,
                    clicks: 0,
                    ..w
                },
                0,
                0,
                true,
                threat,
                false,
            )
        {
            return None;
        }
        Some(self.runner_turn_clicks())
    }
    pub(super) fn variable_crossing(&self) -> bool {
        // return_crossing excludes consumable breakers. A credit quote can
        // still depend on one subtype change, a discard pump or a required
        // stealth payment. Keep open rooms, but never repeat that quote.
        self.view
            .runner
            .active_identity
            .and_then(definition)
            .is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::FirstEncounterSubtype(_)))
            })
            || self.rig().filter_map(rules).any(|d| {
                d.breaker.is_some()
                    && (d.encounter_subtype_fee.is_some()
                        || d.alternate_break.is_some()
                        || d.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::StealthPump(_)))
                        || d.abilities.iter().any(|a| {
                            matches!(a.cost, Cost::TrashGrip) || a.stealth_break().is_some()
                        }))
            })
    }
}
