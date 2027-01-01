//! Reserve a decision only after eligibility has been checked against the
//! current board. Store copy ids, never menu positions, in continuations.
use super::*;
use crate::corp::install::BreachEntry;
use crate::{
    Server,
    Side::Runner,
    run::{self, Window},
    state::{Place, Slot},
};
use trace7_cards::Selection::{self, *};
use trace7_cards::selection::{Candidate, Destination, Target};

#[cfg(test)]
mod tests;

const fn rule(effect: Selection) -> Effect {
    Effect::Corp(SelectCards(effect))
}

/// Physical card picks whose purpose is fixed by the instruction alone.
/// Offers and rendering must agree even when a subroutine fires off-run.
pub const fn pick_purpose(effect: Selection) -> Option<crate::terms::PickPurpose> {
    match effect {
        PayTrash
        | TrashKinds { .. }
        | TrashInstalledRunner
        | TrashRunnerUpTo(_)
        | TrashEquipment(_) => Some(crate::terms::PickPurpose::Trash),
        _ => None,
    }
}

impl Game {
    pub(crate) fn queue_guards(&mut self, guards: Vec<Uid>) -> Result<()> {
        for uid in guards.into_iter().rev() {
            self.effects(Corp, uid, &[rule(InterruptRez)])?;
        }
        Ok(())
    }

    /// Some effect picks name the card and destination in one decision.
    /// Preserve the destination for replacement review and consent.
    pub fn fixed_remote_install(&self, uid: Uid) -> Option<(&str, i16)> {
        let prompt = self.prompt?;
        let Effect::Corp(SelectCards(InstallInOtherRemote(installed))) = prompt.effect else {
            return None;
        };
        let site = other_remote(self, installed)?;
        let piece = self.corp.hand.iter().find(|p| p.uid == uid)?;
        let price = super::orders::install::fixed_price(self, prompt.source, piece, site)?;
        Some((site, price))
    }

    pub(crate) fn pending_break(&self) -> Option<(usize, Uid, &[run::RowId])> {
        // Select the innermost activation before checking eligibility. A
        // stale inner break must never expose an outer activation's rows.
        for (slot, task) in self.current_instructions() {
            if let crate::effects::Task::ConfirmBreak {
                ice,
                source,
                rows,
                resolution,
            } = task
            {
                return run::BreakResolution::can_confirm(self, *ice, *resolution)
                    .then_some((slot, *source, rows));
            }
        }
        None
    }

    fn break_targets(&self) -> impl Iterator<Item = usize> + '_ {
        self.pending_break()
            .into_iter()
            .flat_map(|(_, _, rows)| rows)
            .filter_map(|&id| {
                let r = self.run.as_ref()?;
                let i = r.row_index(id)?;
                let row = &r.subs[i];
                (!row.broken && !row.fired).then_some(i)
            })
    }

    /// The rows are unbroken until the interrupt resolves. The source may
    /// have trashed itself to pay for this exact group of breaks.
    pub fn breaking_card(&self, row: usize) -> Option<&Piece> {
        let (_, source, rows) = self.pending_break()?;
        if !rows.contains(&self.run.as_ref()?.row_id(row)?) {
            return None;
        }
        self.public_piece(source)
    }

    fn intervention(&self, source: Uid) -> Option<Selection> {
        let p = self
            .installed()
            .find(|p| p.uid == source && !self.suppressed(source))?;
        definition(p.id)?.modifiers.iter().find_map(|m| match m {
            trace7_cards::Modifier::PreventExposure(n) if self.exposure_guard(source).is_some() => {
                Some(ExposureCost(*n))
            }
            trace7_cards::Modifier::ProtectBreakHere(_)
                if self.break_targets().next().is_some() =>
            {
                Some(ProtectBreak)
            }
            _ => None,
        })
    }
}

fn other_remote(g: &Game, previous: InstallSite) -> Option<&str> {
    let original = install_site(g, previous);
    g.servers
        .iter()
        .find(|s| !run::central(&s.id) && Some(s.id.as_str()) != original)
        .map(|s| s.id.as_str())
        .or_else(|| g.can_create_remote().then_some("new"))
}

fn attacked(g: &Game) -> Option<&Server> {
    g.server(&g.run.as_ref()?.server)
}

/// Display a selected copy's current ordinal without exposing its storage offset.
pub struct Placement<'a> {
    pub site: &'a Server,
    pub piece: &'a Piece,
    pub ice: bool,
    pub position: usize,
}

pub fn placement(g: &Game, uid: Uid) -> Option<Placement<'_>> {
    let site = attacked(g)?;
    let slot = site.slot(uid)?;
    Some(Placement {
        site,
        piece: site.at(slot),
        ice: slot.protecting(),
        position: site.ordinal(slot),
    })
}

/// The card from HQ must fit the exact location vacated (CR 8.8.4b).
/// The Corp knows its own hand, including a bioroid's printed subtype.
fn hq_replacements(g: &Game, outgoing: Uid) -> impl Iterator<Item = &Piece> {
    let place = g
        .piece(outgoing)
        .filter(|p| !g.fixed_installation(p))
        .and_then(|_| g.place(outgoing));
    g.corp.hand.iter().filter(move |p| match place {
        Some(Place::Server(site, slot)) => site.accepts(p, Some(slot)),
        Some(Place::InstalledOn(host)) => g
            .piece(host)
            .is_some_and(|parent| g.accepts_on_host(parent, p, Some(outgoing))),
        _ => false,
    })
}

fn swap_choices(g: &Game, outgoing: Uid) -> impl Iterator<Item = &Piece> {
    let here = attacked(g).is_some_and(|s| s.protects(outgoing) || s.in_root(outgoing));
    hq_replacements(g, outgoing).filter(move |_| here)
}

/// The accessed card need not be in the attacked server.
fn access_replacements(g: &Game, outgoing: Uid) -> impl Iterator<Item = &Piece> {
    hq_replacements(g, outgoing).filter(|p| matches!(p.id.card().kind, Kind::Asset | Kind::Agenda))
}

fn root_replacements(g: &Game, uid: Uid) -> impl Iterator<Item = &Piece> {
    let outgoing = attacked(g).and_then(|site| {
        site.root_contents()
            .find(|p| p.uid == uid)
            .map(|p| (site, p))
    });
    // Daruma restricts the kinds chosen from HQ. Its other-server
    // alternative can choose any root card, including hosted ice.
    let hand = hq_replacements(g, uid).filter(move |p| {
        outgoing.is_some() && matches!(p.id.card().kind, Kind::Agenda | Kind::Asset | Kind::Upgrade)
    });
    let installed = g
        .servers
        .iter()
        .filter(move |site| outgoing.is_some_and(|(old, _)| site.id != old.id))
        .flat_map(Server::root_contents)
        .filter(move |q| outgoing.is_some_and(|(_, old)| g.can_exchange(Corp, old, q)));
    hand.chain(installed)
}

impl Game {
    /// Keep a legal hosted selection across a save. An older writer could
    /// offer the wrong replacement for a child. Withdraw only an invalid
    /// partial pair. Keep the original activation,
    /// even when no complete pair remains and the instruction must finish.
    pub(crate) fn bind_server_exchange(&mut self, binding: crate::state::Binding) -> Result<()> {
        let Some(&prompt) = self.ordinary_prompt() else {
            return Ok(());
        };
        let Effect::Corp(SelectCards(step)) = prompt.effect else {
            return Ok(());
        };
        let first = match step {
            SwapIn(uid) if swap_choices(self, uid).next().is_none() => Swap,
            SwapRoot(Some(uid)) if root_replacements(self, uid).next().is_none() => SwapRoot(None),
            Swap | SwapRoot(None) | SwapOnAccess => step,
            _ => return Ok(()),
        };
        let mut choices = Vec::new();
        options(self, prompt.source, first, &mut choices);
        if choices.is_empty() {
            return self.finish_empty_prompt(binding);
        }
        self.prompt.as_mut().unwrap().effect = rule(first);
        Ok(())
    }
}

pub(crate) fn swappable(g: &Game) -> impl Iterator<Item = &Piece> {
    attacked(g)
        .into_iter()
        .flat_map(|s| s.root_contents().chain(&s.ice))
        .filter(|p| swap_choices(g, p.uid).next().is_some())
}

pub fn search_subtype(g: &Game, source: Uid, index: u8) -> Option<&'static str> {
    let trace7_cards::orders::Rule::SearchSubtypes(types) = orders::printed(g, source)? else {
        return None;
    };
    types.get(index as usize).copied()
}

fn search_targets(g: &Game, source: Uid, effect: Selection) -> impl Iterator<Item = &Piece> {
    use trace7_cards::orders::Rule;
    let rule = orders::printed(g, source);
    g.corp.deck.iter().filter(move |p| match (effect, rule) {
        (SearchMatching | SearchToHq | SearchToTop, Some(Rule::FindAndReveal { eligible, .. })) => {
            eligible(p.id.card())
        }
        (SearchSubtype(index), Some(Rule::SearchSubtypes(types))) => types
            .get(usize::from(index))
            .is_some_and(|subtype| p.id.card().has_subtype(subtype)),
        _ => false,
    })
}

fn agenda_price(p: &Piece) -> Option<i16> {
    let card = p.id.card();
    (card.kind == Kind::Agenda)
        .then(|| card.points.unwrap_or(0))
        .filter(|&n| n >= 0)
}

pub(crate) fn agenda_prices(g: &Game, source: Uid) -> impl Iterator<Item = i16> {
    let power = g.piece(source).map_or(0, |p| p.power);
    g.corp
        .hand
        .iter()
        .filter_map(agenda_price)
        .filter(move |&n| n <= power)
}

pub(crate) fn boostable(g: &Game, source: Uid, local: bool) -> impl Iterator<Item = &Piece> {
    let site = local.then(|| g.installed_site(source)).flatten();
    rezzed_protectors(site).chain((!local).then(|| g.rezzed_ice()).into_iter().flatten())
}

pub(crate) fn rezzed_protectors(site: Option<&crate::Server>) -> impl Iterator<Item = &Piece> {
    site.into_iter().flat_map(|s| &s.ice).filter(|p| p.rezzed)
}

pub(crate) fn hostable(g: &Game, source: Uid, discount: i16) -> impl Iterator<Item = &Piece> {
    g.corp.hand.iter().filter(move |p| {
        p.id.card().kind == Kind::Asset
            && g.discounted_rez_cost(p, discount).is_some()
            && g.install_destinations(p)
                .any(|(site, _)| g.install_host(&site).is_some_and(|(q, _)| q.uid == source))
    })
}

fn drawn_destination(g: &Game, source: Uid, uid: Uid, discount: i16) -> Option<(String, i16)> {
    let p = g
        .corp
        .hand
        .iter()
        .find(|p| p.uid == uid && p.id.card().kind == Kind::Ice)?;
    let site = g
        .servers
        .iter()
        .find(|s| s.root_contents().any(|q| q.uid == source && q.rezzed))?;
    g.install_destinations(p).find_map(|(id, cost)| {
        let fee = trace7_cards::orders::InstallPrice::Discount(discount)
            .fee(cost, g.designated_install_tax(&id));
        (id == site.id && g.affordable_site(p.id, &id, fee)).then(|| (id.into_owned(), fee))
    })
}

fn recyclable_agendas(g: &Game) -> impl Iterator<Item = &Piece> {
    g.corp
        .hand
        .iter()
        .chain(&g.corp.discard)
        .filter(|p| p.id.card().kind == Kind::Agenda)
}

pub(super) fn options(g: &Game, source: Uid, effect: Selection, out: &mut Vec<Action>) {
    match effect {
        SwapScored(selected) => {
            let side = if selected.is_some() { Runner } else { Corp };
            out.extend(g.player(side).scored.iter().map(|p| Action::Select(p.uid)));
        }
        RecycleAgendas { .. } => {
            let before = out.len();
            out.extend(recyclable_agendas(g).map(|p| Action::Select(p.uid)));
            if out.len() > before {
                out.push(Action::Answer(false));
            }
        }
        SearchMatching | SearchToHq | SearchToTop | SearchSubtype(_) => {
            let mut hits: Vec<_> = search_targets(g, source, effect).collect();
            if !hits.is_empty() {
                hits.sort_by_key(|p| p.id.name());
                out.extend(hits.into_iter().map(|p| Action::Select(p.uid)));
                out.push(Action::Answer(false));
            }
        }
        TrashKinds { kind, .. } => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == kind && !g.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        ),
        BottomAgenda { archives } => {
            let pile = if archives {
                &g.corp.discard
            } else {
                &g.corp.deck
            };
            let mut hits: Vec<_> = pile
                .iter()
                .filter(|p| p.id.card().kind == Kind::Agenda)
                .collect();
            if !archives {
                hits.sort_by_key(|p| p.id.name());
            }
            out.extend(hits.into_iter().map(|p| Action::Select(p.uid)));
            if !archives {
                out.push(Action::Answer(false));
            }
        }
        JackOutOrCore(_) => {
            out.push(Action::Answer(true));
            if g.run
                .as_ref()
                .is_some_and(|r| !r.jack_locked() && r.can_afford_exit(g))
            {
                out.push(Action::Answer(false));
            }
        }
        TrashProgramToExit => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
                .map(|p| Action::Select(p.uid)),
        ),
        OfferRootSwap | OfferExit { .. } | AccessReplacement(_) => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        SwapRoot(None) => out.extend(
            attacked(g)
                .into_iter()
                .flat_map(Server::root_contents)
                .filter(|p| root_replacements(g, p.uid).next().is_some())
                .map(|p| Action::Select(p.uid)),
        ),
        SwapRoot(Some(uid)) => out.extend(root_replacements(g, uid).map(|p| Action::Select(p.uid))),
        SwapOnAccess => {
            out.extend(access_replacements(g, source).map(|p| Action::Select(p.uid)));
            if !out.is_empty() {
                out.push(Action::Answer(false));
            }
        }
        ReplaceOnApproach => {
            if approached(g).is_some() {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .filter(|p| p.id.card().kind == Kind::Ice)
                        .map(|p| Action::Select(p.uid)),
                );
                if !out.is_empty() {
                    out.push(Action::Answer(false));
                }
            }
        }
        WakeIce(discount) => {
            out.extend(
                g.corp_targets()
                    .filter(|p| {
                        p.host == Some(source)
                            && p.id.card().kind == Kind::Ice
                            && g.discounted_rez_cost(p, discount).is_some()
                    })
                    .map(|p| Action::Select(p.uid)),
            );
            if !out.is_empty() {
                out.push(Action::Answer(false));
            }
        }
        EncounterHosted(_) => (),
        InterruptRez => {
            if g.intervention(source).is_some()
                && g.piece(source)
                    .and_then(|p| g.discounted_rez_cost(p, 0))
                    .is_some()
            {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        ExposureCost(cost) => {
            if g.intervention(source).is_some() {
                out.push(Action::Answer(false));
                out.push(Action::CorpChoice(super::orders::Choice::Amount(0)));
                if g.corp.credits >= cost {
                    out.push(Action::CorpChoice(super::orders::Choice::Amount(cost)));
                }
            }
        }
        ProtectBreak => {
            out.extend(
                g.break_targets()
                    .map(|n| Action::CorpChoice(super::orders::Choice::Amount(n as i16))),
            );
            // An already open guard can still be declined when its last
            // target has disappeared. Never create an empty new offer.
            if !out.is_empty() || g.prompt.is_some_and(|p| p.effect == rule(ProtectBreak)) {
                out.push(Action::Answer(false));
            }
        }
        PreserveAdvancement {
            target: None,
            counters,
        } => {
            if counters > 0 {
                out.extend(
                    g.corp_targets()
                        .filter(|p| p.uid != source && g.advanceable(p))
                        .map(|p| Action::Select(p.uid)),
                );
            }
        }
        PreserveAdvancement {
            target: Some(_),
            counters,
        } => {
            out.extend((0..=counters).map(|n| Action::CorpChoice(super::orders::Choice::Amount(n))))
        }
        PreventNetForCredits(_) | ReplaceNetWithCore(_) => {
            if g.pending_net() > 0 && !matches!(effect,ReplaceNetWithCore(n) if g.corp.credits<n) {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        CopyRunnerScored => out.extend(g.runner.scored.iter().map(|p| Action::Select(p.uid))),
        OfferRun(None) => out.extend(
            g.servers
                .iter()
                .filter(|s| run::central(&s.id))
                .map(|s| Action::Runner(crate::runner::Choice::Assign(Some(s.id.clone())))),
        ),
        OfferRun(Some(_)) => out.extend([Action::Answer(true), Action::Answer(false)]),
        RezToFire => out.extend(
            g.free_rez_targets()
                .filter(|&uid| g.piece(uid).is_some_and(|p| p.id.card().kind == Kind::Ice))
                .map(Action::Select),
        ),
        ChooseFiringIce => out.extend(
            attacked(g)
                .into_iter()
                .flat_map(|s| s.ice.iter())
                .filter(|p| p.rezzed && run::live_subroutines(g, p).next().is_some())
                .map(|p| Action::Select(p.uid)),
        ),
        RevealArchivedIce => {
            out.extend(
                g.corp
                    .discard
                    .iter()
                    .filter(|p| !p.faceup && p.id.card().kind == Kind::Ice)
                    .map(|p| Action::Select(p.uid)),
            );
            if !out.is_empty() {
                out.push(Action::Answer(false));
            }
        }
        FireIce | OptionalFireIce | FireAndTrash(_) => {
            let ice = match effect {
                FireAndTrash(uid) => uid,
                _ => source,
            };
            if let Some(p) = g
                .piece(ice)
                .filter(|p| effect != OptionalFireIce || p.rezzed)
            {
                let before = out.len();
                out.extend(
                    run::live_subroutines(g, p).enumerate().map(|(i, _)| {
                        Action::CorpChoice(super::orders::Choice::Subroutine(i as u16))
                    }),
                );
                if effect == OptionalFireIce && out.len() > before {
                    out.push(Action::Answer(false));
                }
            }
        }
        ConfirmFire { ice, .. } => {
            if g.run
                .as_ref()
                .is_some_and(|r| !r.encounter_prevented && r.ice == Some(ice))
                && g.piece(ice)
                    .is_some_and(|p| p.rezzed && !g.immune_to_trash(p))
            {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        UninstallBreaker | PeekForSwap(_) => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        BottomUsedBreaker => {
            if let Some(r) = &g.run {
                out.extend(
                    g.rig
                        .iter()
                        .filter(|p| {
                            p.faceup
                                && r.run_effects().used_breakers.contains(&p.uid)
                                && p.id.card().has_subtype("icebreaker")
                        })
                        .map(|p| Action::Select(p.uid)),
                );
            }
        }
        SwapWithRd { top, chosen: None } => {
            let mut eligible: Vec<_> = g.corp.deck.iter().take(top.into()).collect();
            eligible.sort_by_key(|p| p.id.name());
            if !eligible.is_empty() {
                out.extend(eligible.into_iter().map(|p| Action::Select(p.uid)));
                out.push(Action::Answer(false));
            }
        }
        SwapWithRd {
            chosen: Some(_), ..
        } => out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid))),
        BoostIce { local, .. } => {
            out.extend(boostable(g, source, local).map(|p| Action::Select(p.uid)))
        }
        PayToBoostIce(_) => out.extend(
            (0..=g.corp.credits).map(|n| Action::CorpChoice(super::orders::Choice::Amount(n))),
        ),
        HostAndRez(discount) => {
            out.extend(hostable(g, source, discount).map(|p| Action::Select(p.uid)))
        }
        RezHosted { .. } => {}
        OptionalRez { uid, discount } => {
            if g.corp_targets()
                .any(|p| p.uid == uid && g.discounted_rez_cost(p, discount).is_some())
            {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        ExchangeIce(first) => out.extend(g.ice_swap_choices(Corp, first).map(Action::Select)),
        ScoreByAdvancement => {
            let counters = g.piece(source).map_or(0, |p| p.advancement);
            let before = out.len();
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| p.id.card().kind == Kind::Agenda && g.requirement(p) <= counters)
                    .map(|p| Action::Select(p.uid)),
            );
            if before < out.len() {
                out.push(Action::Answer(false));
            }
        }
        ReturnForInstall | ReturnInstalled => {
            out.extend(g.corp_targets().map(|p| Action::Select(p.uid)))
        }
        OfferPaidRootAdvancement(cost) => {
            if g.corp.credits >= cost {
                let before = out.len();
                out.extend(
                    g.servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .filter(|p| g.advanceable(p))
                        .map(|p| Action::Select(p.uid)),
                );
                if before < out.len() {
                    out.push(Action::Answer(false));
                }
            }
        }
        InstallDrawn(uid) => {
            let spec = super::orders::install::terms(g, source);
            if g.corp
                .hand
                .iter()
                .any(|p| p.uid == uid && super::orders::install::eligible(g, spec, p))
            {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        InstallDrawnIce { uid, discount } => {
            if drawn_destination(g, source, uid, discount).is_some() {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        SwapDrawn(uid) => {
            let start = out.len();
            out.extend(g.draw_substitutes(source, uid).map(Action::Select));
            if out.len() > start {
                out.push(Action::Answer(false));
            }
        }
        RevealGrip => {
            if !g.runner.hand.is_empty() {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        TrashRevealedGrip => out.extend(crate::visibility::hand_choices(g.runner.hand.iter())),
        SwapHere(ice) => {
            let Some(site) = g
                .servers
                .iter()
                .find(|s| s.in_root(source) && s.protects(ice))
            else {
                return;
            };
            if site.ice.len() > 1 {
                out.extend(
                    site.ice
                        .iter()
                        .filter(|p| p.uid != ice)
                        .map(|p| Action::Select(p.uid)),
                );
                out.push(Action::Answer(false));
            }
        }
        DerezToBoost { ice, .. } => {
            let Some(site) = g.run.as_ref().and_then(|r| g.server(&r.server)) else {
                return;
            };
            if site
                .root_contents()
                .any(|p| p.uid == source && p.used != Some(g.serial))
                && g.rezzed_ice().any(|p| p.uid == ice)
            {
                let start = out.len();
                out.extend(
                    g.rezzed_ice()
                        .filter(|p| p.uid != ice)
                        .map(|p| Action::Select(p.uid)),
                );
                if out.len() > start {
                    out.push(Action::Answer(false));
                }
            }
        }
        EncounterLocalIce | RevealCopyToEncounter(_) => {
            let start = out.len();
            if let RevealCopyToEncounter(uid) = effect {
                if let Some(ice) = g.piece(uid).filter(|p| p.rezzed) {
                    out.extend(
                        g.corp
                            .hand
                            .iter()
                            .filter(|p| p.id == ice.id)
                            .map(|p| Action::Select(p.uid)),
                    );
                }
            } else if let Some(site) = g.server(g.access_position(source).0) {
                out.extend(
                    site.ice
                        .iter()
                        .filter(|p| p.rezzed)
                        .map(|p| Action::Select(p.uid)),
                );
            }
            if out.len() > start {
                out.push(Action::Answer(false));
            }
        }
        InstallFromArchives | ReturnFromArchives => {
            if g.corp.discard.iter().any(|p| {
                p.uid == source
                    && (effect == ReturnFromArchives
                        || super::orders::install::eligible(
                            g,
                            super::orders::install::terms(g, source),
                            p,
                        ))
            }) {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
        }
        ChooseRez(discount) => {
            let start = out.len();
            out.extend(
                g.corp_targets()
                    .filter(|p| g.discounted_rez_cost(p, discount).is_some())
                    .map(|p| Action::Select(p.uid)),
            );
            if out.len() > start {
                out.push(Action::Answer(false));
            }
        }
        MoveToRezzedIce(uid) => {
            if g.piece(uid)
                .is_some_and(|p| p.rezzed && p.id.card().kind == Kind::Ice)
                && let Some(p) = g.piece(source).filter(|p| p.advancement > 0)
            {
                out.extend(
                    (0..=p.advancement)
                        .map(|n| Action::CorpChoice(super::orders::Choice::Amount(n))),
                );
            }
        }
        ChooseTransferDestination => {
            out.extend(
                g.installed_targets()
                    .filter(|p| g.advanceable(p))
                    .map(|p| Action::Select(p.uid)),
            );
        }
        Transfer { from, to } => {
            let Some(trace7_cards::orders::Rule::Transfer {
                ice_only,
                amount_limit,
                ..
            }) = orders::printed(g, source)
            else {
                return;
            };
            let eligible = |p: &Piece| !*ice_only || p.id.card().kind == Kind::Ice;
            let targets = || {
                g.corp_installations()
                    .filter(|p| eligible(p) && g.advanceable(p))
            };
            if let Some(from) = from {
                if to.is_none() {
                    out.extend(
                        targets()
                            .filter(|p| p.uid != from)
                            .map(|p| Action::Select(p.uid)),
                    );
                } else if let Some((max, _)) = *amount_limit
                    && let Some(p) = g.piece(from)
                {
                    out.extend(
                        (0..=i16::from(max).min(p.advancement))
                            .map(|n| Action::CorpChoice(super::orders::Choice::Amount(n))),
                    );
                }
            } else if let Some(destination) = to {
                let start = out.len();
                out.extend(
                    g.installed_targets()
                        .filter(|p| p.uid != destination && p.advancement > 0 && eligible(p))
                        .map(|p| Action::Select(p.uid)),
                );
                if out.len() > start {
                    out.push(Action::Answer(false));
                }
            } else {
                let before = out.len();
                out.extend(
                    g.corp_installations()
                        .chain(&g.rig)
                        .filter(|p| {
                            eligible(p) && p.advancement > 0 && targets().any(|q| p.uid != q.uid)
                        })
                        .map(|p| Action::Select(p.uid)),
                );
                if before < out.len() {
                    out.push(Action::Answer(false));
                }
            }
        }
        OfferAdvancement => {
            let before = out.len();
            out.extend(
                g.corp_installations()
                    .filter(|p| g.advanceable(p))
                    .map(|p| Action::Select(p.uid)),
            );
            if before < out.len() {
                out.push(Action::Answer(false));
            }
        }
        SpendAgenda => out.extend(
            g.corp
                .scored
                .iter()
                .filter(|p| p.agenda > 0)
                .map(|p| Action::Select(p.uid)),
        ),
        ForfeitForRez { .. } => {
            out.extend(g.corp.forfeitable_agendas().map(|p| Action::Select(p.uid)))
        }
        DiscountedIce { discount, .. } => {
            out.extend(
                g.installed_ice_cards()
                    .filter(|p| !p.rezzed && g.discounted_rez_cost(p, discount).is_some())
                    .map(|p| Action::Select(p.uid)),
            );
            if !out.is_empty() {
                out.push(Action::Answer(false));
            }
        }
        AwardAdvancement { .. } => {
            out.extend(g.installed_targets().map(|p| Action::Select(p.uid)));
            if !out.is_empty() {
                out.push(Action::Answer(false));
            }
        }
        PaidTransaction => {
            out.extend(
                g.corp
                    .discard
                    .iter()
                    .filter(|p| {
                        p.id.card().has_subtype("transaction")
                            && Grant::operation(g, SelectCards(effect), p).is_some()
                    })
                    .map(|p| Action::Select(p.uid)),
            );
            if !out.is_empty() {
                out.push(Action::Answer(false));
            }
        }
        ArchiveOperation => out.extend(
            g.corp
                .discard
                .iter()
                .filter(|p| {
                    g.corp_has_type(p, "transaction")
                        && Grant::operation(g, SelectCards(effect), p).is_some()
                })
                .map(|p| Action::Select(p.uid)),
        ),
        GrantedPlay => {
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| Grant::operation(g, SelectCards(effect), p).is_some())
                    .map(|p| Action::Select(p.uid)),
            );
            if !out.is_empty() {
                out.push(Action::Answer(false));
            }
        }
        Alliance => {
            let spec = super::orders::install::terms(g, source);
            let mut pool: Vec<_> = g
                .corp
                .deck
                .iter()
                .filter(|p| {
                    g.corp_has_type(p, "alliance")
                        && (Grant::operation(g, SelectCards(effect), p).is_some()
                            || p.id.card().kind != Kind::Operation
                                && super::orders::install::eligible(g, spec, p))
                })
                .collect();
            pool.sort_by_key(|p| p.id.name());
            out.extend(pool.into_iter().map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
        }
        ProtectCopies(_) | RevealToProtect => {
            out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid)))
        }
        SpendForAgenda => {
            let prices: std::collections::BTreeSet<_> = agenda_prices(g, source).collect();
            out.extend(
                prices
                    .into_iter()
                    .map(|n| Action::CorpChoice(super::orders::Choice::Amount(n))),
            );
        }
        ProtectAgenda(paid) => out.extend(
            g.corp
                .hand
                .iter()
                .filter(|p| agenda_price(p) == Some(paid))
                .map(|p| Action::Select(p.uid)),
        ),
        RevealAndProtect => {
            let power = g.piece(source).map_or(0, |p| p.power);
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| {
                        p.id.card().kind == Kind::Agenda && p.id.card().points.unwrap_or(0) <= power
                    })
                    .map(|p| Action::Select(p.uid)),
            );
        }
        RecycleAgendaForPoints => {
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .chain(&g.corp.discard)
                    .filter(|p| p.id.card().kind == Kind::Agenda)
                    .map(|p| Action::Select(p.uid)),
            );
        }
        ScoreMatchingPower => {
            let points = g.piece(source).map(|p| p.power);
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| p.id.card().kind == Kind::Agenda && p.id.card().points == points)
                    .map(|p| Action::Select(p.uid)),
            );
        }
        DerezCopies(0) => {}
        DerezCopies(_) => out.extend(
            g.corp_targets()
                .filter(|p| p.rezzed && !g.fixed_installation(p))
                .map(|p| Action::Select(p.uid)),
        ),
        OrderTop(_) if g.corp.deck.len() < 2 => {}
        RevealToHq(n) | OrderTop(n) | FilterRd(n) => {
            // The revealed group is positional, but deck search menus are sorted by print.
            let mut picks: Vec<_> = g.corp.deck.iter().take(n.into()).collect();
            picks.sort_by_key(|p| p.id.name());
            out.extend(picks.into_iter().map(|p| Action::Select(p.uid)));
        }
        TrashOrReveal => {
            let start = out.len();
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .chain(g.corp.discard.iter().filter(|p| !p.faceup))
                    .map(|p| Action::Select(p.uid)),
            );
            if out.len() > start {
                out.push(Action::Answer(false));
            }
        }
        TrashEquipment(limit) => out.extend(
            g.installed_hardware_or_programs()
                .filter(|p| p.id.card().cost.unwrap_or_default() <= limit)
                .map(|p| Action::Select(p.uid)),
        ),
        TrashInstalledRunner => out.extend(g.rig.iter().map(|p| Action::Select(p.uid))),
        TrashRunnerUpTo(limit) => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().cost.is_some_and(|n| n <= limit))
                .map(|p| Action::Select(p.uid)),
        ),
        PayTrash => {
            if let Some(p) = g.piece(source) {
                out.extend(steal_targets(g, p.into()).map(|p| Action::Select(p.uid)));
            }
        }
        Installed { margin } => {
            if let Some(target) = target(g, source) {
                let start = out.len();
                out.extend(
                    installed(g, Some(source), target, margin).map(|p| Action::Select(p.uid)),
                );
                if target.optional && out.len() > start {
                    out.push(Action::Answer(false));
                }
            }
        }
        InstallInOtherRemote(previous) => {
            let start = out.len();
            if let Some(other) = other_remote(g, previous) {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .filter(|q| {
                            super::orders::install::fixed_price(g, source, q, other).is_some()
                        })
                        .map(|q| Action::Select(q.uid)),
                );
            }
            if out.len() > start {
                out.push(Action::Answer(false));
            }
        }
        Swap => out.extend(swappable(g).map(|q| Action::Select(q.uid))),
        SwapApproached => {
            let Some(trace7_cards::orders::Rule::ReplaceIce { archives, .. }) =
                orders::printed(g, source)
            else {
                return;
            };
            if approached(g).is_some() {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .chain(g.corp.discard.iter().filter(|_| *archives))
                        .filter(|p| p.id.card().kind == Kind::Ice)
                        .map(|p| Action::Select(p.uid)),
                );
                if !out.is_empty() {
                    out.push(Action::Answer(false));
                }
            }
        }
        SwapIn(uid) => out.extend(swap_choices(g, uid).map(|p| Action::Select(p.uid))),
        AdvanceRoot => {
            if let Some(site) = g.installed_site(source) {
                out.extend(site.root_contents().map(|p| Action::Select(p.uid)));
            }
        }
        AdvanceProtectingIce | OfferFirstAdvancement => {
            if let Some(site) = g.installed_site(source) {
                let first = effect == OfferFirstAdvancement;
                let start = out.len();
                out.extend(
                    site.ice
                        .iter()
                        .filter(|p| !first || p.advancement == 0)
                        .map(|p| Action::Select(p.uid)),
                );
                if first && out.len() > start {
                    out.push(Action::Answer(false));
                }
            }
        }
        BottomDrawn => {
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| g.this_turn.draw_batch.contains(p))
                    .map(|p| Action::Select(p.uid)),
            );
        }
        TopOfDeck | PutOnTop | ReturnTop | BottomHq | TrashFromHq => {
            out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid)));
            if matches!(effect, TrashFromHq)
                && !g.corp.hand.is_empty()
                && matches!(
                    orders::printed(g, source),
                    Some(trace7_cards::orders::Rule::TrashFromHq { optional: true, .. })
                )
            {
                out.push(Action::Answer(false));
            }
        }
        _ => out.extend([Action::Answer(true), Action::Answer(false)]),
    }
}

pub fn target(g: &Game, source: Uid) -> Option<&'static Target> {
    g.instruction_text(source)?.target()
}

pub(crate) fn steal_targets(g: &Game, agenda: crate::Source) -> impl Iterator<Item = &Piece> {
    use trace7_cards::{StealCards, StealRequirement};
    let cost = definition(agenda.print).map_or(StealRequirement::None, |d| d.steal_requirement);
    let grip = if cost.cards() == Some(StealCards::TrashGrip {}) {
        &g.runner.hand[..]
    } else {
        &[][..]
    };
    grip.iter().chain(
        cost.trash_target()
            .into_iter()
            .flat_map(move |rule| installed(g, Some(agenda.uid), rule, 0)),
    )
}

pub fn has_target(g: &Game, p: &Piece) -> bool {
    target(g, p.uid).is_some_and(|t| installed(g, Some(p.uid), t, 0).next().is_some())
}

/// A legal trace can succeed without doing anything. Use the same
/// selector as resolution and count only targets visible to the Corp.
pub(crate) fn empty_trace(g: &Game, p: &Piece, d: &trace7_cards::Definition) -> bool {
    matches!(d.play, [Effect::Trace(_)])
        && d.trace.is_some_and(|trace| {
            trace.only_stake(Effect::Corp(SelectCards(Installed { margin: 0 })))
        })
        && d.target().is_some_and(|t| {
            t.owner == Some(Runner) && !installed(g, Some(p.uid), t, 0).any(|p| p.faceup)
        })
        // The printed target can be absent while an independent reward
        // still fires on success. Runs also have their own observers.
        && g.active_run().is_none()
        && g.rezzed_root_observers(trace7_cards::Event::SuccessfulTrace).next().is_none()
}

pub(crate) fn has_play_target(g: &Game, t: &Target) -> bool {
    installed(g, None, t, 0).next().is_some()
}

fn installed<'a>(
    g: &'a Game,
    source: Option<Uid>,
    target: &'a Target,
    margin: i32,
) -> impl Iterator<Item = &'a Piece> {
    let origin = source.and_then(|id| g.piece(id)).map(|p| p.id);
    let sufficient = match target.destination {
        Destination::MoveAdvancement(count) => source
            .and_then(|id| g.piece(id))
            .is_some_and(|p| p.advancement >= i16::from(count)),
        _ => true,
    };
    // Follow the published target order. Each server contributes ice first.
    let (before, after) = g
        .rig
        .split_at(if target.runner_first { g.rig.len() } else { 0 });
    let all = (!target.remote_root).then(|| g.corp_targets());
    let roots = target.remote_root.then(|| g.remote_roots());
    before.iter()
        .chain(all.into_iter().flatten())
        .chain(roots.into_iter().flatten())
        .chain(after)
        .filter(move |p| {
            let card = p.id.card();
            sufficient && target.owner.is_none_or(|s| s == card.side)
                && (!matches!(target.destination, Destination::Trash { .. } | Destination::MatchTrashCost)
                    || !g.immune_to_trash(p))
                && !matches!(target.destination, Destination::MarkWhileRezzed { ice_subtype: Some(s) }
                    if !g.ice_has_type(p, s))
                && (target.eligible)(Candidate {
                    card,
                    source: Some(p.uid) == source,
                    same_print: origin == Some(p.id),
                    advanceable: g.advanceable(p),
                    advancement: p.advancement,
                    power: p.power,
                    can_score: !g.scoring_blocked() && !g.cannot_score(p.uid),
                    rezzed: p.rezzed,
                    attacked: attacked(g).is_some_and(|s| s.slot(p.uid).is_some()),
                    faceup: p.faceup,
                    runner_faction: &g.runner.identity.id.card().faction,
                    margin,
                    tags: g.effective_tags(),
                })
        })
}

pub fn approached(g: &Game) -> Option<Uid> {
    let r = g.run.as_ref()?;
    let ice = attacked(g)?.ice.get(r.position.checked_sub(1)?)?;
    (r.phase == Window::ApproachIce && r.ice == Some(ice.uid)).then_some(ice.uid)
}

pub(super) fn swap(g: &mut Game, source: Uid, outgoing: Uid, incoming: Uid) -> Result<()> {
    swap_install(g, source, outgoing, incoming, BreachEntry::New)
}

fn swap_install(
    g: &mut Game,
    source: Uid,
    outgoing: Uid,
    incoming: Uid,
    entry: BreachEntry,
) -> Result<()> {
    if g.piece(outgoing).is_some_and(|p| g.fixed_installation(p)) {
        return Ok(());
    }
    // The incoming card occupies the same slot without changing the number
    // of ice left to pass. Uninstalling disposes of any hosted programs.
    // CR 8.8.4b. Swapping an installed card with HQ preserves its host.
    enum Destination {
        Protecting(usize),
        Peer { host: Option<Uid>, ordinal: usize },
    }
    let text = g.instruction_text(source).ok_or("Missing swap source")?;
    let (site, destination, after) = match g.place(outgoing) {
        Some(Place::Server(site, slot)) => {
            let ordinal = site.ordinal(slot);
            let destination = match slot {
                Slot::Protecting(index) => Destination::Protecting(index),
                Slot::Root(_) => Destination::Peer {
                    host: None,
                    ordinal,
                },
            };
            let after = text
                .swap()
                .and_then(|rule| rule.after.as_ref())
                .map(|follow| follow.bind(&site.id, slot.protecting(), ordinal))
                .transpose()?;
            (site, destination, after)
        }
        Some(Place::InstalledOn(parent)) => {
            let site = g.installed_site(parent).ok_or("Missing swap host")?;
            let host = Some(parent);
            let ordinal = site
                .child_number(parent, outgoing)
                .ok_or("Missing hosted card")?;
            // A hosted card has no independent root or ice position to
            // announce. Preserve the same jack-out opportunity.
            let after = text
                .swap()
                .and_then(|rule| rule.after.as_ref())
                .map(|_| rule(OfferExit { purpose: true }));
            (site, Destination::Peer { host, ordinal }, after)
        }
        _ => return Err("Missing swap target"),
    };
    let server = site.id.clone();
    let archives = g.corp.discard.iter().any(|p| p.uid == incoming);
    // Only abilities explicitly exchanging with HQ disclose the old
    // slot outside the Corp's view, even if the outgoing ice was public.
    let announces_hq = !archives
        && !matches!(
            text.order_rule,
            Some(trace7_cards::orders::Rule::ReplaceIce { archives: true, .. })
        );
    let mut old = g.detach_for_replacement(outgoing)?;
    let previous = crate::Source::from(&old);
    let public = old.rezzed || old.faceup;
    if archives {
        old.faceup = public;
        old.rezzed = false;
        if !old.faceup {
            g.rotate(&mut old);
        }
        g.discard_card(old);
    } else {
        g.returned_card(
            old,
            previous,
            crate::Location::Installed(Some(server.clone())),
            public,
            false,
        );
    }
    let from = g.location_before_move(incoming);
    let known = from == crate::Location::Hand && g.announce_known_install(incoming);
    let mut next = g.take(incoming)?;
    let original = crate::Source::from(&next);
    g.begin_corp_installation(&mut next);
    if known {
        next.remember_installation();
    }
    let installed = crate::Source::from(&next);
    let site = g.server_mut(&server).ok_or("Missing attacked server")?;
    match destination {
        Destination::Protecting(index) => {
            site.ice.insert(index, next);
            if let Some(run) = &mut g.run {
                run.including_suspended(|r| {
                    if r.server == server {
                        r.replace_ice(previous, installed, &g.servers);
                    }
                });
            }
        }
        Destination::Peer { host, ordinal } => {
            next.host = host;
            site.insert_peer(ordinal, next);
        }
    }
    let receipt = g.record_install(installed, original, from, Some((previous, announces_hq)));
    // Install reactions resolve before the originating card resumes.
    if let Some(effect) = after {
        g.effects(Corp, source, &[effect])?;
    }
    crate::corp::install::Placement {
        uid: incoming,
        server,
        from_hq: !archives,
        created_remote: false,
    }
    .finish(g, receipt, entry)
}

pub(crate) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: Selection,
) -> Result<()> {
    use Action::{Answer, Select};
    match (effect, answer) {
        (SwapScored(None), Some(Select(uid))) => apply(g, source, None, SwapScored(Some(uid))),
        (SwapScored(Some(corp)), Some(Select(runner))) => g.swap_scores(corp, runner),
        (RecycleAgendas { limit, moved }, Some(choice)) => {
            if let Select(uid) = choice {
                let p = g.take(uid)?;
                g.reveal_by_corp(p.id);
                g.return_for_shuffle(p);
                if moved + 1 < limit && recyclable_agendas(g).next().is_some() {
                    return apply(
                        g,
                        source,
                        None,
                        RecycleAgendas {
                            limit,
                            moved: moved + 1,
                        },
                    );
                }
            } else if moved == 0 {
                return Ok(());
            }
            g.shuffle(Corp);
            Ok(())
        }
        (SearchMatching | SearchToHq | SearchToTop | SearchSubtype(_), choice) => {
            // An empty private search has no decision. It still continues
            // to the next subtype and shuffles once after the final search.
            if choice.is_none() && search_targets(g, source, effect).next().is_some() {
                return g.ask(Corp, Corp, source, rule(effect));
            }
            if let Some(Select(uid)) = choice {
                let mut p = g.take(uid)?;
                let reveal = g.reveal_from_rd(p.id);
                if effect == SearchToTop {
                    p.faceup = false;
                    g.rotate(&mut p);
                    g.shuffle(Corp);
                    g.corp.deck.insert(0, p);
                    return Ok(());
                }
                g.give_revealed_to_hand(p, crate::Location::Deck, reveal);
            }
            if let SearchSubtype(index) = effect
                && search_subtype(g, source, index + 1).is_some()
            {
                return apply(g, source, None, SearchSubtype(index + 1));
            }
            g.shuffle(Corp);
            Ok(())
        }
        (PenaltyFor(uid, penalty), Some(Answer(yes))) => {
            use trace7_cards::selection::Penalty::*;
            let present = if penalty == AccessOrLosePoint {
                g.corp_targets().any(|p| p.uid == uid)
            } else {
                g.rig.iter().any(|p| p.uid == uid)
            };
            if !present {
                return Err("Missing penalty target");
            }
            match (penalty, yes) {
                (AccessOrLosePoint, true) => run::access_installed(g, uid),
                (AccessOrLosePoint, false) => {
                    let mut card = g.take(source)?;
                    card.score_value = Some(-1);
                    g.add_to_score_area(card, Runner, false)
                }
                (TrashOrMeat(_), true) => g.trash_by(Runner, uid),
                (TrashOrMeat(n), false) => g.effects(
                    Corp,
                    source,
                    &[Effect::Damage(
                        trace7_cards::behavior::Damage::Meat,
                        n.into(),
                    )],
                ),
                (TagsOrStack(n), true) => g.tag(n.into()),
                (TagsOrStack(_), false) => {
                    g.return_to_stack(uid, false)?;
                    Ok(())
                }
            }
        }
        (TagToPreventTrash, Some(Answer(yes))) => {
            if !g.rig.iter().any(|p| p.uid == source) {
                return Err("Missing prevention target");
            }
            if yes {
                g.tag(1)
            } else {
                g.trash_installed(Some(Corp), source)
            }
        }
        (TrashKinds { kind, next }, selection) => {
            if let Some(Select(uid)) = selection {
                g.selected.push(uid);
            } else if g
                .rig
                .iter()
                .any(|p| p.faceup && p.id.card().kind == kind && !g.selected.contains(&p.uid))
            {
                return g.ask(Corp, Corp, source, rule(effect));
            }
            if let Some(kind) = next {
                return apply(g, source, None, TrashKinds { kind, next: None });
            }
            // Preserve the whole simultaneous selection until each protection
            // offer resolves. An unprotected target must not leave early.
            let targets = std::mem::take(&mut g.selected);
            let batch = crate::runner::protect::Batch::selected(g, Corp, targets);
            g.queue
                .push(crate::effects::Task::ProtectRig(Box::new(batch)));
            Ok(())
        }
        (BottomAgenda { archives }, Some(choice)) => {
            let selected = if let Select(uid) = choice {
                let p = g.take(uid)?;
                g.reveal_by_corp(p.id);
                Some(p)
            } else {
                None
            };
            if !archives {
                g.shuffle(Corp);
            }
            if let Some(mut p) = selected {
                p.faceup = false;
                g.rotate(&mut p);
                g.corp.deck.push(p);
            }
            Ok(())
        }
        (TraceForRequirement(uid), Some(Answer(true))) => {
            let bid = trace7_cards::trace::Bid {
                base: g.requirement(g.piece(uid).ok_or("Missing agenda")?),
                ..trace7_cards::trace::Bid::ABILITY
            };
            crate::trace::begin_at(g, source, bid)
        }
        (JackOutOrCore(_), None) => {
            if g.run.as_ref().is_some_and(|r| r.phase != Window::RunEnd) {
                g.ask(Runner, Corp, source, rule(effect))?;
            }
            Ok(())
        }
        (JackOutOrCore(n), Some(Answer(true))) => g.offer_damage(
            Some(source),
            usize::from(n),
            trace7_cards::behavior::Damage::Core,
            crate::prevention::After::Continue,
        ),
        (JackOutOrCore(_), Some(Answer(false))) => {
            g.effects(Corp, source, &[Effect::OnceJackedOut])?;
            run::jack_out(g)
        }
        (OutsideRdAmount, None) => {
            if !g.corp.deck.iter().any(|p| p.uid == source) {
                super::orders::choose_amount(g, source)?;
            }
            Ok(())
        }
        (DamageOrPoints { .. }, None) => g.ask(Runner, Corp, source, rule(effect)),
        (DamageOrPoints { damage, points }, Some(Answer(take_damage))) => {
            if take_damage {
                return g.offer_damage(
                    Some(source),
                    damage as usize,
                    trace7_cards::behavior::Damage::Net,
                    crate::prevention::After::Continue,
                );
            }
            let archived = g.corp.discard.iter().any(|p| p.uid == source);
            if g.accessed_card() == Some(source) {
                run::finish_access(g, source)?;
            }
            let mut p = g.detach(source)?;
            p.rezzed = false;
            p.faceup = true;
            p.score_value = Some(points);
            g.add_to_score_area(p, Runner, archived)
        }
        (ShuffleExcept { spend, per_card }, None) => {
            crate::pay::demand(g, spend)?;
            g.shuffle_except(Corp, (spend / per_card) as usize);
            Ok(())
        }
        (TrashProgramToExit, None) => g.ask(Runner, Corp, source, rule(effect)),
        (TrashProgramToExit, Some(Select(uid))) => g.trash_as_cost(uid),
        (DestroyServer, None) => {
            let targets: Vec<_> = attacked(g)
                .into_iter()
                .flat_map(|s| s.root_contents().chain(&s.ice))
                .filter(|p| !g.immune_to_trash(p))
                .map(|p| p.uid)
                .collect();
            g.effects(Corp, source, &[rule(TraceDestroyed(targets.len() as i16))])?;
            g.trash_corp_group(Corp, targets, false)
        }
        (TraceDestroyed(base), None) => crate::trace::begin_at(
            g,
            source,
            trace7_cards::trace::Bid {
                base,
                ..trace7_cards::trace::Bid::ABILITY
            },
        ),
        (OfferRootSwap, Some(Answer(true))) => {
            g.effects(Corp, source, &[rule(SwapRoot(None))])?;
            g.trash_corp_cost(source)
        }
        (SwapRoot(None), Some(Select(uid))) => apply(g, source, None, SwapRoot(Some(uid))),
        (SwapRoot(Some(old)), Some(Select(next))) => {
            if !root_replacements(g, old).any(|p| p.uid == next) {
                return Err("Invalid root replacement");
            }
            g.effects(Corp, source, &[rule(OfferExit { purpose: false })])?;
            if g.corp.hand.iter().any(|p| p.uid == next) {
                swap(g, source, old, next)
            } else if g.piece(next).is_some_and(|p| p.id.card().kind == Kind::Ice) {
                crate::runner::swap_ice(g, Corp, old, next)
            } else {
                super::orders::exchange_non_ice(g, old, next)
            }
        }
        (ReplaceOnApproach, Some(Select(next))) => {
            let old = approached(g).ok_or("Missing ice")?;
            g.run.as_mut().ok_or("Missing run")?.mark_used(source);
            g.effects(Corp, source, &[rule(OfferExit { purpose: true })])?;
            swap(g, source, old, next)
        }
        (SwapOnAccess, Some(Select(next))) => {
            if !access_replacements(g, source).any(|p| p.uid == next) {
                return Err("Invalid access replacement");
            }
            let counters = g.piece(source).ok_or("Missing accessed card")?.advancement;
            let direct = g.run.as_ref().is_some_and(|r| r.breach.single_access);
            run::finish_access(g, source)?;
            if direct {
                g.effects(Corp, source, &[rule(AccessReplacement(next))])?;
            }
            g.piece_mut(next).ok_or("Missing card in HQ")?.advancement = counters;
            swap_install(g, source, source, next, BreachEntry::ReplacingAccess)
        }
        (IncludeInBreach | IncludeReplacement, Some(Answer(include))) => {
            g.include_in_breach(source, include)
        }
        (AccessReplacement(uid), None) => {
            if g.installed().any(|p| p.uid == uid) {
                g.ask(Runner, Corp, source, rule(effect))
            } else {
                Ok(())
            }
        }
        (AccessReplacement(uid), Some(Answer(true))) => run::access_installed(g, uid),
        (WakeIce(discount), Some(Select(uid))) => {
            let cost = g
                .corp_targets()
                .find(|p| p.uid == uid && p.host == Some(source) && p.id.card().kind == Kind::Ice)
                .and_then(|p| g.discounted_rez_cost(p, discount))
                .ok_or("Unavailable hosted ice")?;
            g.effects(Corp, source, &[rule(EncounterHosted(uid))])?;
            g.begin_rez(uid, cost)
        }
        (EncounterHosted(uid), None) => {
            if g.corp_targets()
                .any(|p| p.uid == uid && p.rezzed && p.host == Some(source))
                && let Some(run) = g.run.as_mut()
            {
                run.defer_trash(source, uid, g.queue.origin());
                return run::encounter_ice(g, uid);
            }
            Ok(())
        }
        (InterruptRez, None) if g.piece(source).is_some_and(|p| p.rezzed) => {
            if let Some(choice) = g.intervention(source) {
                apply(g, source, None, choice)
            } else {
                Ok(())
            }
        }
        (InterruptRez, Some(Answer(true))) => {
            let cost = g
                .piece(source)
                .and_then(|p| g.discounted_rez_cost(p, 0))
                .ok_or("Missing rez interrupt")?;
            g.effects(Corp, source, &[rule(InterruptRez)])?;
            g.begin_rez(source, cost)
        }
        (ExposureCost(cost), Some(Action::CorpChoice(super::orders::Choice::Amount(paid)))) => {
            g.prevent_exposure(source, cost, paid)
        }
        (ProtectBreak, Some(Action::CorpChoice(super::orders::Choice::Amount(index)))) => {
            let id = g
                .run
                .as_ref()
                .and_then(|r| r.row_id(index as usize))
                .ok_or("Missing protected subroutine")?;
            g.protect_break_row(id)?;
            g.trash_by(Corp, source)
        }
        (
            PreserveAdvancement {
                target: None,
                counters,
            },
            Some(Select(uid)),
        ) => apply(
            g,
            source,
            None,
            PreserveAdvancement {
                target: Some(uid),
                counters,
            },
        ),
        (
            PreserveAdvancement {
                target: Some(uid),
                counters,
            },
            Some(Action::CorpChoice(super::orders::Choice::Amount(n))),
        ) if (0..=counters).contains(&n) => g.place_advancement(uid, n),
        (PreventNetForCredits(gain), Some(Answer(true))) => {
            g.prevent_net(source, 1)?;
            g.add_power(source, 1)?;
            g.card_gain(source, Corp, gain)
        }
        (ReplaceNetWithCore(price), Some(Answer(true))) => {
            g.pay(Corp, price)?;
            g.prevent_net(source, usize::MAX)?;
            g.damage_from(source, 1, trace7_cards::behavior::Damage::Core)
        }
        (OfferRun(None), Some(Action::Runner(crate::runner::Choice::Assign(Some(site))))) => {
            let central = match site.as_str() {
                "hq" => trace7_cards::Central::Hq,
                "rd" => trace7_cards::Central::Rd,
                "archives" => trace7_cards::Central::Archives,
                _ => return Err("Not a central server"),
            };
            let server = g.server(&site).ok_or("Missing run target")?;
            // A charge already prompts the Runner. Do not ask twice.
            if !run::fees::quote(g, server).free() || run::fees::score_toll(g, server).is_some() {
                apply(g, source, Some(Answer(true)), OfferRun(Some(central)))
            } else {
                g.ask(Runner, Corp, source, rule(OfferRun(Some(central))))
            }
        }
        (OfferRun(Some(central)), Some(Answer(yes))) => {
            let site = central.id();
            if !yes || !crate::runner::targets(g, trace7_cards::Target::Any).any(|s| s == site) {
                return g.trigger(source, Event::RunRefused);
            }
            run::start(
                g,
                site,
                Some(source),
                trace7_cards::Run {
                    no_jack_out: true,
                    ..trace7_cards::Run::ANY
                },
            )
        }
        (CopyRunnerScored, Some(Select(uid))) => g.copy_scored_text(source, uid),
        (RezToFire, Some(Select(uid))) => {
            // A rez can open several nested choices and even derez the ice.
            // Re-read its actual rows only when all of those have settled.
            g.effects(Corp, uid, &[rule(OptionalFireIce)])?;
            g.rez_free(uid)
        }
        (ChooseFiringIce, Some(Select(uid))) => apply(g, uid, None, FireIce),
        (RevealArchivedIce, Some(Select(uid))) => {
            let p = g.piece_mut(uid).ok_or("Missing ice")?;
            p.faceup = true;
            let print = p.id;
            g.reveal_by_corp(print);
            apply(g, uid, None, FireIce)
        }
        (
            FireIce | OptionalFireIce,
            Some(Action::CorpChoice(super::orders::Choice::Subroutine(index))),
        ) => run::fire_external(g, source, index),
        (FireAndTrash(ice), Some(Action::CorpChoice(super::orders::Choice::Subroutine(row)))) => {
            // Before-encounter reactions can add or remove arrows. The decision
            // identifies the instruction before those reactions and the trash.
            let card = g.piece(ice).ok_or("Missing ice")?;
            let instruction = run::live_subroutines(g, card)
                .nth(row.into())
                .and_then(|sub| trace7_cards::ice::Template::capture(card.id, sub.label))
                .ok_or("Missing subroutine")?;
            g.run
                .as_mut()
                .ok_or("Missing encounter")?
                .encounter_prevented = false;
            g.effects(
                Corp,
                source,
                &[rule(ConfirmFire {
                    ice,
                    row,
                    instruction,
                })],
            )?;
            crate::runner::notify_on(g, Event::BeforeEncounterAbility, Some(ice))
        }
        (
            ConfirmFire {
                ice,
                row,
                instruction,
            },
            Some(Answer(true)),
        ) => {
            let run = g.run.as_ref().ok_or("Missing encounter")?;
            g.queue.push(crate::effects::Task::FireCaptured {
                owner: run.owner,
                ice,
                row,
                instruction,
            });
            g.trash_by(Corp, ice)
        }
        (UninstallBreaker, Some(Answer(true))) => {
            g.effects(Corp, source, &[rule(BottomUsedBreaker)])?;
            g.trash_corp_cost(source)
        }
        (BottomUsedBreaker, Some(Select(uid))) => {
            g.return_to_stack(uid, true)?;
            Ok(())
        }
        (PeekForSwap(top), Some(Answer(true))) => {
            g.look_at_top(Corp, Corp, top.into(), false);
            apply(g, source, None, SwapWithRd { top, chosen: None })
        }
        (SwapWithRd { top, chosen: None }, Some(Select(uid))) => apply(
            g,
            source,
            None,
            SwapWithRd {
                top,
                chosen: Some(uid),
            },
        ),
        (
            SwapWithRd {
                top,
                chosen: Some(rd),
            },
            Some(Select(uid)),
        ) => {
            let index = g
                .corp
                .deck
                .iter()
                .take(top.into())
                .position(|p| p.uid == rd)
                .ok_or("Card no longer in the inspected group")?;
            let to_hand = g.take(rd)?;
            g.give_to_hand(to_hand, crate::Location::Deck);
            if g.hand_to_deck(uid, false)? {
                // Restore the occupied slot without exposing its depth.
                g.corp.deck[..=index].rotate_left(1);
            }
            Ok(())
        }
        (BoostIce { power: 0, .. }, Some(Select(uid))) => {
            apply(g, source, None, PayToBoostIce(uid))
        }
        (BoostIce { power, .. }, Some(Select(uid))) => {
            g.spend_power(source, power)?;
            g.turn_effects
                .power_boosts
                .push(crate::installation::PowerBoost::new(uid, source));
            Ok(())
        }
        (PayToBoostIce(uid), Some(Action::CorpChoice(super::orders::Choice::Amount(n)))) => {
            if !(0..=g.corp.credits).contains(&n) {
                return Err("Invalid boost");
            }
            g.pay(Corp, n)?;
            g.queue_on_installation(source, uid, |ice| Effect::TurnStrength(ice, n))?;
            g.trash_by(Corp, source)
        }
        (HostAndRez(discount), Some(Select(uid))) => {
            let key = format!("host/{}", g.handle(g.piece(source).ok_or("Missing host")?));
            g.effects(Corp, source, &[rule(RezHosted { uid, discount })])?;
            g.install_corp(uid, key, 0)
        }
        (RezHosted { uid, discount }, None) => {
            if let Some(price) = g
                .piece(uid)
                .filter(|p| p.host == Some(source))
                .and_then(|p| g.discounted_rez_cost(p, discount))
            {
                g.begin_rez(uid, price)?;
            }
            Ok(())
        }
        (OptionalRez { uid, discount }, Some(Answer(true))) => {
            let price = g
                .corp_targets()
                .find(|p| p.uid == uid)
                .and_then(|p| g.discounted_rez_cost(p, discount))
                .ok_or("Cannot rez")?;
            g.begin_rez(uid, price)
        }
        (ExchangeIce(None), Some(Select(uid))) => apply(g, source, None, ExchangeIce(Some(uid))),
        (ExchangeIce(Some(first)), Some(Select(second))) => {
            crate::runner::swap_ice(g, crate::Side::Corp, first, second)
        }
        (ScoreByAdvancement, Some(Select(uid))) => {
            g.reveal_by_corp(g.piece(uid).ok_or("Missing agenda")?.id);
            g.award(uid, Corp)
        }
        (ReturnInstalled | ReturnForInstall, Some(Select(uid))) => {
            g.return_to_hand(uid).map(|_| ())
        }
        (OfferPaidRootAdvancement(cost), Some(Select(uid))) => g.pay_for_placement(uid, cost, 1),
        (InstallDrawn(uid), Some(Answer(true))) => {
            super::orders::install::choose(g, source, uid, trace7_cards::Origin::Hand)
        }
        (InstallDrawnIce { uid, discount }, Some(Answer(true))) => {
            let (server, fee) =
                drawn_destination(g, source, uid, discount).ok_or("Missing destination")?;
            g.reveal_by_corp(g.piece(uid).ok_or("Missing drawn card")?.id);
            g.install_revealed(uid, server, fee)
        }
        (SwapDrawn(uid), Some(Select(other))) => g.swap_drawn(source, uid, other),
        (RevealGrip, Some(Answer(true))) => {
            g.reveal_grip_by_corp();
            apply(g, source, None, TrashRevealedGrip)
        }
        (TrashRevealedGrip, Some(Select(uid))) => g.trash_by(Corp, uid),
        (SwapHere(ice), Some(Select(other))) => {
            crate::runner::swap_ice(g, crate::Side::Corp, ice, other)
        }
        (TrashToRepeat(ice), Some(Answer(true))) => {
            run::at_pass::queue_reapproach(g, source, ice)?;
            g.trash_by(Corp, source)
        }
        (DerezToBoost { ice, amount }, Some(Select(other))) => {
            let serial = g.serial;
            let p = g.piece_mut(source).ok_or("Missing source")?;
            p.used = Some(serial);
            let id = p.id;
            let handle = g.handle(g.piece(source).ok_or("Missing source")?);
            g.derez(other)?;
            if let Some(run) = &mut g.run {
                run.run_effects_mut()
                    .ice_boosts
                    .push((handle, id, ice, amount));
                g.strengthen_ice_for_run(ice, amount, false);
            }
            Ok(())
        }
        (EncounterLocalIce, Some(Select(ice))) => {
            g.effects(Corp, source, &[Effect::EncounterIce(ice)])?;
            g.trash_by(Corp, source)
        }
        (RevealCopyToEncounter(ice), Some(Select(uid))) => {
            let print = g.piece(uid).ok_or("Missing copy")?.id;
            g.reveal_by_corp(print);
            g.effects(Corp, source, &[Effect::EncounterIce(ice)])?;
            g.trash_private_card(uid)
        }
        (ReturnFromArchives, Some(Answer(true))) => {
            let mut p = g.take(source)?;
            if !p.faceup {
                g.reveal_by_corp(p.id);
            }
            p.faceup = false;
            g.rotate(&mut p);
            g.corp.hand.push(p);
            Ok(())
        }
        (InstallFromArchives, Some(Answer(true))) => g.ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::DestinationFor {
                source,
                except_root: None,
            })),
        ),
        (ChooseRez(discount), Some(Select(uid))) => {
            let cost = g
                .piece(uid)
                .and_then(|p| g.discounted_rez_cost(p, discount))
                .ok_or("Cannot rez")?;
            g.begin_rez(uid, cost)
        }
        (ChooseTransferDestination, Some(Select(uid))) => apply(
            g,
            source,
            None,
            Transfer {
                from: None,
                to: Some(uid),
            },
        ),
        (Transfer { from: None, to }, Some(Select(uid))) => apply(
            g,
            source,
            None,
            Transfer {
                from: Some(uid),
                to,
            },
        ),
        (
            Transfer {
                from: Some(from),
                to: None,
            },
            Some(Select(uid)),
        ) => {
            if matches!(
                orders::printed(g, source),
                Some(trace7_cards::orders::Rule::Transfer {
                    amount_limit: Some(_),
                    ..
                })
            ) {
                return apply(
                    g,
                    source,
                    None,
                    Transfer {
                        from: Some(from),
                        to: Some(uid),
                    },
                );
            }
            g.move_advancement(from, uid, 1)
        }
        (MoveToRezzedIce(to), Some(Action::CorpChoice(super::orders::Choice::Amount(n)))) => {
            g.move_advancement(source, to, n)
        }
        (
            Transfer {
                from: Some(from),
                to: Some(to),
            },
            Some(Action::CorpChoice(super::orders::Choice::Amount(n))),
        ) => g.move_advancement(from, to, n),
        (OfferAdvancement, Some(Select(uid))) => g.place_advancement(uid, 1),
        (SpendAgenda, Some(Select(uid))) => g.spend_agenda(uid, 1),
        (ForfeitForRez { count, per_point }, Some(Select(uid))) => {
            let points = g
                .corp
                .forfeitable_agendas()
                .find(|p| p.uid == uid)
                .ok_or("Missing agenda")?
                .id
                .card()
                .points
                .unwrap_or(0);
            g.effects(
                Corp,
                source,
                &[rule(DiscountedIce {
                    left: count,
                    discount: per_point * points,
                })],
            )?;
            g.forfeit(uid)
        }
        (DiscountedIce { left, discount }, Some(Select(uid))) => {
            let cost = g
                .piece(uid)
                .and_then(|p| g.discounted_rez_cost(p, discount))
                .ok_or("Cannot rez ice")?;
            if left > 1 {
                g.effects(
                    Corp,
                    source,
                    &[rule(DiscountedIce {
                        left: left - 1,
                        discount,
                    })],
                )?;
            }
            g.begin_rez(uid, cost)
        }
        (AwardAdvancement { total, remaining }, Some(choice)) => {
            if remaining > 1 {
                g.effects(
                    Corp,
                    source,
                    &[rule(AwardAdvancement {
                        total,
                        remaining: remaining - 1,
                    })],
                )?;
            }
            if let Select(uid) = choice {
                g.place_advancement(uid, 1)?;
            }
            Ok(())
        }
        (PaidTransaction, Some(Select(uid))) => {
            if !g
                .corp
                .discard
                .iter()
                .any(|p| p.uid == uid && p.id.card().has_subtype("transaction"))
            {
                return Err("Transaction is no longer playable");
            }
            g.play_granted_operation(uid, SelectCards(effect))
        }
        (ArchiveOperation | GrantedPlay, Some(Select(uid))) => {
            g.play_granted_operation(uid, SelectCards(effect))
        }
        (Alliance, None) => {
            let mut offers = Vec::new();
            options(g, source, effect, &mut offers);
            if offers == [Answer(false)] {
                g.shuffle(Corp);
                Ok(())
            } else {
                g.ask(Corp, Corp, source, rule(effect))
            }
        }
        (Alliance, Some(Answer(false))) => {
            g.shuffle(Corp);
            Ok(())
        }
        (Alliance, Some(Select(uid))) => {
            if g.piece(uid)
                .is_some_and(|p| p.id.card().kind == Kind::Operation)
            {
                let p = g.take(uid)?;
                g.reveal_by_corp(p.id);
                g.corp.resolving.push(p);
                g.shuffle(Corp);
                g.play_granted_operation(uid, SelectCards(effect))
            } else {
                super::orders::install::choose(g, source, uid, trace7_cards::Origin::Deck)
            }
        }
        (SpendForAgenda, None) => {
            let mut costs = agenda_prices(g, source);
            let Some(first) = costs.next() else {
                return Ok(());
            };
            let choose = costs.any(|n| n != first);
            drop(costs);
            if choose {
                g.ask(Corp, Corp, source, rule(SpendForAgenda))
            } else {
                apply(
                    g,
                    source,
                    Some(Action::CorpChoice(super::orders::Choice::Amount(first))),
                    SpendForAgenda,
                )
            }
        }
        (SpendForAgenda, Some(Action::CorpChoice(super::orders::Choice::Amount(n)))) => {
            if !agenda_prices(g, source).any(|price| price == n) {
                return Err("Invalid agenda payment");
            }
            let caller = g.before_cost();
            if n > 0 {
                g.spend_power_for(source, n, None)?;
            }
            caller.defer_effects(g, |g| g.effects(Corp, source, &[rule(ProtectAgenda(n))]))
        }
        (ProtectAgenda(paid), Some(Select(uid))) => {
            let print = g
                .corp
                .hand
                .iter()
                .find(|p| p.uid == uid && agenda_price(p) == Some(paid))
                .ok_or("Missing paid agenda")?
                .id;
            g.reveal_by_corp(print);
            g.protect_title_this_turn(print);
            Ok(())
        }
        (RevealToProtect | ProtectCopies(_), Some(Select(uid))) => {
            let id = g
                .corp
                .hand
                .iter()
                .find(|p| p.uid == uid)
                .ok_or("Missing copy in HQ")?
                .id;
            let by = crate::Source::from(g.piece(source).ok_or("Missing source")?);
            if let ProtectCopies(cost) = effect {
                g.spend_power(source, cost)?;
            }
            g.reveal_by_corp(id);
            g.run.as_mut().ok_or("Missing run")?.protect_print(id, by);
            Ok(())
        }
        (RevealAndProtect, Some(Select(uid))) => {
            let print = g
                .corp
                .hand
                .iter()
                .find(|p| p.uid == uid && p.id.card().kind == Kind::Agenda)
                .ok_or("Missing agenda")?
                .id;
            let cost = u8::try_from(print.card().points.unwrap_or(0))
                .map_err(|_| "Invalid agenda value")?;
            if cost != 0 {
                g.spend_power(source, cost)?;
            }
            g.reveal_by_corp(print);
            g.protect_title_this_turn(print);
            Ok(())
        }
        (RecycleAgendaForPoints, Some(Select(uid))) => {
            let mut p = g.take(uid)?;
            g.reveal_by_corp(p.id);
            g.card_gain(source, Corp, p.id.card().points.unwrap_or(0))?;
            p.faceup = false;
            g.rotate(&mut p);
            g.corp.deck.insert(0, p);
            g.shuffle(Corp);
            if g.piece(source).is_some_and(|s| s.power == 0) {
                g.trash_by(Corp, source)?;
            }
            Ok(())
        }
        (ScoreMatchingPower, Some(Select(uid))) => {
            let mut agenda = g.take(uid)?;
            agenda.faceup = true;
            g.add_to_score_area(agenda, Corp, false)
        }
        (DerezCopies(n), Some(Select(uid))) if n > 0 => {
            if n > 1 {
                g.effects(Corp, source, &[rule(DerezCopies(n - 1))])?;
            }
            g.derez(uid)
        }
        (RevealToHq(n) | OrderTop(n), Some(Select(uid))) => {
            if !g.corp.deck.iter().take(n.into()).any(|p| p.uid == uid) {
                return Err("Card outside revealed group");
            }
            let p = g.take(uid)?;
            if matches!(effect, RevealToHq(_)) {
                g.give_to_hand(p, crate::Location::Deck);
            } else {
                g.place_in_deck(p, false);
            }
            Ok(())
        }
        (FilterRd(n), Some(Select(uid))) => {
            let index = g
                .corp
                .deck
                .iter()
                .take(n.into())
                .position(|p| p.uid == uid)
                .ok_or("Missing R&D target")?;
            g.record_occurrence(crate::Occurrence::RdTrashDepth(index + 1));
            let count = g.corp.deck.len().min(n.into());
            g.trash_installed(Some(Corp), uid)?;
            for _ in 0..Selection::kept_after_filter(count) {
                let card = g.corp.deck.remove(0);
                g.give_to_hand(card, crate::Location::Deck);
            }
            Ok(())
        }
        (OfferFaceup, Some(Answer(true))) => {
            g.disclose();
            g.piece_mut(source).ok_or("Missing install target")?.faceup = true;
            Ok(())
        }
        (TrashOrReveal, Some(Select(uid))) => {
            let Some(trace7_cards::orders::Rule::TrashOrReveal { trash, reveal, .. }) =
                orders::printed(g, source)
            else {
                return Err("Missing HQ or Archives instructions");
            };
            if g.corp.hand.iter().any(|p| p.uid == uid) {
                g.effects(Corp, source, trash)?;
                g.trash_installed(Some(Corp), uid)
            } else {
                let p = g
                    .corp
                    .discard
                    .iter_mut()
                    .find(|p| p.uid == uid && !p.faceup)
                    .ok_or("Missing facedown card")?;
                p.faceup = true;
                g.effects(Corp, source, reveal)
            }
        }
        (TrashEquipment(_), Some(Select(uid))) => g.trash_by(Runner, uid),
        (TrashEquipment(limit), None) => {
            if g.installed_hardware_or_programs()
                .any(|p| p.id.card().cost.unwrap_or_default() <= limit)
            {
                g.ask(Runner, Corp, source, rule(effect))?;
            }
            Ok(())
        }
        (TrashInstalledRunner, Some(Select(uid))) => g.trash_by(Corp, uid),
        (TrashRunnerUpTo(limit), Some(Select(uid))) => {
            if !g
                .rig
                .iter()
                .any(|p| p.uid == uid && p.faceup && p.id.card().cost.is_some_and(|n| n <= limit))
            {
                return Err("Invalid trash target");
            }
            g.trash_installed(Some(Corp), uid)
        }
        (PayTrash, Some(Select(uid))) => {
            let card = g.piece(source).ok_or("Missing cost source")?;
            if !steal_targets(g, card.into()).any(|p| p.uid == uid) {
                return Err("Invalid cost target");
            }
            g.trash_as_cost(uid)
        }
        (Installed { margin }, Some(Select(uid))) => {
            let target = target(g, source).ok_or("Missing target rule")?;
            let p = installed(g, Some(source), target, margin)
                .find(|p| p.uid == uid)
                .ok_or("Invalid installed target")?;
            match target.destination {
                Destination::RevealAndTrash => {
                    let revealed = p.id;
                    g.reveal_by_corp(revealed);
                    g.effects(
                        Corp,
                        source,
                        &[Effect::Corp(Orders(trace7_cards::Orders::ChooseAmount))],
                    )?;
                    g.trash_by(Corp, uid)?;
                }
                Destination::Trash { .. } => g.trash_installed(Some(Corp), uid)?,
                Destination::MatchTrashCost => {
                    let limit = p.id.card().cost.unwrap_or(0);
                    g.effects(Corp, source, &[rule(TrashRunnerUpTo(limit))])?;
                    g.trash_installed(Some(Corp), uid)?;
                }
                Destination::Score => g.award(uid, Corp)?,
                Destination::GrantSubroutine => {
                    if p.rezzed {
                        run::grant_from(g, source, uid, 1)?;
                    }
                }
                Destination::TrashAsCost => g.trash_corp_cost(uid)?,
                Destination::ReturnToRd => {
                    if let Some(mut piece) = g.leave_play(uid)? {
                        g.rotate(&mut piece);
                        piece.faceup = false;
                        piece.rezzed = false;
                        g.corp.deck.insert(0, piece);
                    }
                }
                Destination::MarkWhileRezzed { .. } => {
                    if g.piece(source).is_some_and(|p| p.rezzed) {
                        g.rez_marks.push((source, uid));
                        crate::runner::enforce_memory(g);
                    }
                }
                Destination::MoveAdvancement(count) => {
                    g.move_advancement(source, uid, i16::from(count))?;
                }
                Destination::AdvanceAndLock(count) => {
                    g.piece(uid).ok_or("Missing advancement target")?;
                    g.block_scoring(source, Some(uid));
                    g.place_advancement(uid, i16::from(count))?;
                }
                Destination::SpendAdvancementFor(income) => {
                    g.spend_advancement(uid, 1)?;
                    g.card_gain(source, Corp, income)?;
                }
                Destination::PayToAdvance(cost) => {
                    g.pay_for_placement(uid, i16::from(cost), 1)?;
                }
                Destination::TrashForStrength(amount) => {
                    // A reaction to the trash may ask another question
                    // before the ice's strength can change.
                    if let Some(bound) = crate::effects::IceBonus::current(g, source) {
                        g.queue.push(crate::effects::Task::StrengthenIce {
                            source,
                            amount,
                            bound: Some(bound),
                        });
                    }
                    g.trash_installed(Some(Corp), uid)?;
                }
                Destination::Advance(amount) => {
                    let count = amount(
                        g.piece(source)
                            .ok_or("Missing advancement source")?
                            .advancement,
                    );
                    g.place_advancement(uid, i16::from(count))?;
                }
                Destination::OfferCounters(kind, max) => {
                    let instruction = trace7_cards::Orders::PlaceCounters(kind, max);
                    g.ask(
                        Corp,
                        Corp,
                        uid,
                        Effect::Corp(CorpEffect::Orders(instruction)),
                    )?;
                }
                Destination::TrashFor(_)
                | Destination::TrashForQuoted(_)
                | Destination::TrashForCost => {
                    let income = match target.destination {
                        Destination::TrashFor(n) | Destination::TrashForQuoted(n) => n,
                        _ => g.trash_cost(p).unwrap_or(0),
                    };
                    g.effects(Corp, source, &[Effect::Gain(income)])?;
                    g.trash_installed(Some(Corp), uid)?;
                }
                Destination::AdvancementCredits { per, trash } => {
                    let n = per.checked_mul(p.advancement).ok_or("Credit limit")?;
                    g.card_gain(source, Corp, n)?;
                    if trash {
                        g.trash_installed(Some(Corp), uid)?;
                    }
                }
                Destination::OfferPenalty(kind) => {
                    g.ask(Runner, Corp, source, rule(PenaltyFor(uid, kind)))?
                }
                Destination::TrashUnlessTag => g.ask(Runner, Corp, uid, rule(TagToPreventTrash))?,
                Destination::Stack | Destination::StackBottom | Destination::ShuffleIntoStack => {
                    let before = g.piece(uid).ok_or("Missing installed target")?;
                    let card = crate::Source::from(before);
                    let public = before.faceup;
                    let bottom = matches!(target.destination, Destination::StackBottom);
                    if g.return_to_stack(uid, bottom)? {
                        if matches!(target.destination, Destination::ShuffleIntoStack) {
                            g.shuffle(Runner);
                        } else if matches!(target.destination, Destination::Stack) {
                            g.record_occurrence(crate::Occurrence::DeckOrder {
                                side: Runner,
                                actor: Corp,
                                bottom: false,
                                public: public.then_some(card.print),
                            });
                        }
                    }
                }
                Destination::Grip => {
                    g.return_to_hand(uid)?;
                }
                Destination::Removed => {
                    g.remove_from_game(uid)?;
                }
            }
            Ok(())
        }
        (InstallInOtherRemote(previous), Some(Select(next))) => {
            let site = other_remote(g, previous)
                .ok_or("Missing alternate server")?
                .to_owned();
            super::orders::install_at(g, source, next, site, None)
        }
        (Swap, Some(Select(uid))) => g.ask(Corp, Corp, source, rule(SwapIn(uid))),
        (SwapIn(old), Some(Select(next))) => {
            if !swap_choices(g, old).any(|q| q.uid == next) {
                return Err("Invalid server swap");
            }
            swap(g, source, old, next)
        }
        (SwapApproached, Some(Select(next))) => {
            let old = approached(g).ok_or("Missing approached ice")?;
            swap(g, source, old, next)
        }
        (JackOut { .. } | OfferExit { .. }, None) => {
            if g.run
                .as_ref()
                .is_some_and(|r| !r.jack_locked() && r.can_afford_exit(g))
            {
                g.ask(Runner, Corp, source, rule(effect))?;
            }
            Ok(())
        }
        (JackOut { .. } | OfferExit { .. }, Some(Answer(true))) => run::jack_out(g),
        (TopOfDeck | PutOnTop | ReturnTop | BottomHq | BottomDrawn, Some(Select(uid))) => {
            g.hand_to_deck(uid, matches!(effect, BottomHq | BottomDrawn))?;
            if effect == TopOfDeck {
                g.ordered_placement(Corp, Corp, false, None);
            }
            Ok(())
        }
        (TrashFromHq, Some(Select(uid))) => {
            let Some(trace7_cards::orders::Rule::TrashFromHq { effects, .. }) =
                orders::printed(g, source)
            else {
                return Err("Missing HQ trash instruction");
            };
            // Let the cost's reactions settle before the next instruction
            // opens a target menu. Keep the continuation's original cause.
            let payment = g.before_cost();
            g.trash_installed(Some(Corp), uid)?;
            payment.defer_effects(g, |g| g.effects(Corp, source, effects))
        }
        (AdvanceRoot | AdvanceProtectingIce | OfferFirstAdvancement, Some(Select(uid))) => {
            g.place_advancement(uid, 1)?;
            Ok(())
        }
        (_, None) => {
            let mut choices = Vec::new();
            if let RevealToHq(n) = effect {
                g.reveal_rd(n.into());
            }
            if let FilterRd(n) = effect {
                g.look_at_top(Corp, Corp, n.into(), false);
            }
            options(g, source, effect, &mut choices);
            if choices.is_empty() {
                return Ok(());
            }
            g.ask(Corp, Corp, source, rule(effect))
        }
        (_, Some(Answer(false))) => Ok(()),
        _ => Err("Invalid Corp choice"),
    }
}
