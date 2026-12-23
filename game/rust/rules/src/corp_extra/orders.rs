//! Corp instructions that manipulate R&D or defer to the standard install
//! pipeline. Looking at cards is not a public reveal. Only the acting
//! side gets the selection menu, and the chosen order survives a save.
use super::{Action, Effect, Game, Kind, Piece, Result, Uid, definition};
use crate::{Side::Corp, cards};
pub(crate) mod install;
pub(crate) mod modes;
pub(crate) mod reverse;
use cards::{
    CorpEffect,
    Orders::{self, *},
    Origin::{self, *},
    orders::{Amount, Budget, Reordered, Rule},
};
pub(super) use install::install_at;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Subroutine(u16),
    Reverse(trace7_catalog::PrintId),
    RevealGrip(bool),
    Partition(u8),
    ChooseGroup(u8),
    Pay(i16),
    TrashFromHand,
    IceSlot { server: String, position: usize },
    Mode(u8),
    Done,
    Amount(i16),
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

pub(crate) fn central_face(server: cards::Central) -> u8 {
    match server {
        cards::Central::Hq => 1,
        cards::Central::Rd => 2,
        cards::Central::Archives => 3,
    }
}

pub(crate) fn local_roots(
    g: &Game,
    source: Uid,
    advanceable: bool,
) -> impl Iterator<Item = &Piece> {
    site(g, source)
        .into_iter()
        .flat_map(|s| &s.root)
        .filter(move |p| p.uid != source && (!advanceable || g.advanceable(p)))
}

fn site(g: &Game, source: Uid) -> Option<&crate::Server> {
    g.servers
        .iter()
        .find(|s| s.root.iter().any(|q| q.uid == source))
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
    g.servers.iter().filter(move |site| {
        crate::corp::install::fits(p, &site.id)
            && site.root.iter().all(|other| {
                p.uid != other.uid
                    && !crate::corp::Replacement::required(p.id.card(), other.id.card())
            })
    })
}

pub(crate) fn movable_upgrades(g: &Game) -> impl Iterator<Item = &Piece> {
    installed(g).filter(|p| {
        p.rezzed && p.id.card().kind == Kind::Upgrade && other_roots(g, p).next().is_some()
    })
}

fn printed(g: &Game, source: Uid) -> Option<&'static Rule> {
    definition(g.piece(source)?.id)?.order_rule
}

pub(crate) fn amount(g: &Game, source: Uid) -> Option<(&'static Amount, Budget)> {
    let printed = definition(g.piece(source)?.id)?.amount?;
    let rate = definition(g.piece(source)?.id)?
        .modifiers
        .iter()
        .find_map(|m| match m {
            trace7_cards::Modifier::RunTollPerPower { credits, .. } => Some(*credits),
            _ => None,
        })
        .unwrap_or(0);
    let budget = Budget {
        power: g.piece(source)?.power,
        run_fee: if rate == 0 {
            0
        } else {
            site(g, source).map_or(0, |s| crate::run::fees::quote(g, s).credits)
        },
        run_fee_per_power: rate,
        credits: g.corp.credits,
        bad_pub: i16::from(g.bad_pub),
        tags: g.runner.tags.into(),
        runner_credits: g.runner.credits,
        runner_funds: crate::pay::ordinary(g),
        rd: g.corp.deck.len().try_into().unwrap_or(i16::MAX),
        effective_tags: g.effective_tags().into(),
    };
    Some((printed, budget))
}

pub(crate) fn choose_amount(g: &mut Game, source: Uid) -> Result<()> {
    let (printed, budget) = amount(g, source).ok_or("Missing amount instruction")?;
    if !printed.confirm_zero && (printed.limit)(budget) == 0 {
        return commit_amount(g, source, 0);
    }
    let side = if matches!(
        self::printed(g, source),
        Some(Rule::AmountHint(
            trace7_cards::orders::AmountHint::ProtectHq { .. }
        ))
    ) {
        crate::Side::Runner
    } else {
        Corp
    };
    g.ask(side, Corp, source, rule(ChooseAmount))
}

fn commit_amount(g: &mut Game, source: Uid, n: i16) -> Result<()> {
    let (printed, budget) = amount(g, source).ok_or("Missing amount instruction")?;
    if !(0..=(printed.limit)(budget)).contains(&n) {
        return Err("Invalid amount");
    }
    let quote = (printed.quote)(budget, n);
    let tags = g
        .runner
        .tags
        .checked_sub(quote.remove_tags)
        .ok_or("Missing tag")?;
    if let Some(price) = quote.pay {
        g.pay(Corp, price)?;
    }
    g.runner.tags = tags;
    if printed.play_cost {
        if !g
            .corp
            .hand
            .iter()
            .chain(&g.corp.resolving)
            .any(|p| p.uid == source)
        {
            return Err("Missing operation");
        }
        let card = g.take(source)?;
        g.play_card(card)?;
    }
    g.effects(Corp, source, &quote.then)
}

pub(crate) fn transfer_limit(g: &Game, source: Uid, op: trace7_cards::orders::Transfer) -> i16 {
    use trace7_cards::orders::Transfer;
    match op {
        Transfer::Deposit => g.corp.credits,
        Transfer::Withdraw { .. } => g.piece(source).map_or(0, |p| p.credits),
    }
}

pub(super) fn options(g: &Game, source: Uid, order: Orders, out: &mut Vec<Action>) {
    use Action::{Answer, CorpChoice, Select};
    match order {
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
                    subtype.is_none_or(|t| g.corp_has_type(p, t)) && g.can_grant_operation(p)
                })
                .collect();
            if origin == Deck {
                eligible.sort_by_key(|p| p.id.name());
            }
            out.extend(eligible.into_iter().map(|p| Select(p.uid)));
            out.push(Answer(false));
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
        DiscountIceRez(_) => {
            out.extend(
                g.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| !p.rezzed)
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        ReturnForExit => out.extend(g.rig.iter().map(|p| Select(p.uid))),
        RedirectAndTaxExit => {
            if let Some(r) = &g.run {
                out.extend(
                    g.servers
                        .iter()
                        .filter(|s| s.id != r.server)
                        .map(|s| CorpChoice(Choice::MoveTo(s.id.clone()))),
                );
            }
        }
        MoveFromHere => out.extend(
            g.servers
                .iter()
                .map(|s| CorpChoice(Choice::MoveTo(s.id.clone()))),
        ),
        SetAdvance { max, .. } => {
            out.extend((0..=i16::from(max)).map(|n| CorpChoice(Choice::Amount(n))))
        }
        AdvanceThenAccess { .. } => {
            out.extend(
                g.servers
                    .iter()
                    .filter(|s| s.id.starts_with("remote"))
                    .flat_map(|s| &s.root)
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        OfferOutermost => out.extend([Answer(true), Answer(false)]),
        ExchangeSelfIce(_) => {
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| p.id.card().kind == Kind::Ice)
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        OfferChosenHqBreach => {
            out.extend(g.corp.hand.iter().map(|p| Select(p.uid)));
            out.push(Answer(false));
        }
        ShuffleOneFromHq => out.extend(g.corp.hand.iter().map(|p| Select(p.uid))),
        InstallPair { .. } => install::options(g, source, Hand, out),
        InstallFrom(origin) | InstallSeveral { origin, .. } => {
            install::options(g, source, origin, out);
            if origin == Search {
                out.push(CorpChoice(Choice::Shuffle));
            }
        }
        DestinationFor { source: by } => install::destinations(g, by, source, out),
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
            let preferred = g
                .replacement
                .as_ref()
                .map_or(total.min(full), |p| p.preferred_split(total, full));
            let minimum = (full - g.reserved_install_funds()).max(0);
            out.push(CorpChoice(Choice::Amount(preferred)));
            out.extend(
                (minimum..=total)
                    .filter(|n| *n != preferred)
                    .map(|n| CorpChoice(Choice::Amount(n))),
            );
        }
        AddAgenda(source) => {
            use cards::orders::AgendaSource;
            let (pile, limit, hidden) = match source {
                AgendaSource::Hand { max_points } => (&g.corp.hand, max_points, false),
                AgendaSource::FacedownArchives { unchanged } => {
                    if unchanged && g.added_archives {
                        return;
                    }
                    (&g.corp.discard, i16::MAX, true)
                }
            };
            out.extend(
                pile.iter()
                    .filter(|p| {
                        (!hidden || !p.faceup)
                            && p.id.card().kind == Kind::Agenda
                            && p.id.card().points.unwrap_or(0) <= limit
                    })
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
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
        PlaceAnywhere(_) | OptionalPlaceAnywhere(_) => {
            out.extend(installed(g).chain(&g.rig).map(|p| Select(p.uid)));
            if matches!(order, OptionalPlaceAnywhere(_)) {
                out.push(Answer(false));
            }
        }
        AdvanceFreshIce => {
            out.extend(
                g.servers
                    .iter()
                    .flat_map(|server| &server.ice)
                    .filter(|p| p.advancement == 0)
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        RefundRez => {
            out.extend(
                installed(g)
                    .filter(|p| p.rezzed && !p.fixed_installation())
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        Place(_) | Distribute(_) | PlaceIndividually(_) | MoveAllAdvancements => out.extend(
            installed(g)
                .filter(|p| matches!(order, Place(_)) || g.advanceable(p))
                .map(|p| Select(p.uid)),
        ),
        DerezWithSource => {
            if installed(g).any(|p| p.uid == source && p.rezzed) {
                out.extend(
                    installed(g)
                        .filter(|p| p.rezzed && !p.fixed_installation() && p.uid != source)
                        .map(|p| Select(p.uid)),
                );
                out.push(Answer(false));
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
            out.extend(cards.into_iter().map(|p| Select(p.uid)));
            if zone == Deck {
                out.push(Answer(false));
            }
        }
        PlaceRevealed => {
            out.extend([false, true].map(|bottom| CorpChoice(Choice::HandOrBottom(bottom))))
        }
        AdvanceLocal => {
            use trace7_cards::orders::LocalCards::*;
            let Some(Rule::AdvanceLocal { targets, .. }) = printed(g, source) else {
                return;
            };
            match targets {
                AdvanceableIce => {
                    if let Some(site) = g
                        .servers
                        .iter()
                        .find(|s| s.ice.iter().any(|p| p.uid == source))
                    {
                        out.extend(
                            site.ice
                                .iter()
                                .filter(|p| g.advanceable(p))
                                .map(|p| Select(p.uid)),
                        );
                    }
                }
                IceAndRoot => {
                    if let Some(s) = site(g, source) {
                        out.extend(s.ice.iter().chain(&s.root).map(|p| Select(p.uid)));
                    }
                }
                OtherRoot | AdvanceableRoot => out.extend(
                    local_roots(g, source, matches!(targets, AdvanceableRoot))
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
            if g.pool_version >= 6 {
                out.push(CorpChoice(Choice::Decline));
            }
        }
        SecretCentral => {
            use cards::Central::*;
            out.extend([Hq, Rd, Archives].map(|id| CorpChoice(Choice::Server(id))));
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
        ProtectPrinted => {
            out.extend(
                installed(g)
                    .filter(|p| p.uid != source)
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        OfferIceSearch => out.extend([Answer(true), Answer(false)]),
        ForceAnotherEncounter => {
            out.extend(
                g.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| p.uid != source && p.rezzed)
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
        RecycleToRd => {
            out.extend(g.corp.discard.iter().map(|p| Select(p.uid)));
            out.push(Answer(false));
        }
        PlaceInRd(_) => out.extend([
            CorpChoice(Choice::Bottom(false)),
            CorpChoice(Choice::Bottom(true)),
        ]),
        OfferBottom { .. } => out.extend([Answer(true), Answer(false)]),
        SwapIce(cost) => {
            out.extend(
                g.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| p.uid != source)
                    .map(|p| Select(p.uid)),
            );
            if cost.is_none() {
                out.push(Answer(false));
            }
        }
        BuyAdvancement(_) => {
            out.extend(
                installed(g)
                    .filter(|p| g.advanceable(p))
                    .map(|p| Select(p.uid)),
            );
            out.push(Answer(false));
        }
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
        ChooseCardType | GrantByGrip => {
            use Kind::*;
            let kinds: &[Kind] = if g.pool_version < 6 {
                &[Event, Program, Hardware, Resource]
            } else {
                &[
                    Event, Hardware, Program, Resource, Agenda, Asset, Ice, Operation, Upgrade,
                    Identity,
                ]
            };
            out.extend(kinds.iter().map(|&k| CorpChoice(Choice::Type(k))));
        }
        Predict(_) => {
            if !g.corp.deck.is_empty()
                && let Some(Rule::Prediction { kinds, .. }) = printed(g, source)
            {
                out.extend(kinds.iter().map(|&k| CorpChoice(Choice::Predict(k))));
                out.push(Answer(false));
            }
        }
        Arrange(n) => out.extend(
            g.corp
                .deck
                .iter()
                .take(n.into())
                .filter(|p| !g.selected.contains(&p.uid))
                .map(|p| Select(p.uid)),
        ),
        _ => out.extend([Answer(true), Answer(false)]),
    }
}

fn rule(e: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(e))
}
fn ask(g: &mut Game, source: Uid, e: Orders) -> Result<()> {
    let mut choices = Vec::new();
    options(g, source, e, &mut choices);
    if matches!(e, InstallFrom(Deck | Top(_)))
        && choices == [Action::Answer(false)]
        && install::terms(g, source).empty_hint.is_none()
    {
        if e == InstallFrom(Deck) {
            g.shuffle(Corp);
        }
        return Ok(());
    }
    if choices.is_empty()
        || (choices == [Action::Answer(false)]
            && !g.manual_windows[Corp as usize]
            && !matches!(e, InstallFrom(Top(_) | Deck | Search)))
    {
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
    if g.selected.len() + 1 < count {
        return ask(g, source, Arrange(n));
    }
    // Bring the chosen cards to the front without disturbing the tail.
    for id in std::mem::take(&mut g.selected).into_iter().rev() {
        let p = g.take(id)?;
        g.corp.deck.insert(0, p);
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
        (ChooseReverse, None) => return reverse::begin(g, source),
        (ChooseReverse, Some(CorpChoice(Choice::Reverse(back)))) => {
            return reverse::choose(g, source, back);
        }
        (InstallReverse(printed), None) => return reverse::install(g, source, printed),
        (Modes(progress), None) => return modes::offer(g, source, progress),
        (Modes(progress), Some(CorpChoice(Choice::Mode(index)))) => {
            return modes::select(g, source, progress, index);
        }
        (Modes(progress), Some(CorpChoice(Choice::Done)))
            if modes::optional(g, source, progress) =>
        {
            return Ok(());
        }
        (ShuffleOneFromHq, Some(Select(uid))) => {
            let mut card = g.take(uid)?;
            card.faceup = false;
            g.rotate(&mut card);
            g.corp.deck.push(card);
            g.shuffle(Corp);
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
        (InstallFrom(origin), Some(Select(uid))) => return install::choose(g, source, uid, origin),
        (InstallSeveral { origin, left }, Some(Select(uid))) => {
            if left > 1 {
                g.effects(
                    Corp,
                    source,
                    &[rule(InstallSeveral {
                        origin,
                        left: left - 1,
                    })],
                )?;
            }
            return install::choose(g, source, uid, origin);
        }
        (OfferScore(uid), Some(Answer(true))) => return g.corp_apply(Action::Score(uid)),
        (OfferRez, Some(Answer(true))) => {
            let id = g.piece(source).ok_or(missing)?.id;
            if g.rez_minimum(id, 0).is_ok() {
                g.begin_rez(source, 0)?;
            }
        }
        (AdvanceForTag { target }, Some(Answer(true))) => {
            if g.runner.tags == 0 {
                return Err("No tag to remove");
            }
            g.remove_tags_by(Corp, 1)?;
            g.place_advancement(target, 1)?;
        }
        (KeepHidden, Some(Select(uid))) => {
            g.revealed
                .extend(g.corp.hand.iter().filter(|p| p.uid != uid).map(|p| p.id));
        }
        (
            DestinationFor { source: by },
            Some(Action::Install {
                uid,
                server: Some(server),
                ..
            }),
        ) => return install_at(g, by, uid, server),
        (AdvanceLocal, Some(Select(uid))) => {
            let Some(Rule::AdvanceLocal {
                cost,
                counters,
                trash,
                ..
            }) = printed(g, source)
            else {
                return Err("Missing advancement terms");
            };
            let amount = counters(g.installed_hq);
            g.pay(Corp, *cost)?;
            if *trash {
                g.queue.push(crate::effects::Task::AdvanceInstalled {
                    uid,
                    counters: amount,
                });
                crate::run::before_paid_trash(g, source);
                g.trash_by(Corp, source)?;
            } else {
                g.piece_mut(source).ok_or(missing)?.used = Some(g.serial);
                g.place_advancement(uid, amount)?;
            }
        }
        (MoveAllAdvancements, Some(Select(uid))) => {
            let mut moved = 0i16;
            let mut removed = Vec::new();
            let recording = g.activity.is_some();
            for p in g
                .servers
                .iter_mut()
                .flat_map(|s| s.root.iter_mut().chain(&mut s.ice))
                .chain(&mut g.rig)
            {
                if p.uid != uid && p.advancement > 0 {
                    let n = std::mem::take(&mut p.advancement);
                    moved = moved.checked_add(n).ok_or("Too many advancements")?;
                    if recording {
                        removed.push((crate::Source::from(&*p), n));
                    }
                }
            }
            let target = g.piece_mut(uid).ok_or(missing)?;
            target.advancement = target
                .advancement
                .checked_add(moved)
                .ok_or("Too many advancements")?;
            let card = crate::Source::from(&*target);
            let remaining = target.advancement;
            for (source, n) in removed {
                g.record_counter(source, crate::CounterKind::Advancement, -n, 0);
            }
            g.record_counter(card, crate::CounterKind::Advancement, moved, remaining);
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
        (
            Place(n) | PlaceAnywhere(n) | OptionalPlaceAnywhere(n) | PlaceOn { count: n, .. },
            Some(Select(uid)),
        ) => {
            if matches!(
                order,
                PlaceOn {
                    target: trace7_cards::orders::Placement::InstalledThenScore,
                    ..
                }
            ) {
                g.effects(Corp, source, &[rule(OfferScore(uid))])?;
            }
            g.place_advancement(uid, i16::from(n))?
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
        (ChooseAmount, Some(CorpChoice(Choice::Amount(n)))) => {
            return commit_amount(g, source, n);
        }
        (Recover(_), Some(Select(uid))) => return install::choose(g, source, uid, Score),
        (ReturnResource, Some(Select(uid))) => {
            let mut p = g.detach(uid)?;
            p.faceup = false;
            g.rotate(&mut p);
            g.runner.deck.insert(0, p);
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
            let id = g.piece(uid).ok_or(missing)?.id;
            g.reveal_by_corp(id);
            return ask(g, uid, PlaceRevealed);
        }
        (RevealAgenda(Deck), Some(Answer(false))) => g.shuffle(Corp),
        (PlaceRevealed, Some(CorpChoice(Choice::HandOrBottom(bottom)))) => {
            let mut p = g.take(source)?;
            g.rotate(&mut p);
            p.faceup = false;
            if bottom {
                g.corp.deck.push(p);
            } else {
                g.corp.hand.push(p);
            }
        }
        (Move { .. } | MoveUpgrade, Some(CorpChoice(Choice::MoveTo(destination)))) => {
            let p = g.take(source)?;
            let card = crate::Source::from(&p);
            g.server_mut(&destination).ok_or(missing)?.root.push(p);
            g.record_occurrence(crate::Occurrence::RootMoved {
                card,
                server: destination,
            });
            g.trigger(source, crate::Event::UpgradeMoved)?;
        }
        (DerezWithSource, Some(Select(uid))) => {
            for id in [source, uid] {
                let p = g.piece_mut(id).ok_or(missing)?;
                p.rezzed = false;
                p.faceup = false;
                p.runner_seen = true;
            }
        }
        (Look(_), None) if g.corp.deck.is_empty() => return after_order(g, source, false),
        (InstallFrom(Top(n)), None) => {
            g.looks[Corp as usize].extend(g.corp.deck.iter().take(n.into()).map(|p| (Corp, p.id)));
            return ask(g, source, order);
        }
        (Look(n), Some(Answer(true))) => {
            g.looks[Corp as usize].extend(g.corp.deck.iter().take(n.into()).map(|p| (Corp, p.id)));
            return arrange(g, source, n);
        }
        (Look(_), Some(Answer(false))) => return after_order(g, source, false),
        (Arrange(n), Some(Select(uid))) => {
            g.selected.push(uid);
            return arrange(g, source, n);
        }
        (DrawIfBare(_), Some(Answer(true))) => g.draw(Corp, 1)?,
        (DistinctReward { credits, .. }, Some(CorpChoice(Choice::Gain(_)))) => {
            g.card_gain(source, Corp, credits)?;
        }
        (DistinctReward { .. }, Some(CorpChoice(Choice::Decline))) => {}
        (DistinctReward { credits, .. }, Some(CorpChoice(Choice::Different))) => {
            g.gain_clicks(Corp, 1)?;
            g.side = Corp;
            g.phase = crate::Phase::Action;
            g.combined = true;
            g.different_action = true;
            if g.actions().is_empty() {
                g.corp.clicks -= 1;
                g.different_action = false;
                g.card_gain(source, Corp, credits)?;
                g.after_action()?;
            }
        }
        (SecretCentral, Some(CorpChoice(Choice::Server(id)))) => g.secret_server = Some(id),
        (RevealCentral, None) => {
            let server = g.secret_server.take().unwrap_or(cards::Central::Hq);
            g.corp.identity.face = central_face(server);
            if g.run.as_ref().is_some_and(|r| r.server == server.id()) && !g.corp.deck.is_empty() {
                return ask(g, source, TrashTopToRecover);
            }
        }
        (TrashTopToRecover, Some(Answer(true))) => {
            let uid = g.corp.deck.first().ok_or("Missing R&D card")?.uid;
            g.enqueue(
                Corp,
                source,
                Some(crate::Event::SuccessfulCentral),
                &[Effect::Corp(CorpEffect::ToHq(
                    cards::orders::Search::Recover,
                ))],
            );
            g.trash_installed(Some(Corp), uid)?;
        }
        (BuyBreakLimit { credits, count }, Some(Answer(true))) => {
            g.gain(crate::Side::Runner, credits)?;
            g.run
                .as_mut()
                .ok_or("Missing run")?
                .printed_limits
                .push((source, count));
        }
        (ForceAnotherEncounter, Some(Select(uid))) => crate::run::encounter_ice(g, uid)?,
        (RecycleToRd, Some(Select(uid))) => return ask(g, source, PlaceInRd(uid)),
        (PlaceInRd(uid), Some(CorpChoice(Choice::Bottom(bottom)))) => {
            if !g.corp.discard.iter().any(|p| p.uid == uid) {
                return Err(missing);
            }
            let mut card = g.take(uid)?;
            card.faceup = false;
            g.rotate(&mut card);
            let index = if bottom { g.corp.deck.len() } else { 0 };
            g.corp.deck.insert(index, card);
        }
        (OfferBottom { inspect }, None) => {
            let Some(card) = g.corp.deck.first() else {
                return Ok(());
            };
            if inspect {
                g.looks[Corp as usize].push((Corp, card.id));
            }
            let uid = card.uid;
            return ask(g, uid, order);
        }
        (OfferBottom { .. }, Some(Answer(true))) => {
            if !g.corp.deck.first().is_some_and(|p| p.uid == source) {
                return Err(missing);
            }
            let mut card = g.take(source)?;
            g.rotate(&mut card);
            g.corp.deck.push(card);
        }
        (SwapIce(cost), Some(Select(other))) => {
            if let Some(clicks) = cost {
                g.spend(Corp, clicks)?;
            }
            crate::runner::exchange(g, source, other)?;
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
            if n == 0 {
                // An explicit transfer of zero still leaves a labelled counter on the card.
                g.piece_mut(source)
                    .ok_or("Missing asset")?
                    .empty_credit_counter = true;
            }
            match op {
                Transfer::Deposit => {
                    g.pay(Corp, n)?;
                    g.add_hosted_credits(source, n)?;
                }
                Transfer::Withdraw { trash: false, .. } => {
                    g.collect_credits(Corp, source, n)?;
                }
                Transfer::Withdraw { trash: true, .. } => {
                    g.effects(Corp, source, &[Effect::Gain(n)])?;
                    g.trash_as_cost(source)?;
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
            g.run.as_mut().ok_or("Missing run")?.cannot_break.push(uid);
        }
        (ProtectPrinted, Some(Select(uid))) => {
            g.trash_by(Corp, uid)?;
            if let Some(run) = &mut g.run
                && run.ice == Some(source)
            {
                run.printed_protected = true;
            }
        }
        (DisableProgram, Some(Select(uid))) => {
            g.run.as_mut().ok_or("Missing run")?.disabled.push(uid);
        }
        (TrashInstalled(_), Some(Select(uid))) => g.trash_installed(Some(Corp), uid)?,
        (GiveFromStack(max), None) => {
            if !g.runner.deck.is_empty() && max > 0 {
                g.revealed
                    .extend(g.runner.deck.iter().take(max.into()).map(|p| p.id));
                return ask(g, source, order);
            }
            g.shuffle(crate::Side::Runner);
            g.trash(source)?;
        }
        (GiveFromStack(_), Some(CorpChoice(Choice::Revealed(uid)))) => {
            let mut card = g.take(uid)?;
            g.card_gain(source, Corp, card.id.card().cost.unwrap_or(0))?;
            g.rotate(&mut card);
            g.runner.hand.push(card);
            g.shuffle(crate::Side::Runner);
            g.trash(source)?;
        }
        (RevealGrip, None) => g.reveal_grip_by_corp(),
        (RevealAndTrashGrip, Some(CorpChoice(Choice::Revealed(uid)))) => g.trash_by(Corp, uid)?,
        (TrashRevealedType | RevealAndTrashGrip, None) => {
            // Reveal the grip even if the declared type is absent. The menu
            // identifies prints rather than disclosing private hand handles.
            g.reveal_grip_by_corp();
            return ask(g, source, order);
        }
        (TrashRevealedType, Some(CorpChoice(Choice::Revealed(uid)))) => g.trash(uid)?,
        (PlayOperations { origin, remaining }, None) => {
            if origin == Deck {
                let mut candidates = Vec::new();
                options(g, source, order, &mut candidates);
                if candidates == [Answer(false)] {
                    g.shuffle(Corp);
                    return Ok(());
                }
            }
            return ask(g, source, PlayOperations { origin, remaining });
        }
        (PlayOperations { origin: Deck, .. }, Some(Answer(false))) => g.shuffle(Corp),
        (PlayOperations { origin, remaining }, Some(Select(uid))) => {
            let id = g.piece(uid).ok_or(missing)?.id;
            if remaining > 1 && !id.card().has_subtype("terminal") {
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
                    g.reveal_by_corp(id);
                }
                // Set aside the selected operation before shuffling. Its
                // cost and effects may consult R&D, even for a zero cost.
                let card = g.take(uid)?;
                g.corp.resolving.push(card);
                g.shuffle(Corp);
            }
            return g.play_operation(uid);
        }
        (TrashGripToBreak, Some(Select(uid))) => {
            g.trash_as_cost(uid)?;
            crate::run::select(g, source, 1)?;
        }
        (LeaseInward(uid), None) => crate::run::lease_inward(g, source, uid)?,
        (DiscountIceRez(discount), Some(Select(uid))) => {
            if let Some(cost) = g
                .piece(uid)
                .and_then(|p| g.discounted_rez_cost(p, discount))
            {
                g.rez(uid, cost)?;
            }
        }
        (RedirectAndTaxExit, Some(CorpChoice(Choice::MoveTo(server)))) => {
            crate::run::reroute::redirect_outside(g, &server)?;
            let run = g.run.as_mut().ok_or("Missing run")?;
            run.stack_exit.push(source);
            if !run.jack_locked() {
                g.effects(Corp, source, &[Effect::OfferJackOut { named: false }])?;
            }
        }
        (ReturnForExit, Some(Select(uid))) => {
            let mut piece = g.leave_play(uid)?.ok_or("Missing installed card")?;
            g.rotate(&mut piece);
            piece.faceup = false;
            piece.rezzed = false;
            g.runner.deck.push(piece);
            let run = g.run.as_mut().ok_or("Missing run")?;
            if run.stack_exit.first() != Some(&source) {
                return Err("Unexpected exit cost");
            }
            run.stack_exit.remove(0);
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
            g.rez(source, cost)?;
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
            if g.installed().any(|p| p.uid == source) {
                g.effects(Corp, source, &[Effect::TrashSelf])?;
            }
            crate::run::breach_hq_first(g, uid)?;
        }
        (GrantByGrip, Some(CorpChoice(Choice::Type(kind)))) => {
            let by = g.piece(source).ok_or(missing)?.id;
            g.reveal_grip_by_corp();
            let count = g
                .runner
                .hand
                .iter()
                .filter(|p| p.id.card().kind == kind)
                .count();
            for _ in 0..count {
                crate::run::grant(g, source, by)?;
            }
        }
        (GainIceTypes { .. }, Some(CorpChoice(Choice::GainTypes(mask)))) => {
            if g.piece(source).is_some_and(|p| p.rezzed) {
                g.ice_types.retain(|(uid, _)| *uid != source);
                g.ice_types.push((source, mask));
            }
        }
        (ChooseCardType, Some(CorpChoice(Choice::Type(kind)))) => {
            let r = g.run.as_mut().ok_or("Missing encounter")?;
            r.card_types.retain(|&(uid, _)| uid != source);
            r.card_types.push((source, kind));
        }
        (Predict(gain), Some(CorpChoice(Choice::Predict(kind)))) => {
            let p = g.corp.deck.first().ok_or(missing)?;
            g.looks[Corp as usize].push((Corp, p.id));
            if p.id.card().kind == kind {
                return ask(g, p.uid, Reveal(gain));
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
