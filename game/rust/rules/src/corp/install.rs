//! Reserve the server and the incoming card until all mandatory and
//! voluntary replacements have been chosen. An installation caused by
//! a subroutine returns to its firing sequence instead of spending a click.
use super::*;
use std::borrow::Cow;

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

impl Replacement {
    pub fn required(incoming: &Card, current: &Card) -> bool {
        (exclusive(incoming.kind) && exclusive(current.kind))
            || (incoming.has_subtype("region") && current.has_subtype("region"))
    }

    fn row<'a>(&self, g: &'a Game) -> Result<&'a [Piece]> {
        if self.host.is_some() {
            return Ok(&[]);
        }
        let site = g.server(&self.server).ok_or("Missing reserved server")?;
        let incoming = g.piece(self.uid).ok_or("Missing incoming installation")?;
        Ok(if incoming.id.card().kind == Kind::Ice {
            &site.ice
        } else {
            &site.root
        })
    }

    fn undiscounted(&self) -> i16 {
        (self.price - self.selected.len() as i16).max(self.minimum)
    }

    pub(crate) fn preferred_split(&self, total: i16, full: i16) -> i16 {
        total.min((full - self.minimum).max(0))
    }

    pub fn cost(&self) -> i16 {
        (self.undiscounted() - self.allowance.unwrap_or_default()).max(self.minimum)
    }

    fn choose(self, g: &mut Game) -> Result<()> {
        if self
            .row(g)?
            .iter()
            .all(|p| self.selected.contains(&p.uid) || p.immune_to_trash())
        {
            return self.place(g);
        }
        g.phase = Phase::Replace;
        g.side = Corp;
        g.replacement = Some(Box::new(self));
        Ok(())
    }

    fn place(mut self, g: &mut Game) -> Result<()> {
        // Removing the last defender removes the outermost-ice surcharge too.
        if self.inward.is_none()
            && self.price > self.selected.len() as i16
            && !self.selected.is_empty()
            && g.piece(self.uid)
                .is_some_and(|p| p.id.card().kind == Kind::Ice)
            && self.selected.len() == self.row(g)?.len()
        {
            self.price -= g.outer_ice_tax();
        }
        if let Some(total) = self.allowance {
            let full = self.undiscounted();
            if g.manual_funding[Corp as usize] {
                let target = self.uid;
                g.replacement = Some(Box::new(self));
                return g.ask(
                    Corp,
                    Corp,
                    target,
                    Effect::Corp(cards::CorpEffect::Orders(cards::Orders::DivideDiscount {
                        total,
                        full,
                    })),
                );
            }
            let preferred = self.preferred_split(total, full);
            self.allocate(g, preferred)?;
        }
        self.commit(g)
    }

    fn allocate(&mut self, g: &mut Game, amount: i16) -> Result<()> {
        let total = self.allowance.take().ok_or("Missing credit allowance")?;
        if !(0..=total).contains(&amount) {
            return Err("Invalid install allocation");
        }
        self.price = (self.price - amount).max(self.minimum);
        g.effects(
            Corp,
            self.uid,
            &[Effect::Corp(cards::CorpEffect::Orders(
                cards::Orders::DiscountedRez(total - amount),
            ))],
        )
    }

    fn commit(self, g: &mut Game) -> Result<()> {
        let cost = self.cost();
        crate::pay::corp::Bill::Install(self).pay(g, cost)
    }

    pub(crate) fn complete(self, g: &mut Game) -> Result<()> {
        let mut position = self.inward;
        let ice = self.row(g)?;
        if let Some(i) = position {
            let before = ice.get(..i).ok_or("Invalid inward position")?;
            position = Some(
                before
                    .iter()
                    .filter(|p| !self.selected.contains(&p.uid))
                    .count(),
            );
        }
        if let Some(r) = &g.run
            && r.server == self.server
            && r.position > 1
        {
            let passed = ice
                .iter()
                .take(r.position - 1)
                .filter(|p| self.selected.contains(&p.uid))
                .count();
            if g.piece(self.uid)
                .is_some_and(|p| p.id.card().kind == Kind::Ice)
            {
                g.run.as_mut().ok_or("Missing run")?.position -= passed;
            }
        }
        for uid in self.selected {
            g.trash_installed(None, uid)?;
        }
        let from_hq = g.corp.hand.iter().any(|p| p.uid == self.uid);
        // Removing a reverse from play restores its front. A staged
        // install is entering play and must preserve the chosen print.
        let staged = g
            .corp
            .resolving
            .iter()
            .find(|p| p.uid == self.uid)
            .map(|p| p.id);
        let mut p = g.take(self.uid)?;
        if let Some(id) = staged {
            p.id = id;
        }
        g.rotate(&mut p);
        p.installed = g.serial;
        p.host = self.host;
        p.rezzed = false;
        p.faceup = self.disclosure == Disclosure::Faceup || p.installs_faceup();
        // Revealing during selection survives a replacement prompt without
        // making an unrezzed card faceup or active.
        p.runner_seen = self.disclosure == Disclosure::Revealed;
        let installed = crate::Source::from(&p);
        let site = g
            .server_mut(&self.server)
            .ok_or("Missing reserved server")?;
        if p.id.card().kind == Kind::Ice {
            let i = position.unwrap_or(site.ice.len());
            site.ice.insert(i, p);
            if position.is_some()
                && let Some(r) = &mut g.run
                && r.server == self.server
                && i < r.position
            {
                r.position += 1;
            }
        } else {
            site.root.push(p);
        }
        g.phase = self.resume;
        g.side = self.side;
        g.record_occurrence(crate::Occurrence::Installed(installed));
        if g.installed_roots.is_empty()
            && g.piece(self.uid)
                .is_some_and(|p| p.id.card().kind != Kind::Ice)
        {
            crate::runner::notify_on(g, Event::FirstRootInstall, Some(self.uid))?;
        }
        if !g.installed_ice && g.installed_roots.is_empty() {
            if g.active == Corp {
                crate::runner::notify_on(g, Event::FirstCorpInstall, Some(self.uid))?;
            }
            g.trigger_on(g.corp.identity.uid, Event::FirstCorpInstall, Some(self.uid))?;
            if g.active != Corp {
                crate::runner::notify_on(g, Event::FirstCorpInstall, Some(self.uid))?;
            }
        }
        g.trigger_rezzed_roots(Event::CorpInstalled)?;
        if !crate::run::central(&self.server)
            && g.server(&self.server)
                .is_some_and(|s| s.root.iter().any(|p| p.uid == self.uid && p.host.is_none()))
        {
            g.trigger_rezzed_roots(Event::RemoteRootInstalled)?;
        }
        if g.piece(self.uid)
            .is_some_and(|p| p.id.card().kind == Kind::Ice)
        {
            g.installed_ice = true;
            g.trigger_ice_roots(self.uid, Event::IceInstalledHere)?;
            g.trigger_rezzed_roots(Event::IceInstalled)?;
        } else if !g.installed_roots.contains(&self.server) {
            g.installed_roots.push(self.server.clone());
            let event = Event::FirstRootInstallHere;
            let sources = g
                .server(&self.server)
                .into_iter()
                .flat_map(|s| &s.root)
                .filter(|p| p.rezzed && g.matches_trigger(p, event))
                .map(|p| p.uid)
                .collect::<Vec<_>>();
            g.order_triggers(event, sources, Vec::new())?;
        }
        if self.created_remote {
            g.first_identity_trigger(Event::FirstNewRemote, Some(self.uid))?;
        }
        g.remote_install_event(self.uid, &self.server)?;
        if from_hq {
            g.installed_hq = true;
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
        if self.resume == Phase::Action {
            g.after_action()?;
        }
        Ok(())
    }
}

impl Game {
    /// Installation and swapping in a replacement both count. Consume
    /// the first event before another install can trigger recursively.
    pub(crate) fn remote_install_event(&mut self, uid: Uid, server: &str) -> Result<()> {
        if !run::central(server) {
            self.first_identity_trigger(Event::FirstRemoteInstall, Some(uid))?;
        }
        Ok(())
    }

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

    fn free_ice_install(&self) -> bool {
        !self.installed_ice
            && self.corp.scored.iter().any(|a| {
                definition(a.id)
                    .is_some_and(|d| d.modifiers.contains(&cards::Modifier::FirstIceInstallFree))
            })
    }

    fn outer_ice_tax(&self) -> i16 {
        runner::bonuses(self)
            .filter_map(|m| match m {
                cards::Modifier::OuterIceTax(n) => Some(n),
                _ => None,
            })
            .sum()
    }

    fn accepts_install(&self, host: &Piece, incoming: &Card) -> bool {
        host.rezzed
            && !self.suppressed(host.uid)
            && definition(host.id).is_some_and(|rule| {
                rule.modifiers.iter().any(|m| {
                    let cards::Modifier::HostAssets {
                        limit,
                        allow_agendas,
                        allow_restricted,
                        ..
                    } = *m
                    else {
                        return false;
                    };
                    match incoming.kind {
                        Kind::Agenda if !allow_agendas => return false,
                        Kind::Asset
                            if !allow_restricted
                                && (incoming.has_subtype("ambush")
                                    || incoming.has_subtype("executive")) =>
                        {
                            return false;
                        }
                        Kind::Agenda | Kind::Asset => (),
                        _ => return false,
                    }
                    self.corp_targets()
                        .filter(|p| p.host == Some(host.uid))
                        .count()
                        < usize::from(limit)
                })
            })
    }

    /// A host has a public, rotating handle. The parent remains in its own
    /// server and never competes with its children for the normal root slot.
    pub(crate) fn install_host(&self, key: &str) -> Option<(&Piece, &str)> {
        let handle = key.strip_prefix("host/")?;
        self.servers.iter().find_map(|s| {
            s.root
                .iter()
                .find(|p| p.rezzed && self.handle(p) == handle)
                .map(|p| (p, s.id.as_str()))
        })
    }

    /// Quote the full price before any voluntary replacement. Keep server
    /// names borrowed until a player-facing action needs an owned handle.
    pub(crate) fn install_destinations<'a>(
        &'a self,
        p: &'a Piece,
    ) -> impl Iterator<Item = (Cow<'a, str>, i16)> + 'a {
        let blocked = self.run.as_ref().is_some_and(|r| r.no_install)
            || (self.installed_ice
                && p.id.card().kind == Kind::Ice
                && self
                    .current_modifiers()
                    .any(|m| m == cards::Modifier::NoFurtherIceInstalls));
        let ice = p.id.card().kind == Kind::Ice;
        let paid_ice = ice && !self.free_ice_install();
        let tax = if paid_ice || (ice && self.pool_version < 6) {
            self.outer_ice_tax()
        } else {
            0
        };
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
        let local = !blocked
            && exclusive(p.id.card().kind)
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
            .flat_map(|s| &s.root)
            .filter(move |host| self.accepts_install(host, p.id.card()))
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
            site.ice.iter().all(Piece::immune_to_trash)
        } else {
            site.root.is_empty()
        }
    }

    // Only removable ice can be trashed to reduce the install fee. Callers
    // apply discounts first, including effects which waive the whole fee.
    pub(crate) fn affordable_site(&self, card: PrintId, id: &str, fee: i16) -> bool {
        if fee <= self.corp.credits {
            return true;
        }
        let credits = self.installation_funds(card, id);
        fee <= credits
            || (card.card().kind == Kind::Ice
                && (self.pool_version < 6 || credits >= self.designated_install_tax(id))
                && self.server(id).is_some_and(|s| {
                    let removable = s.ice.iter().filter(|p| !p.immune_to_trash()).count();
                    let waiver = if removable > 0 && removable == s.ice.len() {
                        self.outer_ice_tax()
                    } else {
                        0
                    };
                    let position = if self.free_ice_install() {
                        0
                    } else {
                        removable as i16
                    };
                    position + waiver >= fee - credits
                }))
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

    pub(crate) fn finish_discounted_install(&mut self, amount: i16) -> Result<()> {
        let mut plan = self.replacement.take().ok_or("Missing reserved install")?;
        plan.allocate(self, amount)?;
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
        if self.run.as_ref().is_some_and(|r| r.no_install) {
            return Err("This card cannot be installed.");
        }
        let mut host = None;
        if let Some((parent, site)) = self.install_host(&server) {
            let incoming = self.piece(uid).ok_or("Unknown install")?;
            if parent.uid == uid || !self.accepts_install(parent, incoming.id.card()) {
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
            // The server is reserved exactly once, before the incoming
            // (unrezzed) card becomes part of it.
            // Simultaneous triggers use the same active-player order as
            // rez windows. Replacement choices settle before either queue.
            if self.active == Corp {
                runner::notify(self, Event::RemoteCreated)?;
            }
            self.trigger_rezzed_roots(Event::RemoteCreated)?;
            if self.active == Runner {
                runner::notify(self, Event::RemoteCreated)?;
            }
        }
        let incoming = self.piece(uid).ok_or("Unknown install")?.id.card();
        let site = self.server(&server).ok_or("Unknown server")?;
        let mut selected = Vec::new();
        if host.is_none() && incoming.kind != Kind::Ice {
            selected.extend(
                site.root
                    .iter()
                    .filter(|p| p.host.is_none() && Replacement::required(incoming, p.id.card()))
                    .map(|p| p.uid),
            );
        }
        // Root replacements never waive a surcharge. For ice, only the
        // cost of installing outside existing ice is reduced by replacement.
        let minimum = if incoming.kind != Kind::Ice {
            price
        } else if self.pool_version >= 6 {
            price.min(self.designated_install_tax(&server))
        } else {
            0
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

    pub(crate) fn replace_options(&self, out: &mut Vec<Action>) {
        let Some(plan) = &self.replacement else {
            return;
        };
        let Ok(row) = plan.row(self) else { return };
        out.extend(
            row.iter()
                .filter(|p| !p.immune_to_trash() && !plan.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        );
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
