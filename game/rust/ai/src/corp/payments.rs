//! Optional spending at an actual payment prompt. The first, compulsory
//! effect has resolved, so compare the two future positions directly.
use super::*;
use defense::Layer;
use trace7_rules::cards::CorpEffect;

#[derive(Clone, Copy)]
struct Clear {
    left: i64,
    clicks: i64,
}

fn tagged_damage(d: &Definition) -> bool {
    d.ai.iter().any(|h| {
        matches!(
            h,
            Hint::TaggedDamage { .. } | Hint::DamagePerTag { .. } | Hint::MeatPerTag(_)
        )
    }) || d
        .requires
        .contains(&trace7_rules::cards::Condition::RunnerTagged)
        && d.timing.damage_threat.is_some()
}

impl Seat<'_> {
    fn clear_window(&self, count: i64, next: bool, mut bank: i64) -> Clear {
        let mut clicks = if next { 4 } else { self.view.runner.clicks };
        let mut left = count;
        if next {
            for p in self.rig().filter(|p| !p.suppressed && p.counters.power > 0) {
                if left > 0
                    && rules(p)
                        .is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::ClearTagAtStart)))
                {
                    left -= 1;
                }
            }
        }
        while left > 0 {
            let spent = 1 + (2 - bank).max(0);
            if clicks < spent {
                break;
            }
            clicks -= spent;
            bank = (bank - 2).max(0);
            left -= 1;
        }
        Clear { left, clicks }
    }

    fn loses_window(&self, bank: i64, after: i64) -> bool {
        for site in &self.view.servers {
            for p in site.root.iter().filter(|p| agenda(*p)) {
                let need = left(p);
                let spare = 3 - need;
                if spare >= 0 && need <= bank + spare && need > after + spare {
                    return true;
                }
                if (self.view.active.is_corp() || self.view.runner.clicks > 0)
                    && near_win(
                        &self.view.runner,
                        printed(p)
                            .and_then(|p| p.points)
                            .map(i64::from)
                            .unwrap_or_default(),
                    )
                    && site.ice.iter().any(|p| !p.rezzed)
                    && self.guard(site, bank).stop
                    && !self.guard(site, after).stop
                {
                    return true;
                }
            }
        }
        false
    }

    fn tag_payoff(&self, id: PrintId, count: i64, bank: i64) -> bool {
        let Some(d) = definition(id) else {
            return false;
        };
        if count == 0 || i64::from(id.card().cost.unwrap_or_default()) > bank + 2 {
            return false;
        }
        if d.play
            .iter()
            .any(|e| matches!(e, Effect::TrashProgramOrHardware))
        {
            return self.rig().any(|p| {
                printed(p).is_some_and(|f| matches!(f.kind, Kind::Program | Kind::Hardware))
            });
        }
        tagged_damage(d)
    }

    fn welcomes_tags(&self) -> bool {
        let tagged = |d: &Definition| {
            d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::ExtraCentralWhenTagged(_)))
        };
        self.rig()
            .any(|p| !p.suppressed && rules(p).is_some_and(tagged))
            || self.opponent.is_some_and(|list| {
                list.keys().any(|id| {
                    definition(*id).is_some_and(tagged)
                        && self.memory.knowledge.possible(self.opponent, id.name()) > 0
                })
            })
    }

    fn buys_pressure(&self, price: i64, tags: i64, next: bool) -> bool {
        self.additional_pressure(self.view.runner.tags, tags, self.credits, price, next, None)
    }

    fn additional_pressure(
        &self,
        current: i64,
        tags: i64,
        bank: i64,
        price: i64,
        next: bool,
        spent: Option<&str>,
    ) -> bool {
        if self.opponent.is_none() {
            return true;
        }
        let r = &self.view.runner;
        let after = bank - price;
        let base = self.clear_window(current, next, r.credits);
        let boosted = self.clear_window(current + tags, next, r.credits);
        let play = |id| self.tag_payoff(id, base.left, bank);
        let boost = |id| self.tag_payoff(id, boosted.left, after);
        let grows = |id| {
            definition(id).is_some_and(|d| {
                d.ai.iter()
                    .any(|h| matches!(h,Hint::DamagePerTag{cap,..} if i64::from(*cap)>base.left))
            }) && boosted.left > base.left
        };
        let held = || {
            self.hand
                .iter()
                .filter(|p| Some(p.uid.as_str()) != spent)
                .filter_map(Visible::print)
        };
        if base.left > 0
            && held().any(|id| definition(id).is_some_and(tagged_damage) && play(id) && !boost(id))
            || self.loses_window(bank, after)
        {
            return false;
        }
        if held().any(|id| boost(id) && (!play(id) || grows(id))) {
            return true;
        }
        if boosted.clicks == base.clicks && boosted.left == 0 {
            return false;
        }
        let pool = self.remaining_corp_deck().unwrap_or_default();
        if base.left > 0 {
            return pool.iter().any(|(&id, &n)| {
                n > 0 && grows(id) && i64::from(id.card().cost.unwrap_or_default()) <= after
            });
        }
        let threat = held()
            .chain(
                self.view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter_map(Visible::print),
            )
            .chain(pool.iter().filter_map(|(&id, &n)| (n > 0).then_some(id)))
            .any(|id| self.tag_payoff(id, current + tags, after));
        if !threat
            && (self.welcomes_tags()
                || !self
                    .rig()
                    .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Resource)))
        {
            return false;
        }
        (threat && boosted.left > 0)
            || (base.clicks - boosted.clicks >= 2 && (after >= 2 || threat))
    }

    fn share_income(&self, amount: i64) -> bool {
        if self.opponent.is_none() {
            return true;
        }
        let r = &self.view.runner;
        if r.tags > 0
            && self.clear_window(r.tags, true, r.credits).left > 0
            && self.clear_window(r.tags, true, r.credits + amount).left == 0
        {
            return false;
        }
        for site in &self.view.servers {
            if let Some(p) = site.root.iter().find(|p| agenda(*p))
                && self.view.active.is_corp()
                && self.view.run.is_none()
                && self.funded_reveal_risk(
                    site,
                    Layer::Current,
                    self.credits + amount,
                    0,
                    p,
                    amount,
                ) > self.reveal_risk(site, Layer::Current, self.credits, 0, p)
            {
                return false;
            }
        }
        true
    }

    pub(super) fn paid_pressure(&self) -> Option<usize> {
        if !self.view.active.is_corp() && self.view.run.is_none() {
            return None;
        }
        let source = self.view.focus.as_ref()?;
        let d = rules(source)?;
        if !self
            .view
            .offers
            .iter()
            .any(|a| a.answer == Some(true) && a.pick_purpose == Some("optional"))
        {
            return None;
        }
        let yes = d
            .ai
            .iter()
            .find_map(|h| match *h {
                Hint::AccessTags { cost, tags } => {
                    Some(self.buys_pressure(cost.into(), tags.into(), false))
                }
                Hint::AccessDamage {
                    cost,
                    base,
                    per_advance,
                    ..
                } => {
                    let mut hit =
                        i64::from(base) + i64::from(per_advance) * source.counters.advancement;
                    if self.view.run.is_some() && d.ai.iter().any(|h| matches!(h, Hint::NetAmbush))
                    {
                        for p in self.rig().filter(|p| {
                            !p.suppressed
                                && rules(*p).is_some_and(|d| {
                                    d.ai.iter().any(|h| matches!(h, Hint::PreventRunNet))
                                })
                        }) {
                            hit -= p.counters.power;
                        }
                    }
                    Some(
                        hit > self.view.runner.hand_size as i64
                            || hit > 0
                                && (self.opponent.is_none()
                                    || !self.loses_window(
                                        self.credits,
                                        self.credits - i64::from(cost),
                                    )),
                    )
                }
                Hint::SharedIncome(amount) => Some(self.share_income(amount.into())),
                _ => None,
            })
            .or_else(|| {
                d.play.iter().find_map(|e| match *e {
                    Effect::Corp(CorpEffect::OptionalTagForCredits { credits, tags, .. }) => {
                        Some(self.buys_pressure(credits.into(), tags.into(), true))
                    }
                    _ => None,
                })
            })?;
        self.view.offers.iter().position(|a| a.answer == Some(yes))
    }
}

/// A terminal action consumes every remaining click. Include its extra
/// payment only when both the action and the payment condition are live.
struct Terminal {
    cost: i64,
    count: i64,
    extra: i64,
    price: i64,
    threshold: i64,
    clicks: i64,
}

fn terminal(a: &Offer) -> Option<Terminal> {
    if a.kind != "play" || !legal(a) || !printed(a)?.has_subtype("terminal") {
        return None;
    }
    let d = rules(a)?;
    let count = d
        .play
        .iter()
        .filter_map(|e| match e {
            Effect::Tag(n) => Some(i64::from(*n)),
            _ => None,
        })
        .sum();
    d.play.iter().find_map(|e| match *e {
        Effect::Corp(CorpEffect::OptionalTagForCredits {
            minimum,
            credits,
            tags,
        }) => Some(Terminal {
            count,
            cost: cost(a),
            clicks: a.click_cost.max(1),
            extra: tags.into(),
            price: credits.into(),
            threshold: minimum.into(),
        }),
        _ => None,
    })
}
impl Seat<'_> {
    /// Threatening start-of-turn assets are worth deploying on a spare
    /// click when the final click is already reserved for a tag play.
    pub(super) fn stage_start_threat(&self) -> Option<usize> {
        if self.level != ARCHITECT
            || self.clicks < 2
            || !self.view.offers.iter().any(|a| terminal(a).is_some())
        {
            return None;
        }
        self.view.offers.iter().position(|a| {
            a.kind == "play"
                && legal(a)
                && a.server.as_deref() == Some("new")
                && printed(a).is_some_and(|p| p.kind == Kind::Asset)
                && rules(a).is_some_and(|d| d.timing.threatens_start.is_some())
        })
    }

    pub(super) fn fund_terminal_tags(&self) -> Option<usize> {
        if self.level != ARCHITECT || self.opponent.is_none() || self.clicks < 2 {
            return None;
        }
        let v = self.view;
        let needed = v.offers.iter().filter_map(terminal).any(|play| {
            let gap = play.price + play.cost - self.credits;
            v.runner.points.max(v.corp.points) >= play.threshold
                && gap > 0
                && gap <= self.clicks - play.clicks
                && self.additional_pressure(
                    v.runner.tags + play.count,
                    play.extra,
                    play.price,
                    play.price,
                    true,
                    None,
                )
        });
        needed
            .then(|| v.offers.iter().position(|a| a.kind == "credit"))
            .flatten()
    }

    pub(super) fn forced_rebuild(&self, played: &Offer, hit: i64) -> bool {
        let Some(list) = self.opponent else {
            return false;
        };
        let r = &self.view.runner;
        let grip = r.hand_size as i64 - hit;
        let funds = self.credits - cost(played);
        if grip > 1 || funds < 0 {
            return false;
        }
        let mut forced = 0;
        let mut reserve = funds;
        for play in self.view.offers.iter().filter_map(terminal) {
            let left = funds - play.cost;
            if self.clicks < played.click_cost.max(1) + play.clicks || left < 0 {
                continue;
            }
            let boost = left >= play.price
                && r.points.max(self.view.corp.points) >= play.threshold
                && self.additional_pressure(
                    play.count,
                    play.extra,
                    left,
                    play.price,
                    true,
                    played.card.as_deref(),
                );
            let n = play.count + if boost { play.extra } else { 0 };
            if n > forced {
                forced = n;
                reserve = left - if boost { play.price } else { 0 };
            }
        }
        if forced < 2 {
            return false;
        }
        let mut refill = 0.;
        for m in self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
        {
            if let Modifier::FirstDraw(n) = m {
                refill += f64::from(*n);
            }
        }
        // Estimate the refill from the public pool, never individual
        // hidden grip cards. Known copies in the heap have already left.
        for id in list.keys() {
            let Some(d) = definition(*id) else { continue };
            for m in d.modifiers {
                if let Modifier::GripTrashReward { draw, .. } = m {
                    let copies = self.memory.knowledge.possible(self.opponent, id.name());
                    refill += f64::from(*draw) * hit as f64 * copies as f64
                        / (r.deck + r.hand_size as i64).max(1) as f64;
                }
            }
        }
        let follow = self
            .hand
            .iter()
            .filter(|p| Some(&p.uid) != played.card.as_ref())
            .filter_map(|p| {
                if i64::from(printed(p)?.cost?) > reserve + 2 {
                    return None;
                }
                let d = rules(p)?;
                tagged_damage(d).then(|| self.strike(p, d, 1).damage)
            })
            .max()
            .unwrap_or(0);
        let spare = self.clear_window(forced, true, 2 * forced).clicks;
        (follow - grip - spare) as f64 > refill.min(r.deck as f64)
    }
}
