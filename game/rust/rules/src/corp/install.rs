//! Reserve the server and the incoming card until all mandatory and
//! voluntary replacements have been chosen. An installation caused by
//! a subroutine returns to its firing sequence instead of spending a click.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Replacement {
    pub uid: Uid,
    pub server: String,
    pub selected: Vec<Uid>,
    pub mandatory: usize,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    revealed: bool,
    price: i16,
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
        && (site == "hq"
            || !definition(p.id).is_some_and(|d| {
                d.modifiers.contains(&cards::Modifier::HqOnly)
                    || (site != "rd" && d.modifiers.contains(&cards::Modifier::HqOrRdOnly))
            }))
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
        let site = g.server(&self.server).ok_or("Missing reserved server")?;
        let incoming = g.piece(self.uid).ok_or("Missing incoming installation")?;
        Ok(if incoming.id.card().kind == Kind::Ice {
            &site.ice
        } else {
            &site.root
        })
    }

    pub fn cost(&self) -> i16 {
        (self.price - self.selected.len() as i16 - self.allowance.unwrap_or_default()).max(0)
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
        if let Some(total) = self.allowance {
            let full = (self.price - self.selected.len() as i16).max(0);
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
            self.allocate(g, total.min(full))?;
        }
        self.commit(g)
    }

    fn allocate(&mut self, g: &mut Game, amount: i16) -> Result<()> {
        let total = self.allowance.take().ok_or("Missing credit allowance")?;
        if !(0..=total).contains(&amount) {
            return Err("Invalid install allocation");
        }
        self.price = (self.price - amount).max(0);
        g.effects(
            Corp,
            self.uid,
            &[Effect::Corp(cards::CorpEffect::Orders(
                cards::Orders::DiscountedRez(total - amount),
            ))],
        )
    }

    fn commit(self, g: &mut Game) -> Result<()> {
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
        let fee = self.cost();
        for uid in self.selected {
            g.trash_installed(None, uid)?;
        }
        g.pay(Corp, fee)?;
        let from_hq = g.corp.hand.iter().any(|p| p.uid == self.uid);
        let mut p = g.take(self.uid)?;
        g.rotate(&mut p);
        p.installed = g.serial;
        p.rezzed = false;
        p.faceup = p.installs_faceup();
        // Revealing during selection survives a replacement prompt without
        // making an unrezzed card faceup or active.
        p.runner_seen = self.revealed;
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
        g.record_occurrence(crate::Occurrence::Installed(Corp));
        g.trigger_rezzed_roots(Event::CorpInstalled)?;
        if g.piece(self.uid)
            .is_some_and(|p| p.id.card().kind == Kind::Ice)
        {
            g.installed_ice = true;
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
        let identity = &self.corp.identity;
        if run::central(server)
            || !self.matches_trigger(identity, Event::FirstRemoteInstall)
            || identity.used == Some(self.serial)
        {
            return Ok(());
        }
        let source = identity.uid;
        self.corp.identity.used = Some(self.serial);
        self.trigger_on(source, Event::FirstRemoteInstall, Some(uid))
    }

    pub(crate) fn can_create_remote(&self) -> bool {
        let Some(rule) = definition(self.corp.identity.id) else {
            return true;
        };
        !rule.modifiers.iter().any(|m| {
            let cards::Modifier::RemoteLimit(n) = m else {
                return false;
            };
            self.servers.iter().filter(|s| !run::central(&s.id)).count() >= usize::from(*n)
        })
    }

    /// Quote the full price before any voluntary replacement. Keep server
    /// names borrowed until a player-facing action needs an owned handle.
    pub(crate) fn install_destinations<'a>(
        &'a self,
        p: &'a Piece,
    ) -> impl Iterator<Item = (&'a str, i16)> + 'a {
        let paid_ice = p.id.card().kind == Kind::Ice
            && (self.installed_ice
                || !self.corp.scored.iter().any(|a| {
                    definition(a.id).is_some_and(|d| {
                        d.modifiers.contains(&cards::Modifier::FirstIceInstallFree)
                    })
                }));
        let sites = self
            .servers
            .iter()
            .filter(move |site| fits(p, &site.id))
            .map(move |site| {
                let cost = if paid_ice { site.ice.len() as i16 } else { 0 };
                (site.id.as_str(), cost)
            });
        sites.chain((fits(p, "new") && self.can_create_remote()).then_some(("new", 0)))
    }

    /// A single free destination can still require a replacement choice.
    pub(crate) fn uncontested_destination(&self, uid: Uid, server: &str) -> bool {
        if server == "new" {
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
    pub(crate) fn affordable_site(&self, id: &str, fee: i16) -> bool {
        fee <= self.corp.credits
            || self.server(id).is_some_and(|s| {
                s.ice.iter().filter(|p| !p.immune_to_trash()).count() as i16
                    >= fee - self.corp.credits
            })
    }

    pub(crate) fn install_options(&self, p: &Piece, out: &mut Vec<Action>) {
        out.extend(
            self.install_destinations(p)
                .filter(|(id, cost)| self.affordable_site(id, *cost))
                .map(|(server, cost)| Action::Install {
                    uid: p.uid,
                    server: Some(server.to_owned()),
                    cost,
                }),
        );
    }

    pub(crate) fn install_inward(&mut self, uid: Uid, server: &str, index: usize) -> Result<()> {
        self.reserve_install(uid, server.to_owned(), 0, Some(index), None, false)
    }

    pub(crate) fn install_corp(&mut self, uid: Uid, server: String, cost: i16) -> Result<()> {
        self.reserve_install(uid, server, cost, None, None, false)
    }

    pub(crate) fn install_and_rez(
        &mut self,
        uid: Uid,
        server: String,
        cost: i16,
        discount: i16,
    ) -> Result<()> {
        self.reserve_install(uid, server, cost, None, Some(discount), false)
    }

    pub(crate) fn finish_discounted_install(&mut self, amount: i16) -> Result<()> {
        let mut plan = self.replacement.take().ok_or("Missing reserved install")?;
        plan.allocate(self, amount)?;
        plan.commit(self)
    }

    pub(crate) fn install_revealed(&mut self, uid: Uid, server: String, cost: i16) -> Result<()> {
        self.reserve_install(uid, server, cost, None, None, true)
    }

    fn reserve_install(
        &mut self,
        uid: Uid,
        mut server: String,
        price: i16,
        inward: Option<usize>,
        allowance: Option<i16>,
        revealed: bool,
    ) -> Result<()> {
        if server == "new" {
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
        if incoming.kind != Kind::Ice {
            selected.extend(
                site.root
                    .iter()
                    .filter(|p| Replacement::required(incoming, p.id.card()))
                    .map(|p| p.uid),
            );
        }
        Replacement {
            uid,
            server,
            mandatory: selected.len(),
            revealed,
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
        if self.corp.credits >= plan.cost() {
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
