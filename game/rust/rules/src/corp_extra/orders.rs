//! Corp instructions that manipulate R&D or defer to the standard install
//! pipeline. Looking at cards is not a public reveal. Only the acting
//! side gets the selection menu, and the chosen order survives a save.
use super::{Action, Effect, Game, Kind, Piece, Result, Uid, definition};
use crate::play::grant::Grant;
use crate::runner::discount::{self, EarnedReduction};
use crate::{Side::Corp, cards};
pub mod install;
pub mod modes;
#[cfg(test)]
mod pricing_tests;
pub mod reverse;
pub mod top;
use cards::{
    CorpEffect,
    Orders::{self, *},
    Origin::{self, *},
    orders::{Amount, Budget, InstallSite, Reordered, Rule},
};
pub(super) use install::install_at;
use serde::{Deserialize, Serialize};

/// The Corp chooses from these destinations. The Runner knows the
/// domain of the declaration until the central is revealed.
pub(crate) const SECRET_CENTRALS: [cards::Central; 3] = [
    cards::Central::Hq,
    cards::Central::Rd,
    cards::Central::Archives,
];

impl Game {
    /// A server destination and its optional decline answer the same
    /// question, including when offered before both players have passed.
    pub fn moving_upgrade(&self) -> bool {
        let effect = self
            .prompt
            .map(|p| p.effect)
            .or_else(|| self.legal_start_question().map(|q| q.instruction()));
        matches!(
            effect,
            Some(Effect::Corp(CorpEffect::Orders(Move { .. } | MoveUpgrade)))
        )
    }

    /// Optional address supplied by the printed selection. A script must
    /// see exactly the same destination choices as the live seat.
    pub fn placement_offer(&self) -> cards::orders::PlacementOffer {
        let source = self.prompt.and_then(|q| self.instruction_print(q.source));
        cards::orders::PlacementOffer::for_source(source)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    OrderPart(Uid, crate::InstructionId),
    SkipWindow {
        scope: cards::reactions::Decline,
        source: Uid,
        remaining: Vec<(Uid, crate::InstructionId)>,
    },
    Subroutine(u16),
    Reverse(trace7_catalog::PrintId),
    Partition(u8),
    ChooseGroup(u8),
    Pay(i16),
    TrashFromHand,
    IceSlot {
        server: String,
        position: usize,
    },
    Mode(cards::orders::modes::ModeId),
    Done,
    Amount(i16),
    Memory {
        virus: i16,
        chess: i16,
        utility: i16,
    },
    Predict(Kind),
    Type(Kind),
    Revealed(Uid),
    Server(cards::Central),
    KeepRemote(String),
    Gain(i16),
    Different,
    Decline,
    MoveTo(String),
    GainTypes(u8),
    Restrict(cards::Class),
    SearchPile(Option<Origin>),
    HandOrBottom(bool),
    Bottom(bool),
    Shuffle,
}

pub(crate) fn local_roots(
    g: &Game,
    source: Uid,
    advanceable: bool,
) -> impl Iterator<Item = &Piece> {
    roots_at(g, site(g, source), source, advanceable)
}

fn roots_at<'a>(
    g: &'a Game,
    site: Option<&'a crate::Server>,
    source: Uid,
    advanceable: bool,
) -> impl Iterator<Item = &'a Piece> {
    site.into_iter()
        .flat_map(crate::Server::root_contents)
        .filter(move |p| p.uid != source && (!advanceable || g.advanceable(p)))
}

pub(crate) fn site_of(g: &Game, source: Uid) -> Result<cards::selection::Site> {
    site(g, source)
        .and_then(|s| cards::selection::Site::from_id(&s.id))
        .ok_or("Missing activation server")
}

fn site(g: &Game, source: Uid) -> Option<&crate::Server> {
    g.installed_site(source)
}
fn installed(g: &Game) -> impl Iterator<Item = &Piece> {
    g.corp_targets()
}

/// Paid agenda abilities can place counters on either player's installed
/// cards. Check exactly the same pool for both the offer and the action.
pub(crate) fn placement_targets(
    g: &Game,
    target: trace7_cards::orders::Placement,
) -> impl Iterator<Item = &Piece> {
    use trace7_cards::orders::Placement::*;
    installed(g).chain(&g.rig).filter(move |p| match target {
        Installed | InstalledThenScore => true,
        Advanceable => g.advanceable(p),
        AdvanceableIce => p.id.card().kind == crate::Kind::Ice && g.advanceable(p),
        PreviouslyInstalled => p.installed != g.serial && g.advanceable(p),
    })
}

fn other_roots<'a>(g: &'a Game, p: &'a Piece) -> impl Iterator<Item = &'a crate::Server> {
    g.servers
        .iter()
        .filter(move |site| p.host.is_none() && site.slot(p.uid).is_none() && site.accepts(p, None))
}

pub(crate) fn movable_upgrades(g: &Game) -> impl Iterator<Item = &Piece> {
    installed(g).filter(|p| {
        p.rezzed && p.id.card().kind == Kind::Upgrade && other_roots(g, p).next().is_some()
    })
}

pub fn deferred_order(print: crate::PrintId) -> bool {
    matches!(
        definition(print).and_then(|d| d.order_rule),
        Some(Rule::DeferredOrder)
    )
}

/// A returned prefix belongs to the instruction that chose it, including
/// when another piece borrowed that instruction for this encounter.
pub fn deferred_order_print(g: &Game, source: Uid) -> Option<crate::PrintId> {
    g.instruction_print(source)
        .filter(|&print| deferred_order(print))
}

/// All selection phases use the text that issued the instruction. The
/// grantor and the actor can be different physical cards.
pub fn printed(g: &Game, source: Uid) -> Option<&'static Rule> {
    g.instruction_text(source)?.order_rule
}

pub fn amount_hint(g: &Game, source: Uid) -> Option<&'static cards::orders::AmountHint> {
    match printed(g, source)? {
        Rule::AmountHint(hint) => Some(hint),
        _ => None,
    }
}

pub(super) fn transfers_advancement(g: &Game, source: Uid, cost: u8) -> bool {
    matches!(printed(g, source), Some(Rule::AdvanceLocal {
        counters: cards::orders::LocalAdvancement::Transfer(n), ..
    }) if *n == cost)
}

pub fn amount(g: &Game, source: Uid) -> Option<(&'static Amount, Budget)> {
    let reduction = g
        .prompt
        .filter(|p| p.source == source)
        .and_then(|p| p.event_reduction);
    amount_with(g, source, reduction)
}

/// X is the instruction's input, not necessarily what the Runner pays.
/// Funding and the policy's credit cost must include the same reductions.
pub(crate) fn runner_payment(g: &Game, n: i16) -> Option<(crate::pay::Purpose, i16)> {
    let prompt = g.prompt?;
    if prompt.effect != rule(ChooseAmount) {
        return None;
    }
    let id = g.piece(prompt.source)?.id;
    let (terms, budget) = amount(g, prompt.source)?;
    let quote = terms.quote_for(budget, n)?;
    if terms.play_cost && id.card().kind == Kind::Event {
        return Some((crate::pay::event_purpose(id), quote.pay?));
    }
    if let Some(cards::Selection::ShuffleExcept { spend, .. }) = runner_demand(&quote) {
        return Some((crate::pay::Purpose::Ordinary, spend));
    }
    None
}

fn runner_demand(quote: &cards::orders::Quote) -> Option<cards::Selection> {
    match quote.then.as_slice() {
        [
            Effect::Corp(CorpEffect::SelectCards(demand @ cards::Selection::ShuffleExcept { .. })),
        ] => Some(*demand),
        _ => None,
    }
}

fn amount_with(
    g: &Game,
    source: Uid,
    reduction: Option<EarnedReduction>,
) -> Option<(&'static Amount, Budget)> {
    let printed = g.instruction_text(source)?.amount?;
    let rate = definition(g.piece(source)?.id)?
        .modifiers
        .iter()
        .find_map(|m| match m {
            trace7_cards::Modifier::RunTollPerPower { credits, .. } => Some(*credits),
            _ => None,
        })
        .unwrap_or(0);
    let p = g.piece(source)?;
    let event = p.id.card().kind == Kind::Event && printed.play_cost;
    let mut cheapest_rezzed = None;
    let mut unrezzed = false;
    if event {
        for ice in g.installed_ice_cards() {
            if ice.rezzed {
                let n = ice.id.card().cost.unwrap_or_default();
                cheapest_rezzed = Some(cheapest_rezzed.map_or(n, |old: i16| old.min(n)));
            } else {
                unrezzed = true;
            }
        }
    }
    let waive_additional = printed.play_cost
        && if event {
            staged_event(g, source)
        } else {
            top::pending_price(g, source)
        };
    let additional = if event && !waive_additional {
        crate::runner::extra_cost(g, p)
    } else {
        0
    };
    let budget = Budget {
        waive_additional,
        event_adjustment: if event {
            crate::runner::event_adjustment(g) + additional - reduction.map_or(0, |r| r.amount)
        } else {
            0
        },
        additional,
        cheapest_rezzed,
        unrezzed,
        power: p.power,
        run_fee: if rate == 0 {
            0
        } else {
            site(g, source).map_or(0, |s| crate::run::fees::quote(g, s).credits)
        },
        run_fee_per_power: rate,
        planned_installs: install::planned_installs(g, source),
        credits: g.corp.credits,
        bad_pub: i16::from(g.bad_pub),
        removable_tags: trace7_cards::tag_amount(g.runner.tags),
        runner_credits: g.runner.credits,
        runner_funds: if event {
            crate::pay::event(g, p.id)
        } else {
            crate::pay::ordinary(g)
        },
        rd: g.corp.deck.len().try_into().unwrap_or(i16::MAX),
        effective_tags: trace7_cards::tag_amount(g.effective_tags()),
    };
    Some((printed, budget))
}

/// Both live offers and restored prompts bind the payer and the decision maker.
pub(crate) fn amount_seats(g: &Game, source: Uid) -> Option<(crate::Side, crate::Side)> {
    use crate::Side::Runner;
    let rule = g.instruction_text(source)?.amount?;
    Some(
        if rule.play_cost && g.piece(source)?.id.card().kind == Kind::Event {
            (Runner, Runner)
        } else if matches!(
            amount_hint(g, source),
            Some(cards::orders::AmountHint::ProtectHq { .. })
        ) {
            (Runner, Corp)
        } else {
            (Corp, Corp)
        },
    )
}

pub(crate) fn choose_amount(g: &mut Game, source: Uid) -> Result<()> {
    choose_amount_with(g, source, None)
}

pub(crate) fn choose_amount_with(
    g: &mut Game,
    source: Uid,
    reduction: Option<EarnedReduction>,
) -> Result<()> {
    let (printed, budget) =
        amount_with(g, source, reduction).ok_or("Missing amount instruction")?;
    if !printed.confirm_zero && (printed.limit)(budget) == 0 {
        return commit_amount(g, source, 0, reduction);
    }
    let (side, owner) = amount_seats(g, source).ok_or("Missing amount payer")?;
    g.ask(side, owner, source, rule(ChooseAmount))?;
    g.prompt
        .as_mut()
        .ok_or("Missing amount prompt")?
        .event_reduction = reduction;
    Ok(())
}

/// A search grant puts its event in the resolving area before the price
/// choice. A normal event remains in hand. Bind the grant to the physical
/// source, since another copy of the same event may itself be resolving.
fn staged_event(g: &Game, source: Uid) -> bool {
    g.runner.resolving.iter().any(|p| p.uid == source)
}

pub(crate) fn commit_amount(
    g: &mut Game,
    source: Uid,
    n: i16,
    reduction: Option<EarnedReduction>,
) -> Result<()> {
    let (printed, budget) =
        amount_with(g, source, reduction).ok_or("Missing amount instruction")?;
    let quote = printed.quote_for(budget, n).ok_or("Invalid amount")?;
    if printed.play_cost
        && g.piece(source)
            .is_some_and(|p| p.id.card().kind == Kind::Event)
    {
        return discount::pay_variable(g, source, n, &quote, budget.waive_additional, reduction);
    }
    if !g.can_pay_tags(quote.remove_tags) {
        return Err("Missing tag");
    }
    let payment = g.before_cost();
    if let Some(price) = quote.pay {
        if printed.play_cost {
            let played = crate::Source::from(g.piece(source).ok_or("Missing play source")?);
            crate::pay::play(g, played, price)?;
        } else {
            g.pay(Corp, price)?;
        }
    }
    if budget.waive_additional {
        return top::play(g, source, Some(&quote));
    } else if printed.play_cost {
        if !g
            .corp
            .hand
            .iter()
            .chain(&g.corp.resolving)
            .any(|p| p.uid == source)
        {
            return Err("Missing operation");
        }
        let from = g.operation_origin(source);
        let card = g.take(source)?;
        return g.play_with_terms(card, None, false, from, None, Some(&quote));
    }
    // This amount belongs to an effect already in progress. Keep its
    // continuation below any nested decisions caused by the payment.
    if quote.remove_tags > 0 {
        g.pay_tags(Corp, quote.remove_tags, None)?;
    }
    // A Runner payment must consume the committed split in this action.
    // Delaying the demand until the effect queue drains loses that reservation.
    if let Some(demand) = runner_demand(&quote) {
        return super::selection::apply(g, source, None, demand);
    }
    payment.defer_effects(g, |g| g.effects(Corp, source, &quote.then))
}

pub fn transfer_limit(g: &Game, source: Uid, op: trace7_cards::orders::Transfer) -> i16 {
    use trace7_cards::orders::Transfer;
    match op {
        Transfer::Deposit => g.corp.credits,
        Transfer::Withdraw { .. } => g.piece(source).map_or(0, |p| p.credits),
    }
}

fn swap_pool(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    g.corp_installations().filter(move |p| p.uid != source)
}

/// Preserve both installations and disclose only the two server names.
pub(super) fn exchange_non_ice(g: &mut Game, a: Uid, b: Uid) -> Result<()> {
    let at = |uid| {
        let site = g.installed_site(uid)?;
        let piece = site.non_ice().find(|p| p.uid == uid)?;
        Some((piece, site))
    };
    let (left, s) = at(a).ok_or("Missing swap target")?;
    let (right, t) = at(b).ok_or("Missing swap target")?;
    if !g.can_exchange(crate::Side::Corp, left, right) {
        return Err("Invalid swap");
    }
    let from = g
        .activity
        .is_some()
        .then(|| Box::new([(left.into(), s.id.clone()), (right.into(), t.id.clone())]));
    g.exchange_installations(a, b)?;
    if let Some(from) = from {
        g.record_occurrence(crate::Occurrence::RootSwap { from });
    }
    Ok(())
}

/// Ordinary optional picks resolve silently when no target remains. Check at
/// resolution because earlier simultaneous instructions can change the pool.
/// Picks that explicitly review an empty set keep their own decline action.
fn optional_pick<'a>(out: &mut Vec<Action>, cards: impl Iterator<Item = &'a Piece>) {
    let start = out.len();
    out.extend(cards.map(|p| Action::Select(p.uid)));
    if out.len() > start {
        out.push(Action::Answer(false));
    }
}

pub(super) fn options(g: &Game, source: Uid, order: Orders, out: &mut Vec<Action>) {
    use Action::{Answer, CorpChoice, Select};
    match order {
        OfferAtThreat(offer) => {
            if offer.available(
                g.threat().into(),
                g.corp.credits.into(),
                g.runner.hand.len(),
            ) {
                out.extend([Answer(true), Answer(false)]);
            }
        }
        RevealToStack { .. } => {}
        ClearViruses => out.extend(
            installed(g)
                .chain(&g.rig)
                .filter(|p| p.virus > 0)
                .map(|p| Select(p.uid)),
        ),
        PlayOrInstallAtThreat(minimum) => {
            if g.corp.points.max(g.runner.points) >= minimum {
                let spec = install::terms(g, source);
                optional_pick(
                    out,
                    g.corp.hand.iter().filter(|p| {
                        Grant::operation(g, CorpEffect::Orders(order), p).is_some()
                            || install::eligible(g, spec, p)
                    }),
                );
            }
        }
        TrashIceForSlot => out.extend(g.rezzed_ice().map(|p| Select(p.uid))),
        InstallFirstIce(_) | RezInstalledIce(_) => {}
        PlayTopOperations(count) => top::options(g, source, count, out),
        PlayNonterminal => optional_pick(
            out,
            g.corp.hand.iter().filter(|p| {
                !p.id.card().has_subtype("terminal")
                    && Grant::operation(g, CorpEffect::Orders(order), p).is_some()
            }),
        ),
        InstallReverse(_) => {}
        PlayOperations { origin, .. } => {
            let cards = if origin == Hand {
                &g.corp.hand
            } else {
                &g.corp.deck
            };
            let subtype = match printed(g, source) {
                Some(Rule::PlayFromDeck { subtype, .. }) => *subtype,
                _ => None,
            };
            let mut eligible: Vec<_> = cards
                .iter()
                .filter(|p| {
                    subtype.is_none_or(|t| g.corp_has_type(p, t))
                        && Grant::operation(g, CorpEffect::Orders(order), p).is_some()
                })
                .collect();
            if origin == Deck {
                eligible.sort_by_key(|p| p.id.name());
            }
            optional_pick(out, eligible.into_iter());
        }
        ChooseReverse => {
            if let Some(p) = g.piece(source) {
                out.extend(reverse::designs(p.id).map(|id| CorpChoice(Choice::Reverse(id))));
            }
        }
        TransferCredits(op) => {
            out.extend((0..=transfer_limit(g, source, op)).map(|n| CorpChoice(Choice::Amount(n))))
        }
        Modes(progress) => modes::options(g, source, progress, out),
        TrashGripToBreak => out.extend(g.runner.hand.iter().map(|p| Select(p.uid))),
        LeaseInward(_) => {}
        DiscountIceRez(discount) | RezForDiscount(discount) => {
            let start = out.len();
            optional_pick(
                out,
                g.corp_targets().filter(|p| {
                    (!matches!(order, DiscountIceRez(_)) || p.id.card().kind == Kind::Ice)
                        && g.discounted_rez_cost(p, discount).is_some()
                }),
            );
            // Older saves could offer only unaffordable ice. Allow those prompts
            // to finish, but let ask skip a new offer with no payable target.
            if out.len() == start
                && g.prompt
                    .is_some_and(|p| p.source == source && p.effect == rule(order))
            {
                out.push(Answer(false));
            }
        }
        ReturnForExit => out.extend(g.rig.iter().map(|p| Select(p.uid))),
        RedirectAndTaxExit => out.extend(crate::run::reroute::Arrival::Approach.offers(g)),
        MoveFromHere => out.extend(
            g.servers
                .iter()
                .map(|s| CorpChoice(Choice::MoveTo(s.id.clone()))),
        ),
        SetAdvance { max, .. } => {
            out.extend((0..=i16::from(max)).map(|n| CorpChoice(Choice::Amount(n))))
        }
        AdvanceThenAccess { .. } => optional_pick(out, g.remote_roots()),
        OfferOutermost => out.extend([Answer(true), Answer(false)]),
        ExchangeSelfIce(_) => optional_pick(
            out,
            g.corp.hand.iter().filter(|p| p.id.card().kind == Kind::Ice),
        ),
        OfferChosenHqBreach | OfferHqForResource => optional_pick(out, g.corp.hand.iter()),
        ShuffleOneFromHq | ShuffleHandPick => out.extend(g.corp.hand.iter().map(|p| Select(p.uid))),
        InstallPair { .. } => install::options(g, source, Hand, out),
        InstallFrom(origin) | InstallSeveral { origin, .. } => {
            install::options(g, source, origin, out);
            if origin == Search {
                out.push(CorpChoice(Choice::Shuffle));
            }
        }
        DestinationFor {
            source: by,
            except_root,
        } => install::destinations(g, by, source, except_root, out),
        DerezOrPublicity(_) => {
            if let Some(site) = g.run.as_ref().and_then(|run| g.server(&run.server)) {
                out.extend(
                    site.ice
                        .iter()
                        .filter(|p| p.rezzed && !g.fixed_installation(p))
                        .map(|p| Select(p.uid)),
                );
            }
            out.push(CorpChoice(Choice::Decline));
        }
        OfferScore(uid) => {
            if g.piece(uid)
                .is_some_and(|p| g.may_score_installed(p) && p.advancement >= g.requirement(p))
            {
                out.extend([Answer(true), Answer(false)]);
            }
        }
        AdvanceForTag { .. } => out.extend([Answer(true), Answer(false)]),
        KeepHidden => out.extend(g.corp.hand.iter().map(|p| Select(p.uid))),
        DivideDiscount { total, full } => {
            if let Some(split) = g.install_discount(total, full) {
                out.extend(split.choices().map(|n| CorpChoice(Choice::Amount(n))));
            }
        }
        AddAgenda(source) => {
            use cards::orders::AgendaSource;
            let (pile, limit, hidden) = match source {
                AgendaSource::Hand { max_points } => (&g.corp.hand, max_points, false),
                AgendaSource::FacedownArchives { unchanged } => {
                    if unchanged && g.this_turn.added_archives {
                        return;
                    }
                    (&g.corp.discard, i16::MAX, true)
                }
            };
            optional_pick(
                out,
                pile.iter().filter(|p| {
                    (!hidden || !p.faceup)
                        && p.id.card().kind == Kind::Agenda
                        && p.id.card().points.unwrap_or(0) <= limit
                }),
            );
        }
        PlaceCounters(_, max) => {
            out.extend((0..=i16::from(max)).map(|n| CorpChoice(Choice::Amount(n))));
        }
        ChooseAmount => {
            if let Some((printed, budget)) = amount(g, source) {
                out.extend((0..=(printed.limit)(budget)).map(|n| CorpChoice(Choice::Amount(n))));
            }
        }
        Recover(n) => out.extend(
            g.runner
                .scored
                .iter()
                .filter(|p| p.id.card().points == Some(n))
                .map(|p| Select(p.uid)),
        ),
        PlaceOn { target, .. } => out.extend(placement_targets(g, target).map(|p| Select(p.uid))),
        PlaceAnywhere(_) => out.extend(installed(g).chain(&g.rig).map(|p| Select(p.uid))),
        OptionalPlaceAnywhere(_) => optional_pick(out, installed(g).chain(&g.rig)),
        AdvanceFreshIce => {
            optional_pick(out, g.installed_ice_cards().filter(|p| p.advancement == 0))
        }
        RefundRez => optional_pick(
            out,
            installed(g).filter(|p| p.rezzed && !g.fixed_installation(p)),
        ),
        Place(_) | Distribute(_) | PlaceIndividually(_) | MoveAllAdvancements => out.extend(
            installed(g)
                .filter(|p| matches!(order, Place(_)) || g.advanceable(p))
                .map(|p| Select(p.uid)),
        ),
        DerezWithSource => {
            if installed(g).any(|p| p.uid == source && p.rezzed) {
                optional_pick(
                    out,
                    installed(g)
                        .filter(|p| p.rezzed && !g.fixed_installation(p) && p.uid != source),
                );
            }
        }
        BlockBreaks => {
            if let Some(Rule::BreakRestriction(classes)) = printed(g, source) {
                out.extend(
                    classes
                        .iter()
                        .copied()
                        .map(|class| CorpChoice(Choice::Restrict(class))),
                );
            }
        }
        ChooseUpgrade => out.extend(movable_upgrades(g).map(|p| Select(p.uid))),
        Move { .. } | MoveUpgrade => {
            if let Some(p) = site(g, source).and_then(|_| g.piece(source)) {
                out.extend(other_roots(g, p).map(|s| CorpChoice(Choice::MoveTo(s.id.clone()))));
                if matches!(order, Move { optional: true }) {
                    out.push(Answer(false));
                }
            }
        }
        ChooseCentral => out.extend(
            [Some(Hand), Some(Deck), Some(Archives), None]
                .into_iter()
                .map(|zone| CorpChoice(Choice::SearchPile(zone))),
        ),
        RevealAgenda(zone) => {
            let pile = match zone {
                Hand => &g.corp.hand,
                Deck => &g.corp.deck,
                Archives => &g.corp.discard,
                _ => return,
            };
            let mut cards: Vec<_> = pile
                .iter()
                .filter(|p| p.id.card().kind == Kind::Agenda)
                .collect();
            if zone != Hand {
                cards.sort_by_key(|p| p.id.name());
            }
            if zone == Deck {
                optional_pick(out, cards.into_iter());
            } else {
                out.extend(cards.into_iter().map(|p| Select(p.uid)));
            }
        }
        PlaceRevealed => {
            out.extend([false, true].map(|bottom| CorpChoice(Choice::HandOrBottom(bottom))))
        }
        order @ (AdvanceLocal | AdvanceAt(_)) => {
            use trace7_cards::orders::LocalCards::*;
            let origin = match order {
                AdvanceAt(server) => g.server(&server.id()),
                _ => site(g, source),
            };
            let Some(Rule::AdvanceLocal { targets, .. }) = printed(g, source) else {
                return;
            };
            match targets {
                AdvanceableIce => {
                    if let Some(site) = origin.filter(|s| s.ice.iter().any(|p| p.uid == source)) {
                        out.extend(
                            site.ice
                                .iter()
                                .filter(|p| g.advanceable(p))
                                .map(|p| Select(p.uid)),
                        );
                    }
                }
                IceAndRoot => {
                    if let Some(s) = origin {
                        out.extend(s.ice.iter().chain(s.root_contents()).map(|p| Select(p.uid)));
                    }
                }
                OtherRoot | AdvanceableRoot => out.extend(
                    roots_at(g, origin, source, matches!(targets, AdvanceableRoot))
                        .map(|p| Select(p.uid)),
                ),
            }
        }
        ReturnResource => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Resource)
                .map(|p| Select(p.uid)),
        ),
        DistinctReward { credits, .. } => {
            out.push(CorpChoice(Choice::Gain(credits)));
            let resumed = g.prompt.as_ref().map_or(g.phase, |d| d.resume);
            if !matches!(resumed, crate::Phase::End | crate::Phase::Discard) {
                out.push(CorpChoice(Choice::Different));
            }
            out.push(CorpChoice(Choice::Decline));
        }
        SecretCentral => {
            out.extend(SECRET_CENTRALS.map(|id| CorpChoice(Choice::Server(id))));
        }
        BuyBreakLimit { .. } => out.extend([Answer(true), Answer(false)]),
        PreventBreaking => out.extend(g.rig.iter().map(|p| Select(p.uid))),
        TrashVirus | RemoveHeapVirus => {
            let targets = if order == TrashVirus {
                &g.rig
            } else {
                &g.runner.discard
            };
            out.extend(
                targets
                    .iter()
                    .filter(|p| p.faceup && p.id.card().has_subtype("virus"))
                    .map(|p| Select(p.uid)),
            );
        }
        ProtectPrinted => optional_pick(out, installed(g).filter(|p| p.uid != source)),
        OfferIceSearch => out.extend([Answer(true), Answer(false)]),
        ForceAnotherEncounter => optional_pick(out, g.rezzed_ice().filter(|p| p.uid != source)),
        RecycleToRd => optional_pick(out, g.corp.discard.iter()),
        PlaceInRd(_) => out.extend([
            CorpChoice(Choice::Bottom(false)),
            CorpChoice(Choice::Bottom(true)),
        ]),
        OfferBottom { .. } => out.extend([Answer(true), Answer(false)]),
        MuteResource(_) => optional_pick(
            out,
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Resource),
        ),
        ChooseTrashResource => out.extend(
            g.rig
                .iter()
                .filter(|p| super::resource(p))
                .map(|p| Select(p.uid)),
        ),
        DrawUpTo(n) => out.extend((0..=n).map(|i| CorpChoice(Choice::Amount(i as i16)))),
        StackNominated(pair) => out.extend(pair.map(Select)),
        TakeHostedProgram => out.extend(
            g.rig
                .iter()
                .filter(|p| {
                    p.faceup
                        && p.id.card().kind == Kind::Program
                        && p.host
                            .and_then(|host| g.piece(host))
                            .is_some_and(|h| h.id.card().kind == Kind::Ice)
                })
                .map(|p| Select(p.uid)),
        ),
        InheritDefense => out.extend(
            g.rezzed_ice()
                .filter(|p| p.uid != source)
                .map(|p| Select(p.uid)),
        ),
        SwapOther | SwapPartner(_) => {
            let (by, first) = match order {
                SwapPartner(by) => (by, Some(source)),
                _ => (source, None),
            };
            for p in swap_pool(g, by) {
                let eligible = if let Some(id) = first {
                    g.piece(id)
                        .is_some_and(|q| g.can_exchange(crate::Side::Corp, p, q))
                } else {
                    swap_pool(g, by).any(|q| g.can_exchange(crate::Side::Corp, p, q))
                };
                if eligible {
                    out.push(Select(p.uid));
                }
            }
        }
        BoostWithPower => out.extend(g.rezzed_ice().map(|p| Select(p.uid))),
        BoostAt(server, _) => {
            if let Some(site) = g.server(&server.id()) {
                out.extend(site.ice.iter().filter(|p| p.rezzed).map(|p| Select(p.uid)));
            }
        }
        SpendToBoost => out.extend((0..=g.corp.credits).map(|n| CorpChoice(Choice::Amount(n)))),
        WithdrawUpTo(limit) => out.extend((0..=limit).map(|n| CorpChoice(Choice::Amount(n)))),
        order @ (SwapIce(_) | SwapInstalled) => {
            let start = out.len();
            out.extend(
                g.ice_swap_choices(crate::Side::Corp, Some(source))
                    .map(Select),
            );
            if matches!(order, SwapIce(None)) && out.len() > start {
                out.push(Answer(false));
            }
        }
        BuyAdvancement(_) => optional_pick(out, installed(g).filter(|p| g.advanceable(p))),
        ChooseAdvancement(max) => out.extend(
            (0..=g.corp.credits.min(i16::from(max))).map(|n| CorpChoice(Choice::Amount(n))),
        ),
        BuyIcePower => out.extend((0..=g.corp.credits).map(|n| CorpChoice(Choice::Amount(n)))),
        DisableProgram => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
                .map(|p| Select(p.uid)),
        ),
        TrashInstalled(target) => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && g.can_target_for_trash(target, p))
                .map(|p| Select(p.uid)),
        ),
        RevealGrip => (),
        GiveFromStack(max) => out.extend(
            g.runner
                .deck
                .iter()
                .take(max.into())
                .map(|p| CorpChoice(Choice::Revealed(p.uid))),
        ),
        RevealAndTrashGrip => out.extend(
            g.runner
                .hand
                .iter()
                .map(|p| CorpChoice(Choice::Revealed(p.uid))),
        ),
        TrashRevealedType => {
            if let Some(&(_, kind)) = g
                .run
                .as_ref()
                .and_then(|r| r.card_types.iter().find(|(uid, _)| *uid == source))
            {
                out.extend(
                    g.runner
                        .hand
                        .iter()
                        .filter(|p| p.id.card().kind == kind)
                        .map(|p| CorpChoice(Choice::Revealed(p.uid))),
                );
                if !out.is_empty() {
                    out.push(Answer(false));
                }
            }
        }
        GainIceTypes { multiple } => {
            let masks: &[u8] = if multiple {
                &[1, 2, 3, 4, 5, 6, 7]
            } else {
                &[2, 4, 1]
            };
            out.extend(
                masks
                    .iter()
                    .map(|&mask| CorpChoice(Choice::GainTypes(mask))),
            );
        }
        ChooseIceToOrder => out.extend(
            g.servers
                .iter()
                .map(|s| CorpChoice(Choice::MoveTo(s.id.clone()))),
        ),
        TrashIceForInstall => out.extend(modes::reinstallation_targets(g).map(Select)),
        ReduceMemory(n) => {
            crate::runner::memory::loss_options(g, n, out);
        }
        PriceSearch => {
            let max = g.corp.credits.saturating_add(1).max(g.runner.credits);
            out.extend((0..=max).map(|n| CorpChoice(Choice::Amount(n))));
        }
        ChooseCardType | GrantByGrip => {
            out.extend(
                cards::selection::CARD_TYPES
                    .iter()
                    .map(|&kind| CorpChoice(Choice::Type(kind))),
            );
        }
        Predict(_) => {
            if !g.corp.deck.is_empty()
                && let Some(Rule::Prediction { kinds, .. }) = printed(g, source)
            {
                out.extend(kinds.iter().map(|&k| CorpChoice(Choice::Predict(k))));
                out.push(Answer(false));
            }
        }
        Arrange(n) => crate::effects::order::options(g, n, out),
        _ => out.extend([Answer(true), Answer(false)]),
    }
}

fn rule(e: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(e))
}
fn ask(g: &mut Game, source: Uid, e: Orders) -> Result<()> {
    let mut choices = Vec::new();
    options(g, source, e, &mut choices);
    if choices.is_empty() {
        // A failed search still shuffles. Merely looking at the top cards
        // or declining to begin a search leaves the deck untouched.
        if matches!(
            e,
            InstallFrom(Deck) | PlayOperations { origin: Deck, .. } | RevealAgenda(Deck)
        ) {
            g.shuffle(Corp);
        }
        return Ok(());
    }
    g.ask(Corp, Corp, source, rule(e))
}

fn after_order(g: &mut Game, source: Uid, looked: bool) -> Result<()> {
    if let Some(Rule::Reorder(f)) = printed(g, source)
        && let Some(server) = site(g, source)
        && let Some(next) = f(Reordered {
            looked,
            protected: !server.ice.is_empty(),
        })
    {
        ask(g, source, next)?;
    }
    Ok(())
}

fn arrange(g: &mut Game, source: Uid, n: u8) -> Result<()> {
    let count = usize::from(n).min(g.corp.deck.len());
    let complete = g.selected.len() + 1 >= count;
    crate::effects::order::arrange_rd(g, source, Corp, count, complete)?;
    if !complete {
        return ask(g, source, Arrange(n));
    }
    after_order(g, source, true)
}

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    order: Orders,
) -> Result<()> {
    use Action::{Answer, CorpChoice, Select};
    let missing = "Missing Corp effect target";
    match (order, answer) {
        (TrashForScoredAdvancement(agenda), None) => {
            // Remember the pre-score counters before any trash reactions.
            let n = g.piece(agenda).map_or(0, |p| p.scored_advancement);
            if n > 0 {
                g.effects(
                    Corp,
                    source,
                    &[
                        Effect::Corp(CorpEffect::LoseRunnerCredits(n)),
                        Effect::Gain(n),
                    ],
                )?;
            }
            return g.trash_by(Corp, source);
        }
        (TrashStackPerPurged(divisor), None) => {
            let n = g
                .runner_state
                .purged_counters
                .checked_div(i16::from(divisor))
                .ok_or("Invalid counter divisor")?;
            if n > 0 {
                let available = g.runner.deck.len().min(n as usize);
                g.effects(
                    Corp,
                    source,
                    &[Effect::TrashStack {
                        by: Corp,
                        count: available
                            .try_into()
                            .map_err(|_| "Too many cards to trash")?,
                    }],
                )?;
            }
        }
        (RevealAccessInRd, None) => {
            if let Some(target) = g.run.as_ref().and_then(|r| r.breach.access)
                && let Some(p) = g.corp.deck.iter().find(|p| p.uid == target)
            {
                let print = p.id;
                g.revealed_access = Some(target);
                g.reveal_by_corp(print);
            }
        }
        (TrashIceForInstall, Some(Select(uid))) => {
            g.effects(Corp, source, &[rule(InstallIfInArchives(uid))])?;
            return g.trash_by(Corp, uid);
        }
        (InstallIfInArchives(uid), None) => {
            if g.corp.discard.iter().any(|p| p.uid == uid) {
                return install::choose(g, source, uid, Archives);
            }
        }
        (ChooseIceToOrder, Some(CorpChoice(Choice::MoveTo(site)))) => {
            let ice = &g.server(&site).ok_or("Missing server")?.ice;
            if ice.len() > 1 {
                let first = ice[0].uid;
                g.effects(
                    Corp,
                    source,
                    &[Effect::Corp(CorpEffect::Batch(
                        cards::orders::Batch::OrderIce { first },
                    ))],
                )?;
            }
        }
        (GainForInstalled(kind, rate), None) => {
            let n = super::installed_runner_kind(g, kind).count();
            g.card_gain(source, Corp, rate.saturating_mul(n as i16))?;
        }
        (RezForDiscount(n) | DiscountIceRez(n), Some(Select(uid))) => {
            let price = g
                .piece(uid)
                .and_then(|p| g.discounted_rez_cost(p, n))
                .ok_or(missing)?;
            return g.begin_rez(uid, price);
        }
        (ReduceMemory(_), None) => {
            let mut choices = Vec::new();
            options(g, source, order, &mut choices);
            if choices.len() == 1 {
                return apply(g, source, choices.pop(), order);
            }
            return g.ask(crate::Side::Runner, Corp, source, rule(order));
        }
        (
            ReduceMemory(n),
            Some(CorpChoice(Choice::Memory {
                virus,
                chess,
                utility,
            })),
        ) => {
            crate::runner::memory::reduce(g, n, virus, chess, utility);
        }
        (PriceSearch, None) => return g.ask(crate::Side::Runner, Corp, source, rule(order)),
        (PriceSearch, Some(CorpChoice(Choice::Amount(n)))) => {
            if n <= g.corp.credits {
                return ask(g, source, PayToSearch(n));
            }
            g.lose_to_corp(n);
        }
        (PayToSearch(n), Some(Answer(yes))) => {
            if yes {
                g.pay(Corp, n)?;
                return g.effects(
                    Corp,
                    source,
                    &[Effect::Corp(CorpEffect::ToHq(cards::orders::Search::Deck))],
                );
            }
            g.lose_to_corp(n);
        }
        (ChooseReverse, None) => return reverse::begin(g, source),
        (ChooseReverse, Some(CorpChoice(Choice::Reverse(back)))) => {
            return reverse::choose(g, source, back);
        }
        (InstallReverse(printed), None) => return reverse::install(g, source, printed),
        (ClearViruses, Some(Select(uid))) => {
            let count = g.piece(uid).ok_or(missing)?.virus;
            g.change_virus(uid, -count)?;
            // Clearing a counter type removes it entirely, unlike a purge.
            g.piece_mut(uid).ok_or(missing)?.empty.virus = false;
            return Ok(());
        }
        (
            Modes(progress @ trace7_cards::orders::modes::Progress::AfterFirst(first)),
            Some(Answer(true)),
        ) => {
            let (other, _) = modes::menu(g, source)
                .and_then(|menu| menu.other(first))
                .ok_or("Missing mode")?;
            return modes::select(g, source, progress, other);
        }
        (Modes(progress), None) => return modes::offer(g, source, progress),
        (Modes(progress), Some(CorpChoice(Choice::Mode(id)))) => {
            return modes::select(g, source, progress, id);
        }
        (Modes(progress), Some(CorpChoice(Choice::Done)))
            if modes::optional(g, source, progress) =>
        {
            return Ok(());
        }
        (ShuffleOneFromHq | ShuffleHandPick, Some(Select(uid))) => {
            let card = g.take(uid)?;
            g.return_for_shuffle(card);
            g.shuffle_batch(Corp, crate::ShuffleBatch::Hand(1));
        }
        (BlockBreaks, Some(CorpChoice(Choice::Restrict(class)))) => {
            if !g.blocked_breaks.contains(&class) {
                g.blocked_breaks.push(class);
            }
        }
        (InstallFrom(Deck), Some(Answer(false))) => g.shuffle(Corp),
        (InstallFrom(Search), Some(CorpChoice(Choice::Shuffle))) => g.shuffle(Corp),
        (DivideDiscount { .. }, Some(CorpChoice(Choice::Amount(chosen)))) => {
            return g.finish_discounted_install(chosen);
        }
        (DiscountedRez(amount), None) => return install::rez(g, source, amount, None),
        (ConfirmAdditionalRez(amount), Some(Answer(yes))) => {
            return install::rez(g, source, amount, Some(yes));
        }
        (AfterInstall { target }, None) => return install::after(g, source, target),
        (InstallPair { first, counters }, choice) => {
            if choice.is_none() {
                let mut options = Vec::new();
                install::options(g, source, Hand, &mut options);
                if options.iter().any(|a| matches!(a, Select(_))) {
                    return g.ask(Corp, Corp, source, rule(order));
                }
            }
            if let Some(Select(uid)) = choice {
                let after = match first {
                    None => InstallPair {
                        first: Some(uid),
                        counters,
                    },
                    Some(first) => FinishPair {
                        first,
                        second: Some(uid),
                        counters,
                    },
                };
                g.effects(Corp, source, &[rule(after)])?;
                return install::choose(g, source, uid, Hand);
            }
            if let Some(first) = first {
                install::advance_and_lock(g, source, first, counters, true)?;
            }
        }
        (
            FinishPair {
                first,
                second,
                counters,
            },
            None,
        ) => {
            for uid in std::iter::once(first).chain(second) {
                install::advance_and_lock(g, source, uid, counters, true)?;
            }
        }
        (InstallFrom(origin), Some(Select(uid))) => {
            if let Top(n) = origin {
                let index = g
                    .corp
                    .deck
                    .iter()
                    .take(n.into())
                    .position(|p| p.uid == uid)
                    .ok_or("Missing R&D install target")?;
                g.record_occurrence(crate::Occurrence::RdInstallDepth(index + 1));
            }
            return install::choose(g, source, uid, origin);
        }
        (InstallSeveral { origin, left }, Some(Select(uid))) => {
            if left > 1 {
                g.effects(
                    Corp,
                    source,
                    &[rule(InstallSeveral {
                        origin: match origin {
                            HandTogether(_) => HandTogether(Some(InstallSite::Incoming(uid))),
                            other => other,
                        },
                        left: left - 1,
                    })],
                )?;
            }
            return install::choose(g, source, uid, origin);
        }
        (PlayOrInstallAtThreat(_), Some(Select(uid))) => {
            if g.piece(uid)
                .is_some_and(|p| p.id.card().kind == Kind::Operation)
            {
                return g.play_granted_operation(uid, CorpEffect::Orders(order));
            }
            return install::choose(g, source, uid, Hand);
        }
        (TrashIceForSlot, Some(Select(uid))) => return top::reserve(g, source, uid),
        (InstallFirstIce(slot), None) => return top::install_first(g, source, slot),
        (RezInstalledIce(uid), None) => {
            if g.installed_ice_cards()
                .any(|p| p.uid == uid && !p.rezzed && g.rez_restriction(p.id).is_none())
            {
                return g.rez_free(uid);
            }
        }
        (PlayTopOperations(count), None) => return top::begin(g, source, count),
        (PlayTopOperations(count), Some(action)) => return top::choose(g, source, count, action),
        (PlayNonterminal, Some(Select(uid))) => {
            return g.play_granted_operation(uid, CorpEffect::Orders(order));
        }
        (OfferAtThreat(offer), Some(Answer(true))) => {
            let reason = crate::PaymentReason::ThreatBonus(offer.reward);
            return g.after_corp_payment(offer.credits, reason, |g| {
                g.effects(Corp, source, &[offer.reward.effect()])
            });
        }
        (RevealToStack { count, shuffle }, None) => {
            let mut cards = g.sample_grip(count);
            if !cards.is_empty() {
                g.reveal_group(
                    Corp,
                    cards.iter().map(|p| p.id).collect(),
                    Some(crate::Location::Hand),
                    false,
                );
            }
            // Reveal the sample in pick order, then randomize placement separately.
            for i in (1..cards.len()).rev() {
                let j = g.random(i + 1);
                cards.swap(i, i - j);
            }
            for p in cards {
                g.place_from_hand(p, false);
            }
            if shuffle {
                g.shuffle(crate::Side::Runner);
            }
        }
        (DerezOrPublicity(_), None) => return g.ask(Corp, Corp, source, rule(order)),
        (DerezOrPublicity(n), Some(CorpChoice(Choice::Decline))) => {
            return g.effects(Corp, source, &[Effect::BadPublicity(n)]);
        }
        (DerezOrPublicity(_), Some(Select(uid))) => return g.derez_by(Corp, uid),
        (OfferScore(uid), Some(Answer(true))) => return g.corp_apply(Action::Score(uid)),
        (OfferRez, Some(Answer(true))) => return install::rez_waiving_credits(g, source),
        (AdvanceForTag { target }, Some(Answer(true))) => {
            g.pay_tags(Corp, 1, None)?;
            g.place_advancement(target, 1)?;
        }
        (KeepHidden, Some(Select(uid))) => {
            let ids = crate::visibility::hand_prints(
                g.corp.hand.iter().filter(|p| p.uid != uid).map(|p| p.id),
            );
            g.reveal_group(Corp, ids, Some(crate::Location::Hand), false);
        }
        (
            DestinationFor {
                source: by,
                except_root,
            },
            Some(Action::Install {
                uid,
                server: Some(server),
                ..
            }),
        ) => return install_at(g, by, uid, server, except_root),
        (AdvanceAt(_), Some(Select(uid))) => {
            use cards::orders::LocalAdvancement;
            let Some(Rule::AdvanceLocal { counters, .. }) = printed(g, source) else {
                return Err("Missing advancement terms");
            };
            let n = match counters {
                LocalAdvancement::Place(amount) => amount(g.this_turn.installed_hq),
                LocalAdvancement::TrashThenPlace(n) => *n,
                LocalAdvancement::Transfer(n) => i16::from(*n),
            };
            g.place_advancement(uid, n)?;
        }
        (AdvanceLocal, Some(Select(uid))) => {
            use cards::orders::LocalAdvancement;
            let Some(Rule::AdvanceLocal { cost, counters, .. }) = printed(g, source) else {
                return Err("Missing advancement terms");
            };
            // The click opens the target choice. An activation price is
            // only paid after the Corp commits to the physical target.
            g.after_corp_payment(
                *cost,
                crate::PaymentReason::Activation,
                |g| match counters {
                    LocalAdvancement::TrashThenPlace(n) => {
                        let n = u8::try_from(*n).map_err(|_| "Invalid advancement count")?;
                        g.queue_on_installation(uid, uid, |_| Effect::AddAdvancement(n))?;
                        g.trash_by(Corp, source)
                    }
                    LocalAdvancement::Transfer(n) => g.move_advancement(source, uid, i16::from(*n)),
                    LocalAdvancement::Place(amount) => {
                        g.place_advancement(uid, amount(g.this_turn.installed_hq))
                    }
                },
            )?;
        }
        (MoveAllAdvancements, Some(Select(uid))) => {
            // Check the total before touching any donor. Each physical move
            // retains its own source and only the first can earn a grid bonus.
            let mut total = g.piece(uid).ok_or(missing)?.advancement;
            let mut donors = Vec::new();
            for p in g
                .installed_targets()
                .filter(|p| p.uid != uid && p.advancement > 0)
            {
                total = total
                    .checked_add(p.advancement)
                    .ok_or("Too many advancements")?;
                donors.push((p.uid, p.advancement));
            }
            for (donor, count) in donors {
                g.move_advancement(donor, uid, count)?;
            }
        }
        (RefundRez, Some(Select(uid))) => {
            let p = g.piece(uid).ok_or(missing)?;
            // Local and global cost changes must be quoted while still installed.
            let amount = if p.id.card().kind == Kind::Ice {
                g.ice_rez_cost(p)
            } else {
                g.root_rez_cost(p)
            }
            .unwrap_or(0);
            g.return_to_hand(uid)?;
            g.card_gain(source, Corp, amount)?;
        }
        (AdvanceFreshIce, Some(Select(uid))) => {
            g.place_advancement(uid, g.faceup_points())?;
        }
        (Place(n) | PlaceAnywhere(n) | OptionalPlaceAnywhere(n), Some(Select(uid))) => {
            g.place_advancement(uid, i16::from(n))?
        }
        (PlaceOn { count, target }, Some(Select(uid))) => {
            if count < 0 {
                return Err("Invalid advancement count");
            }
            if target == trace7_cards::orders::Placement::InstalledThenScore {
                g.effects(Corp, source, &[rule(OfferScore(uid))])?;
            }
            g.place_advancement(uid, count)?
        }
        (Distribute(n) | PlaceIndividually(n), Some(Select(uid))) => {
            g.place_advancement(uid, 1)?;
            if n > 1 {
                let next = if matches!(order, PlaceIndividually(_)) {
                    PlaceIndividually(n - 1)
                } else {
                    Distribute(n - 1)
                };
                return ask(g, source, next);
            }
        }
        (AddAgenda(source), Some(Select(uid))) => {
            // This is not scoring. The card enters face up, without its
            // printed on-score effect, but its ongoing text is active.
            let from_archives =
                matches!(source, cards::orders::AgendaSource::FacedownArchives { .. });
            let mut agenda = g.take(uid)?;
            agenda.faceup = true;
            g.enter_score_area(agenda, Corp, from_archives)?;
            if g.has_winning_score(Corp) {
                g.win(Corp, "points");
            }
        }
        (PlaceCounters(counter, max), Some(CorpChoice(Choice::Amount(n))))
            if (0..=i16::from(max)).contains(&n) =>
        {
            match counter {
                cards::orders::Counter::Power => g.add_power(source, n)?,
                cards::orders::Counter::Advancement => g.place_advancement(source, n)?,
            }
        }
        (ChooseAmount, None) => {
            return choose_amount(g, source);
        }
        (Recover(_), Some(Select(uid))) => return install::choose(g, source, uid, Score),
        (ReturnResource, Some(Select(uid))) => {
            g.return_to_stack(uid, false)?;
        }
        (ChooseUpgrade, Some(Select(uid))) => return ask(g, uid, MoveUpgrade),
        (ChooseCentral, Some(CorpChoice(Choice::SearchPile(zone)))) => {
            if let Some(zone) = zone {
                return ask(g, source, RevealAgenda(zone));
            }
        }
        (RevealAgenda(zone), Some(Select(uid))) => {
            if zone == Deck {
                g.shuffle(Corp);
            }
            g.reveal_for_destination(uid)?;
            return ask(g, uid, PlaceRevealed);
        }
        (RevealAgenda(Deck), Some(Answer(false))) => g.shuffle(Corp),
        (PlaceRevealed, Some(CorpChoice(Choice::HandOrBottom(bottom)))) => {
            if bottom {
                let from = g.location_before_move(source);
                let p = g.take(source)?;
                let id = p.id;
                g.place_in_deck(p, true);
                if from == crate::Location::Hand {
                    g.observed.revealed_left_hq(id);
                }
            } else {
                g.accept_revealed_to_hq(source)?;
            }
        }
        (Move { .. } | MoveUpgrade, Some(CorpChoice(Choice::MoveTo(destination)))) => {
            // Changing roots leaves the upgrade installed. Keep any
            // restrictions, grant order, counters and attachments in play.
            let public = g.activity.is_some() && g.public_piece(source).is_some();
            let upgrade = g.corp_targets().find(|p| p.uid == source).ok_or(missing)?;
            if !other_roots(g, upgrade).any(|s| s.id == destination) {
                return Err(missing);
            }
            let card = crate::Source::from(upgrade);
            g.relocate_root(source, &destination)?;
            g.record_occurrence(crate::Occurrence::RootMoved {
                card,
                server: destination,
                public: Some(public),
            });
            g.trigger(source, crate::Event::UpgradeMoved)?;
        }
        (DerezWithSource, Some(Select(uid))) => {
            g.derez(source)?;
            g.derez(uid)?;
        }
        (Look(_), None) if g.corp.deck.is_empty() => return after_order(g, source, false),
        (InstallFrom(Top(n)), None) => {
            if !install::terms(g, source).only_installable {
                g.look_at_top(Corp, Corp, n.into(), true);
            }
            return ask(g, source, order);
        }
        (Look(n), Some(Answer(true))) => {
            g.look_at_top(Corp, Corp, n.into(), false);
            return arrange(g, source, n);
        }
        (Look(_), Some(Answer(false))) => return after_order(g, source, false),
        (Arrange(n), Some(Select(uid))) => {
            g.selected.push(uid);
            return arrange(g, source, n);
        }
        (DrawIfBare(_), Some(Answer(true))) => g.draw(Corp, Orders::BARE_DRAW.into())?,
        (DistinctReward { credits, .. }, Some(CorpChoice(Choice::Gain(_)))) => {
            g.card_gain(source, Corp, credits)?;
        }
        (DistinctReward { .. }, Some(CorpChoice(Choice::Decline))) => {}
        (DistinctReward { credits, .. }, Some(CorpChoice(Choice::Different))) => {
            g.gain_clicks(Corp, 1)?;
            g.side = Corp;
            g.phase = crate::Phase::Action;
            g.combined = true;
            g.this_turn.distinct_action_from = Some(crate::Source::from(
                g.piece(source).ok_or("Missing action source")?,
            ));
            if g.actions().is_empty() {
                g.spend(Corp, 1)?;
                g.this_turn.distinct_action_from = None;
                g.card_gain(source, Corp, credits)?;
                g.after_action()?;
            }
        }
        (SecretCentral, Some(CorpChoice(Choice::Server(id)))) => g.secret_server = Some(id),
        (BuyBreakLimit { credits, count }, Some(Answer(true))) => {
            g.gain(crate::Side::Runner, credits)?;
            g.run
                .as_mut()
                .ok_or("Missing run")?
                .run_effects_mut()
                .printed_limits
                .push((source, count));
            g.record_reminder(crate::Occurrence::PrintedBreakLimit { count });
        }
        (ForceAnotherEncounter, Some(Select(uid))) => crate::run::encounter_ice(g, uid)?,
        (RecycleToRd, Some(Select(uid))) => return ask(g, source, PlaceInRd(uid)),
        (PlaceInRd(uid), Some(CorpChoice(Choice::Bottom(bottom)))) => {
            g.place_discard_on_deck(Corp, uid, bottom)?;
        }
        (OfferBottom { inspect }, None) => {
            let Some(card) = g.corp.deck.first() else {
                return Ok(());
            };
            let uid = card.uid;
            if inspect {
                g.look_at_top(Corp, Corp, 1, true);
            }
            return ask(g, uid, order);
        }
        (OfferBottom { .. }, Some(Answer(true))) => {
            if !g.corp.deck.first().is_some_and(|p| p.uid == source) {
                return Err(missing);
            }
            let mut card = g.take(source)?;
            g.rotate(&mut card);
            g.corp.deck.push(card);
            g.observed.rd_reordered();
            g.ordered_placement(Corp, Corp, true, None);
        }
        (MuteResource(n), Some(Select(uid))) => {
            let from = crate::Source::from(g.piece(source).ok_or("Missing source")?);
            g.card_gain(source, crate::Side::Runner, n)?;
            let until = g.serial + if g.active == Corp { 2 } else { 1 };
            g.runner_state
                .temporary_blanks
                .push((from, uid, until, g.turn + 1));
        }
        (OrderOrShuffle(n), None) => {
            let n = n.min(g.corp.deck.len().try_into().unwrap_or(u8::MAX));
            crate::effects::order::look(g, Corp, n);
            return ask(g, source, OrderOrShuffle(n));
        }
        (OrderOrShuffle(n), Some(Answer(ordered))) => {
            if ordered {
                return crate::effects::order::next(g, source, Corp, n);
            }
            g.shuffle(Corp);
        }
        (OfferHqForResource, Some(Select(uid))) => {
            g.effects(Corp, source, &[rule(ChooseTrashResource)])?;
            g.trash_private_card(uid)?;
        }
        (ChooseTrashResource, Some(Select(uid))) => g.trash_by(Corp, uid)?,
        (TrashIfInstalled, None) => {
            if g.installed().any(|p| p.uid == source) {
                g.trash_by(Corp, source)?;
            }
        }
        (DrawUpTo(_), Some(CorpChoice(Choice::Amount(n)))) => {
            if n > 0 {
                g.draw(Corp, n as usize)?;
            }
        }
        (ForbidRunnerInstall, None) => {
            g.runner_state.turn_effects.install_prohibited = Some(g.serial)
        }
        (StackNominated(_), None) => return g.ask(crate::Side::Runner, Corp, source, rule(order)),
        (StackNominated(_), Some(Select(uid))) => {
            g.return_to_stack(uid, false)?;
        }
        (TakeHostedProgram, Some(Select(uid))) => {
            if !g.installed_ice_cards().any(|p| p.uid == source) {
                return Ok(());
            }
            g.piece_mut(uid).ok_or("Missing hosted program")?.host = Some(source);
        }
        (InheritDefense, Some(Select(donor))) => return crate::run::inherit(g, source, donor),
        (ShuffleGripOrEnd, None) => {
            if g.runner.hand.is_empty() && g.runner.deck.len() < 2 {
                return crate::run::end_from_card(g, source);
            }
            return g.ask(crate::Side::Runner, Corp, source, rule(order));
        }
        (ShuffleGripOrEnd, Some(Answer(yes))) => {
            if !yes {
                return crate::run::end_from_card(g, source);
            }
            g.shuffle_hand_back(crate::Side::Runner);
        }
        (SwapOther, Some(Select(first))) => return ask(g, first, SwapPartner(source)),
        (SwapPartner(_), Some(Select(other))) => {
            if g.piece(other)
                .is_some_and(|p| p.id.card().kind == Kind::Ice)
            {
                return crate::runner::swap_ice(g, crate::Side::Corp, source, other);
            }
            exchange_non_ice(g, source, other)?;
        }
        (SpendToBoost, Some(CorpChoice(Choice::Amount(n)))) => {
            if !(0..=g.corp.credits).contains(&n) {
                return Err("Invalid boost");
            }
            let server = site_of(g, source)?;
            let price = crate::resolution::cost::credits(n, |g, amount| {
                g.pay_pool(
                    Corp,
                    amount,
                    crate::PaymentReason::Ability {
                        source,
                        stealth: false,
                    },
                )
                .map(drop)
            });
            return g.trash_for_corp_ability(source, &[rule(BoostAt(server, n))], price);
        }
        (BoostAt(_, n), Some(Select(uid))) => {
            g.queue_on_installation(source, uid, |ice| Effect::TurnStrength(ice, n))?;
        }
        (BoostWithPower, Some(Select(uid))) => {
            g.turn_effects
                .power_boosts
                .push(crate::installation::PowerBoost::new(uid, source));
        }
        (WithdrawUpTo(limit), Some(CorpChoice(Choice::Amount(n)))) if (0..=limit).contains(&n) => {
            g.effects(Corp, source, &[Effect::Gain(n)])?;
        }
        (SwapInstalled, Some(Select(other))) => {
            crate::runner::swap_ice(g, crate::Side::Corp, source, other)?;
        }
        (SwapIce(cost), Some(Select(other))) => {
            if let Some(clicks) = cost {
                g.spend(Corp, clicks)?;
            }
            crate::runner::swap_ice(g, crate::Side::Corp, source, other)?;
        }
        (BuyAdvancement(max), Some(Select(uid))) => return ask(g, uid, ChooseAdvancement(max)),
        (ChooseAdvancement(_), Some(CorpChoice(Choice::Amount(n)))) => {
            if n > 0 {
                g.pay(Corp, n)?;
                g.place_advancement(source, n)?;
            }
        }
        (TransferCredits(op), Some(CorpChoice(Choice::Amount(n)))) => {
            use trace7_cards::orders::Transfer;
            if !(0..=transfer_limit(g, source, op)).contains(&n) {
                return Err("Invalid transfer");
            }
            if op == Transfer::Deposit && n == 0 {
                // Depositing zero places a labelled counter. Withdrawing zero does nothing.
                g.piece_mut(source).ok_or("Missing asset")?.empty.credits = true;
            }
            match op {
                Transfer::Deposit => g.deposit_from_pool(Corp, source, n)?,
                Transfer::Withdraw { trash: false, .. } => {
                    g.collect_credits(Corp, source, n)?;
                }
                Transfer::Withdraw { trash: true, .. } => {
                    g.effects(Corp, source, &[Effect::Gain(n)])?;
                    g.trash_corp_cost(source)?;
                }
            }
        }
        (BuyIcePower, Some(CorpChoice(Choice::Amount(amount)))) => {
            if amount > 0 {
                g.pay(Corp, amount)?;
                if installed(g).any(|p| p.uid == source) {
                    return super::apply(g, source, None, CorpEffect::ChangePower(amount));
                }
            }
        }
        (OfferIceSearch, Some(Answer(true))) => {
            return super::apply(
                g,
                source,
                None,
                CorpEffect::ToHq(cards::orders::Search::RevealIce),
            );
        }
        (TrashVirus, Some(Select(uid))) => g.trash_installed(Some(Corp), uid)?,
        (RemoveHeapVirus, Some(Select(uid))) => {
            if !g.heap_locked() {
                let p = g.take(uid)?;
                g.runner.removed.push(p);
            }
        }
        (PreventBreaking, Some(Select(uid))) => {
            let target = crate::Source::from(g.piece(uid).ok_or(missing)?);
            let public = g.public_piece(uid).is_some();
            let source = crate::Source::from(g.piece(source).ok_or(missing)?);
            g.run
                .as_mut()
                .ok_or("Missing run")?
                .prevent_breaks(crate::run::BreakLock { source, target });
            g.record_reminder(crate::Occurrence::BreaksPrevented { target, public });
        }
        (ProtectPrinted, Some(Select(uid))) => {
            // Paying with unrezzed ice does not turn it faceup in Archives.
            g.trash_installed(Some(Corp), uid)?;
            if let Some(run) = &mut g.run
                && run.ice == Some(source)
            {
                run.printed_protected = true;
                g.record_reminder(crate::Occurrence::PrintedBreaksProtected);
            }
        }
        (DisableProgram, Some(Select(uid))) => {
            g.run
                .as_mut()
                .ok_or("Missing run")?
                .run_effects_mut()
                .disabled
                .push(uid);
        }
        (TrashInstalled(_), Some(Select(uid))) => g.trash_installed(Some(Corp), uid)?,
        (GiveFromStack(max), None) => {
            if !g.runner.deck.is_empty() && max > 0 {
                g.reveal_top(Corp, crate::Side::Runner, max.into());
                return ask(g, source, order);
            }
            g.shuffle(crate::Side::Runner);
            g.trash_by(Corp, source)?;
        }
        (GiveFromStack(_), Some(CorpChoice(Choice::Revealed(uid)))) => {
            let card = g.take(uid)?;
            g.card_gain(source, Corp, card.id.card().cost.unwrap_or(0))?;
            g.give_to_hand(card, crate::Location::Deck);
            g.shuffle(crate::Side::Runner);
            g.trash_by(Corp, source)?;
        }
        (RevealGrip, None) => g.reveal_grip(crate::Side::Runner, false),
        (RevealAndTrashGrip, Some(CorpChoice(Choice::Revealed(uid)))) => g.trash_by(Corp, uid)?,
        (TrashRevealedType | RevealAndTrashGrip, None) => {
            // Reveal the grip even if the declared type is absent. The menu
            // identifies prints rather than disclosing private hand handles.
            g.reveal_grip(crate::Side::Runner, false);
            return ask(g, source, order);
        }
        (TrashRevealedType, Some(CorpChoice(Choice::Revealed(uid)))) => g.trash_by(Corp, uid)?,
        (PlayOperations { origin: Deck, .. }, Some(Answer(false))) => g.shuffle(Corp),
        (PlayOperations { origin, remaining }, Some(Select(uid))) => {
            let id = g.piece(uid).ok_or(missing)?.id;
            // Only completion knows if a nested play ended the action phase.
            if remaining > 1 {
                g.effects(
                    Corp,
                    source,
                    &[rule(PlayOperations {
                        origin,
                        remaining: remaining - 1,
                    })],
                )?;
            }
            if origin == Deck {
                if matches!(
                    printed(g, source),
                    Some(Rule::PlayFromDeck { reveal: true, .. })
                ) {
                    g.reveal_from_rd(id);
                }
                // Set aside the selected operation before shuffling. Its
                // cost and effects may consult R&D, even for a zero cost.
                let card = g.take(uid)?;
                g.corp.resolving.push(card);
                g.shuffle(Corp);
            }
            return g.play_granted_operation(uid, CorpEffect::Orders(order));
        }
        (TrashGripToBreak, Some(Select(uid))) => {
            g.commit_grip_break(source)?;
            g.trash_as_cost(uid)?;
        }
        (LeaseInward(uid), None) => crate::run::lease_inward(g, source, uid)?,
        (RedirectAndTaxExit, Some(CorpChoice(Choice::MoveTo(server)))) => {
            crate::run::reroute::Arrival::Approach.redirect(g, &server)?;
            let run = g.run.as_mut().ok_or("Missing run")?;
            run.run_effects_mut().stack_exit.push(source);
            if !run.jack_locked() {
                g.effects(Corp, source, &[Effect::OfferJackOut { named: false }])?;
            }
        }
        (ReturnForExit, Some(Select(uid))) => {
            g.return_to_stack(uid, true)?;
            let run = g.run.as_mut().ok_or("Missing run")?;
            if run.run_effects().stack_exit.first() != Some(&source) {
                return Err("Unexpected exit cost");
            }
            run.run_effects_mut().stack_exit.remove(0);
            g.queue.push(crate::effects::Task::PayJackOut);
        }
        (RezAndIntercept, None) => {
            if g.piece(source)
                .and_then(|p| g.discounted_rez_cost(p, 0))
                .is_some()
            {
                return ask(g, source, order);
            }
        }
        (RezAndIntercept, Some(Answer(true))) => {
            let cost = g
                .piece(source)
                .and_then(|p| g.discounted_rez_cost(p, 0))
                .ok_or("Cannot rez")?;
            g.effects(Corp, source, &[rule(Intercept)])?;
            g.begin_rez(source, cost)?;
        }
        (Intercept, None) => return crate::run::reroute::intercept(g, source),
        (DamageOrEnd(n), None) => {
            if g.net_damage_cost_blocked() || g.runner.hand.len() < usize::from(n) {
                return crate::run::end_from_card(g, source);
            }
            g.ask(crate::Side::Runner, Corp, source, rule(order))?;
        }
        (DamageOrEnd(n), Some(Answer(yes))) => {
            if !yes {
                return crate::run::end_from_card(g, source);
            }
            g.damage_cost(n.into(), cards::behavior::Damage::Net)?;
        }
        (AdvanceThenAccess { max, fee }, Some(Select(card))) => {
            g.ask(
                Corp,
                Corp,
                card,
                rule(SetAdvance {
                    ice: source,
                    max,
                    fee,
                }),
            )?;
        }
        (SetAdvance { ice, fee, .. }, Some(CorpChoice(Choice::Amount(n)))) => {
            if n > 0 {
                g.place_advancement(source, n)?;
            }
            g.effects(Corp, ice, &[rule(PayOrAccess { card: source, fee })])?;
        }
        (PayOrAccess { card, fee }, None) => {
            if crate::run::available(g) < fee {
                return crate::run::access_root(g, card);
            }
            g.ask(crate::Side::Runner, Corp, source, rule(order))?;
        }
        (PayOrAccess { card, fee }, Some(Answer(pay))) => {
            if pay {
                return crate::pay::mandatory(g, fee);
            }
            return crate::run::access_root(g, card);
        }
        (MoveFromHere, Some(CorpChoice(Choice::MoveTo(server)))) => {
            crate::run::reroute::move_ice(g, source, &server, false)?;
        }
        (OfferOutermost, Some(Answer(true))) => {
            let Some(run) = &g.run else {
                return Ok(());
            };
            let server = run.server.clone();
            crate::run::reroute::move_ice(g, source, &server, false)?;
            let outside = g.server(&server).ok_or("Missing server")?.ice.len();
            if let Some(run) = &mut g.run {
                run.position = outside;
            }
        }
        (ExchangeSelfIce(income), Some(Select(uid))) => {
            g.effects(Corp, source, &[Effect::Gain(income)])?;
            super::selection::swap(g, source, source, uid)?;
        }
        (OfferChosenHqBreach, Some(Select(uid))) => {
            crate::run::BreachRequest::ChosenHq(uid).issue(g, source)?;
        }
        (GrantByGrip, Some(CorpChoice(Choice::Type(kind)))) => {
            g.record_occurrence(crate::Occurrence::TypeChosen(kind));
            g.reveal_grip(crate::Side::Runner, true);
            let count = g
                .runner
                .hand
                .iter()
                .filter(|p| p.id.card().kind == kind)
                .count();
            if count > 0 {
                crate::run::grant_from(g, source, source, count)?;
            }
        }
        (GainIceTypes { .. }, Some(CorpChoice(Choice::GainTypes(mask)))) => {
            if g.piece(source).is_some_and(|p| p.rezzed) {
                g.ice_types.retain(|(uid, _)| *uid != source);
                g.ice_types.push((source, mask));
            }
        }
        (ChooseCardType, Some(CorpChoice(Choice::Type(kind)))) => {
            g.record_occurrence(crate::Occurrence::TypeChosen(kind));
            let r = g.run.as_mut().ok_or("Missing encounter")?;
            r.card_types.retain(|&(uid, _)| uid != source);
            r.card_types.push((source, kind));
        }
        (Predict(gain), Some(CorpChoice(Choice::Predict(kind)))) => {
            let p = g.corp.deck.first().ok_or(missing)?;
            let (uid, actual) = (p.uid, p.id.card().kind);
            g.look_at_top(Corp, Corp, 1, false);
            if actual == kind {
                return ask(g, uid, Reveal(gain));
            }
        }
        (Reveal(gain), Some(Answer(true))) => {
            let print = g.piece(source).ok_or(missing)?.id;
            g.reveal_by_corp(print);
            g.card_gain(source, Corp, gain)?;
        }
        (_, None) => return ask(g, source, order),
        (_, Some(Answer(false))) => {}
        _ => return Err("Invalid Corp instruction"),
    }
    Ok(())
}
