//! A replacement review is one decision. Resolve it on the same transaction
//! as the signed action, including funding, reveals and triggered effects.
use crate::{Action, Game, Phase, Piece, Result, Side, Uid, run, runner, turns::Batch};
use runner::{Choice, Pending};

pub(crate) const INVALID: &str = "Invalid install plan";

struct ServerReview {
    uid: Uid,
    server: String,
    required: Vec<Uid>,
    mandatory_only: bool,
}

impl Game {
    /// A fixed-site selection is an install even when the action names
    /// just its incoming copy. Keep the encounter's positional waiver
    /// distinct from the full waiver for inward installation.
    pub fn fixed_install(&self, action: &Action) -> Option<(Uid, &str, i16)> {
        match *action {
            Action::Select(uid) if self.side == Side::Corp && self.phase != Phase::Replace => {
                let (server, cost) = if self.prompt.is_some() {
                    self.fixed_remote_install(uid)
                        .or_else(|| self.fixed_order_install(uid))?
                } else if self.phase == Phase::Run {
                    self.fixed_ice_install()?
                } else {
                    return None;
                };
                Some((uid, server, cost))
            }
            Action::Encounter(run::Choice::InstallIce(uid)) => {
                Some((uid, self.inward_ice_install()?.0, 0))
            }
            _ => None,
        }
    }

    pub fn apply_install_plan(&mut self, first: Action, order: Vec<Uid>) -> Result<Vec<Action>> {
        self.perform(first, Batch::Install(order))
    }

    /// Direct, fixed-site and inward installations all identify a physical
    /// incoming card, a destination and a price before replacements.
    pub fn server_install<'a>(&'a self, first: &'a Action) -> Option<(Uid, &'a str, i16)> {
        match first {
            Action::Install {
                uid,
                server: Some(site),
                cost,
            } => Some((*uid, site, *cost)),
            _ => self.fixed_install(first),
        }
    }

    /// A historical reference may name a child. Addressing that copy
    /// does not independently authorize trashing it as a replacement.
    pub fn installation_addresses<'a>(
        &'a self,
        uid: Uid,
        server: &str,
    ) -> Option<impl Iterator<Item = &'a Piece> + Clone + use<'a>> {
        let site = self.server(server)?;
        let ice = self.piece(uid)?.id.card().kind == crate::Kind::Ice;
        Some(
            site.root_contents()
                .filter(move |_| !ice)
                .chain(site.ice.iter().filter(move |_| ice)),
        )
    }

    pub(crate) fn installation_row<'a>(
        &'a self,
        uid: Uid,
        server: &str,
    ) -> Option<impl Iterator<Item = &'a Piece> + Clone + use<'a>> {
        Some(
            self.server(server)?
                .placement_row(self.piece(uid)?.id.card().kind),
        )
    }

    pub(crate) fn resolve_install_plan(&mut self, first: Action, order: Vec<Uid>) -> Result<()> {
        match self.side {
            Side::Runner => self.review_programs(first, order),
            Side::Corp => self.review_server(first, order),
        }
    }

    /// A scripted reply can reach the same install after its replacement
    /// requirements changed. Check the live quote without spending a click.
    pub fn check_install_plan(&self, first: &Action, order: &[Uid]) -> Result<()> {
        match self.side {
            Side::Runner => self.check_programs(first, order),
            Side::Corp => self.check_server(first, order).map(|_| ()),
        }
    }

    fn check_programs(&self, first: &Action, order: &[Uid]) -> Result<()> {
        let Some(Pending::Memory {
            incoming,
            replacing,
            ..
        }) = &self.runner_pending
        else {
            return Err(INVALID);
        };
        let expected = order.first().copied().map_or(Choice::Keep, Choice::Replace);
        if self.funding.is_some()
            || !replacing.is_empty()
            || *first != Action::Runner(expected)
            || order.len() > self.rig.len()
        {
            return Err(INVALID);
        }
        // The original picker may offer both a host and its child. Either
        // order is valid and the install path trashes each copy only once.
        let mut available = runner::replacement_options(self, incoming, replacing)
            .map(|p| p.uid)
            .collect::<std::collections::HashSet<_>>();
        if !order.iter().all(|uid| available.remove(uid))
            || runner::program_hosts::leaving(self, incoming, order, None)
            || runner::needs_memory(self, incoming, order)
        {
            return Err(INVALID);
        }
        // Two individually affordable removals can lose the last discount
        // or account together. Check before trashing, since its destination
        // can suspend the install for a Corp decision ahead of the debit.
        let cost = self.install_cost_after_replacements(incoming, order);
        if cost == 0 {
            return Ok(());
        }
        let mut credits = crate::pay::install(self, incoming.id);
        for p in self
            .rig
            .iter()
            .filter(|p| p.credits > 0 && runner::program_hosts::leaving(self, p, order, None))
        {
            credits = credits.saturating_sub(crate::pay::install_credit(self, p, incoming.id));
        }
        if cost > credits {
            return Err(INVALID);
        }
        Ok(())
    }

    fn review_programs(&mut self, first: Action, order: Vec<Uid>) -> Result<()> {
        self.check_programs(&first, &order)?;
        let Some(Pending::Memory { replacing, .. }) = &mut self.runner_pending else {
            return Err(INVALID);
        };
        *replacing = order;
        // Use the ordinary payment path once, even if an earlier removal
        // would already free enough memory.
        self.advance(Action::Runner(Choice::Keep))
    }

    fn check_server(&self, first: &Action, order: &[Uid]) -> Result<ServerReview> {
        let (uid, site, price) = self.server_install(first).ok_or(INVALID)?;
        let incoming = self.piece(uid).ok_or(INVALID)?;
        let row = self.installation_row(uid, site).ok_or(INVALID)?;
        let n = row.clone().count();
        if n == 0 || order.len() > n {
            return Err(INVALID);
        }
        // An effect choosing the card for a fixed remote can replace
        // root cards too. Only an encounter's ice-only offer has its own
        // positional contract.
        let (required, charge) = if matches!(first, Action::Install { .. }) || self.prompt.is_some()
        {
            let terms = self.server_placement(incoming, site, price);
            let quote = terms.server.ok_or(INVALID)?;
            if order.len() < quote.minimum as usize {
                return Err(INVALID);
            }
            (terms.replaces, quote.price.unwrap_or(price))
        } else {
            (Vec::new(), price)
        };
        // Only the current picker and the replacements already reserved
        // can authorize a removal.
        let mut offered = self
            .corp_replacements(incoming.id, site, row, &required, charge)
            .map(|p| p.uid)
            .collect::<std::collections::HashSet<_>>();
        let mandatory_only = offered.is_empty();
        offered.extend(&required);
        if !order.iter().all(|uid| offered.remove(uid))
            || required.iter().any(|uid| offered.contains(uid))
        {
            return Err(INVALID);
        }
        Ok(ServerReview {
            uid,
            server: site.to_owned(),
            required,
            mandatory_only,
        })
    }

    fn review_server(&mut self, first: Action, order: Vec<Uid>) -> Result<()> {
        let ServerReview {
            uid,
            server,
            required,
            mandatory_only,
        } = self.check_server(&first, &order)?;
        self.advance(first)?;
        // If mandatory replacements exhaust the row, the action already
        // placed the card. Never spend this answer on a subsequent prompt.
        if mandatory_only {
            return Ok(());
        }
        let plan = self.replacement.take().ok_or(INVALID)?;
        if self.phase != Phase::Replace
            || plan.uid != uid
            || plan.server != server
            || plan.selected != required
            || plan.mandatory != required.len()
        {
            return Err(INVALID);
        }
        plan.place_reviewed(self, order)
    }
}
