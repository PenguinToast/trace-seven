//! Resolve one benefit at a time. A suspended draw, install, damage
//! prevention or payment must finish before computing the next menu.
use super::*;
use cards::orders::modes::{Benefit, Count, Menu, Progress};

pub(crate) fn menu(g: &Game, source: Uid) -> Option<&'static Menu> {
    match printed(g, source)? {
        Rule::Modes(menu) => Some(menu),
        _ => None,
    }
}

pub(crate) fn limit(g: &Game, source: Uid, progress: Progress) -> Option<u8> {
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

pub(crate) fn visible(g: &Game, benefit: Benefit) -> bool {
    !matches!(benefit, Benefit::AdvanceIce(_)) || g.servers.iter().any(|s| !s.ice.is_empty())
}
pub(super) fn options(g: &Game, source: Uid, progress: Progress, out: &mut Vec<Action>) {
    if let Some(menu) = menu(g, source) {
        out.extend(
            (0..menu.rows.len())
                .filter(|i| progress.available(*i) && visible(g, menu.rows[*i].1))
                .map(|i| Action::CorpChoice(Choice::Mode(i as u8))),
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
        (Count::RepeatPerDefendedRemote(_), Progress::AfterFirst(slot)) => {
            let n = g
                .servers
                .iter()
                .filter(|s| !crate::run::central(&s.id) && !s.root.is_empty() && !s.ice.is_empty())
                .count();
            if n == 0 {
                return Ok(());
            }
            let mut taken = [0; 2];
            *taken.get_mut(usize::from(slot)).ok_or(INVALID)? = 1;
            Progress::Repeating {
                taken,
                total: u16::try_from(n + 1).map_err(|_| INVALID)?,
            }
        }
        _ => progress,
    };
    ask(g, source, Modes(progress))
}

pub(super) fn select(g: &mut Game, source: Uid, progress: Progress, index: u8) -> Result<()> {
    let menu = menu(g, source).ok_or(INVALID)?;
    let slot = usize::from(index);
    let (_, benefit) = menu
        .rows
        .get(slot)
        .filter(|(_, benefit)| progress.available(slot) && visible(g, *benefit))
        .ok_or(INVALID)?;
    let next = match (menu.count, progress) {
        (Count::MoreIfOnlyAsset { .. }, _) => {
            let total = limit(g, source, progress).ok_or(INVALID)?;
            let taken = if let Progress::Different { taken, .. } = progress {
                taken
            } else {
                0
            };
            (progress.step() < usize::from(total)).then_some(Progress::Different {
                taken: taken | (1 << index),
                total,
            })
        }
        (Count::One, Progress::First) | (Count::TwoDifferent, Progress::AfterFirst(_)) => None,
        (_, Progress::First) => Some(Progress::AfterFirst(index)),
        (Count::RepeatPerDefendedRemote(_), Progress::Repeating { mut taken, total }) => {
            *taken.get_mut(slot).ok_or(INVALID)? += 1;
            (progress.step() < usize::from(total)).then_some(Progress::Repeating { taken, total })
        }
        _ => return Err(INVALID),
    };
    if let Some(next) = next {
        g.enqueue(Corp, source, menu.public_trigger, &[rule(Modes(next))]);
    }
    use Benefit::*;
    match *benefit {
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
    }
}
