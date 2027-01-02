//! Reserve the server and the incoming card until all mandatory and
//! voluntary replacements have been chosen. An installation caused by
//! a subroutine returns to its firing sequence instead of spending a click.
use super::*;
use crate::play::HandQuote;
use std::borrow::Cow;
use trace7_cards::{orders::InstallSite, selection::Site};

#[cfg(test)]
mod tests;

/// A new placement must meet the restriction now. An existing installation
/// is evidence that it could have met the restriction at entry, even after
/// the host derezzes or a subtype donor disappears (CR 1.13, 8.8).
pub(crate) enum HostChild<'a> {
    Entering(&'a Game, &'a Piece),
    Attached(PrintId),
    /// An unknown back. Only the kind is being tested, so a subtype
    /// requirement may still be satisfied by some compatible title.
    Possible(Kind),
}

impl HostChild<'_> {
    fn has_type(&self, required: &str) -> bool {
        match self {
            Self::Possible(_) => true,
            Self::Entering(g, p) if p.rezzed => g.ice_has_type(p, required),
            Self::Entering(_, p) => p.id.card().has_subtype(required),
            Self::Attached(id) => {
                id.card().has_subtype(required)
                    || definition(*id)
                        .is_some_and(|d| d.modifiers.contains(&cards::Modifier::MirrorIceSubtypes))
            }
        }
    }

    pub(crate) fn fits(&self, rule: &cards::Definition, occupied: impl Fn() -> usize) -> bool {
        let (kind, face) = match self {
            Self::Entering(_, p) => (p.id.card().kind, Some(p.id.card())),
            Self::Attached(id) => (id.card().kind, Some(id.card())),
            Self::Possible(kind) => (*kind, None),
        };
        rule.modifiers.iter().any(|m| match *m {
            cards::Modifier::HostIceSubtype(required) => {
                kind == Kind::Ice && self.has_type(required)
            }
            cards::Modifier::HostAssets {
                limit,
                allow_agendas,
                allow_restricted,
                ..
            } => {
                let allowed = match kind {
                    Kind::Agenda => allow_agendas,
                    Kind::Asset => {
                        allow_restricted
                            || face.is_none_or(|face| {
                                !(face.has_subtype("ambush") || face.has_subtype("executive"))
                            })
                    }
                    _ => false,
                };
                allowed && occupied() < usize::from(limit)
            }
            _ => false,
        })
    }
}

/// These instructions name a server relative to an installation. The
/// reference belongs to the instruction, never to the next occupant of a
/// slot. A card-dependent follow-up such as a free rez remains separate.
pub(crate) fn site_reference(effect: &mut Effect) -> Option<&mut InstallSite> {
    use cards::{CorpEffect as C, Orders, Origin, Selection};
    match effect {
        Effect::Corp(
            C::BuildRemote {
                previous: Some(site),
                ..
            }
            | C::Orders(Orders::InstallSeveral {
                origin: Origin::HandTogether(Some(site)),
                ..
            })
            | C::InstallAtSubject(site)
            | C::SelectCards(Selection::InstallInOtherRemote(site)),
        ) => Some(site),
        _ => None,
    }
}

/// Bind only the placement that this continuation is awaiting. A new
/// remote has its real ID now, before a reaction can replace its first card.
pub(crate) fn bind_site(effect: &mut Effect, uid: Uid, server: &str) -> Result<bool> {
    let Some(reference) = site_reference(effect) else {
        return Ok(false);
    };
    if *reference != InstallSite::Incoming(uid) {
        return Ok(false);
    }
    let site = Site::from_id(server).ok_or("Missing installed server")?;
    *reference = InstallSite::Bound { site };
    Ok(true)
}

/// Installing *in* or *protecting* a server cannot attach the incoming
/// card to a host, even to one installed in that server.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destinations {
    Any,
    Servers,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Disclosure {
    #[default]
    Printed,
    Revealed,
    Faceup,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Replacement {
    pub uid: Uid,
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<Uid>,
    pub selected: Vec<Uid>,
    pub mandatory: usize,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    disclosure: Disclosure,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    created_remote: bool,
    price: i16,
    /// Mandatory charges survive replacement, including discounted installs.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    minimum: i16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allowance: Option<i16>,
    inward: Option<usize>,
    resume: Phase,
    side: Side,
}

pub(crate) struct IcePrice {
    pub(crate) full: i16,
    positions: i16,
    outer: i16,
    minimum: i16,
    count: i16,
}

/// A discount can cover installation and rez. Each step has its own
/// eligible credits. The suggested split must fund the installation.
#[derive(Clone, Copy)]
pub struct InstallDiscount {
    pub total: i16,
    pub full: i16,
    pub minimum: i16,
    pub preferred: i16,
}

impl InstallDiscount {
    pub(crate) fn choices(self) -> impl Iterator<Item = i16> {
        std::iter::once(self.preferred)
            .chain((self.minimum..=self.total).filter(move |&n| n != self.preferred))
    }
}

impl IcePrice {
    fn after(&self, removed: usize) -> i16 {
        let waiver = if removed as i16 == self.count {
            self.outer
        } else {
            0
        };
        (self.full - waiver - (removed as i16).min(self.positions)).max(self.minimum)
    }

    pub(crate) fn minimum_removals(&self, available: i16) -> i16 {
        let shortage = (self.full - available).max(0);
        if shortage > self.positions && self.after(self.count as usize) <= available {
            self.count
        } else {
            shortage
        }
    }

    pub(crate) fn costs(&self) -> impl Iterator<Item = i16> {
        (0..=self.count as usize).map(|removed| self.after(removed))
    }

    // The signed placement and older browsers carry the exceptional price
    // of removing every layer alongside the full price.
    pub(crate) fn empty_price(&self) -> Option<i16> {
        let empty = self.after(self.count as usize);
        (self.full > 0 && empty != (self.full - self.count).max(0)).then_some(empty)
    }
}

fn exclusive(kind: Kind) -> bool {
    matches!(kind, Kind::Asset | Kind::Agenda)
}

pub(crate) fn fits(p: &Piece, site: &str) -> bool {
    let kind = p.id.card().kind;
    matches!(kind, Kind::Asset | Kind::Agenda | Kind::Ice | Kind::Upgrade)
        && !definition(p.id).is_some_and(|d| {
            (site != "hq" && d.modifiers.contains(&cards::Modifier::HqOnly))
                || (site != "rd" && d.modifiers.contains(&cards::Modifier::RdOnly))
                || (!matches!(site, "hq" | "rd")
                    && d.modifiers.contains(&cards::Modifier::HqOrRdOnly))
        })
        && (run::central(site)
            || !definition(p.id)
                .is_some_and(|d| d.modifiers.contains(&cards::Modifier::CentralOnly)))
        && (!run::central(site)
            || !(exclusive(kind)
                || definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::RemoteOnly))))
}

impl crate::Server {
    /// A relocation has no optional trash step. Check the location after
    /// the outgoing card leaves, ignoring the mover at its previous slot.
    pub(crate) fn accepts(&self, incoming: &Piece, outgoing: Option<crate::state::Slot>) -> bool {
        let ice = outgoing.is_some_and(crate::state::Slot::protecting);
        ice == (incoming.id.card().kind == Kind::Ice)
            && fits(incoming, &self.id)
            && (ice
                || self.root_slots().all(|p| {
                    p.uid == incoming.uid
                        || outgoing.is_some_and(|slot| p.uid == self.at(slot).uid)
                        || !Replacement::required(incoming.id.card(), p.id.card())
                }))
    }
}

impl Replacement {
    pub fn required(incoming: &Card, current: &Card) -> bool {
        (exclusive(incoming.kind) && exclusive(current.kind))
            || (incoming.has_subtype("region") && current.has_subtype("region"))
    }

    fn protectors<'a>(&self, g: &'a Game) -> Result<&'a [Piece]> {
        Ok(&g.server(&self.server).ok_or("Missing reserved server")?.ice)
    }

    /// A bulk choice is made against the original set of offers. Mandatory
    /// replacements are already reserved. Keep voluntary removals in order.
    pub(crate) fn place_reviewed(mut self, g: &mut Game, order: Vec<Uid>) -> Result<()> {
        let mut offered = self
            .alternatives(g)?
            .map(|p| p.uid)
            .collect::<std::collections::HashSet<_>>();
        for uid in order {
            if self.selected[..self.mandatory].contains(&uid) {
                continue;
            }
            if !offered.remove(&uid) {
                return Err(crate::install_plan::INVALID);
            }
            self.selected.push(uid);
        }
        self.place(g)
    }

    fn undiscounted(&self) -> i16 {
        (self.price - self.selected.len() as i16).max(self.minimum)
    }

    fn discount(&self, g: &Game) -> Option<InstallDiscount> {
        let total = self.allowance?;
        let full = self.undiscounted();
        let available = self.funds(g);
        let remaining = self.cost();
        if remaining > available {
            return None;
        }
        // Spend install-only credits first if that leaves a useful rez
        // discount. Mandatory additional costs cannot consume the allowance.
        let hosted = available - g.corp.credits;
        let rez = g.piece(self.uid)?.id.card().cost.unwrap_or_default();
        let reducible = full - remaining;
        let preferred = total
            .min(reducible)
            .min((full - hosted).max(total - rez).max(0));
        let minimum = (full - available).max(0);
        (minimum..=total)
            .contains(&preferred)
            .then_some(InstallDiscount {
                total,
                full,
                preferred,
                minimum,
            })
    }

    pub fn cost(&self) -> i16 {
        self.cost_with_allowance(self.allowance.unwrap_or_default())
    }

    pub(crate) fn cost_with_allowance(&self, allowance: i16) -> i16 {
        (self.undiscounted() - allowance).max(self.minimum)
    }

    fn alternatives<'a>(&'a self, g: &'a Game) -> Result<impl Iterator<Item = &'a Piece>> {
        let incoming = g.piece(self.uid).ok_or("Unknown install")?.id;
        let row = g
            .installation_row(self.uid, &self.server)
            .ok_or("Missing reserved installation")?;
        Ok(g.corp_replacements(
            incoming,
            &self.server,
            row.filter(|_| self.host.is_none()),
            &self.selected,
            self.cost(),
        ))
    }

    fn choose(self, g: &mut Game) -> Result<()> {
        if self.alternatives(g)?.next().is_none() {
            return self.place(g);
        }
        g.phase = Phase::Replace;
        g.side = Corp;
        g.replacement = Some(Box::new(self));
        Ok(())
    }

    fn place(mut self, g: &mut Game) -> Result<()> {
        // Resolve the chosen batch before quoting any discount or payment.
        // Removed sources cannot fund the incoming card.
        let price = if self.inward.is_none()
            && !self.selected.is_empty()
            && g.piece(self.uid)
                .is_some_and(|p| p.id.card().kind == Kind::Ice)
        {
            let quote = g.ice_price(&self.server, self.price, self.protectors(g)?.len());
            quote.after(self.selected.len())
        } else {
            self.undiscounted()
        };
        if let Some(caller) = self.clear_replacements(g, price)? {
            // A replacement can itself be a choice. The incoming copy
            // stays in its source zone until the trash reactions finish.
            // Resume above the original granting effect and below every
            // reaction earned by this batch, with the same committed cost.
            if g.phase == Phase::Replace {
                g.phase = self.resume;
                g.side = self.side;
            }
            caller.defer(g, crate::effects::Task::FundCorpInstall(Box::new(self)));
            return Ok(());
        }
        self.fund(g)
    }

    pub(crate) fn fund(mut self, g: &mut Game) -> Result<()> {
        if self.allowance.is_some() {
            let split = self.discount(g).ok_or("Unfunded installation")?;
            if !g.automation().funding(Corp, false) {
                let target = self.uid;
                g.replacement = Some(Box::new(self));
                return g.ask(
                    Corp,
                    Corp,
                    target,
                    Effect::Corp(cards::CorpEffect::Orders(cards::Orders::DivideDiscount {
                        total: split.total,
                        full: split.full,
                    })),
                );
            }
            self.allocate(g, split, split.preferred)?;
        }
        self.commit(g)
    }

    fn allocate(&mut self, g: &mut Game, split: InstallDiscount, amount: i16) -> Result<()> {
        if !(split.minimum..=split.total).contains(&amount) {
            return Err("Invalid install allocation");
        }
        self.allowance = None;
        self.price = (self.price - amount).max(self.minimum);
        // The installed card is the target, not the owner of this
        // continuation. The original allowance also pays for its rez.
        g.queue.push(crate::effects::Task::Apply {
            sibling: None,
            owner: Corp,
            source: self.uid,
            subject: None,
            event: None,
            effect: Effect::Corp(cards::CorpEffect::Orders(cards::Orders::DiscountedRez(
                split.total - amount,
            ))),
        });
        Ok(())
    }

    fn commit(self, g: &mut Game) -> Result<()> {
        let cost = self.cost();
        crate::pay::corp::Bill::Install(self).pay(g, cost)
    }

    /// Return the caller only when this batch has work left. Without
    /// a batch there is no replacement step. A granting instruction may
    /// already have an open choice of its own.
    fn clear_replacements(
        &mut self,
        g: &mut Game,
        price: i16,
    ) -> Result<Option<crate::resolution::Boundary>> {
        if self.selected.is_empty() {
            return Ok(None);
        }
        if let Some(i) = self.inward {
            let before = self
                .protectors(g)?
                .get(..i)
                .ok_or("Invalid inward position")?;
            self.inward = Some(
                before
                    .iter()
                    .filter(|p| !self.selected.contains(&p.uid))
                    .count(),
            );
        }
        // The install rule owns replacements, including when an operation
        // or ice granted the installation. Retain that grant for the install.
        self.price = price;
        self.mandatory = 0;
        let caller = g.boundary();
        g.trash_replacements(std::mem::take(&mut self.selected))?;
        Ok((!caller.settled(g)).then_some(caller))
    }

    pub(crate) fn complete(mut self, g: &mut Game) -> Result<()> {
        // A save made before replacement and payment were separate may
        // still carry an unexecuted batch on a committed payment.
        if let Some(caller) = self.clear_replacements(g, self.undiscounted())? {
            caller.defer(
                g,
                crate::effects::Task::PlacePaidCorpInstall(Box::new(self)),
            );
            return Ok(());
        }
        let position = self.inward;
        let charge = self.cost();
        let base = if self.host.is_none()
            && g.piece(self.uid)
                .is_some_and(|p| p.id.card().kind == Kind::Ice)
            && !g.free_ice_install()
        {
            self.protectors(g)?.len() as i16
        } else {
            0
        };
        // An uninstalled card staged for installation is outside the
        // ordinary piles, even when stored among resolving operations.
        let from = match g.location_before_move(self.uid) {
            crate::Location::Resolving => crate::Location::Other,
            location => location,
        };
        let from_hq = from == crate::Location::Hand;
        let known = from_hq && g.announce_known_install(self.uid);
        // Removing a reverse from play restores its front. A staged
        // install is entering play and must preserve the chosen print.
        let staged = g
            .corp
            .resolving
            .iter()
            .find(|p| p.uid == self.uid)
            .map(|p| p.id);
        let mut p = g.take(self.uid)?;
        let original = crate::Source::from(&p);
        if let Some(id) = staged {
            p.id = id;
        }
        g.begin_corp_installation(&mut p);
        p.host = self.host;
        p.faceup |= self.disclosure == Disclosure::Faceup;
        // Revealing during selection survives a replacement prompt without
        // making an unrezzed card faceup or active.
        if known || self.disclosure == Disclosure::Revealed {
            p.remember_installation();
        }
        let installed = crate::Source::from(&p);
        let site = g
            .server_mut(&self.server)
            .ok_or("Missing reserved server")?;
        if let Some(i) = position {
            site.ice.insert(i, p);
            if let Some(r) = &mut g.run {
                r.ice_inserted_at(&self.server, i);
            }
        } else {
            site.store_installation(p);
        }
        g.phase = self.resume;
        g.side = self.side;
        g.bind_install_followups(self.uid, &self.server)?;
        let receipt = g.record_install(installed, original, from, None);
        g.record_grant(receipt, base, charge);
        Placement {
            uid: self.uid,
            server: self.server,
            from_hq,
            created_remote: self.created_remote,
        }
        .finish(g, receipt, BreachEntry::New)?;
        if self.resume == Phase::Action {
            g.after_action()?;
        }
        Ok(())
    }
}

/// Normal installations and swaps publish the same event. A root installed
/// during a breach must be included or excluded before any installation
/// reaction can reveal or move it (CR 7.4.6a).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Placement {
    pub(crate) uid: Uid,
    pub(crate) server: String,
    pub(crate) from_hq: bool,
    pub(crate) created_remote: bool,
}

pub(crate) enum BreachEntry {
    New,
    ReplacingAccess,
}

impl Placement {
    /// A same-server or other-server reaction must remember the server
    /// before any of its siblings are ordered. Ordinary identity reactions
    /// keep their usual live instructions.
    fn identity_reaction(
        &self,
        g: &Game,
        event: Event,
    ) -> Result<crate::triggers::CorpInstruction> {
        use crate::triggers::CorpInstruction;
        let identity = &g.corp.identity;
        let mut effects = cards::effects_on(
            g.ability_print(identity),
            event,
            Some(self.uid),
            g.piece(self.uid).map(|p| p.id),
        );
        if let Some(mut effect) = effects.next()
            && effects.next().is_none()
            && bind_site(&mut effect, self.uid, &self.server)?
        {
            return Ok(CorpInstruction::bound(identity.uid, event, effect));
        }
        Ok(CorpInstruction::new(identity.uid, event))
    }

    pub(crate) fn finish(
        self,
        g: &mut Game,
        receipt: Option<crate::EventRef>,
        entry: BreachEntry,
    ) -> Result<()> {
        g.during_event(receipt, |g| {
            if g.run.as_ref().is_some_and(|r| r.breaching(&self.server))
                && g.server(&self.server).is_some_and(|s| s.in_root(self.uid))
            {
                let effect = Effect::Corp(cards::CorpEffect::SelectCards(match entry {
                    BreachEntry::New => cards::Selection::IncludeInBreach,
                    BreachEntry::ReplacingAccess => cards::Selection::IncludeReplacement,
                }));
                g.ask(Runner, Corp, self.uid, effect)?;
                g.queue
                    .push(crate::effects::Task::CorpInstallReactions(self));
                return Ok(());
            }
            self.react(g)
        })
    }

    /// Creating a server and installing its first card are one installation
    /// occurrence. Collect observers after placement, before resolving any
    /// of them, so the same copy and event parent survive an interruption.
    fn installation_window(&self, g: &mut Game) -> Result<()> {
        use crate::triggers::CorpInstruction;
        use Event::*;
        let subject = Some(self.uid);
        let ice = g
            .piece(self.uid)
            .is_some_and(|p| p.id.card().kind == Kind::Ice);
        // A hosted installation enters the root through its host. Ice is
        // still ice there, but only the protecting row fires IceInstalledHere.
        let site = g
            .server(&self.server)
            .ok_or("Missing installation server")?;
        let root = site.in_root(self.uid);
        let remote = !run::central(&self.server);
        let first_root = root && g.this_turn.installed_roots.is_empty();
        let first = !g.corp_installed_this_turn();
        let local = if site.protects(self.uid) {
            Some(IceInstalledHere)
        } else if root && !g.this_turn.installed_roots.contains(&self.server) {
            g.this_turn.installed_roots.push(self.server.clone());
            Some(FirstRootInstallHere)
        } else {
            None
        };
        g.this_turn.installed_ice |= ice;

        let mut corp = Vec::new();
        if first && g.matches_subject(&g.corp.identity, FirstCorpInstall, subject) {
            corp.push(self.identity_reaction(g, FirstCorpInstall)?);
        }
        for event in [
            self.created_remote.then_some(FirstNewRemote),
            remote.then_some(FirstRemoteInstall),
        ]
        .into_iter()
        .flatten()
        {
            if g.claim_identity_occurrence(Corp, event, subject).is_some() {
                corp.push(self.identity_reaction(g, event)?);
            }
        }
        for event in [
            Some(CorpInstalled),
            self.created_remote.then_some(RemoteCreated),
            (remote && root).then_some(RemoteRootInstalled),
            ice.then_some(IceInstalled),
        ]
        .into_iter()
        .flatten()
        {
            corp.extend(
                g.rezzed_root_observers(event)
                    .map(|p| CorpInstruction::new(p.uid, event)),
            );
        }
        if let Some(event) = local
            && let Some(site) = g.server(&self.server)
        {
            corp.extend(
                site.non_ice()
                    .filter(|p| p.rezzed && g.matches_subject(p, event, subject))
                    .map(|p| CorpInstruction::new(p.uid, event)),
            );
        }

        let mut observers = Vec::new();
        for card in runner::active(g) {
            for event in [
                first_root.then_some(FirstRootInstall),
                first.then_some(FirstCorpInstall),
                self.created_remote.then_some(RemoteCreated),
            ]
            .into_iter()
            .flatten()
            {
                observers.extend(runner::Trigger::new(g, card, event, subject));
            }
        }
        g.queue_reaction_window(CorpInstalled, subject, corp, observers)
    }

    pub(crate) fn react(self, g: &mut Game) -> Result<()> {
        self.installation_window(g)?;
        if self.from_hq {
            g.this_turn.installed_hq = true;
        } else {
            g.trigger(self.uid, Event::InstalledOutsideHq)?;
        }
        g.trigger(self.uid, Event::Installed)?;
        if let Some(p) = g.piece(self.uid)
            && !g.suppressed(g.corp.identity.uid)
            && definition(g.corp.identity.id).is_some_and(|d| {
                d.modifiers
                    .contains(&cards::Modifier::OfferFaceup(p.id.card().kind))
            })
        {
            g.effects(
                Corp,
                self.uid,
                &[Effect::Corp(cards::CorpEffect::SelectCards(
                    cards::Selection::OfferFaceup,
                ))],
            )?;
        }
        Ok(())
    }
}

impl Game {
    pub(crate) fn remote_limit(&self) -> Option<u8> {
        if self.suppressed(self.corp.identity.uid) {
            return None;
        }
        definition(self.corp.identity.id)?
            .modifiers
            .iter()
            .find_map(|m| match *m {
                cards::Modifier::RemoteLimit(n) => Some(n),
                _ => None,
            })
    }

    pub(crate) fn can_create_remote(&self) -> bool {
        self.remote_limit().is_none_or(|limit| {
            self.servers.iter().filter(|s| !run::central(&s.id)).count() < usize::from(limit)
        })
    }

    pub(crate) fn designated_install_tax(&self, site: &str) -> i16 {
        self.runner_state
            .designated
            .iter()
            .filter(|(_, s)| s == site)
            .filter_map(|(source, _)| self.rig.iter().find(|p| p.faceup && p.uid == *source))
            .flat_map(|p| definition(p.id).into_iter().flat_map(|d| d.modifiers))
            .filter_map(|m| match m {
                cards::Modifier::DesignatedInstallTax(n) => Some(*n),
                _ => None,
            })
            .sum()
    }

    /// Expire references to the previous installation before a swap can
    /// bind the incoming ice to the slot the Runner is approaching.
    pub(crate) fn begin_corp_installation(&mut self, p: &mut Piece) {
        self.rotate(p);
        p.installed = self.serial;
        p.rezzed = false;
        p.faceup = p.installs_faceup();
        p.runner_seen = false;
        if p.id.card().kind == Kind::Ice
            && let Some(run) = &mut self.run
        {
            run.installed_ice(p.uid);
        }
    }

    pub(crate) fn corp_installed_this_turn(&self) -> bool {
        self.this_turn.installed_hosted
            || self.this_turn.installed_ice
            || !self.this_turn.installed_roots.is_empty()
    }

    fn free_ice_install(&self) -> bool {
        !self.this_turn.installed_ice
            && self
                .agenda_modifiers()
                .any(|(_, m)| m == cards::Modifier::FirstIceInstallFree)
    }

    fn outer_ice_tax(&self) -> i16 {
        runner::bonuses(self)
            .filter_map(|m| match m {
                cards::Modifier::OuterIceTax(n) => Some(n),
                _ => None,
            })
            .sum()
    }

    /// The same host restrictions apply when exchanging an installed piece
    /// of ice. An unrezzed installation uses only its printed subtypes.
    pub(crate) fn accepts_install(&self, host: &Piece, incoming: &Piece) -> bool {
        self.accepts_on_host(host, incoming, None)
    }

    /// A swap installs into the slot vacated by the outgoing child. Every
    /// other child still counts against the live host's capacity.
    pub(crate) fn accepts_on_host(
        &self,
        host: &Piece,
        incoming: &Piece,
        outgoing: Option<Uid>,
    ) -> bool {
        self.rezzed_text(host).is_some_and(|rule| {
            HostChild::Entering(self, incoming).fits(rule, || {
                self.corp_targets()
                    .filter(|p| p.host == Some(host.uid) && Some(p.uid) != outgoing)
                    .count()
            })
        })
    }

    /// A puzzle or proposal describes an existing installation. The
    /// host may have become inactive since the card was installed.
    pub(crate) fn existing_host(&self, host: &Piece, child: &Piece) -> bool {
        definition(host.id).is_some_and(|rule| {
            HostChild::Attached(child.id).fits(rule, || {
                self.corp_targets()
                    .filter(|p| p.host == Some(host.uid) && p.uid != child.uid)
                    .count()
            })
        })
    }

    /// A host has a public, rotating handle. The parent remains in its own
    /// server and never competes with its children for the normal root slot.
    pub fn install_host(&self, key: &str) -> Option<(&Piece, &str)> {
        let handle = key.strip_prefix("host/")?;
        self.servers.iter().find_map(|s| {
            s.non_ice()
                .find(|p| p.rezzed && self.handle(p) == handle)
                .map(|p| (p, s.id.as_str()))
        })
    }

    /// Quote the full price before any voluntary replacement. Keep server
    /// names borrowed until a player-facing action needs an owned handle.
    pub fn install_destinations<'a>(
        &'a self,
        p: &'a Piece,
    ) -> impl Iterator<Item = (Cow<'a, str>, i16)> + 'a {
        self.install_locations(p, Destinations::Any)
    }

    pub(crate) fn install_locations<'a>(
        &'a self,
        p: &'a Piece,
        destinations: Destinations,
    ) -> impl Iterator<Item = (Cow<'a, str>, i16)> + 'a {
        let blocked = self
            .run
            .as_ref()
            .is_some_and(|r| r.run_effects().no_install)
            || (self.this_turn.installed_ice
                && p.id.card().kind == Kind::Ice
                && self
                    .current_modifiers()
                    .any(|m| m == cards::Modifier::NoFurtherIceInstalls));
        let ice = p.id.card().kind == Kind::Ice;
        let paid_ice = ice && !self.free_ice_install();
        let tax = if paid_ice { self.outer_ice_tax() } else { 0 };
        let sites = self
            .servers
            .iter()
            .filter(move |site| !blocked && fits(p, &site.id))
            .map(move |site| {
                let position = if paid_ice { site.ice.len() as i16 } else { 0 };
                let cost = if site.ice.is_empty() {
                    0
                } else {
                    position + tax
                };
                (
                    Cow::Borrowed(site.id.as_str()),
                    cost + self.designated_install_tax(&site.id),
                )
            });
        let local = destinations == Destinations::Any
            && !blocked
            && (ice || exclusive(p.id.card().kind))
            && !definition(p.id).is_some_and(|d| {
                d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        cards::Modifier::HqOnly
                            | cards::Modifier::RdOnly
                            | cards::Modifier::HqOrRdOnly
                            | cards::Modifier::CentralOnly
                            | cards::Modifier::RemoteOnly
                    )
                })
            });
        let hosts = local
            .then_some(&self.servers)
            .into_iter()
            .flatten()
            .flat_map(crate::Server::non_ice)
            .filter(move |host| self.accepts_install(host, p))
            .map(move |host| (Cow::Owned(format!("host/{}", self.handle(host))), 0));
        sites.chain(hosts).chain(
            (!blocked && fits(p, "new") && self.can_create_remote())
                .then_some((Cow::Borrowed("new"), 0)),
        )
    }

    /// A single free destination can still require a replacement choice.
    pub(crate) fn uncontested_destination(&self, uid: Uid, server: &str) -> bool {
        if server == "new" || self.install_host(server).is_some() {
            return true;
        }
        let (Some(site), Some(card)) = (self.server(server), self.piece(uid)) else {
            return false;
        };
        if card.id.card().kind == Kind::Ice {
            site.ice.iter().all(|p| self.immune_to_trash(p))
        } else {
            site.root_slots().next().is_none()
        }
    }

    /// Position is paid only for surviving ice. The last removal can
    /// eliminate the outer tax too, but never a separate server charge.
    pub(crate) fn ice_price(&self, server: &str, full: i16, count: usize) -> IcePrice {
        let positions = if self.free_ice_install() {
            0
        } else {
            count as i16
        };
        let minimum = full.min(self.designated_install_tax(server));
        let outer = if count > 0 && full > positions && positions > 0 {
            self.outer_ice_tax()
        } else {
            0
        };
        IcePrice {
            full,
            positions,
            outer,
            minimum,
            count: count as i16,
        }
    }

    /// Apply the same position, outer-layer and server charges to a bulk
    /// replacement quote as to a one-at-a-time selection.
    pub fn ice_price_after(&self, server: &str, full: i16, removed: usize) -> Option<i16> {
        let count = self.server(server)?.ice.len();
        (removed <= count).then(|| self.ice_price(server, full, count).after(removed))
    }

    // Only removable ice can be trashed to reduce the install fee. Callers
    // apply discounts first, including effects which waive the whole fee.
    pub(crate) fn affordable_site(&self, card: PrintId, id: &str, fee: i16) -> bool {
        self.site_quote(card, id, fee).blocker.is_none()
    }

    pub(crate) fn site_quote(&self, card: PrintId, id: &str, fee: i16) -> HandQuote {
        if fee <= self.corp.credits {
            return HandQuote::fixed(fee, fee, self.corp.credits);
        }
        let Some(site) = self.server(id) else {
            return HandQuote::fixed(fee, fee, self.installation_funds(card, id));
        };
        if card.card().kind != Kind::Ice {
            let conflicts = site
                .root_slots()
                .filter(|p| Replacement::required(card.card(), p.id.card()))
                .map(|p| p.uid)
                .collect::<Vec<_>>();
            return HandQuote::fixed(fee, fee, self.install_funds_after(card, id, &conflicts));
        }
        let available = self.installation_funds(card, id);
        if fee <= available {
            return HandQuote::fixed(fee, fee, available);
        }
        let removable = site.ice.iter().filter(|p| !self.immune_to_trash(p)).count();
        let minimum = self.ice_price(id, fee, site.ice.len()).after(removable);
        HandQuote::fixed(fee, minimum, available)
    }

    pub(crate) fn install_options(&self, p: &Piece, out: &mut Vec<Action>) {
        out.extend(
            self.install_destinations(p)
                .filter(|(id, cost)| self.affordable_site(p.id, id, *cost))
                .map(|(server, cost)| Action::Install {
                    uid: p.uid,
                    server: Some(server.into_owned()),
                    cost,
                }),
        );
    }

    pub(crate) fn install_inward(&mut self, uid: Uid, server: &str, index: usize) -> Result<()> {
        self.reserve_install(
            uid,
            server.to_owned(),
            0,
            Some(index),
            None,
            Disclosure::Printed,
        )
    }

    pub(crate) fn install_corp(&mut self, uid: Uid, server: String, cost: i16) -> Result<()> {
        self.reserve_install(uid, server, cost, None, None, Disclosure::Printed)
    }

    pub(crate) fn install_and_rez(
        &mut self,
        uid: Uid,
        server: String,
        cost: i16,
        discount: i16,
    ) -> Result<()> {
        self.reserve_install(uid, server, cost, None, Some(discount), Disclosure::Printed)
    }

    pub fn install_discount(&self, total: i16, full: i16) -> Option<InstallDiscount> {
        self.replacement
            .as_ref()?
            .discount(self)
            .filter(|p| p.total == total && p.full == full)
    }

    pub(crate) fn finish_discounted_install(&mut self, amount: i16) -> Result<()> {
        let mut plan = self.replacement.take().ok_or("Missing reserved install")?;
        let split = plan.discount(self).ok_or("Unfunded installation")?;
        plan.allocate(self, split, amount)?;
        plan.commit(self)
    }

    pub(crate) fn install_revealed(&mut self, uid: Uid, server: String, cost: i16) -> Result<()> {
        self.reserve_install(uid, server, cost, None, None, Disclosure::Revealed)
    }

    pub(crate) fn install_faceup(&mut self, uid: Uid, server: String, cost: i16) -> Result<()> {
        self.reserve_install(uid, server, cost, None, None, Disclosure::Faceup)
    }

    fn reserve_install(
        &mut self,
        uid: Uid,
        mut server: String,
        price: i16,
        inward: Option<usize>,
        allowance: Option<i16>,
        disclosure: Disclosure,
    ) -> Result<()> {
        if self
            .run
            .as_ref()
            .is_some_and(|r| r.run_effects().no_install)
        {
            return Err("This card cannot be installed.");
        }
        let mut host = None;
        if let Some((parent, site)) = self.install_host(&server) {
            let incoming = self.piece(uid).ok_or("Unknown install")?;
            if parent.uid == uid || !self.accepts_install(parent, incoming) {
                return Err("Invalid install host");
            }
            host = Some(parent.uid);
            server = site.to_owned();
        }
        let created_remote = server == "new";
        if created_remote {
            if !self.can_create_remote() {
                return Err("Remote limit reached");
            }
            server = format!("remote{}", self.next_remote);
            self.next_remote = self.next_remote.checked_add(1).ok_or("Too many servers")?;
            self.servers.push(Server::new(server.clone()));
            // Reservation alone is not an install. Reactions are earned
            // when the incoming card reaches the server.
        }
        let incoming = self.piece(uid).ok_or("Unknown install")?.id.card();
        let site = self.server(&server).ok_or("Unknown server")?;
        let mut selected = Vec::new();
        if host.is_none() && incoming.kind != Kind::Ice {
            selected.extend(
                site.root_slots()
                    .filter(|p| Replacement::required(incoming, p.id.card()))
                    .map(|p| p.uid),
            );
        }
        // Root replacements never waive a surcharge. For ice, only the
        // cost of installing outside existing ice is reduced by replacement.
        let minimum = if incoming.kind != Kind::Ice {
            price
        } else {
            price.min(self.designated_install_tax(&server))
        };
        Replacement {
            uid,
            host,
            minimum,
            server,
            mandatory: selected.len(),
            disclosure,
            created_remote,
            selected,
            price,
            allowance,
            inward,
            resume: self.phase,
            side: self.side,
        }
        .choose(self)
    }

    /// Use the same voluntary choices before reservation and in the picker.
    /// Hosted copies leave with their host. A root must leave enough funding
    /// for the install, while removing ice can lower the price itself.
    pub(crate) fn corp_replacements<'a>(
        &'a self,
        incoming: PrintId,
        server: &str,
        row: impl Iterator<Item = &'a Piece>,
        selected: &[Uid],
        price: i16,
    ) -> impl Iterator<Item = &'a Piece> {
        let check_funds = price > self.corp.credits && incoming.card().kind != Kind::Ice;
        let mut removed = Vec::new();
        row.filter(move |p| {
            if self.immune_to_trash(p) || selected.contains(&p.uid) {
                return false;
            }
            if !check_funds {
                return true;
            }
            removed.clear();
            removed.extend_from_slice(selected);
            removed.push(p.uid);
            price <= self.install_funds_after(incoming, server, &removed)
        })
    }

    pub(crate) fn replace_options(&self, out: &mut Vec<Action>) {
        let Some(plan) = &self.replacement else {
            return;
        };
        let Ok(choices) = plan.alternatives(self) else {
            return;
        };
        out.extend(choices.map(|p| Action::Select(p.uid)));
        if self.corp.credits >= plan.cost() || plan.funds(self) >= plan.cost() {
            out.push(Action::Answer(false));
        }
    }

    pub(crate) fn replace(&mut self, action: Action) -> Result<()> {
        let mut plan = self.replacement.take().ok_or("No installation pending")?;
        match action {
            Action::Answer(false) => plan.place(self),
            Action::Select(uid) => {
                plan.selected.push(uid);
                plan.choose(self)
            }
            _ => Err("Invalid replacement choice"),
        }
    }
}
