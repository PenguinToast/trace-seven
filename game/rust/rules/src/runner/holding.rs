//! Held Runner cards are outside the rig, stack and grip until released.
//! Preserve chosen order and identity when a decision is interrupted.
use super::{
    Action, Choice, Game, INVALID, Pending, Result, Runner, Uid, discount::Funding, finish,
    install, installable_hosted, interrupt,
};
use crate::effects::Task;
use trace7_cards::selection::{SelectedCard, Storage, StorageArea, StorageChoice, StorageStep};
mod batch;
pub use batch::batch_rule;
pub(super) use batch::begin as begin_batch;

pub(super) fn host_copy(g: &mut Game, source: Uid) -> Result<()> {
    let id = g.piece(source).ok_or(INVALID)?.id;
    let uid = g
        .runner
        .hand
        .iter()
        .find(|p| p.id == id)
        .ok_or(INVALID)?
        .uid;
    g.take_for_storage(uid)?.store(g, source, true)
}

pub(super) fn host_stack(g: &mut Game, source: Uid, count: u8) -> Result<()> {
    for _ in 0..count {
        let Some(card) = g.runner.deck.first() else {
            break;
        };
        g.store_runner_card(source, card.uid)?;
    }
    Ok(())
}

fn detach_held(g: &mut Game, host: Uid) -> Result<Vec<crate::Piece>> {
    // Set these aside first. Neither a host leaving play nor an effect
    // drawing or shuffling during the trash cost may act on these cards.
    let ids: Vec<_> = g.stored_cards(host).map(|p| p.uid).collect();
    let mut held = Vec::with_capacity(ids.len());
    for uid in ids {
        let mut card = g.take(uid)?;
        card.host = None;
        card.faceup = false;
        held.push(card);
    }
    Ok(held)
}

/// CR 9.5.5. The paid ability, and only that ability, can still
/// interact with these hosted cards while its cost reactions resolve.
pub(super) fn return_after_trash(g: &mut Game, host: Uid) -> Result<()> {
    let held = detach_held(g, host)?;
    if !held.is_empty() {
        g.queue.push(Task::ReturnHeld(held));
    }
    g.trash_for_ability(host)
}

pub(super) fn release(g: &mut Game, host: Uid) -> Result<()> {
    let held = detach_held(g, host)?;
    g.queue.push(Task::ShuffleHeld(held));
    g.trash_for_ability(host)
}

impl Game {
    fn storage_host(&self, source: Uid) -> Option<(crate::PrintId, &'static Storage)> {
        let p = self.rig.iter().find(|p| p.uid == source && p.faceup)?;
        Some((p.id, crate::definition(p.id)?.storage.as_ref()?))
    }

    // A held copy must satisfy the same orientation used when showing it
    // to its owner, sampling it for an opponent and offering its release.
    pub(crate) fn store_runner_card(&mut self, source: Uid, uid: Uid) -> Result<()> {
        let (_, storage) = self.storage_host(source).ok_or(INVALID)?;
        let faceup = storage.faceup.ok_or(INVALID)?;
        self.take_for_storage(uid)?.store(self, source, faceup)
    }

    pub fn storage_choice(&self, source: Uid, step: StorageStep) -> Option<&'static StorageChoice> {
        self.storage_host(source)?.1.choice(step)
    }

    pub fn storage_targets(
        &self,
        source: Uid,
        step: StorageStep,
    ) -> impl Iterator<Item = Uid> + '_ {
        let host = self.storage_host(source);
        let rule = host.and_then(|(_, s)| s.choice(step));
        let pile = match rule.map(|c| c.area) {
            Some(StorageArea::Grip) => self.runner.hand.as_slice(),
            Some(StorageArea::Held) => self.hosted.as_slice(),
            None => &[],
        };
        pile.iter()
            .filter(move |p| {
                rule.is_some_and(|c| {
                    let eligible = match c.area {
                        StorageArea::Grip => host.is_some_and(|(print, s)| {
                            s.permits_print(print, p.id)
                                && (!s.distinct || !self.stored_cards(source).any(|q| q.id == p.id))
                                && (s.limit == usize::MAX
                                    || self.stored_cards(source).count() < s.limit)
                        }),
                        StorageArea::Held => {
                            p.host == Some(source)
                                && !p.is_condition()
                                && host.is_some_and(|(print, s)| s.permits(print, p.id, p.faceup))
                        }
                    };
                    eligible && (c.accept)(p.id, p.power)
                })
            })
            .map(|p| p.uid)
    }

    pub(crate) fn resolve_storage(
        &mut self,
        source: Uid,
        step: StorageStep,
        uid: Uid,
    ) -> Result<()> {
        if !self.storage_targets(source, step).any(|p| p == uid) {
            return Err(INVALID);
        }
        let rule = self.storage_choice(source, step).ok_or(INVALID)?;
        let print = self.piece(uid).ok_or(INVALID)?.id;
        (rule.resolve)(&mut ChoiceTarget {
            g: self,
            source,
            uid,
            print,
        })
    }
}

struct ChoiceTarget<'g> {
    g: &'g mut Game,
    source: Uid,
    uid: Uid,
    print: crate::PrintId,
}

impl SelectedCard for ChoiceTarget<'_> {
    fn print(&self) -> crate::PrintId {
        self.print
    }
    fn host(&mut self) -> Result<()> {
        self.g.store_runner_card(self.source, self.uid)
    }
    fn add_power(&mut self, n: i16) -> Result<()> {
        self.g.add_power(self.uid, n)
    }
    fn spend_power(&mut self, n: u8) -> Result<i16> {
        self.g.spend_power(self.uid, n)?;
        Ok(self.g.piece(self.uid).ok_or(INVALID)?.power)
    }
    fn can_install_free(&self) -> bool {
        self.g
            .piece(self.uid)
            .is_some_and(|p| p.host == Some(self.source) && install::eligible_free(self.g, p))
    }
    fn install_free(&mut self) -> Result<()> {
        if !self.can_install_free() {
            return Err(INVALID);
        }
        let mut p = self.g.take(self.uid)?;
        p.host = None;
        self.g.runner_state.offer_free_install();
        self.g.runner_state.return_to = Some((self.g.phase, self.g.side));
        install::begin(self.g, p, crate::Location::Hosted)
    }
    fn trash(&mut self) -> Result<()> {
        self.g.trash(self.uid)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Grant {
    Storage {
        mark_used: bool,
    },
    Required,
    Optional,
    /// Physical cards are held outside all piles until installation finishes.
    Detached(Vec<Uid>),
}

/// Resolve a release against the same held set that will detach when its
/// source is trashed. These cards may be facedown, unlike storage choices.
pub(crate) fn release_offers(
    g: &Game,
    source: Uid,
    discount: i16,
) -> impl Iterator<Item = (&crate::Piece, i16)> {
    g.stored_cards(source)
        .filter(move |p| install::eligible_with(g, p, discount))
        .map(move |p| (p, install::price(g, p).discounted(discount)))
}

pub fn can_release(g: &Game, source: Uid, discount: i16) -> bool {
    release_offers(g, source, discount).next().is_some()
}

fn choices<'a>(
    g: &'a Game,
    source: Uid,
    grant: &'a Grant,
) -> impl Iterator<Item = &'a crate::Piece> {
    g.hosted.iter().filter(move |p| {
        let offered = match grant {
            Grant::Detached(ids) => p.host.is_none() && ids.contains(&p.uid),
            _ => p.host == Some(source) && p.faceup && !p.is_condition(),
        };
        offered && install::eligible(g, p)
    })
}

pub(super) fn pay_host(g: &mut Game, source: Uid, discount: i16) -> Result<()> {
    let cards = detach_held(g, source)?;
    g.queue.push(Task::ChooseHeldInstall {
        source,
        discount,
        cards,
    });
    g.trash_for_ability(source)
}

pub(crate) fn released(
    g: &mut Game,
    source: Uid,
    discount: i16,
    cards: Vec<crate::Piece>,
) -> Result<()> {
    let ids = cards.iter().map(|p| p.uid).collect::<Vec<_>>();
    g.hosted.extend(cards);
    g.queue.push(Task::DiscardUninstalled(ids.clone()));
    g.runner_state.offer_install_discount(discount);
    let grant = Grant::Detached(ids);
    if choices(g, source, &grant).next().is_some() {
        interrupt(g, Pending::InstallHeld { source, grant })
    } else {
        g.runner_state.cancel_install();
        Ok(())
    }
}

fn start_chosen(g: &mut Game, mut card: crate::Piece) -> Result<()> {
    card.faceup = true;
    card.host = None;
    install::begin(g, card, crate::Location::Hosted)
}

pub fn storage_install(host: &crate::Piece) -> Option<trace7_cards::selection::StorageInstall> {
    crate::definition(host.id)?.storage?.install
}

fn discount(g: &Game, host: &crate::Piece, rule: trace7_cards::selection::StorageInstall) -> i16 {
    (rule.discount)(trace7_cards::selection::InstallContext {
        own_turn: g.active == Runner,
        used: host.used == Some(g.serial),
        rig: &mut g.rig.iter().filter(|p| p.faceup).map(|p| p.id),
    })
}

pub fn install_offers<'a>(
    g: &'a Game,
    host: &crate::Piece,
    activation: i16,
) -> impl Iterator<Item = (&'a crate::Piece, i16)> + Clone {
    let discount = storage_install(host).map_or(0, |rule| discount(g, host, rule));
    quoted_install_offers(g, host, activation, discount)
}

fn quoted_install_offers<'a>(
    g: &'a Game,
    host: &crate::Piece,
    activation: i16,
    discount: i16,
) -> impl Iterator<Item = (&'a crate::Piece, i16)> + Clone {
    let source = host.uid;
    g.stored_cards(source).filter_map(move |p| {
        if !p.faceup {
            return None;
        }
        let reserve = crate::pay::shared_install_cost(g, source, p.id, activation);
        if !install::can_pay(g, p, Funding::preview(g, p, discount, reserve)) {
            return None;
        }
        Some((p, install::price(g, p).discounted(discount)))
    })
}

pub(super) fn offer_storage_install(g: &mut Game, source: Uid) -> Result<()> {
    let host = g.piece(source).ok_or(INVALID)?;
    let rule = storage_install(host).ok_or(INVALID)?;
    let discount = discount(g, host, rule);
    if quoted_install_offers(g, host, 0, discount).next().is_none() {
        return Ok(());
    }
    g.runner_state.offer_install_discount(discount);
    interrupt(
        g,
        Pending::InstallHeld {
            source,
            grant: Grant::Storage {
                mark_used: rule.mark_used,
            },
        },
    )
}

pub(super) fn offer_install(
    g: &mut Game,
    source: Uid,
    discount: i16,
    optional: bool,
) -> Result<()> {
    g.runner_state.offer_install_discount(discount);
    if installable_hosted(g, source).next().is_some() {
        interrupt(
            g,
            Pending::InstallHeld {
                source,
                grant: if optional {
                    Grant::Optional
                } else {
                    Grant::Required
                },
            },
        )?;
    } else {
        g.runner_state.cancel_install();
    }
    Ok(())
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |uid| Action::Runner(Choice::Pick(uid));
    match pending {
        Pending::SelectForStorage {
            source,
            candidates,
            picked,
        } => batch::options(g, *source, candidates, picked, out),
        Pending::InstallHeld { source, grant } => {
            out.extend(choices(g, *source, grant).map(|p| pick(p.uid)));
            if matches!(grant, Grant::Optional) {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        _ => unreachable!(),
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (
            Pending::SelectForStorage {
                source,
                candidates,
                picked,
            },
            answer,
        ) => batch::resume(g, source, candidates, picked, answer),
        (
            Pending::InstallHeld {
                grant: Grant::Optional,
                ..
            },
            Choice::Pass,
        ) => {
            g.runner_state.cancel_install();
            finish(g)
        }
        (Pending::InstallHeld { source, grant }, Choice::Pick(uid))
            if choices(g, source, &grant).any(|p| p.uid == *uid) =>
        {
            let card = g.take(*uid)?;
            if matches!(grant, Grant::Storage { mark_used: true }) {
                let serial = g.serial;
                g.piece_mut(source).ok_or(INVALID)?.used = Some(serial);
            }
            start_chosen(g, card)
        }
        _ => Err(INVALID),
    }
}
