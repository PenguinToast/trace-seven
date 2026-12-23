//! Delayed derezzes survive a forfeit. A physical target expires on leaving
//! play, whereas a server target is recomputed at the end of the turn.
use super::*;
use cards::CorpEffect;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DelayedDerez {
    pub source: Source,
    pub target: DerezTarget,
    /// Preserve the original activation across intervening decisions, even
    /// if the source leaves the score area before the end of the turn.
    pub(crate) scope: Option<crate::activity::Scope>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DerezTarget {
    Installation(Source),
    Ice { site: String, count: u8 },
}

impl Game {
    fn delay_derez(&mut self, source: Uid, target: DerezTarget) -> Result<()> {
        let source = self
            .piece(source)
            .map(Source::from)
            .ok_or("Missing rez source")?;
        self.deferred_derezzes.push(DelayedDerez {
            source,
            target,
            scope: self.queue.suspend(),
        });
        Ok(())
    }

    pub(crate) fn queue_delayed_derezzes(&mut self) {
        if self.deferred_derezzes.is_empty() {
            return;
        }
        let instructions = std::mem::take(&mut self.deferred_derezzes)
            .into_iter()
            .map(crate::triggers::CorpInstruction::delayed_derez)
            .collect();
        self.queue_instructions(Event::TurnEnded, None, instructions);
    }

    /// Includes both unselected instructions suspended under another
    /// question and the currently resolving server selection.
    pub fn delayed_derezzes(&self) -> impl Iterator<Item = &DelayedDerez> {
        self.deferred_derezzes.iter().chain(
            self.queue
                .iter()
                .filter_map(|task| {
                    if let crate::effects::Task::Triggers { remaining, .. } = task {
                        Some(remaining)
                    } else {
                        None
                    }
                })
                .flatten()
                .filter_map(crate::triggers::CorpInstruction::derez),
        )
    }

    pub fn ordered_derez(&self, action: &Action) -> Option<&DerezTarget> {
        Some(&self.ordered_instruction(action)?.derez()?.target)
    }

    pub(crate) fn temporary_rez_targets(&self, source: Uid) -> impl Iterator<Item = Uid> + '_ {
        let kind = self
            .piece(source)
            .and_then(|p| definition(p.id))
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| match m {
                    cards::Modifier::TemporaryRezSubtype(kind) => Some(*kind),
                    _ => None,
                })
            });
        self.free_rez_targets().filter(move |uid| {
            self.piece(*uid).is_some_and(|p| {
                (p.id.card().kind != Kind::Ice || self.ice_rez_available(0))
                    && kind.is_some_and(|kind| self.corp_has_type(p, kind))
            })
        })
    }

    pub(crate) fn temporary_rez(&mut self, source: Uid, uid: Uid) -> Result<()> {
        if !self.temporary_rez_targets(source).any(|id| id == uid) {
            return Err("Invalid temporary rez");
        }
        let card = Source::from(self.piece(uid).ok_or("Missing rez target")?);
        self.delay_derez(source, DerezTarget::Installation(card))?;
        self.complete_rez(uid, 0)
    }

    pub(crate) fn lease_ice(&mut self, source: Uid, count: u8) -> Result<()> {
        let site = self
            .run
            .as_ref()
            .ok_or("No attacked server")?
            .server
            .clone();
        self.delay_derez(source, DerezTarget::Ice { site, count })?;
        self.spend_agenda(source, 1)?;
        if self.temporary_ice(true).next().is_some() {
            self.ask(
                Corp,
                Corp,
                source,
                Effect::Corp(CorpEffect::RezAttackedIce(count)),
            )?;
        }
        Ok(())
    }

    /// Select active ice at turn end, or unrezzed ice when paying the cost.
    pub(crate) fn temporary_ice(&self, rez: bool) -> impl Iterator<Item = Uid> + '_ {
        let site = if rez {
            self.run.as_ref().map(|r| r.server.as_str())
        } else {
            self.deferred_derezzes.last().and_then(|d| match &d.target {
                DerezTarget::Ice { site, .. } => Some(site.as_str()),
                _ => None,
            })
        };
        site.and_then(|id| self.server(id))
            .into_iter()
            .flat_map(|s| &s.ice)
            .filter(move |p| {
                p.rezzed != rez
                    && !self.selected.contains(&p.uid)
                    && (!rez
                        || self.ice_rez_available(self.selected.len())
                            && !self.rez_locked(p.uid)
                            && self.rez_restriction(p.id).is_none())
            })
            .map(|p| p.uid)
    }

    pub(crate) fn finish_delayed_derez(&mut self) -> Result<()> {
        let Some(next) = self.deferred_derezzes.last() else {
            return Ok(());
        };
        let source = next.source;
        self.queue.resume(next.scope);
        match next.target {
            DerezTarget::Installation(Source { uid, handle, .. }) => {
                self.deferred_derezzes.pop();
                if self
                    .installed()
                    .any(|p| p.uid == uid && p.handle == handle && p.rezzed)
                {
                    self.derez(uid)?;
                }
            }
            DerezTarget::Ice { count, .. } => {
                if self.temporary_ice(false).next().is_none() {
                    self.deferred_derezzes.pop();
                } else {
                    self.ask(
                        Corp,
                        Corp,
                        source.uid,
                        Effect::Corp(CorpEffect::DerezScheduledIce(count)),
                    )?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn choose_temporary_ice(
        &mut self,
        source: Uid,
        effect: CorpEffect,
        count: u8,
        action: Option<Action>,
    ) -> Result<()> {
        let rez = matches!(effect, CorpEffect::RezAttackedIce(_));
        match action {
            Some(Action::Select(uid)) if self.temporary_ice(rez).any(|id| id == uid) => {
                self.selected.push(uid);
                if self.selected.len() < usize::from(count)
                    && self.temporary_ice(rez).next().is_some()
                {
                    return self.ask(Corp, Corp, source, Effect::Corp(effect));
                }
            }
            Some(Action::Answer(false)) if rez => (),
            _ => return Err("Invalid ice selection"),
        }
        let selected = std::mem::take(&mut self.selected);
        if rez {
            return self.rez_ice_group(selected);
        }
        self.deferred_derezzes.pop();
        for uid in selected {
            self.derez(uid)?;
        }
        Ok(())
    }
}
