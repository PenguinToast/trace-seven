//! Power counters, program searches and ordered run rewards.
//! A choice can suspend another reward or a paid window. Follow-ups run
//! only after the chosen installation and its own triggers have resolved.
use super::{Choice, HeapOffer, INVALID, Pending, finish, install, notify, reactions::interrupt};
use crate::{
    Action, Effect, Event, Game, Kind, Piece, Result, Side::Runner, Uid, effects::Task, run,
};
use serde::{Deserialize, Serialize};

use super::resource;
pub use trace7_cards::modes::Key as Mode;
use trace7_cards::{
    definition,
    modes::{Chosen, Menu, OptionText, Reward},
};

/// Preserve the run's original count across nested installs and searches.
/// Spent benefits use the same stable keys as the submitted decisions.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Modes {
    pub source: Uid,
    /// Only borrowed instructions need a separate print. Native menus keep
    /// their original signed scope and checkpoint encoding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    borrowed: Option<crate::PrintId>,
    pub passed: u16,
    pub picked: Chosen<Mode>,
}

impl Modes {
    fn start(g: &Game, source: Uid) -> Result<Self> {
        let owner = g.piece(source).ok_or(INVALID)?;
        let print = g.ability_print(owner);
        Ok(Self {
            source,
            borrowed: (print != owner.id).then_some(print),
            passed: u16::try_from(run::passed_count(g)).map_err(|_| INVALID)?,
            picked: Chosen::EMPTY,
        })
    }

    fn instruction(self, g: &Game) -> Option<&'static Menu> {
        let print = self
            .borrowed
            .or_else(|| g.piece(self.source).map(|p| p.id))?;
        definition(print)?.modes
    }

    pub fn count(self) -> usize {
        self.picked.len()
    }

    pub fn menu(self, g: &Game) -> Option<&'static Menu> {
        let menu = self.instruction(g)?;
        (menu.recognizes(self.picked) && self.count() < menu.limit(self.passed.into()))
            .then_some(menu)
    }

    pub fn option(self, g: &Game, key: Mode) -> Option<&'static OptionText> {
        self.menu(g)?
            .available(self.picked)
            .find(|option| option.reward.key() == key)
    }
}

/// An ineffective mode still consumes a choice. Evaluate warnings on
/// demand: an earlier draw, install, or credit gain may change the targets.
pub fn mode_warning(g: &Game, option: &OptionText) -> Option<&'static str> {
    let warning = option.warning?;
    let useful = match option.reward {
        Reward::InstallFromHeap { kind, discount } => {
            !g.heap_locked()
                && g.runner
                    .discard
                    .iter()
                    .any(|p| p.id.card().kind == kind && install::eligible_with(g, p, discount))
        }
        Reward::Program => programs(g).next().is_some(),
        Reward::Charge => g.rig.iter().any(|p| p.power > 0),
        Reward::Install { discount } => install::discounted_grip(g, discount).next().is_some(),
        Reward::RemoveTags(_) => g.runner.tags > 0,
        _ => true,
    };
    (!useful).then_some(warning)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum After {
    Move {
        paid: super::PaidMove,
        intended: crate::Source,
    },
    TrashInspected(Vec<u64>),
    AttachInstalled {
        source: Uid,
        target: crate::InstallationId,
    },
    DiscountCost(Box<super::discount::Paid>),
    SearchToGrip {
        source: Uid,
        filter: trace7_cards::selection::Program,
    },
    SearchProgram(Uid),
    ReplaceFromStack {
        source: Uid,
        old: trace7_catalog::PrintId,
        faceup: bool,
        discount: i16,
        searched: bool,
    },
    StackPurchase {
        offer: super::stack::Offer,
        target: Uid,
    },
    StackChoice {
        source: Uid,
        search: trace7_cards::selection::StackChoice,
    },
    SearchBreaker(Uid),
    RevealBreaker(Uid),
    SearchHost(Uid),
    SearchForTurn(Uid),
    ShuffleHeld,
    Modes(Modes),
    ChargeInstalled {
        source: Uid,
        target: crate::InstallationId,
    },
    ExpireProgram {
        source: Uid,
        target: crate::InstallationId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attack: Option<run::RunOwner>,
    },
    CountAccess,
    CheckMemory,
    ResumeReaction((crate::Phase, crate::Side)),
    PowerPurchase {
        target: crate::InstallationId,
        amount: i16,
    },
    RemoveTag,
    PurchasedTagRemoval(u16),
}

impl After {
    /// Once paid, only the instruction belongs on the stack. The picker
    /// has already returned control to its caller before a reaction opens.
    pub(crate) fn paid(self, g: &mut Game, at: crate::resolution::Boundary) -> Result<()> {
        if !crate::resolution::WRITE_FRAMES
            && matches!(
                self,
                Self::PowerPurchase { .. } | Self::RemoveTag | Self::PurchasedTagRemoval(_)
            )
        {
            return after(g, self);
        }
        at.finish(g, self, |next, g| after(g, next), Task::RunnerAfter)
    }
}

pub(crate) fn after(g: &mut Game, next: After) -> Result<()> {
    match next {
        After::PowerPurchase { target, amount } => {
            if target.in_rig(g).is_some() {
                g.add_power(target.uid, amount)?;
            }
            Ok(())
        }
        After::RemoveTag => g.remove_paid_tag(),
        After::PurchasedTagRemoval(n) => g.remove_tags_by(Runner, n),
        After::Move { paid, intended } => paid.announce(g, intended),
        After::SearchToGrip { source, filter } => super::routes::search_to_grip(g, source, filter),
        After::StackPurchase { offer, target } => offer.paid(g, target),
        After::StackChoice { source, search } => super::stack::select(g, source, search),
        After::SearchProgram(source) => search(g, source),
        After::ReplaceFromStack {
            source,
            old,
            faceup,
            discount,
            searched,
        } => {
            // Trashing the old card may have reduced the Runner's memory.
            // Resolve that obligation before searching or quoting a card.
            if super::enforce_memory(g) {
                g.queue.push(Task::RunnerAfter(next));
                return Ok(());
            }
            if !searched {
                return super::search_stack(
                    g,
                    After::ReplaceFromStack {
                        source,
                        old,
                        faceup,
                        discount,
                        searched: true,
                    },
                );
            }
            g.offer_install_discount(source, discount);
            interrupt(
                g,
                Pending::StackInstall {
                    source,
                    replacing: Some((old, faceup)),
                },
            )
        }
        After::SearchBreaker(source) => super::routes::search(g, source),
        After::RevealBreaker(source) => g.reveal_breaker_from_stack(source),
        After::SearchForTurn(source) => {
            super::temporary::offer(g, source, super::ProgramPrompt::Stack)
        }
        After::SearchHost(source) => super::ask(
            g,
            Pending::HostFromPile {
                source,
                area: Some(trace7_cards::selection::ProgramArea::Stack),
            },
        ),
        After::Modes(progress) => interrupt(g, Pending::Modes(progress)),
        After::ExpireProgram {
            source,
            target,
            attack,
        } => {
            let origin = g.queue.origin();
            if let Some(uid) = target
                .in_rig(g)
                .filter(|p| !p.id.card().has_subtype("trojan"))
                .map(|p| p.uid)
                && let Some(run) = g.active_run_mut()
                && attack.is_none_or(|owner| run.owner == owner)
            {
                run.defer_trash(source, uid, origin);
            }
            Ok(())
        }
        After::ChargeInstalled { source, target } => {
            if target.in_rig(g).is_some_and(|p| p.power > 0) {
                interrupt(g, Pending::ChargeInstalled { source, target })?;
            }
            Ok(())
        }
        After::AttachInstalled { source, target } => {
            if let Some(uid) = target.in_rig(g).map(|p| p.uid)
                && g.runner.resolving.iter().any(|p| p.uid == source)
            {
                let condition = g.take(source)?;
                g.attach_condition(condition, uid)?;
            }
            Ok(())
        }
        After::DiscountCost(offer) => offer.resume(g),
        After::ResumeReaction(resume) => super::reactions::set_return(g, resume),
        After::TrashInspected(handles) => {
            let start = g.runner.discard.len();
            for handle in handles {
                // An intervening shuffle changes all hidden handles.
                if let Some(i) = g.runner.deck.iter().position(|p| p.handle == handle) {
                    let mut card = g.edit_deck(crate::Side::Runner).remove(i);
                    card.faceup = true;
                    g.runner.discard.push(card);
                }
            }
            g.heap_batch(start, crate::Location::Deck, Runner)
        }
        After::ShuffleHeld => super::set_aside::shuffle(g),
        After::CheckMemory => {
            super::enforce_memory(g);
            Ok(())
        }
        After::CountAccess => {
            if run::remaining(g) >= 2 {
                notify(g, Event::RdMultiAccess)?;
            }
            Ok(())
        }
    }
}

pub(crate) fn threat_modes(g: &mut Game, source: Uid, threshold: u8) -> Result<()> {
    if g.corp.points.max(g.runner.points) >= i16::from(threshold) {
        return modes(g, source);
    }
    let first = Modes::start(g, source)?
        .instruction(g)
        .and_then(|menu| menu.choices.first())
        .ok_or(INVALID)?;
    resolve_mode(g, source, first.reward)
}

pub(super) fn modes(g: &mut Game, source: Uid) -> Result<()> {
    let progress = Modes::start(g, source)?;
    let menu = progress.instruction(g).ok_or(INVALID)?;
    if matches!(menu.count, trace7_cards::modes::Count::PowerCycle(_)) {
        let power = g.piece(source).ok_or(INVALID)?.power;
        g.add_power(source, 1)?;
        if let Some(reward) = usize::try_from(power)
            .ok()
            .and_then(|n| menu.next_power_reward(n))
        {
            return resolve_mode(g, source, reward);
        }
        // The reward survives an interrupt. Reset only the installation
        // that earned it. The native identity has no rig lifetime.
        if g.rig.iter().any(|p| p.uid == source) {
            g.queue_on_installation(source, source, |_| Effect::ClearPower)?;
        } else {
            g.effects(Runner, source, &[Effect::ClearPower])?;
        }
    }
    if menu.limit(progress.passed.into()) == 0 {
        return Ok(());
    }
    after(g, After::Modes(progress))
}

fn resolve_mode(g: &mut Game, source: Uid, reward: Reward) -> Result<()> {
    match reward {
        Reward::InstallFromHeap { kind, discount } => {
            let cards = g
                .runner
                .discard
                .iter()
                .filter(|p| p.id.card().kind == kind)
                .map(|p| p.uid)
                .collect();
            offer_batch(g, source, cards, discount, false, Some(kind))
        }
        Reward::Instructions(_, sequence) => g.effects(Runner, source, sequence),
        Reward::Gain(credits) => g.effects(Runner, source, &[Effect::Gain(credits)]),
        Reward::Program => search(g, source),
        Reward::Charge => charge(g, source, false),
        Reward::Draw(n) => g.draw(Runner, n.into()),
        Reward::Install { discount } => resource::install_discounted(g, source, discount),
        Reward::RemoveTags(n) => {
            resource::resolve_effect(g, source, trace7_cards::Response::RemoveTags(n))
        }
        Reward::TrashBudget(credits) => g.add_hosted_credits(source, credits),
    }
}

pub(super) fn charge(g: &mut Game, source: Uid, optional: bool) -> Result<()> {
    if g.rig.iter().any(|p| p.power > 0) {
        interrupt(g, Pending::Charge { source, optional })?;
    }
    Ok(())
}

fn add_power(g: &mut Game, uid: Uid) -> Result<()> {
    if !g.rig.iter().any(|p| p.uid == uid && p.power > 0) {
        return Err(INVALID);
    }
    g.add_power(uid, 1)
}

/// Resolve all optional counter spends before checking any abilities
/// conditional on the *final* access quota, even if R&D has fewer cards.
pub fn rd_access(g: &mut Game) -> Result<()> {
    g.queue.push(Task::RunnerAfter(After::CountAccess));
    notify(g, Event::RdAccessCount)?;
    notify(g, Event::RdBreach)
}

fn spend_for_access(g: &mut Game, source: Uid, power: u8, count: u8) -> Result<()> {
    if power == 0 {
        return run::extra_access(g, usize::from(count));
    }
    let server = g.run.as_ref().ok_or("Missing run")?.breach_server();
    let server = run::Run::access_central(server)?;
    let purpose = crate::CounterPurpose::Access { count, server };
    g.spend_power_for(source, power, Some(purpose))?;
    g.run
        .as_mut()
        .ok_or("Missing run")?
        .increase_access(usize::from(count))?;
    g.used_hardware(source)
}

pub(super) fn access(g: &mut Game, source: Uid, limit: u8) -> Result<()> {
    let Some(p) = g.piece(source) else {
        return Ok(());
    };
    let cost = p.power.clamp(0, i16::from(limit)) as u8;
    if cost > 0 || limit == 0 {
        interrupt(g, Pending::AccessPower { source, cost })?;
    }
    Ok(())
}

fn eligible_program(g: &Game, p: &Piece) -> bool {
    p.id.card().kind == Kind::Program && install::eligible(g, p)
}

pub fn stack_choices(
    g: &Game,
    replacing: Option<(trace7_catalog::PrintId, bool)>,
) -> impl Iterator<Item = &Piece> {
    let kind = match replacing {
        None => Some(Kind::Program),
        Some((old, faceup)) => faceup.then_some(old.card().kind),
    };
    g.runner
        .deck
        .iter()
        .filter(move |p| Some(p.id.card().kind) == kind && install::eligible(g, p))
}

pub fn programs(g: &Game) -> impl Iterator<Item = &Piece> {
    stack_choices(g, None)
}

pub(crate) fn heap_programs(g: &Game) -> impl Iterator<Item = &Piece> {
    let unlocked = !g.heap_locked();
    g.runner
        .discard
        .iter()
        .filter(move |p| unlocked && eligible_program(g, p))
}

fn matching_copies(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    let print = g.piece(source).map(|p| p.id);
    let unlocked = !g.heap_locked();
    g.runner
        .discard
        .iter()
        .filter(move |p| unlocked && Some(p.id) == print)
}

pub(super) fn shuffle_copy(g: &mut Game, source: Uid) -> Result<()> {
    if matching_copies(g, source).next().is_none() {
        return Ok(());
    }
    interrupt(g, Pending::ShuffleCopy { source })
}

pub(super) fn reinstallable(g: &Game, uid: Uid) -> bool {
    !g.heap_locked()
        && g.runner
            .discard
            .iter()
            .any(|p| p.uid == uid && install::eligible(g, p))
}

pub(crate) fn heap_installable(g: &Game, uid: Uid) -> bool {
    g.runner.clicks > 0 && reinstallable(g, uid)
}

pub(crate) fn install_from_discard(g: &mut Game, mut batch: Vec<Uid>) -> Result<()> {
    let Some((source, kinds)) = super::modifier_sources(g).find_map(|(p, m)| match m {
        trace7_cards::Modifier::InstallDiscarded(kinds) => Some((p.uid, kinds)),
        _ => None,
    }) else {
        return Ok(());
    };
    batch.retain(|uid| {
        g.piece(*uid)
            .is_some_and(|p| kinds.contains(&p.id.card().kind))
    });
    offer_batch(g, source, batch, 0, true, None)
}

pub(crate) fn install_from_trash(
    g: &mut Game,
    source: Uid,
    candidates: Vec<Uid>,
    discount: i16,
) -> Result<()> {
    offer_batch(g, source, candidates, discount, false, None)
}

fn offer_batch(
    g: &mut Game,
    source: Uid,
    mut candidates: Vec<Uid>,
    discount: i16,
    discarded: bool,
    kind: Option<Kind>,
) -> Result<()> {
    if g.heap_locked() {
        return Ok(());
    }
    g.offer_install_discount(source, discount);
    candidates.retain(|uid| {
        g.runner
            .discard
            .iter()
            .any(|p| p.uid == *uid && install::eligible(g, p))
    });
    if candidates.is_empty() {
        g.runner_state.cancel_install();
        return Ok(());
    }
    interrupt(
        g,
        Pending::HeapBatch {
            source,
            candidates,
            discarded,
            kind,
        },
    )
}

fn heap_targets(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    let terms = g
        .piece(source)
        .and_then(|p| g.ability_text(p))
        .and_then(|d| d.heap_install);
    let unlocked = !g.heap_locked();
    g.runner.discard.iter().filter(move |p| {
        unlocked && terms.is_some_and(|t| (t.accepts)(p.id)) && install::eligible(g, p)
    })
}

pub(super) fn install_from_heap(g: &mut Game, source: Uid) -> Result<()> {
    let terms = g
        .piece(source)
        .and_then(|p| g.ability_text(p))
        .and_then(|d| d.heap_install)
        .ok_or(INVALID)?;
    g.offer_install_discount(source, terms.discount);
    // Costs and their reactions may have changed the public candidate pool.
    if heap_targets(g, source).next().is_none() {
        g.runner_state.cancel_install();
        return Ok(());
    }
    interrupt(g, Pending::HeapProgram { source })
}

pub(super) fn search(g: &mut Game, source: Uid) -> Result<()> {
    // Always offer the private decline, even if no eligible program exists.
    interrupt(
        g,
        Pending::StackInstall {
            source,
            replacing: None,
        },
    )
}

impl Game {
    pub(crate) fn trade_programs(&self) -> impl Iterator<Item = &Piece> {
        self.rig
            .iter()
            .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
    }
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |p: &Piece| Action::Runner(Choice::Pick(p.uid));
    match pending {
        Pending::TradeProgram { .. } => out.extend(g.trade_programs().map(pick)),
        Pending::ShuffleCopy { source } => {
            out.extend(matching_copies(g, *source).map(pick));
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::InstallFromHeap { source, offer } => {
            let eligible = match offer {
                HeapOffer::Encounter => heap_programs(g).any(|p| p.uid == *source),
                HeapOffer::LoseClick => heap_installable(g, *source),
                HeapOffer::Install => reinstallable(g, *source),
            };
            if eligible {
                out.push(Action::Runner(Choice::Confirm(true)));
            }
            // The order menu can decline a group. Once the Runner picks a
            // physical card, declining that install leaves its siblings.
            out.push(Action::Runner(Choice::Confirm(false)));
        }
        Pending::HeapProgram { source } => out.extend(heap_targets(g, *source).map(pick)),
        Pending::HeapBatch { candidates, .. } => {
            out.extend(
                candidates
                    .iter()
                    .map(|uid| Action::Runner(Choice::Pick(*uid))),
            );
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::RecycleInstalled { source, .. } => {
            out.extend(g.rig.iter().filter(|p| p.uid != *source).map(pick));
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::StackInstall { replacing, .. } => {
            let mut eligible = stack_choices(g, *replacing).collect::<Vec<_>>();
            eligible.sort_by_key(|p| p.id.name());
            out.extend(eligible.into_iter().map(pick));
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::Charge { optional, .. } => {
            out.extend(g.rig.iter().filter(|p| p.power > 0).map(pick));
            if *optional {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::DerezPower { source, .. } => {
            if let Some(p) = g.piece(*source) {
                out.extend(
                    (0..=p.power)
                        .rev()
                        .map(|n| Action::Runner(Choice::Amount(n))),
                );
            }
        }
        Pending::AccessPower { source, cost } => {
            crate::terms::AccessOffer::power(g, *source, *cost).options(out)
        }
        Pending::ChargeInstalled { .. } => {
            out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))))
        }
        Pending::Modes(progress) => {
            if let Some(menu) = progress.menu(g) {
                out.extend(
                    menu.available(progress.picked)
                        .map(|option| Action::Runner(Choice::Mode(option.reward.key()))),
                );
            }
        }
        _ => {}
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::TradeProgram { source, index }, Choice::Pick(uid)) => {
            if !g.trade_programs().any(|p| p.uid == *uid) {
                return Err(INVALID);
            }
            finish(g)?;
            super::paid::pay_program_trade(g, source, index, *uid)
        }
        (Pending::ShuffleCopy { source }, Choice::Pick(uid)) => {
            if !matching_copies(g, source).any(|p| p.uid == *uid) {
                return Err(INVALID);
            }
            let piece = g.take(*uid)?;
            g.return_for_shuffle(piece);
            g.shuffle_batch(Runner, crate::ShuffleBatch::Discard(1));
            finish(g)
        }
        (Pending::ShuffleCopy { .. }, Choice::Pass) => finish(g),
        (Pending::InstallFromHeap { .. }, Choice::Confirm(false)) => finish(g),
        (
            Pending::InstallFromHeap {
                source,
                offer: HeapOffer::Encounter,
            },
            Choice::Confirm(true),
        ) if heap_programs(g).any(|p| p.uid == source) => {
            install::from_pile(g, source, crate::Location::Discard)
        }
        (Pending::InstallFromHeap { source, offer }, Choice::Confirm(true))
            if offer == HeapOffer::LoseClick && heap_installable(g, source)
                || offer == HeapOffer::Install && reinstallable(g, source) =>
        {
            if offer == HeapOffer::LoseClick {
                g.lose_clicks(crate::Side::Runner, 1)?;
            }
            install::from_pile(g, source, crate::Location::Discard)
        }
        (Pending::HeapBatch { .. }, Choice::Pass) => {
            g.runner_state.cancel_install();
            finish(g)
        }
        (
            pending @ (Pending::HeapProgram { .. } | Pending::HeapBatch { .. }),
            Choice::Pick(uid),
        ) => {
            let valid = match pending {
                Pending::HeapBatch { candidates, .. } => {
                    candidates.contains(uid) && g.runner.discard.iter().any(|p| p.uid == *uid)
                }
                Pending::HeapProgram { source } => heap_targets(g, source).any(|p| p.uid == *uid),
                _ => false,
            };
            if !valid {
                return Err(INVALID);
            }
            install::from_pile(g, *uid, crate::Location::Discard)
        }
        (Pending::RecycleInstalled { .. }, Choice::Pass) => finish(g),
        (Pending::RecycleInstalled { source, discount }, Choice::Pick(uid)) => {
            let old = g
                .rig
                .iter()
                .find(|p| p.uid == *uid && p.uid != source)
                .ok_or(INVALID)?;
            let next = After::ReplaceFromStack {
                source,
                old: old.id,
                faceup: old.faceup,
                discount,
                searched: false,
            };
            // The old type is fixed before trashing. Reactions and memory
            // cleanup finish before any search or installation discount.
            finish(g)?;
            g.queue.push(Task::RunnerAfter(next));
            g.trash_as_cost(*uid)
        }
        (Pending::StackInstall { .. }, Choice::Pick(uid)) => {
            // Set aside the selected card and shuffle before determining
            // installation costs or running any install/draw triggers.
            let mut incoming = g.take(*uid)?;
            incoming.faceup = true;
            g.shuffle(Runner);
            install::begin(g, incoming, crate::Location::Deck)
        }
        (Pending::StackInstall { .. }, Choice::Pass) => {
            g.runner_state.cancel_install();
            g.shuffle(Runner);
            finish(g)
        }
        (Pending::Charge { optional: true, .. }, Choice::Pass) => finish(g),
        (Pending::Charge { .. }, Choice::Pick(uid)) => {
            add_power(g, *uid)?;
            finish(g)
        }
        (Pending::ChargeInstalled { target, .. }, Choice::Confirm(yes)) => {
            if *yes && let Some(uid) = target.in_rig(g).map(|p| p.uid) {
                add_power(g, uid)?;
            }
            finish(g)
        }
        (
            Pending::DerezPower {
                source,
                grantor,
                target,
                index,
            },
            Choice::Amount(n),
        ) => {
            finish(g)?;
            g.resolve_power_derez(source, grantor, target, index, *n)
        }
        (Pending::AccessPower { source, cost }, choice) => {
            let answer = crate::terms::AccessOffer::power(g, source, cost)
                .choose(choice)
                .ok_or(INVALID)?;
            if answer.extra() > 0 {
                spend_for_access(g, source, answer.power(), answer.extra() as u8)?;
            }
            finish(g)
        }
        (Pending::Modes(mut progress), Choice::Mode(key)) => {
            let option = progress.option(g, *key).ok_or(INVALID)?;
            if !progress.picked.insert(*key) {
                return Err(INVALID);
            }
            finish(g)?;
            if progress.menu(g).is_some() {
                // Stack the next choice below this benefit and its reactions.
                g.queue.push(Task::RunnerAfter(After::Modes(progress)));
            }
            resolve_mode(g, progress.source, option.reward)
        }
        _ => Err(INVALID),
    }
}
