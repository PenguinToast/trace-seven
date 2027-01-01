//! Place authored attachments in the same zones as a live install. A
//! trojan belongs to the Runner even when its parent is a Corp ice. Held
//! cards never enter the installed set or grant abilities or memory.
use super::*;
use crate::puzzle::limits;
use crate::{Uid, definition};
use trace7_cards::Modifier;

#[cfg(test)]
mod editor;

impl Game {
    /// Eligibility of an already attached copy. Neither buying a new
    /// installation nor moving a live card is part of opening a position.
    fn attached_child(&self, owner: &Piece, p: &Piece) -> bool {
        match p.id.card().side {
            Side::Corp => self.existing_host(owner, p),
            Side::Runner if owner.id.card().kind == Kind::Ice => {
                definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::HostIce))
                    && self.accepts_hosted_program(owner)
            }
            Side::Runner => crate::runner::targets::can_attach(self, p, owner),
        }
    }
}

impl Slot {
    pub(super) fn count(&self, decks: &mut [Deck; 2], depth: usize) -> Result<()> {
        if depth > limits::HOST_DEPTH || self.children().len() > limits::CHILDREN {
            return Err(UNSUPPORTED);
        }
        let side = self.id().card().side;
        decks[usize::from(side == Side::Runner)]
            .copies
            .push(self.id());
        for child in self.children() {
            child.count(decks, depth + 1)?;
        }
        Ok(())
    }

    fn held(&self, rule: trace7_cards::selection::Storage) -> bool {
        match self {
            Self::Print(_) => true,
            Self::Copy(p) => {
                p.installed.is_none()
                    && p.rezzed.is_none()
                    && (p.faceup.is_none() || rule.faceup.is_none())
                    && p.marks.is_empty()
                    && p.counters.is_none()
                    && p.hosted.is_empty()
            }
        }
    }

    fn detach(&mut self) -> Vec<Slot> {
        match self {
            Self::Print(_) => Vec::new(),
            Self::Copy(p) => std::mem::take(&mut p.hosted),
        }
    }
}

pub(super) struct Layout<'a> {
    g: &'a mut Game,
    corp: &'a mut Vec<Piece>,
    runner: &'a mut Vec<Piece>,
    installed: usize,
    default_turn: u32,
}

impl<'a> Layout<'a> {
    pub(super) fn new(
        g: &'a mut Game,
        corp: &'a mut Vec<Piece>,
        runner: &'a mut Vec<Piece>,
        default_turn: u32,
    ) -> Self {
        Self {
            g,
            corp,
            runner,
            installed: 0,
            default_turn,
        }
    }

    pub(super) fn install(&mut self, rig: Vec<Slot>, servers: Vec<Site>) -> Result<()> {
        for slot in rig {
            self.place(slot, None, None)?;
        }
        for site in servers {
            self.g.ensure_server(&site.id)?;
            for slot in site.ice.into_iter().chain(site.root) {
                self.place(slot, Some(&site.id), None)?;
            }
        }
        // Capacity and subtype grants can depend on other branches of the
        // tree. An authored board and a sampled deal both describe a whole
        // position. Traversal order is not an installation sequence.
        for p in self.g.installed() {
            let Some(parent) = p.host else { continue };
            let owner = self.g.piece(parent).ok_or(UNSUPPORTED)?;
            if !self.g.attached_child(owner, p) {
                return Err(UNSUPPORTED);
            }
        }
        Ok(())
    }

    fn place(&mut self, mut slot: Slot, server: Option<&str>, host: Option<Uid>) -> Result<()> {
        self.installed += 1;
        if self.installed > limits::INSTALLED {
            return Err(UNSUPPORTED);
        }
        let children = slot.detach();
        let side = slot.id().card().side;
        let mut p = match side {
            Side::Runner => slot.install(self.runner, self.default_turn)?,
            Side::Corp => slot.install(self.corp, self.default_turn)?,
        };
        let uid = p.uid;
        if p.installed > self.g.serial || p.used.is_some_and(|n| n != self.g.serial) {
            return Err(UNSUPPORTED);
        }
        p.host = host;
        match (side, server) {
            (Side::Corp, Some(site)) => {
                let site = self.g.server_mut(site).ok_or(UNSUPPORTED)?;
                site.store_installation(p);
            }
            (Side::Runner, None) => self.g.rig.push(p),
            _ => return Err(UNSUPPORTED),
        }
        if children.is_empty() {
            return Ok(());
        }
        let id = slot.id();
        if let Some(rule) = definition(id).and_then(|d| d.storage) {
            if children.len() > rule.limit {
                return Err(UNSUPPORTED);
            }
            for (i, child) in children.iter().enumerate() {
                if child.id().card().kind == Kind::Identity
                    || !rule.permits_print(id, child.id())
                    || rule.distinct && children[..i].iter().any(|prev| prev.id() == child.id())
                    || !child.held(rule)
                {
                    return Err(UNSUPPORTED);
                }
                let pile = match rule.side {
                    Side::Runner => &mut *self.runner,
                    Side::Corp => &mut *self.corp,
                };
                let held = child.take(pile, rule.faceup.unwrap_or(true))?;
                self.g.place_stored(held, uid);
            }
        } else {
            for child in children {
                let site = if child.id().card().side == Side::Corp {
                    server
                } else {
                    None
                };
                self.place(child, site, Some(uid))?;
            }
        }
        Ok(())
    }
}
