//! Price the Corp's mandatory draw separately from a draw past the
//! end of R&D. Resource installs and activations share the same clicks.
use super::*;
use trace7_rules::{Side, cards::CorpEffect};

fn ready(a: &Offer) -> bool {
    !a.secondary && !a.early_answer && !a.play_warning
}

fn corp_draw(a: &Offer) -> Option<i64> {
    let steps = match a.kind {
        "play" => rules(a)?.play,
        "ability" => a.direct_ability()?.effects(),
        _ => return None,
    };
    match steps {
        [Effect::DrawTogether(n) | Effect::DrawFor(Side::Corp, n)] => Some(i64::from(*n)),
        _ => None,
    }
}

fn repeatable(a: &Offer) -> bool {
    a.kind == "ability" && a.direct_ability().is_some_and(Seat::tagged_activation)
}

impl Seat<'_> {
    // A face-up paid recycling ability can resolve before the mandatory draw.
    // Its existence limits the finish, not the value of individual mills.
    pub(super) fn visible_recycler(&self) -> bool {
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !p.suppressed)
            .any(|p| {
                p.id.is_some_and(crate::corp::recycler)
                    || rules(p).is_some_and(|d| {
                        d.abilities.iter().any(|a| {
                            a.cost.clicks().unwrap_or_default() == 0
                                && a.effects()
                                    .iter()
                                    .any(|e| matches!(e, Effect::Corp(CorpEffect::Recycle(1..))))
                        })
                    })
            })
    }

    // End and start windows occur before the mandatory draw. Reserve
    // grip for known hits, spending only uncommitted clicks to refill.
    fn reaches_mandatory_draw(&self, grip: i64, spare: i64) -> bool {
        spare >= 0
            && (self.flatline_blocked()
                || self.grip_after_draws(grip, spare) >= self.turn_end_hit() + self.start_damage())
    }

    // A free first-success draw can force a loss before access. An
    // empty but open central is a valid destination for that reward.
    fn force_last_draw(&self) -> Option<usize> {
        if !self.view.central_runs.is_empty() {
            return None;
        }
        let d = definition(self.view.runner.active_identity?)?;
        let q = d.optional_choice(trace7_rules::Event::FirstCentralSuccess, Default::default())?;
        let [Effect::DrawFor(Side::Corp, n)] = q.yes.instructions()? else {
            return None;
        };
        if i64::from(*n) <= self.view.corp.deck
            || q.side != Side::Runner
            || q.yes.price.credits != 0
            || q.yes.price.clicks != 0
        {
            return None;
        }
        self.view.offers.iter().position(|a| {
            ready(a)
                && a.kind == "run"
                && a.server.as_deref().is_some_and(|name| {
                    matches!(name, "rd" | "hq" | "archives")
                        && self.arrival_succeeds(name)
                        && self.server(name).ice.is_empty()
                        && self.server(name).root.is_empty()
                })
        })
    }

    /// Extra draws win immediately. Otherwise exhaust R&D with a legal
    /// draw and/or enough repeatable mills, including the two setup
    /// purchases if necessary. Recheck the offers after each action.
    pub(super) fn exhaust_rd(&self) -> Option<usize> {
        let deck = self.view.corp.deck;
        let menu = &self.view.offers;
        let draws = || {
            menu.iter()
                .enumerate()
                .filter(|(_, a)| ready(a))
                .filter_map(|(i, a)| Some((i, corp_draw(a)?)))
        };
        if let Some((i, _)) = draws().find(|&(_, n)| n > deck) {
            return Some(i);
        }
        if let Some(i) = self.force_last_draw() {
            return Some(i);
        }
        if deck == 0
            || deck > self.clicks && !draws().any(|(_, n)| n + self.clicks >= deck)
            || self.visible_recycler()
        {
            return None;
        }
        let mill = self.mill_setup();
        for (i, n) in draws() {
            let a = &menu[i];
            let (clicks, cash) = if n == deck {
                (0, 0)
            } else if let Some((_, clicks, cash)) = mill {
                (clicks, cash)
            } else {
                continue;
            };
            let play = i64::from(a.kind == "play");
            let spare = self.clicks - clicks - a.click_cost.max(play) - (deck - n);
            let grip = self.hand.len() as i64 - clicks - play;
            let both = a.kind == "play"
                && rules(a).is_some_and(|d| matches!(d.play, [Effect::DrawTogether(_)]));
            let refill = if both {
                n.min(self.view.runner.deck)
                    .min(self.view.runner.draw_limit.map_or(n, |cap| cap as i64))
            } else {
                0
            };
            if cash + cost(a) <= self.credits
                && spare >= 0
                && (self.reaches_mandatory_draw(grip, spare)
                    || self.reaches_mandatory_draw(grip + refill, 0))
            {
                return Some(i);
            }
        }
        let (i, clicks, cash) = mill?;
        (self.credits >= cash
            && self.reaches_mandatory_draw(
                self.hand.len() as i64 - clicks,
                self.clicks - clicks - deck,
            ))
        .then_some(i)
    }

    /// First action and setup cost. The actual play offers enforce the
    /// central success requirement. A delayed tag cannot fund this turn.
    fn mill_setup(&self) -> Option<(usize, i64, i64)> {
        let menu = &self.view.offers;
        if let Some(i) = menu.iter().position(|a| ready(a) && repeatable(a)) {
            return Some((i, 0, 0));
        }
        let play = |test: fn(&Definition) -> bool| {
            menu.iter()
                .position(|a| ready(a) && a.kind == "play" && rules(a).is_some_and(test))
        };
        let mut installs = [None; 2];
        if !self.mill_installed() {
            installs[0] = Some(play(Self::tagged_mill)?);
        }
        if !self.view.runner.tagged() {
            installs[1] = Some(play(|d| d.modifiers.contains(&Modifier::AlwaysTagged))?);
        }
        let first = installs[0].or(installs[1])?;
        let (mut clicks, mut credits) = (0, 0);
        for i in installs.into_iter().flatten() {
            clicks += menu[i].click_cost.max(1);
            credits += cost(&menu[i]);
        }
        Some((first, clicks, credits))
    }

    // Some decks attack the size of R&D by spending clicks while
    // tagged. Protection and a dependable tag make the engine repeatable.
    pub(crate) fn tagged_mill(d: &Definition) -> bool {
        d.abilities.iter().any(Self::tagged_activation)
    }

    fn tagged_activation(a: &trace7_rules::cards::Ability) -> bool {
        use trace7_rules::cards::ability::Requirement;
        matches!(a.cost, Cost::Click(1))
            && !a.once
            && a.extra.is_none()
            && a.requirement == Some(Requirement::Tagged)
            && matches!(a.effects(), [Effect::TrashTopRd])
    }

    pub(super) fn mill_this_turn(&self) -> bool {
        self.view.corp.deck > 0
            && self
                .mill_setup()
                .is_some_and(|(_, clicks, cash)| clicks < self.clicks && cash <= self.credits)
    }

    fn guards_mill(d: &Definition) -> bool {
        d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::ProtectOtherResources | Modifier::ResourceTrashCredits(1..)
            )
        })
    }

    pub(super) fn defend_mill(&self) -> Option<usize> {
        if self.view.corp.deck <= 0 || !self.view.offers.iter().any(repeatable) {
            return None;
        }
        self.view.offers.iter().position(|a| {
            ready(a)
                && a.kind == "play"
                && rules(a).is_some_and(Self::guards_mill)
                && !self.fatal_tag_swap(self.view.runner.tags)
                && self.tag_damage_at(self.view.runner.tags, true) < self.hand.len() as i64
        })
    }

    pub(super) fn mill_installed(&self) -> bool {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .any(Self::tagged_mill)
    }

    fn end_tag(id: PrintId) -> bool {
        use trace7_rules::cards::{Event, effects};
        id.card().kind == Kind::Resource
            && effects(id, Event::DelayedTurnEnd).any(|e| matches!(e, Effect::Tag(1..)))
    }

    pub(super) fn mill_component(&self, id: PrintId, d: &Definition) -> Option<i64> {
        if self.level != ARCHITECT || id.card().kind != Kind::Resource {
            return None;
        }
        let permanent = d.modifiers.contains(&Modifier::AlwaysTagged);
        let protect = Self::guards_mill(d);
        let source = |p| {
            definition(p).is_some_and(|d| d.modifiers.contains(&Modifier::AlwaysTagged))
                || Self::end_tag(p)
        };
        if Self::tagged_mill(d) {
            if self.mill_installed() || self.view.corp.deck == 0 {
                return Some(0);
            }
            return (self.view.runner.tagged()
                || self.rig().chain(self.hand).filter_map(|p| p.id).any(source)
                || self.own.is_some_and(|l| l.keys().copied().any(source)))
            .then_some(150);
        }
        if !permanent && !protect && !Self::end_tag(id) {
            return None;
        }
        let ready =
            self.mill_installed() || self.hand.iter().filter_map(rules).any(Self::tagged_mill);
        if !ready
            && (permanent
                || !self.own.is_some_and(|l| {
                    l.keys()
                        .copied()
                        .filter_map(definition)
                        .any(Self::tagged_mill)
                }))
        {
            return None;
        }
        Some(if protect { 140 } else { 130 })
    }

    pub(super) fn mill_install(&self, id: PrintId, d: &Definition) -> Option<i64> {
        self.mill_install_at(id, d, self.clicks)
    }

    fn mill_install_at(&self, id: PrintId, d: &Definition, clicks: i64) -> Option<i64> {
        let value = self.mill_component(id, d)?;
        let tagged = self.view.runner.tagged();
        // With three clicks the Corp can buy two credits and trash an
        // unguarded last-click install before its first activation.
        if Self::tagged_mill(d)
            && clicks <= 1
            && tagged
            && !self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .any(Self::guards_mill)
        {
            return Some(0);
        }
        // Keep the permanent tag in grip until the tag can be used.
        if d.modifiers.contains(&Modifier::AlwaysTagged)
            && !tagged
            && (!self.mill_installed() || clicks <= 1)
        {
            return Some(0);
        }
        Some(value)
    }

    pub(super) fn enables_mill(&self, cash: i64, clicks: i64) -> bool {
        use trace7_rules::cards::Condition;
        self.level == ARCHITECT
            && self.view.central_runs.is_empty()
            && self.hand.iter().filter_map(|p| p.id).any(|id| {
                id.card().kind == Kind::Resource
                    && cash >= i64::from(id.card().cost.unwrap_or_default())
                    && definition(id).is_some_and(|d| {
                        Self::tagged_mill(d)
                            && self
                                .mill_install_at(id, d, clicks)
                                .is_some_and(|score| score > 0)
                            && d.first_unmet(false, |c| !matches!(c, Condition::AnyCentral(_)))
                                .is_some()
                    })
            })
            && !self.mill_installed()
    }

    /// Both players draw, even if the Runner's draw is capped. Drawing
    /// past R&D wins now. Emptying it threatens the next mandatory draw.
    pub(crate) fn shared_draw(&self, d: &Definition) -> Option<i64> {
        let [Effect::DrawTogether(n)] = d.play else {
            return None;
        };
        if self.level != ARCHITECT {
            return None;
        }
        let n = i64::from(*n);
        let deck = self.view.corp.deck;
        let r = &self.view.runner;
        let draw = n.min(r.deck).min(r.draw_limit.map_or(n, |cap| cap as i64));
        Some(if deck < n {
            500
        } else if deck == n && !self.visible_recycler() {
            460
        } else if self.mill_installed() && r.tagged()
            || draw >= 3 && self.hand.len() as i64 <= r.limit
        {
            // The first-action window closes with even a basic draw.
            // Three fresh cards replace the event and two basic clicks.
            153
        } else {
            0
        })
    }

    pub(super) fn mill_action(&self, a: &Offer) -> Option<i64> {
        let ability = a.direct_ability()?;
        if self.level != ARCHITECT
            || !matches!(ability.effects(), [Effect::TrashTopRd])
            || ability.cost.clicks() != Some(1)
        {
            return None;
        }
        let deck = self.view.corp.deck;
        if deck <= 0 {
            return Some(-1);
        }
        let grip = self.hand.len() as i64;
        if !self.reaches_mandatory_draw(grip, self.clicks - 1)
            && self.reaches_mandatory_draw(grip, self.clicks)
        {
            return Some(0);
        }
        if Self::tagged_activation(ability) {
            if self.reaches_mandatory_draw(grip, self.clicks - deck) && !self.visible_recycler() {
                return Some(460);
            }
            let tags = self.view.runner.tags;
            if !self.fatal_tag_swap(tags)
                && self.tag_damage_at(tags, true) <= self.hand.len() as i64
            {
                return Some(124);
            }
            return Some(0);
        }
        Some(if deck == 1 && !self.visible_recycler() {
            400
        } else {
            61
        })
    }
}
