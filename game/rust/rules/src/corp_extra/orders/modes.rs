//! Resolve one benefit at a time. A suspended draw, install, damage
//! prevention or payment must finish before computing the next menu.
use super::*;
use cards::orders::modes::{Benefit, Count, Menu, ModeId, Progress, RevealSource};

pub fn menu(g: &Game, source: Uid) -> Option<&'static Menu> {
    match printed(g, source)? {
        Rule::Modes(menu) => Some(menu),
        _ => None,
    }
}

pub fn limit(g: &Game, source: Uid, progress: Progress) -> Option<u8> {
    match (menu(g, source)?.count, progress) {
        (Count::MoreIfOnlyAsset { maximum, .. }, Progress::First) => {
            let other = g.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.uid != source
                    && p.rezzed
                    && !g.suppressed(p.uid)
                    && p.id.card().kind == Kind::Asset
            });
            Some(if other { 1 } else { maximum })
        }
        (_, Progress::Different { total, .. }) => Some(total),
        _ => None,
    }
}

pub(super) fn optional(g: &Game, source: Uid, progress: Progress) -> bool {
    limit(g, source, progress).is_some_and(|n| n > 1)
}

pub fn reinstallation_targets(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(|p| p.rezzed && !g.immune_to_trash(p))
        .map(|p| p.uid)
}

pub fn visible(g: &Game, benefit: Benefit) -> bool {
    match benefit {
        Benefit::AdvanceIce(_) => g.servers.iter().any(|s| !s.ice.is_empty()),
        Benefit::Reveal {
            from: RevealSource::RandomHand(owner),
            ..
        } => !g.player(owner).hand.is_empty(),
        Benefit::Reveal {
            from: RevealSource::TopOfDeck(owner),
            ..
        } => !g.player(owner).deck.is_empty(),
        _ => true,
    }
}
pub(super) fn options(g: &Game, source: Uid, progress: Progress, out: &mut Vec<Action>) {
    if let Some(menu) = menu(g, source) {
        if let (Count::SecondAtThreat(minimum), Progress::AfterFirst(_)) = (menu.count, progress) {
            if g.corp.points.max(g.runner.points) >= minimum {
                out.extend([Action::Answer(true), Action::Answer(false)]);
            }
            return;
        }
        out.extend(
            menu.rows
                .iter()
                .copied()
                .filter(|(id, benefit)| progress.available(*id) && visible(g, *benefit))
                .map(|(id, _)| Action::CorpChoice(Choice::Mode(id))),
        );
        if optional(g, source, progress) {
            out.push(Action::CorpChoice(Choice::Done));
        }
    }
}

const INVALID: &str = "Invalid printed choice";
pub(super) fn offer(g: &mut Game, source: Uid, progress: Progress) -> Result<()> {
    let menu = menu(g, source).ok_or(INVALID)?;
    let progress = match (menu.count, progress) {
        (Count::RepeatPerDefendedRemote(_), Progress::AfterFirst(first)) => {
            let n = g
                .servers
                .iter()
                .filter(|s| {
                    !crate::run::central(&s.id)
                        && s.root_cards().next().is_some()
                        && !s.ice.is_empty()
                })
                .count();
            g.record_reminder(crate::Occurrence::PlayRepeats(n));
            if n == 0 {
                return Ok(());
            }
            let (other, _) = menu.other(first).ok_or(INVALID)?;
            Progress::Repeating {
                taken: [(first, 1), (other, 0)],
                total: u16::try_from(n + 1).map_err(|_| INVALID)?,
            }
        }
        _ => progress,
    };
    ask(g, source, Modes(progress))
}

pub(super) fn select(g: &mut Game, source: Uid, progress: Progress, id: ModeId) -> Result<()> {
    let menu = menu(g, source).ok_or(INVALID)?;
    let benefit = menu
        .benefit(id)
        .filter(|benefit| progress.available(id) && visible(g, *benefit))
        .ok_or(INVALID)?;
    let next = match (menu.count, progress) {
        (Count::MoreIfOnlyAsset { .. }, _) => {
            let total = limit(g, source, progress).ok_or(INVALID)?;
            let mut taken = if let Progress::Different { taken, .. } = progress {
                taken
            } else {
                cards::modes::Chosen::EMPTY
            };
            if !taken.insert(id) {
                return Err(INVALID);
            }
            (taken.len() < usize::from(total)).then_some(Progress::Different { taken, total })
        }
        (Count::One(_), Progress::First)
        | (Count::TwoDifferent | Count::SecondAtThreat(_), Progress::AfterFirst(_)) => None,
        (_, Progress::First) => Some(Progress::AfterFirst(id)),
        (Count::RepeatPerDefendedRemote(_), Progress::Repeating { mut taken, total }) => {
            let (_, count) = taken.iter_mut().find(|row| row.0 == id).ok_or(INVALID)?;
            *count = count.checked_add(1).ok_or(INVALID)?;
            (progress.step() < usize::from(total)).then_some(Progress::Repeating { taken, total })
        }
        _ => return Err(INVALID),
    };
    if let Some(next) = next {
        g.enqueue(Corp, source, menu.public_trigger, &[rule(Modes(next))]);
    }
    use Benefit::*;
    match benefit {
        Reveal { from, .. } => {
            // The selected mode and its pile were revalidated above.
            match from {
                RevealSource::RandomHand(owner) => {
                    let index = g.random(g.player(owner).hand.len());
                    let print = g.player(owner).hand[index].id;
                    g.corp_reveal(print, Some(crate::Location::Hand));
                }
                RevealSource::TopOfDeck(owner) => {
                    g.reveal_top_cards(Corp, owner, 1, false);
                }
            }
            Ok(())
        }
        Targeted { effect, .. } => g.effects(Corp, source, &[effect]),
        Labeled(_, effects) => g.effects(Corp, source, effects),
        ReturnSource => g.return_to_hand(source).map(|_| ()),
        AdvanceIce(_) => {
            g.enqueue(
                Corp,
                source,
                menu.public_trigger,
                &[Effect::Corp(CorpEffect::AdvanceIce(1))],
            );
            Ok(())
        }
        Credits(n) => g.effects(Corp, source, &[Effect::Gain(n)]),
        Draw(n) => g.effects(Corp, source, &[Effect::Draw(n)]),
        Clicks(n) => g.effects(Corp, source, &[Effect::GainClicks(n)]),
        Install { .. } => ask(g, source, InstallFrom(Hand)),
        Advance(_) => ask(
            g,
            source,
            PlaceOn {
                count: 1,
                target: cards::orders::Placement::Advanceable,
            },
        ),
        DrawThenShuffle(_) => g.effects(Corp, source, &[Effect::Draw(1), rule(ShuffleOneFromHq)]),
        DrawThenShuffleHand(_) => {
            g.effects(Corp, source, &[Effect::Draw(1), rule(ShuffleHandPick)])
        }
        ReinstallIce => ask(g, source, TrashIceForInstall),
        ArrangeRd(count) => g.effects(Corp, source, &[Effect::OrderRd { side: Corp, count }]),
        PayToPurge(n) => {
            if g.corp.credits >= n {
                g.pay(Corp, n)?;
                g.purge()?;
            }
            Ok(())
        }
    }
}
