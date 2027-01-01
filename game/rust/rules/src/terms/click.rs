//! A queued click commits the owner to the exact set of offers, including
//! locations and prices. A replacement card with the same name is a new offer.
use super::ActionTerms;
use crate::corp::install::IcePrice;
use crate::{Action, Effect, Game, Kind, Piece, Uid, definition, runner};
use serde::Serialize;
use trace7_cards::{
    CorpEffect, Modifier, Orders,
    orders::{InstallPrice, InstallQuote},
};

#[derive(Serialize)]
pub struct ClickTerms<'a> {
    pub price: ActionTerms,
    servers: Option<Vec<&'a str>>,
    install: Option<Placement>,
    discard: Option<usize>,
}

#[derive(Default, Serialize)]
pub struct Placement {
    pub server: Option<ServerInstall>,
    pub replaces: Vec<Uid>,
    pub ice_hosts: Option<Vec<Uid>>,
    pub rig_hosts: Vec<(Uid, i16)>,
    pub review: Option<runner::ProgramReview>,
}

#[derive(Serialize)]
pub struct ServerInstall {
    pub ice: bool,
    pub minimum: i16,
    pub price: Option<i16>,
    pub empty_price: Option<i16>,
    // Only the acting view expands the schedule. Keep the original signed
    // terms for queued clicks and skip allocation during validation.
    #[serde(skip)]
    quote: Option<IcePrice>,
}

/// A particular installation, after the chosen removals. Keep the selected
/// price for historical moves that recorded it before applying a waiver.
/// A split has no charge until its allowance is allocated.
pub struct ServerQuote<'a> {
    pub incoming: Uid,
    pub server: &'a str,
    pub selected: i16,
    pub credits: Option<i16>,
}

impl ServerInstall {
    fn ice(quote: Option<IcePrice>, minimum: i16) -> Self {
        Self {
            ice: true,
            minimum,
            price: quote.as_ref().map(|q| q.full),
            empty_price: quote.as_ref().and_then(IcePrice::empty_price),
            quote,
        }
    }

    pub fn costs_by_removal(&self) -> Option<impl Iterator<Item = i16>> {
        self.quote.as_ref().map(IcePrice::costs)
    }
}

impl ClickTerms<'_> {
    pub(super) fn offers_program_review(&self) -> bool {
        self.install.as_ref().is_some_and(|p| p.review.is_some())
    }

    /// Target lists are sets. Display order is allowed to change on recovery.
    pub(super) fn canonical(mut self, g: &Game) -> (Self, Vec<u64>) {
        let mut handles = Vec::new();
        if let Some(servers) = &mut self.servers {
            servers.sort_unstable();
        }
        if let Some(p) = &mut self.install {
            p.replaces.sort_unstable();
            if let Some(hosts) = &mut p.ice_hosts {
                hosts.sort_unstable();
            }
            p.rig_hosts.sort_unstable();
            if let Some(review) = &mut p.review {
                review.targets.sort_unstable();
            }
            let copies = p
                .replaces
                .iter()
                .chain(p.ice_hosts.iter().flatten())
                .chain(p.rig_hosts.iter().map(|(id, _)| id))
                .chain(p.review.iter().flat_map(|r| &r.targets));
            handles.extend(copies.filter_map(|uid| g.piece(*uid).map(|p| p.handle)));
        }
        (self, handles)
    }
}

impl Game {
    /// Private, signed alongside the executable action. Never send this object
    /// to a client: server replacements and host bindings use internal IDs.
    pub fn click_terms(&self, action: &Action) -> ClickTerms<'_> {
        // Encounter choices bind the firing ice and its own positional
        // terms separately. An effect can fix a site before the player
        // selects a copy, including a guaranteed new remote.
        let fixed = self
            .prompt
            .and_then(|_| self.fixed_install(action))
            .map(|(_, site, fee)| (site, fee));
        let mut price = self.action_terms(action);
        if let Some((_, fee)) = fixed
            && fee > 0
        {
            // A mandatory tax is still owed on an empty row.
            price.credits = Some(fee);
        }
        ClickTerms {
            price,
            servers: fixed
                .map(|(site, _)| vec![site])
                .or_else(|| self.offered_servers(action)),
            install: match action {
                Action::Install { uid, server, cost } => self.piece(*uid).map(|p| match server {
                    Some(site) => self.signed_placement(p, site, *cost),
                    None => self.rig_placement(p, true),
                }),
                Action::Select(uid) => fixed.and_then(|(site, cost)| {
                    Some(self.signed_placement(self.piece(*uid)?, site, cost))
                }),
                _ => None,
            },
            discard: self.discard_count(action),
        }
    }

    pub fn offered_servers(&self, action: &Action) -> Option<Vec<&str>> {
        self.run_offer(action).map(|quote| quote.servers)
    }

    /// What the initiating player can afford after the action. The
    /// payment prompt will quote again with the actual allocation.
    pub fn run_offer(&self, action: &Action) -> Option<crate::run::fees::Offer<'_>> {
        let (mut runs, once, notes, extra_cost) = match *action {
            Action::Play { uid, .. } => {
                let d = definition(self.piece(uid)?.id)?;
                (d.play_runs(), false, d.run_notes, !d.pay_extra.is_empty())
            }
            Action::Ability { uid, index } => {
                let text = self.printed_ability(self.piece(uid)?, index)?;
                let ability = text.ability;
                (
                    ability.runs(),
                    ability.once,
                    text.definition.run_notes,
                    ability.extra.is_some(),
                )
            }
            _ => return None,
        };
        if notes.deferred_target || (extra_cost && notes.commitment.is_none()) {
            return None;
        }
        let opening = runs.next()?;
        // Additional costs can interrupt the launch. A failed quote is
        // still useful to warn before payment. A successful quote cannot
        // authorize a shortcut across the intervening decision.
        let quote = crate::run::fees::offer(
            self,
            action,
            opening.run.target,
            opening.click_refund(),
            once,
            notes.commitment,
        );
        (notes.commitment.is_none() || quote.servers.is_empty()).then_some(quote)
    }

    pub fn discard_count(&self, action: &Action) -> Option<usize> {
        if !matches!(action, Action::Discard(_) | Action::EndTurn) {
            return None;
        }
        let count = self
            .player(self.side)
            .hand
            .len()
            .saturating_sub(self.hand_limit(self.side) + self.selected.len());
        match action {
            Action::Discard(_) => Some(count),
            // An action-phase-end trigger can still change the hand or limit.
            Action::EndTurn
                if count > 0
                    && !self.turn_effects.skip_discard
                    && !self.has_end_action_observer() =>
            {
                Some(count)
            }
            _ => None,
        }
    }

    pub fn install_destination(&self, p: &Piece) -> Option<Uid> {
        match self.prompt?.effect {
            Effect::Corp(CorpEffect::Orders(Orders::DestinationFor { source, .. }))
                if self.prompt?.source == p.uid =>
            {
                Some(source)
            }
            _ => None,
        }
    }

    pub fn server_quote<'a>(
        &'a self,
        action: &'a Action,
        removed: usize,
    ) -> Option<ServerQuote<'a>> {
        let (incoming, server, cost) = self.server_install(action)?;
        let card = self.piece(incoming)?;
        let selected = if removed > 0 && card.id.card().kind == Kind::Ice {
            self.ice_price_after(server, cost, removed)?
        } else {
            cost
        };
        Some(ServerQuote {
            incoming,
            server,
            selected,
            credits: self.install_charge(card, selected),
        })
    }

    /// The destination already includes any ordinary discount. A waiver
    /// applied after selection still takes effect, and a split has only a
    /// lower bound until the Corp allocates its allowance.
    pub fn install_charge(&self, p: &Piece, selected: i16) -> Option<i16> {
        let Some(source) = self.install_destination(p) else {
            return Some(selected);
        };
        match crate::corp_extra::orders::install::terms(self, source).price {
            InstallPrice::Split(_) => None,
            InstallPrice::FreeAfterSelection => {
                Some(InstallQuote::FreeAfterSelection(selected).fee())
            }
            _ => Some(selected),
        }
    }

    /// Keep the original selection amount in the signed replacement terms
    /// so an outstanding destination key still identifies the same action.
    fn signed_placement(&self, p: &Piece, id: &str, selected: i16) -> Placement {
        let price = self.install_charge(p, selected).map(|_| selected);
        self.placement(p, id, selected, price)
    }

    pub fn server_placement(&self, p: &Piece, id: &str, selected: i16) -> Placement {
        let price = self.install_charge(p, selected);
        self.placement(p, id, price.unwrap_or(selected), price)
    }

    /// Encounter instructions already fixed the site and waived position.
    /// A server surcharge can still survive replacing every layer.
    pub fn fixed_ice_review(&self, id: &str, cost: i16) -> Option<ServerInstall> {
        let count = self.server(id)?.ice.len();
        Some(ServerInstall::ice(Some(self.ice_price(id, cost, count)), 0))
    }

    fn placement(&self, p: &Piece, id: &str, cost: i16, price: Option<i16>) -> Placement {
        let Some(site) = self.server(id) else {
            return Placement::default();
        };
        let ice = p.id.card().kind == Kind::Ice;
        let pile = if ice { &site.ice } else { &site.root };
        let occupants = pile.iter().filter(|p| p.host.is_none());
        if occupants.clone().next().is_none() || occupants.clone().any(|p| self.immune_to_trash(p))
        {
            return Placement::default();
        }
        let server = if ice {
            let funds = if cost > self.corp.credits {
                self.installation_funds(p.id, id)
            } else {
                self.corp.credits
            };
            let quote = self.ice_price(id, cost, pile.len());
            let minimum = quote.minimum_removals(funds);
            ServerInstall::ice(price.map(|_| quote), minimum)
        } else {
            // A bulk review permits any replacement subset. If a removed
            // card could be needed for funding, use the individual picker.
            if cost > self.corp.credits {
                let removed = occupants.clone().map(|p| p.uid).collect::<Vec<_>>();
                if self.install_funds_after(p.id, id, &removed) < cost {
                    return Placement::default();
                }
            }
            ServerInstall {
                ice: false,
                minimum: 0,
                price,
                empty_price: None,
                quote: None,
            }
        };
        Placement {
            server: Some(server),
            replaces: occupants
                .filter(|q| crate::Replacement::required(p.id.card(), q.id.card()))
                .map(|q| q.uid)
                .collect(),
            ..Default::default()
        }
    }

    pub fn rig_placement(&self, p: &Piece, direct: bool) -> Placement {
        let mut placement = Placement {
            replaces: runner::conflicts(self, p).map(|p| p.uid).collect(),
            review: self.review_offer(p, direct),
            ..Default::default()
        };
        if direct {
            if placement.replaces.is_empty() {
                placement.rig_hosts = runner::program_hosts::choices(self, p, 0)
                    .map(|(host, price)| (host.uid, price))
                    .collect();
            }
            if definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::HostIce)) {
                placement.ice_hosts = Some(self.ice_hosts_for(p.id).map(|p| p.uid).collect());
            }
        }
        placement
    }
}
