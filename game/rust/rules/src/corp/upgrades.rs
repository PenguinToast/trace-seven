//! Continuously applied effects from active cards in the target server.
use super::*;
use cards::Modifier;

pub(super) enum Placement {
    Effect,
    Paid(crate::EventRef),
    Moved(crate::Source),
}

fn breaker_tax(resolved: i16, modifiers: impl Iterator<Item = Modifier>) -> i16 {
    resolved.saturating_add(
        modifiers
            .filter_map(|m| match m {
                Modifier::BreakFeeHere(n) => Some(n),
                _ => None,
            })
            .sum(),
    )
}

impl crate::observation::Observation {
    /// The attacked server can differ from the physical location of forced
    /// ice. A separate run inherits neither that server nor resolved taxes.
    pub fn projected_breaker_tax(&self, ice: &crate::observation::Card, current: bool) -> i16 {
        let live = self.run.as_ref().filter(|_| current);
        let room = self.servers.iter().find(|s| {
            live.map_or_else(
                || s.ice.iter().any(|p| p.uid == ice.uid),
                |r| r.server == s.id,
            )
        });
        breaker_tax(
            live.map_or(0, |r| r.breaker_tax),
            room.into_iter()
                .flat_map(|s| s.rezzed_non_ice())
                .filter_map(|p| p.rezzed_text())
                .flat_map(|d| d.modifiers.iter().copied()),
        )
    }
}

impl Game {
    /// Virtual counters affect printed ice text, never removal costs or
    /// eligibility to move a physical counter.
    pub fn advancement(&self, p: &Piece) -> i16 {
        if p.id.card().kind != Kind::Ice {
            return p.advancement;
        }
        self.local_modifiers(p, crate::Server::protects)
            .fold(p.advancement, |v, m| match m {
                Modifier::VirtualIceAdvancement(n) => v.saturating_add(n),
                _ => v,
            })
    }

    pub(crate) fn run_modifiers(&self) -> impl Iterator<Item = Modifier> {
        self.active_run()
            .and_then(|r| self.server(&r.server))
            .into_iter()
            .flat_map(crate::Server::non_ice)
            .filter(|p| p.rezzed && !self.suppressed(p.uid))
            .filter_map(|p| definition(p.id))
            .flat_map(|d| d.modifiers.iter().copied())
    }

    pub fn run_breaker_tax(&self) -> i16 {
        breaker_tax(
            self.run.as_ref().map_or(0, |r| r.run_effects().breaker_tax),
            self.run_modifiers(),
        )
    }

    pub(crate) fn spend_advancement(&mut self, uid: Uid, count: u8) -> Result<()> {
        self.remove_advancements(uid, i16::from(count))
    }

    pub(crate) fn remove_advancements(&mut self, uid: Uid, count: i16) -> Result<()> {
        let p = self.piece_mut(uid).ok_or("Missing advancement source")?;
        p.spend_advancement(count)?;
        let card = crate::Source::from(&*p);
        let remaining = p.advancement;
        self.record_counter(card, crate::CounterKind::Advancement, -count, remaining);
        Ok(())
    }

    /// A placement can come from a basic action, a paid ability, or an
    /// effect moving counters. Only a basic advance fires Advanced.
    pub(crate) fn place_advancement(&mut self, uid: Uid, amount: i16) -> Result<()> {
        self.place_from(uid, amount, Placement::Effect)
    }

    /// Paying a card to place counters does not perform the basic advance
    /// action. Preserve both the price and the amount actually placed.
    pub(crate) fn pay_for_placement(&mut self, uid: Uid, price: i16, amount: i16) -> Result<()> {
        self.after_corp_payment(price, crate::PaymentReason::Cost, |g| {
            g.place_advancement(uid, amount)
        })
    }

    pub(crate) fn move_advancement(&mut self, from: Uid, to: Uid, amount: i16) -> Result<()> {
        if amount == 0 {
            return Ok(());
        }
        if from != to {
            self.piece(to)
                .ok_or("Missing advancement target")?
                .advancement
                .checked_add(amount)
                .ok_or("Advancement limit")?;
        }
        let donor = self.piece_mut(from).ok_or("Missing advancement source")?;
        donor.spend_advancement(amount)?;
        let card = crate::Source::from(&*donor);
        self.place_from(to, amount, Placement::Moved(card))
    }

    /// Freeze the physical placement separately from the invocation.
    /// Even a facedown installed source has a public slot. A hand, deck,
    /// rotated handle or missing copy must never acquire one later.
    fn placement_purpose(&self) -> Option<crate::CounterPurpose> {
        self.activity.as_ref()?;
        let origin = self.queue.origin()?;
        let source = origin.cause.source()?;
        let same = |piece: &crate::Piece| crate::Source::from(piece) == source;
        let public = self.public_piece(source.uid).is_some_and(same)
            || matches!(origin.cause, crate::Cause::Play(_))
                && self
                    .player(source.print.card().side)
                    .resolving
                    .iter()
                    .any(same);
        if public {
            return Some(crate::CounterPurpose::Placement { public: true });
        }
        self.installed()
            .any(same)
            .then_some(crate::CounterPurpose::Placement {
                public: matches!(origin.cause, crate::Cause::Access { public: true, .. }),
            })
    }

    pub(super) fn place_from(&mut self, uid: Uid, amount: i16, source: Placement) -> Result<()> {
        let p = self.piece_mut(uid).ok_or("Missing advancement target")?;
        p.advancement = p
            .advancement
            .checked_add(amount)
            .ok_or("Advancement limit")?;
        let is_ice = p.id.card().kind == Kind::Ice;
        let card = crate::Source::from(&*p);
        let remaining = p.advancement;
        let entry = match source {
            Placement::Moved(_) if self.activity.is_none() => None,
            Placement::Moved(from) => self.record_occurrence(crate::Occurrence::AdvancementMoved {
                from,
                to: card,
                amount,
                remaining,
                from_public: Some(self.public_piece(from.uid).is_some()),
                to_public: Some(self.public_piece(card.uid).is_some()),
            }),
            Placement::Paid(payment) => self.record_child(
                Some(payment),
                crate::Occurrence::Counter {
                    card,
                    kind: crate::CounterKind::Advancement,
                    delta: amount,
                    remaining,
                    purpose: Some(crate::CounterPurpose::Advance),
                },
            ),
            Placement::Effect => self.record_counter_for(
                card,
                crate::CounterKind::Advancement,
                amount,
                remaining,
                self.placement_purpose(),
            ),
        };
        if matches!(source, Placement::Paid(_)) {
            self.settle_payment(crate::PaymentReason::Advance(card), entry);
        }
        if !matches!(source, Placement::Effect) {
            self.resolved_by(entry);
        }
        if amount <= 0 || is_ice {
            return Ok(());
        }
        let Some(site) = self.servers.iter().find(|s| s.in_root(uid)) else {
            return Ok(());
        };
        if self.this_turn.advanced_roots.contains(&site.id) {
            return Ok(());
        }
        // Remember even an unpaid first placement so a grid rezzed
        // later in the turn does not pay on a second placement.
        let rewards: Vec<_> = site
            .non_ice()
            .filter(|p| p.rezzed && !self.suppressed(p.uid))
            .filter_map(|p| {
                definition(p.id)?.modifiers.iter().find_map(|m| match m {
                    Modifier::FirstRootAdvanceIncome(n) => Some((p.uid, *n)),
                    _ => None,
                })
            })
            .collect();
        self.this_turn.advanced_roots.push(site.id.clone());
        for (source, amount) in rewards {
            self.during_event(entry, |g| g.income_from(source, amount))?;
        }
        Ok(())
    }

    pub(crate) fn corp_has_type(&self, card: &Piece, kind: &str) -> bool {
        if card.id.card().kind == Kind::Identity {
            return card.identity_has_subtype(kind);
        }
        if card.id.card().kind == Kind::Ice {
            return self.ice_has_type(card, kind);
        }
        card.id.card().has_subtype(kind)
            || self.operations_on(card.uid).any(|source| {
                definition(source.id).is_some_and(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(*m, Modifier::HostSubtype(subtype) if subtype == kind))
                })
            })
            || (card.id.card().kind == Kind::Asset
                && self.agenda_modifiers().any(|(p, m)| {
                    matches!(m, Modifier::AssetSubtype(s) if s == kind) && !self.suppressed(p.uid)
                }))
    }

    /// Physical card identity is important here. A second copy in HQ, or
    /// in a different root, cannot benefit from a server-local effect.
    pub fn local_modifiers(
        &self,
        target: &Piece,
        applies: fn(&crate::Server, crate::Uid) -> bool,
    ) -> impl Iterator<Item = Modifier> {
        self.local_modifier_sources(target, applies).map(|(_, m)| m)
    }
    pub(super) fn local_modifier_sources(
        &self,
        target: &Piece,
        applies: fn(&crate::Server, crate::Uid) -> bool,
    ) -> impl Iterator<Item = (&Piece, Modifier)> {
        self.servers
            .iter()
            .find(|site| applies(site, target.uid))
            .into_iter()
            .flat_map(crate::Server::non_ice)
            .filter(|p| p.rezzed && !self.suppressed(p.uid))
            .flat_map(|p| {
                definition(p.id)
                    .into_iter()
                    .flat_map(|d| d.modifiers)
                    .map(move |m| (p, *m))
            })
    }

    /// A discount for each card in the root also applies to hosted ice.
    /// Discounts for protecting ice are a separate location requirement.
    pub(super) fn root_rez_discounts(&self, p: &Piece) -> impl Iterator<Item = (&Piece, i16)> {
        let points = self.corp.points.max(self.runner.points);
        self.local_modifier_sources(p, crate::Server::in_root)
            .filter_map(move |(source, m)| match m {
                Modifier::RootRezDiscountHere(n) => Some((source, n)),
                Modifier::RootRezDiscountAtThreat { minimum, amount } if points >= minimum => {
                    Some((source, amount))
                }
                _ => None,
            })
    }

    pub fn root_rez_cost(&self, p: &Piece) -> Option<i16> {
        self.root_rez_cost_with(p, |_, _| {}).map(|n| n.max(0))
    }

    pub(super) fn root_rez_cost_with(
        &self,
        p: &Piece,
        mut contribute: impl FnMut(Option<Uid>, i16),
    ) -> Option<i16> {
        let mut price = p.id.card().cost?;
        if let Some(host) = p.host.and_then(|uid| self.piece(uid))
            && host.rezzed
            && !self.suppressed(host.uid)
            && let Some(def) = crate::definition(host.id)
        {
            for modifier in def.modifiers {
                if let Modifier::HostAssets { discount, .. } = *modifier {
                    contribute(Some(host.uid), -discount);
                    price -= discount;
                }
            }
        }
        if (self.this_turn.scored || self.this_turn.stole)
            && let Some(rule) = crate::definition(p.id)
        {
            for modifier in rule.modifiers {
                if let Modifier::RezDiscountAfterAgenda(amount) = *modifier {
                    contribute(Some(p.uid), -amount);
                    price -= amount;
                }
            }
        }
        for (source, amount) in self.root_rez_discounts(p) {
            contribute(Some(source.uid), -amount);
            price -= amount;
        }
        Some(price)
    }
}
