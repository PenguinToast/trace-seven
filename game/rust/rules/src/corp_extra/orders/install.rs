//! Stage the physical copy separately from its destination. Replacements,
//! install reactions and any follow-up rez must finish before the next pick.
use super::*;
use crate::run;
use cards::orders::{Benefit, Filter, Install, InstallQuote, Installed, RezWaiver};

/// Validate saved work before re-entering the install pipeline. A chosen
/// copy can already have left play during an intervening reaction. Its
/// identity must still exist, but legality is rechecked at resolution.
pub(crate) fn validate(g: &Game, source: Uid, order: Orders) -> Result<()> {
    let invalid = "Invalid pending installation";
    let prior = |uid| g.piece(uid).is_some_and(|p| p.id.card().side == Corp);
    let known = match order {
        InstallSeveral {
            origin: HandTogether(previous),
            ..
        } => previous.is_none_or(|origin| match origin {
            InstallSite::Incoming(uid) => prior(uid),
            InstallSite::Bound {
                site: cards::selection::Site::Remote(n),
            } => n > 0 && n < g.next_remote,
            InstallSite::Bound { .. } => false,
        }),
        InstallPair {
            first: previous, ..
        } => previous.is_none_or(prior),
        InstallSeveral { .. } => true,
        FinishPair { first, second, .. } => prior(first) && second.is_none_or(prior),
        _ => return Ok(()),
    };
    if !known
        || !g
            .instruction_text(source)
            .is_some_and(|card| card.permits_install_progress(order))
    {
        return Err(invalid);
    }
    Ok(())
}

pub fn terms(g: &Game, source: Uid) -> &'static Install {
    g.instruction_text(source)
        .and_then(|d| d.install_order(g.corp.discard.iter().any(|p| p.uid == source)))
        .unwrap_or(&Install::DEFAULT)
}

fn sites<'a>(
    g: &'a Game,
    spec: &'static Install,
    p: &'a Piece,
    except_root: Option<cards::selection::Site>,
) -> impl Iterator<Item = (std::borrow::Cow<'a, str>, InstallQuote)> + 'a {
    use crate::corp::install::Destinations;
    let destination = if spec.remote || spec.new_remote || spec.unprotected || spec.except_attacked
    {
        Destinations::Servers
    } else {
        Destinations::Any
    };
    g.install_locations(p, destination)
        .filter(|(id, _)| !spec.unprotected || g.server(id).is_none_or(|s| s.ice.is_empty()))
        .filter(|(id, _)| !matches!(spec.filter, Filter::CentralIce) || run::central(id))
        .filter(|(id, _)| !spec.remote || !run::central(id))
        .filter(|(id, _)| !spec.new_remote || *id == "new")
        .filter(move |(id, _)| {
            (!spec.except_attacked || g.run.as_ref().is_none_or(|r| *id != r.server))
                && (p.id.card().kind == Kind::Ice
                    || except_root
                        .is_none_or(|site| cards::selection::Site::from_id(id) != Some(site)))
        })
        .filter_map(move |(id, full)| {
            let quote = spec.price.quote(full, g.designated_install_tax(&id));
            g.affordable_site(p.id, &id, quote.fee())
                .then_some((id, quote))
        })
}

/// The same location and price rules apply when an effect fixes the
/// destination and the player chooses only a physical card.
pub(in crate::corp_extra) fn fixed_price(
    g: &Game,
    source: Uid,
    piece: &Piece,
    server: &str,
) -> Option<i16> {
    let spec = terms(g, source);
    sites(g, spec, piece, None)
        .find(|(id, _)| *id == server)
        .map(|(_, quote)| quote.fee())
}

impl Game {
    /// A card pick commits the destination only when the instruction
    /// supplies it. Even a single legal destination can require an answer.
    pub(crate) fn fixed_order_install(&self, uid: Uid) -> Option<(&str, i16)> {
        let prompt = self.prompt?;
        let Effect::Corp(effect) = prompt.effect else {
            return None;
        };
        let site = match effect {
            CorpEffect::InstallAtSubject(target)
            | CorpEffect::Orders(InstallSeveral {
                origin: HandTogether(Some(target)),
                ..
            }) => crate::corp_extra::install_site(self, target)?,
            CorpEffect::Orders(InstallFrom(_) | InstallSeveral { .. } | InstallPair { .. })
                if terms(self, prompt.source).new_remote =>
            {
                "new"
            }
            CorpEffect::BuildRemote { previous, .. } => {
                return Some((crate::corp_extra::building_site(self, previous)?, 0));
            }
            _ => return None,
        };
        Some((
            site,
            fixed_price(self, prompt.source, self.piece(uid)?, site)?,
        ))
    }

    /// The incoming card is the only selection for a paired install.
    /// It already commits to the new remote at the printed install terms.
    pub(crate) fn fixed_new_install(&self, uid: Uid) -> Option<(&'static str, i16)> {
        let prompt = self.prompt?;
        let Effect::Corp(CorpEffect::Orders(InstallPair { .. })) = prompt.effect else {
            return None;
        };
        let piece = self.corp.hand.iter().find(|p| p.uid == uid)?;
        let site = "new";
        Some((site, fixed_price(self, prompt.source, piece, site)?))
    }
}

pub fn eligible(g: &Game, spec: &'static Install, p: &Piece) -> bool {
    let card = p.id.card();
    let allowed = match spec.filter {
        Filter::Any => true,
        Filter::Asset => card.kind == Kind::Asset,
        Filter::Agenda => card.kind == Kind::Agenda,
        Filter::NonAgenda => card.kind != Kind::Agenda,
        Filter::ExceptUpgrade => card.kind != Kind::Upgrade,
        Filter::Facedown => !p.faceup,
        Filter::Ice | Filter::CentralIce => card.kind == Kind::Ice,
        Filter::AssetOrUpgrade => matches!(card.kind, Kind::Asset | Kind::Upgrade),
        Filter::Barrier => card.kind == Kind::Ice && card.has_subtype("barrier"),
        Filter::RezzableSubtype(subtype) => {
            g.corp_has_type(p, subtype) && g.discounted_rez_cost(p, 0).is_some()
        }
        Filter::Root => card.kind != Kind::Ice,
    };
    // Search and reveal precede checking the restricted destinations.
    allowed
        && (matches!(spec.filter, Filter::CentralIce) || sites(g, spec, p, None).next().is_some())
}

/// A suggestion for a variable-cost sequence, never a ceiling. Only count
/// currently affordable cards and ordinary credits. Re-evaluate the real
/// costs and optional funding from the board at each installation.
pub(super) fn planned_installs(g: &Game, source: Uid) -> i16 {
    let spec = terms(g, source);
    if !matches!(spec.price, cards::orders::InstallPrice::Split(_)) {
        return 0;
    }
    let mut prices: Vec<_> = g
        .corp
        .hand
        .iter()
        .chain(&g.corp.discard)
        .filter(|p| eligible(g, spec, p))
        .filter_map(|p| g.discounted_rez_cost(p, 0))
        .collect();
    prices.sort_unstable();
    let mut funds = g.corp.credits;
    let mut count = 0;
    for price in prices {
        // Installation in an empty remote has no position cost.
        if funds - price <= count {
            break;
        }
        funds -= price;
        count += 1;
    }
    count
}

pub fn can_search(g: &Game, spec: &'static Install) -> bool {
    g.corp.deck.iter().any(|p| eligible(g, spec, p))
}

pub(super) fn options(g: &Game, source: Uid, origin: Origin, out: &mut Vec<Action>) {
    let spec = terms(g, source);
    let start = out.len();
    let pick = |p: &Piece| eligible(g, spec, p).then_some(Action::Select(p.uid));
    match origin {
        Hand | Origin::HandExceptRoot(_) | HandTogether(None) => {
            out.extend(g.corp.hand.iter().filter_map(pick))
        }
        HandTogether(Some(previous)) => {
            let Some(site) = crate::corp_extra::install_site(g, previous) else {
                return;
            };
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| sites(g, spec, p, None).any(|(id, _)| id == site))
                    .filter_map(pick),
            );
        }
        Archives => out.extend(g.corp.discard.iter().filter_map(pick)),
        HandOrArchives => out.extend(g.corp.hand.iter().chain(&g.corp.discard).filter_map(pick)),
        Top(_) | Deck | Search => {
            let limit = match origin {
                Top(n) => n.into(),
                _ => g.corp.deck.len(),
            };
            let mut cards = g.corp.deck.iter().take(limit).collect::<Vec<_>>();
            cards.sort_by_key(|p| p.id.name());
            out.extend(cards.into_iter().filter_map(pick));
        }
        Score => return,
    }
    if spec.optional && (out.len() > start || spec.empty_hint.is_some()) {
        out.push(Action::Answer(false));
    }
}

pub(crate) fn quoted_sites(
    g: &Game,
    source: Uid,
    uid: Uid,
    except_root: Option<cards::selection::Site>,
) -> impl Iterator<Item = (String, i16)> + '_ {
    let spec = terms(g, source);
    g.piece(uid)
        .into_iter()
        .flat_map(move |p| sites(g, spec, p, except_root))
        .map(|(server, quote)| (server.into_owned(), quote.selection()))
}

pub(super) fn destinations(
    g: &Game,
    source: Uid,
    uid: Uid,
    except_root: Option<cards::selection::Site>,
    out: &mut Vec<Action>,
) {
    out.extend(
        quoted_sites(g, source, uid, except_root).map(|(server, cost)| Action::Install {
            uid,
            server: Some(server),
            cost,
        }),
    );
}

pub(in crate::corp_extra) fn choose(
    g: &mut Game,
    source: Uid,
    uid: Uid,
    origin: Origin,
) -> Result<()> {
    let reveal = terms(g, source).reveal;
    if reveal && !matches!(origin, Deck | Search) {
        let id = g.piece(uid).ok_or("Missing revealed card")?.id;
        if matches!(origin, Hand | Origin::HandExceptRoot(_) | HandTogether(_)) {
            g.reveal_group(Corp, vec![id], Some(crate::Location::Hand), true);
        } else {
            g.reveal_by_corp(id);
        }
    }
    if let HandTogether(Some(previous)) = origin {
        let site = crate::corp_extra::install_site(g, previous)
            .ok_or("Missing previous install")?
            .to_owned();
        return install_at(g, source, uid, site, None);
    }
    if origin == Score {
        let p = g.take_scored(crate::Side::Runner, uid)?;
        g.corp.resolving.push(p);
    }
    if origin == Search
        || (origin == Deck
            && (reveal
                || matches!(
                    terms(g, source).price,
                    cards::orders::InstallPrice::Split(_)
                )))
    {
        let p = g.take(uid)?;
        g.corp.resolving.push(p);
    }
    if matches!(origin, Deck | Search) {
        // A selection awaiting its destination still belongs to the shuffled pile.
        g.shuffle(Corp);
        if reveal {
            let print = g.piece(uid).ok_or("Missing searched card")?.id;
            g.reveal_from_rd(print);
        }
    }
    let spec = terms(g, source);
    if spec.repeat {
        g.effects(Corp, source, &[rule(InstallFrom(origin))])?;
    }
    if spec.new_remote {
        return install_at(g, source, uid, "new".to_owned(), None);
    }
    let except_root = if let Origin::HandExceptRoot(site) = origin {
        Some(site)
    } else {
        None
    };
    ask(
        g,
        uid,
        DestinationFor {
            source,
            except_root,
        },
    )
}

/// A split allowance reduces only the ordinary rez cost. Disclose the
/// installed copy if the Corp cannot or will not pay the remainder.
pub(super) fn rez(g: &mut Game, target: Uid, allowance: i16, answer: Option<bool>) -> Result<()> {
    let Some(p) = installed(g).find(|p| p.uid == target && !p.rezzed) else {
        return Ok(());
    };
    if answer != Some(false)
        && let Some(offer) = g.discounted_rez(p, allowance)
    {
        if answer.is_none() && offer.additional {
            return ask(g, target, ConfirmAdditionalRez(allowance));
        }
        g.begin_rez(target, offer.cost)
    } else {
        g.reveal_if_unrezzed(crate::Source::from(p));
        Ok(())
    }
}

/// An OfferRez prompt (including one from a save) committed to zero
/// credits. Printed and other non-credit costs are still due.
pub(super) fn rez_waiving_credits(g: &mut Game, target: Uid) -> Result<()> {
    let p = g.piece(target).ok_or("Missing Corp effect target")?;
    if let Some(offer) = g.waived_rez(p, RezWaiver::CreditCosts) {
        g.begin_rez(target, offer.cost)?;
    }
    Ok(())
}

/// Fixed destinations and player-picked destinations commit identically.
pub(in crate::corp_extra) fn install_at(
    g: &mut Game,
    source: Uid,
    target: Uid,
    server: String,
    except_root: Option<cards::selection::Site>,
) -> Result<()> {
    let spec = terms(g, source);
    let p = g.piece(target).ok_or("Missing install target")?;
    let (_, quote) = sites(g, spec, p, except_root)
        .find(|(id, _)| *id == server)
        .ok_or("Invalid install destination")?;
    if spec.after.is_some() || spec.after_rez.is_some() {
        g.effects(Corp, source, &[rule(AfterInstall { target })])?;
    }
    if let InstallQuote::Split {
        full, allowance, ..
    } = quote
    {
        return g.install_and_rez(target, server, full, allowance);
    }
    let fee = quote.fee();
    if spec.faceup {
        g.install_faceup(target, server, fee)
    } else if spec.reveal {
        g.install_revealed(target, server, fee)
    } else {
        g.install_corp(target, server, fee)
    }
}

pub(super) fn advance_and_lock(
    g: &mut Game,
    source: Uid,
    target: Uid,
    count: i16,
    this_turn_only: bool,
) -> Result<()> {
    if !installed(g).any(|p| p.uid == target) {
        return Ok(());
    }
    let declaration = g
        .piece(source)
        .filter(|p| p.id.card().kind == Kind::Operation)
        .map(crate::Source::from);
    g.score_locks.push(crate::ScoreLock {
        target: Some(target),
        declaration,
        scope: if this_turn_only {
            crate::ScoreScope::ScoreAndRez
        } else {
            crate::ScoreScope::ScoreAndRezUntilCorp
        },
    });
    g.place_advancement(target, count)
}

pub fn context(g: &Game, source: Uid) -> Installed {
    Installed {
        source_advancement: g.piece(source).map_or(0, |p| p.advancement),
        removable_tags: g.runner.tags,
        tagged: g.is_tagged(),
    }
}

pub(super) fn after(g: &mut Game, source: Uid, target: Uid) -> Result<()> {
    let spec = terms(g, source);
    let Some(p) = installed(g).find(|p| p.uid == target) else {
        return Ok(());
    };
    if p.rezzed
        && let Some(rezzed) = spec.after_rez
    {
        let effects = rezzed(p.id);
        return g.effects(Corp, source, effects);
    }
    let Some(then) = spec.after else {
        return Ok(());
    };
    match then(context(g, source)) {
        Some(Benefit::MoveSourceHere) => {
            if let Some(site) = g
                .servers
                .iter()
                .find(|s| s.ice.iter().any(|p| p.uid == target))
                && !site.root.iter().any(|p| p.uid == source)
                && g.servers
                    .iter()
                    .any(|s| s.root.iter().any(|p| p.uid == source))
            {
                let server = site.id.clone();
                return super::apply(
                    g,
                    source,
                    Some(Action::CorpChoice(super::Choice::MoveTo(server))),
                    MoveUpgrade,
                );
            }
        }
        Some(Benefit::RezAndRemoveCopies) => {
            let price = g.discounted_rez_cost(p, 0);
            let copy = crate::Source::from(p);
            g.queue
                .push(crate::effects::Task::RemoveArchiveCopies(copy));
            if let Some(cost) = price {
                g.begin_rez(target, cost)?;
            }
        }
        Some(Benefit::WaiveRezCredits {
            waiver,
            reveal_if_unrezzed,
        }) if !p.rezzed => {
            // Additional costs can suspend the rez or change the installation.
            // Disclose only this copy, only after the rez has finished.
            let offer = g.waived_rez(p, waiver);
            if reveal_if_unrezzed {
                let copy = crate::Source::from(p);
                g.queue.push(crate::effects::Task::RevealIfUnrezzed(copy));
            }
            let Some(offer) = offer else {
                return Ok(());
            };
            // CR 1.16.4c. Confirm the remaining payment before charging.
            if !offer.additional {
                g.begin_rez(target, offer.cost)?;
            } else if offer.cost == 0 {
                ask(g, target, OfferRez)?;
            } else if let Some(pick) = offer.waive_ordinary(target) {
                g.ask(
                    Corp,
                    Corp,
                    source,
                    Effect::Corp(CorpEffect::SelectCards(pick)),
                )?;
            }
        }
        Some(Benefit::RezFree) if !p.rezzed => {
            if p.id.card().kind == Kind::Agenda || g.rez_restriction(p.id).is_some() {
                g.reveal_if_unrezzed(crate::Source::from(p));
            } else {
                g.rez_free(target)?
            }
        }
        Some(Benefit::OfferTagForAdvancement) if g.can_pay_tags(1) => {
            ask(g, source, AdvanceForTag { target })?
        }
        Some(Benefit::AdvanceAndLockUntilCorp(count)) => {
            advance_and_lock(g, source, target, count, false)?;
        }
        Some(Benefit::Attach) => crate::corp_extra::conditions::attach(g, source, target)?,
        Some(Benefit::PreventScore) => g.prevent_score(source, target),
        Some(Benefit::Advance(n)) => g.place_advancement(target, n)?,
        _ => {}
    }
    Ok(())
}
