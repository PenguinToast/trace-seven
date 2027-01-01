//! Trash costs use the target's physical location, not the attacked
//! server. In particular a card in HQ is not installed in the HQ root.
use super::*;
use crate::observation::{AccessScope, Card, Observation, Server};

pub(super) fn first_action(d: &trace7_cards::Definition) -> i16 {
    d.modifiers
        .iter()
        .map(|m| match m {
            Modifier::FirstActionRunTrashDiscount(n) => -*n,
            _ => 0,
        })
        .sum()
}

/// The price is signed until all costs and discounts have been applied.
/// Paying for the trash and receiving any subsequent gains are separate.
struct Price {
    credits: i16,
    installed: bool,
    asset: bool,
}

impl Price {
    fn new(id: PrintId, installed: impl FnOnce() -> bool, asset_tax: i16) -> Option<Self> {
        let asset = id.card().kind == crate::Kind::Asset;
        Some(Self {
            credits: id.card().trash? + if asset { asset_tax } else { 0 },
            installed: installed(),
            asset,
        })
    }

    fn local(&mut self, modifiers: impl Iterator<Item = Modifier>, lingering: bool) {
        for m in modifiers {
            self.credits += match m {
                Modifier::RootTrashCostHere(n) if !lingering => n,
                Modifier::AssetTrashCostHere(n) if self.asset => n,
                _ => 0,
            }
        }
    }

    fn global(
        &mut self,
        source: PrintId,
        facedown: impl Fn() -> usize,
        hosted: impl Fn() -> usize,
    ) {
        let Some(d) = definition(source) else { return };
        for &m in d.modifiers {
            self.credits += match m {
                Modifier::InstalledTrashCost(n) if self.installed => n,
                Modifier::TrashCostPerFacedownArchive(n) => n * facedown() as i16,
                Modifier::TrashPerHosted(n) => n * hosted() as i16,
                _ => 0,
            };
        }
    }

    fn total(self) -> i16 {
        self.credits.max(0)
    }
}

impl Game {
    pub fn trash_cost(&self, target: &Piece) -> Option<i16> {
        let mut price = Price::new(
            target.id,
            || self.installed().any(|p| p.uid == target.uid),
            self.active_run()
                .map_or(0, |r| r.run_effects().asset_trash_tax),
        )?;
        price.credits += self.runner_bonuses().map(|b| b.trash_cost).sum::<i16>();
        price.local(self.local_modifiers(target, false), false);
        if price.asset
            && let Some(run) = &self.run
        {
            price.local(
                run.persistent_upgrades()
                    .iter()
                    .filter(|(site, _)| {
                        self.server(site)
                            .is_some_and(|s| s.root.iter().any(|p| p.uid == target.uid))
                    })
                    .filter_map(|(_, source)| definition(source.print))
                    .flat_map(|d| d.modifiers.iter().copied()),
                true,
            );
        }
        for p in self.corp_sources() {
            price.global(
                p.id,
                || self.corp.discard.iter().filter(|p| !p.faceup).count(),
                || {
                    if p.uid == target.uid {
                        self.installed().filter(|q| q.host == Some(p.uid)).count()
                    } else {
                        0
                    }
                },
            );
        }
        Some(price.total())
    }
}

/// A possible installation has a room but no physical card or hosted children.
#[derive(Clone, Copy)]
pub enum TrashSite<'a> {
    Pile,
    Root(Option<&'a Server>),
    Installed(&'a Card),
}

impl Observation {
    pub fn projected_trash_cost<'a>(
        &self,
        id: PrintId,
        site: TrashSite<'_>,
        scope: AccessScope,
        rig: impl Iterator<Item = &'a Card>,
    ) -> Option<i16> {
        let current = scope.current_run();
        let run = self.run.as_ref().filter(|_| current);
        let mut price = Price::new(
            id,
            || !matches!(site, TrashSite::Pile),
            run.map_or(0, |r| r.asset_trash_tax),
        )?;
        let runner = &self.runner;
        let first = runner.passage.first_action_run
            && (current || self.run.is_none() && matches!(scope, AccessScope::NextRun(_)));
        price.credits += runner.passage.outside_trash_cost;
        for p in rig {
            let Some(d) = p.live_text() else { continue };
            if d.system.is_some() && self.heist.is_none() {
                continue;
            }
            price.credits += attributes(
                d,
                Facts {
                    grip: runner.hand_size as i16,
                    power: p.counters.power as i16,
                    credits: runner.credits as i16,
                },
                runner.points as i16,
            )
            .trash_cost;
            if first {
                price.credits += first_action(d);
            }
        }
        let room = match site {
            TrashSite::Pile => None,
            TrashSite::Root(room) => room,
            TrashSite::Installed(card) => self
                .servers
                .iter()
                .find(|s| s.root.iter().any(|p| p.uid == card.uid)),
        };
        if let Some(room) = room {
            price.local(
                room.root
                    .iter()
                    .filter_map(Card::rezzed_text)
                    .flat_map(|d| d.modifiers.iter().copied()),
                false,
            );
            if current {
                price.local(
                    room.lingering
                        .iter()
                        .copied()
                        .filter_map(definition)
                        .flat_map(|d| d.modifiers.iter().copied()),
                    true,
                );
            }
        }
        let corp = &self.corp;
        let facedown = || {
            corp.discard
                .iter()
                .filter(|p| p.facedown_in_archives)
                .count()
        };
        for id in corp
            .active_identity
            .into_iter()
            .chain(corp.scored.iter().filter_map(Card::ability_print))
            .chain(corp.active_current)
            .chain(runner.active_current)
        {
            price.global(id, facedown, || 0);
        }
        for p in self
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !p.suppressed)
        {
            if let Some(source) = p.id {
                price.global(source, facedown, || match site {
                    TrashSite::Installed(card) if p.uid == card.uid => p.hosted.len(),
                    _ => 0,
                });
            }
        }
        Some(price.total())
    }
}
