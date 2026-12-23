//! Corp support cards whose value depends on the next use of a server,
//! the cards left in Archives, or the Runner's visible scoring locks.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, ability::Cost, effects};

pub(super) fn mushin_target(p: &impl Visible) -> bool {
    matches!(
        p.print().map(PrintId::name),
        Some("project_junebug" | "ronin" | "cerebral_overwriter" | "grndl_refinery" | "plan_b")
    )
}

impl Seat<'_> {
    pub(crate) fn support_action(&self, a: &Offer) -> Option<i64> {
        if let Some(rank) = self.salvage(a) {
            return Some(rank);
        }
        if let Some(rank) = self.upgrade_window(a) {
            return Some(rank);
        }
        if let Some(rank) = self.window_asset(a) {
            return Some(rank);
        }
        if let Some(rank) = self
            .archive_response(a)
            .or_else(|| self.clear_one(a))
            .or_else(|| self.purge_ability(a))
        {
            return Some(rank);
        }
        let d = rules(a)?;
        let name = a.id?.name();
        if a.kind == "play" {
            return match name {
                "punitive_counterstrike" if self.view.runner.stolen_last_turn == 0 => Some(0),
                "mushin_no_shin" => Some(if self.hand.iter().any(mushin_target) {
                    80
                } else {
                    0
                }),
                "spin_doctor"
                    if a.server.as_deref() == Some("new")
                        && !self
                            .view
                            .servers
                            .iter()
                            .any(|s| s.root.iter().any(|p| p.id == a.id)) =>
                {
                    Some(70)
                }
                _ => None,
            };
        }
        if !matches!(a.kind, "ability" | "rez") {
            return None;
        }
        let rez = a.kind == "rez";
        for ability in d.abilities {
            match (ability.cost, ability.effects()) {
                (Cost::Click(n), [Effect::Gain(amount)]) if n >= 3 && *amount > i16::from(n) => {
                    return Some(if self.clicks >= i64::from(n) && self.credits < 12 {
                        95
                    } else {
                        0
                    });
                }
                (Cost::RemoveSelf, [Effect::Corp(CorpEffect::Recycle(_))])
                    if (rez || a.ability_mode == ability.mode.and_then(|mode| mode.id))
                        && !self.view.corp.discard.is_empty()
                        && (self.view.corp.discard.iter().any(agenda)
                            || self.view.corp.deck <= 4
                            || self.view.run.as_ref().is_some_and(|r| {
                                self.view.servers.iter().any(|site| {
                                    site.id == r.server
                                        && site.root.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                                })
                            })) =>
                {
                    // Keep a live recycle while the opponent can mill R&D.
                    // It can still save the prize during the Archives run.
                    if !rez
                        && self.view.run.is_none()
                        && self.view.corp.deck > 2
                        && self.opponent.is_some_and(|list| {
                            list.keys().any(|id| {
                                definition(*id).is_some_and(|d| {
                                    d.modifiers
                                        .iter()
                                        .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
                                })
                            })
                        })
                    {
                        return Some(0);
                    }
                    return Some(190);
                }
                (_, [Effect::Corp(CorpEffect::Purge)])
                    if self.hand.iter().any(agenda)
                        && self.rig().any(|p| {
                            !p.suppressed
                                && rules(p).is_some_and(|d| {
                                    d.modifiers.contains(&Modifier::BlockFastScore)
                                })
                                && p.id.is_some_and(|id| {
                                    effects(id, Event::Purged)
                                        .any(|e| matches!(e, Effect::TrashSelf))
                                })
                        }) =>
                {
                    return Some(180);
                }
                _ => {}
            }
        }
        None
    }

    /// Prepare to score in one turn from HQ. The Runner may force the
    /// rez, but merely installing the ice must leave the line funded.
    pub(super) fn protect_fast_score(&self) -> Option<usize> {
        if self.opponent.is_none()
            || self.clicks < 1
            || self.view.corp.deck <= 1
            || self.view.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return None;
        }
        let hq = self.server("hq");
        let budget = self.credits + self.clicks + self.start_income();
        let target = self
            .hand
            .iter()
            .find(|p| agenda(*p) && left(p) >= 3 && self.fast_from_hand(p, budget))?;
        let wall = self.guard(hq, self.credits);
        if wall.stop {
            // An actual income source is preferable to clicking when it
            // can fund the same turn without touching the scoring package.
            return self
                .view
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| legal(a))
                .filter(|(_, a)| {
                    a.kind == "credit" || (a.kind == "ability" && self.cash_gain(a) > 1)
                })
                .max_by_key(|(_, a)| self.cash_gain(a))
                .map(|(i, _)| i);
        }
        let needed =
            |a: &Offer| i64::from(printed(a).and_then(|f| f.cost).unwrap_or_default()) + cost(a);
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == "play" && a.server.as_deref() == Some("hq") && legal(a))
            .filter(|(_, a)| {
                printed(a).is_some_and(|f| f.kind == Kind::Ice)
                    && self
                        .hand
                        .iter()
                        .find(|p| a.card.as_deref() == Some(&p.uid))
                        .is_some_and(|p| self.strong_stop(p))
                    && self.credits >= needed(a)
                    && self.fast_from_hand(target, budget - 1 - cost(a))
            })
            .min_by_key(|(_, a)| needed(a))
            .map(|(i, _)| i)
    }
}

// A mandatory draw can circulate indefinitely with a recycling campaign
// or a scored agenda that puts a card back each turn. Use the accumulated
// bank to start a contest even if no server is ideal.
impl Seat<'_> {
    pub(super) fn break_stalemate(&self, a: &Offer) -> Option<i64> {
        if self.view.turn < 30 || !agenda(a) {
            return None;
        }
        let c = &self.view.corp;
        let campaign = c.deck <= 2
            && self
                .hand
                .iter()
                .chain(self.view.servers.iter().flat_map(|s| &s.root))
                .any(|p| p.id.map(PrintId::name) == Some("marilyn_campaign"));
        if !campaign
            && !c
                .scored
                .iter()
                .any(|p| !p.suppressed && p.id.map(PrintId::name) == Some("hades_fragment"))
        {
            return None;
        }
        let f = printed(a)?;
        let points = i64::from(f.points?);
        if a.kind == "select"
            && self
                .view
                .focus
                .as_ref()
                .and_then(Visible::print)
                .map(PrintId::name)
                == Some("hades_fragment")
        {
            return Some(120 + 10 * points);
        }
        let target = self
            .hand
            .iter()
            .chain(self.view.servers.iter().flat_map(|s| &s.root))
            .find(|p| a.card.as_ref() == Some(&p.uid))?;
        let needed = left(target);
        let hide = campaign && needed <= 3 && target.counters.advancement == 0;
        if a.kind == "advance" && !hide && needed > self.clicks && self.credits >= needed {
            return Some(100);
        }
        if a.kind != "play"
            || self.view.servers.iter().any(|s| s.root.iter().any(agenda))
            || self.credits < 20 + needed
            || !(hide || self.clicks == 1 + needed % 3)
        {
            return None;
        }
        let site = self.server(a.server.as_deref()?);
        let cover = self.guard(site, self.credits - needed);
        let asset = site
            .root
            .iter()
            .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Asset));
        let hit = campaign
            && (self.lethal_score(target)
                || (f.id == "philotic_entanglement"
                    && self.view.runner.scored.len() > self.view.runner.hand_size));
        Some(
            60 + 30 * i64::from(cover.stop) + (2.5 * cover.tax.min(12.)).round() as i64
                - 10 * i64::from(near_win(&self.view.runner, points))
                - 10 * i64::from(asset)
                + 10 * i64::from(hide)
                + 70 * i64::from(hit),
        )
    }
}

impl Seat<'_> {
    /// A protected occupied remote powers Flood. Leave a second protected
    /// location vacant for the agenda, and price the extra click operation.
    pub(super) fn expand_for_flood(&self) -> Option<usize> {
        if self.opponent.is_none()
            || self.clicks < 1
            || self.view.corp.deck < 2
            || !self.guard(self.server("hq"), self.credits).stop
        {
            return None;
        }
        let flood = self
            .hand
            .iter()
            .find(|p| p.id.is_some_and(|id| id.name() == "flood_the_market"))?;
        let boost = self.hand.iter().find(|p| {
            rules(*p).is_some_and(|d| matches!(d.play,[Effect::GainClicks(n)] if *n>=2))
        })?;
        let rooms = || {
            self.view
                .servers
                .iter()
                .filter(|s| remote(s) && !s.ice.is_empty())
        };
        let occupied = rooms().filter(|s| !s.root.is_empty()).count() as i64;
        let mut vacant = rooms().filter(|s| s.root.is_empty());
        let first = vacant.next()?;
        if vacant.next().is_none()
            || !self
                .hand
                .iter()
                .any(|p| agenda(p) && left(p) == occupied + 3)
        {
            return None;
        }
        let price = i64::from(printed(flood)?.cost?) + i64::from(printed(boost)?.cost?) + 1;
        self.view.offers.iter().position(|a| {
            a.kind == "play"
                && legal(a)
                && a.server.as_deref() == Some(&first.id)
                && printed(a).is_some_and(|f| matches!(f.kind, Kind::Asset | Kind::Upgrade))
                && self.credits + self.clicks - 1 - cost(a) >= price
        })
    }
}
