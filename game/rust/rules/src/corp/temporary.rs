//! Delayed derezzes survive a forfeit. A physical target expires on leaving
//! play, whereas a server target is recomputed at the end of the turn.
use super::*;
use cards::{CorpEffect, selection::Site};
use std::borrow::Cow;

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

/// The prompt already owns the source UID and the number to choose. Retain
/// the public declaration made before the agenda could leave its score area.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lease {
    site: Site,
    print: PrintId,
    handle: u64,
}

impl Lease {
    fn bind(source: Source, site: &str) -> Result<Self> {
        Ok(Self {
            site: Site::from_id(site).ok_or("Unknown leased server")?,
            print: source.print,
            handle: source.handle,
        })
    }
}

impl DelayedDerez {
    /// Consume this occurrence. Only a live server choice can suspend.
    pub(crate) fn resolve(self, g: &mut Game) -> Result<()> {
        g.queue.resume(self.scope);
        match self.target {
            DerezTarget::Installation(Source { uid, handle, .. }) => {
                if g.installed()
                    .any(|p| p.uid == uid && p.handle == handle && p.rezzed)
                {
                    g.derez(uid)?;
                }
            }
            DerezTarget::Ice { site, count } => {
                let lease = Lease::bind(self.source, &site)?;
                IceChoice::Derez(lease).ask(g, self.source.uid, count)?;
            }
        }
        Ok(())
    }
}

/// The optional rez looks at the current attack. The mandatory derez has
/// no dependency on a run or on any other pending activation.
#[derive(Clone, Copy)]
enum IceChoice {
    Rez,
    Derez(Lease),
}

impl IceChoice {
    fn of(prompt: effects::Prompt) -> Option<Self> {
        match prompt.effect {
            Effect::Corp(CorpEffect::RezAttackedIce(_)) => Some(Self::Rez),
            Effect::Corp(CorpEffect::DerezScheduledIce(_)) => prompt.derez.map(Self::Derez),
            _ => None,
        }
    }

    fn targets(self, g: &Game) -> impl Iterator<Item = Uid> + '_ {
        let server = match self {
            Self::Rez => g.run.as_ref().and_then(|r| g.server(&r.server)),
            Self::Derez(lease) => g.server(&lease.site.id()),
        };
        server
            .into_iter()
            .flat_map(|s| &s.ice)
            .filter(move |p| {
                !g.selected.contains(&p.uid)
                    && match self {
                        Self::Rez => {
                            !p.rezzed
                                && g.ice_rez_available(g.selected.len())
                                && !g.rez_locked(p.uid)
                                && g.rez_restriction(p.id).is_none()
                        }
                        Self::Derez(_) => p.rezzed,
                    }
            })
            .map(|p| p.uid)
    }

    fn ask(self, g: &mut Game, source: Uid, count: u8) -> Result<()> {
        if self.targets(g).next().is_none() {
            return Ok(());
        }
        let effect = match self {
            Self::Rez => CorpEffect::RezAttackedIce(count),
            Self::Derez(_) => CorpEffect::DerezScheduledIce(count),
        };
        g.ask(Corp, Corp, source, Effect::Corp(effect))?;
        if let Self::Derez(lease) = self {
            g.prompt.as_mut().ok_or("Missing ice selection")?.derez = Some(lease);
        }
        Ok(())
    }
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

    fn queued_derezzes(&self) -> impl Iterator<Item = &DelayedDerez> {
        self.queue
            .iter()
            .flat_map(crate::effects::Task::corp_observers)
            .filter_map(crate::triggers::CorpInstruction::derez)
    }

    /// An active question already retains its invocation on the current
    /// frame. Unstarted occurrences have their own saved receipt scopes.
    pub(crate) fn waiting_derezzes(&self) -> impl Iterator<Item = &DelayedDerez> {
        self.deferred_derezzes.iter().chain(self.queued_derezzes())
    }

    pub fn derez_site(&self) -> Option<Cow<'static, str>> {
        Some(self.prompt?.derez?.site.id())
    }

    /// A staged prefix moves no cards and allows no intervening effects.
    /// It must still consist of distinct rezzed ice on this very server.
    pub(crate) fn validate_derez(&self, side: Side, count: u8) -> Result<()> {
        let server = self
            .derez_site()
            .and_then(|site| self.server(&site))
            .ok_or("Missing leased server")?;
        if side != Corp
            || self.selected.len() >= usize::from(count)
            || self.selected.iter().enumerate().any(|(i, uid)| {
                self.selected[..i].contains(uid)
                    || !server.ice.iter().any(|p| p.uid == *uid && p.rezzed)
            })
            || self.temporary_ice().next().is_none()
        {
            return Err("Invalid scheduled derez");
        }
        Ok(())
    }

    fn active_derez(&self) -> Option<DelayedDerez> {
        let prompt = self.prompt?;
        let Effect::Corp(CorpEffect::DerezScheduledIce(count)) = prompt.effect else {
            return None;
        };
        let Lease {
            site,
            print,
            handle,
        } = prompt.derez?;
        Some(DelayedDerez {
            source: Source {
                uid: prompt.source,
                print,
                handle,
            },
            target: DerezTarget::Ice {
                site: site.id().into_owned(),
                count,
            },
            scope: self.queue.suspend(),
        })
    }

    /// Board reminders include future, active and unstarted instructions.
    pub fn delayed_derezzes(&self) -> impl Iterator<Item = Cow<'_, DelayedDerez>> {
        self.deferred_derezzes
            .iter()
            .map(Cow::Borrowed)
            .chain(self.active_derez().map(Cow::Owned))
            .chain(self.queued_derezzes().map(Cow::Borrowed))
    }

    /// Earlier readers expect the resolving declaration as the final row.
    /// This layout is exclusively a checkpoint convention.
    pub(crate) fn checkpoint_derezzes(&self) -> Cow<'_, Vec<DelayedDerez>> {
        let mut saved = Cow::Borrowed(&self.deferred_derezzes);
        if let Some(active) = self.active_derez() {
            saved.to_mut().push(active);
        }
        saved
    }

    pub(crate) fn import_derez(&mut self) -> Result<()> {
        let Some(prompt) = &mut self.prompt else {
            return Ok(());
        };
        let Effect::Corp(CorpEffect::DerezScheduledIce(count)) = prompt.effect else {
            return Ok(());
        };
        let Some(DelayedDerez {
            source,
            target:
                DerezTarget::Ice {
                    site,
                    count: declared,
                },
            ..
        }) = self.deferred_derezzes.pop()
        else {
            return Err("Missing scheduled derez");
        };
        if prompt.owner != Corp || prompt.source != source.uid || count != declared {
            return Err("Mismatched scheduled derez");
        }
        prompt.derez = Some(Lease::bind(source, &site)?);
        Ok(())
    }

    pub fn ordered_derez(&self, action: &Action) -> Option<&DerezTarget> {
        Some(&self.ordered_instruction(action)?.derez()?.target)
    }

    pub(crate) fn temporary_rez_targets(&self, source: Uid) -> impl Iterator<Item = Uid> + '_ {
        let kind = self
            .piece(source)
            .and_then(|p| definition(self.ability_print(p)))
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
        IceChoice::Rez.ask(self, source, count)
    }

    pub(crate) fn temporary_ice(&self) -> impl Iterator<Item = Uid> + '_ {
        self.prompt
            .and_then(IceChoice::of)
            .into_iter()
            .flat_map(|choice| choice.targets(self))
    }

    pub(crate) fn choose_temporary_ice(
        &mut self,
        prompt: effects::Prompt,
        count: u8,
        action: Action,
    ) -> Result<()> {
        let choice = IceChoice::of(prompt).ok_or("Missing ice selection")?;
        match action {
            Action::Select(uid) if choice.targets(self).any(|id| id == uid) => {
                self.selected.push(uid);
                if self.selected.len() < usize::from(count) && choice.targets(self).next().is_some()
                {
                    return choice.ask(self, prompt.source, count);
                }
            }
            Action::Answer(false) if matches!(choice, IceChoice::Rez) => (),
            _ => return Err("Invalid ice selection"),
        }
        let selected = std::mem::take(&mut self.selected);
        if matches!(choice, IceChoice::Rez) {
            return self.rez_ice_group(selected);
        }
        for uid in selected {
            self.derez(uid)?;
        }
        Ok(())
    }
}
