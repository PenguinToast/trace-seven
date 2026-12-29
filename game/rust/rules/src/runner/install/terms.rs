//! Before a pick the grant applies to the candidates. After a pick it
//! belongs to one incoming copy. Park it with that copy when a sacrifice
//! opens another decision. Committing or declining consumes it.
use super::super::{INVALID, State};
use super::FollowUp;
use crate::{Game, Location, Phase, Result, Side, Source, Uid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug)]
pub(in crate::runner) enum Grant {
    Discount(i16),
    Waive,
}

#[derive(Clone, Debug)]
struct Selected {
    // Legacy detached installs may have saved only the origin. Their
    // pending choice still carries the one physical incoming card.
    uid: Option<Uid>,
    from: Location,
    virus_answered: bool,
    sponsor: Option<Uid>,
    follow_up: Option<FollowUp>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "Saved", into = "Saved")]
pub(crate) struct Terms {
    pub(super) grant: Grant,
    pub(super) grant_source: Option<Source>,
    // A paid sacrifice or counter is independent of the permission to
    // install. Keep its copy through memory review and manual funding.
    pub(super) paid: Vec<(Option<Source>, i16)>,
    selected: Option<Selected>,
}

impl Default for Terms {
    fn default() -> Self {
        Self {
            grant: Grant::Discount(0),
            grant_source: None,
            paid: Vec::new(),
            selected: None,
        }
    }
}

impl Game {
    /// A grant belongs to the instruction making the offer. A later cost,
    /// search or funding decision can have an entirely different source.
    pub(in crate::runner) fn offer_grant(&mut self, source: Uid, grant: Grant) {
        let grant_source = match grant {
            Grant::Discount(0) => None,
            _ => self
                .queue
                .source(source)
                .or_else(|| self.piece(source).map(Source::from)),
        };
        self.runner_state.installation = Terms {
            grant,
            grant_source,
            ..Terms::default()
        };
    }

    pub(in crate::runner) fn offer_install_discount(&mut self, source: Uid, amount: i16) {
        self.offer_grant(source, Grant::Discount(amount));
    }

    pub(crate) fn offer_free_install(&mut self, source: Uid) {
        self.offer_grant(source, Grant::Waive);
    }
}

impl State {
    pub fn install_discount(&self) -> i16 {
        self.installation.discount()
    }

    pub(crate) fn free_install(&self) -> bool {
        self.installation.free()
    }

    /// Historical positions can supply a bare allowance without an issuer.
    pub fn offer_install_discount(&mut self, amount: i16) {
        self.installation = Terms {
            grant: Grant::Discount(amount),
            ..Terms::default()
        };
    }

    #[cfg(test)]
    pub(crate) fn offer_free_install(&mut self) {
        self.installation = Terms {
            grant: Grant::Waive,
            ..Terms::default()
        };
    }

    pub(crate) fn cancel_install(&mut self) {
        self.installation = Terms::default();
    }

    pub(in crate::runner) fn select_install(
        &mut self,
        uid: Uid,
        from: Location,
        sponsor: Option<Uid>,
        follow_up: Option<FollowUp>,
    ) {
        // A pending follow-up already needs the new reader, even if a
        // sacrifice or a funding decision prevents immediate placement.
        self.installation_ids |= follow_up.is_some();
        self.installation.selected = Some(Selected {
            uid: Some(uid),
            from,
            sponsor,
            follow_up,
            virus_answered: false,
        });
    }
}

impl Terms {
    pub(in crate::runner) fn free(&self) -> bool {
        matches!(self.grant, Grant::Waive)
    }

    pub(super) fn discount(&self) -> i16 {
        match self.grant {
            Grant::Discount(n) => n.saturating_add(self.earned()),
            Grant::Waive => 0,
        }
    }

    pub(in crate::runner) fn selected_from_heap(&self, uid: Uid) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|s| s.uid == Some(uid) && s.from == Location::Discard)
    }

    pub(in crate::runner) fn virus_answered(&self, uid: Uid) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|s| s.uid == Some(uid) && s.virus_answered)
    }

    pub(in crate::runner) fn answer_virus(&mut self, uid: Uid) -> Result<()> {
        let s = self.selected.as_mut().ok_or(INVALID)?;
        if s.uid.is_some_and(|p| p != uid) {
            return Err(INVALID);
        }
        s.uid = Some(uid);
        s.virus_answered = true;
        Ok(())
    }

    fn earned(&self) -> i16 {
        self.paid.iter().map(|&(_, n)| n).sum()
    }

    pub(in crate::runner) fn reduce(&mut self, source: Option<Source>, amount: i16) {
        if matches!(self.grant, Grant::Discount(_)) {
            self.paid.push((source, amount));
        }
    }

    pub(super) fn take_legacy_sponsor(&mut self, uid: Uid) -> Option<Uid> {
        if self.selected.as_ref().is_some_and(|s| s.uid == Some(uid)) {
            return self.selected.take().and_then(|s| s.sponsor);
        }
        None
    }

    pub(super) fn finish(self, uid: Uid) -> Result<(Location, Option<Uid>, Option<FollowUp>)> {
        let Some(s) = self.selected else {
            return Ok((Location::Other, None, None));
        };
        if s.uid.is_some_and(|p| p != uid) {
            return Err(INVALID);
        }
        Ok((s.from, s.sponsor, s.follow_up))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Suspended {
    terms: Terms,
    caller: Option<(Phase, Side)>,
}

impl Suspended {
    pub(crate) fn take(state: &mut State) -> Self {
        Self {
            terms: std::mem::take(&mut state.installation),
            caller: state.return_to.take(),
        }
    }

    pub(crate) fn resume(self, state: &mut State) -> Result<()> {
        if state.return_to.is_some() || state.installation.selected.is_some() {
            return Err(INVALID);
        }
        state.installation = self.terms;
        state.return_to = self.caller;
        Ok(())
    }
}

// Only the snapshot adapter knows the original flat field names. Older
// readers use the pile-specific copy keys while a card is detached.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    install_discount: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    install_grant_source: Option<Source>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    paid_install_discounts: Vec<(Option<Source>, i16)>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    free_install: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    install_from: Option<Location>,
    #[serde(skip_serializing_if = "Option::is_none")]
    install_copy: Option<Uid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    heap_install: Option<Uid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_grip: Option<Uid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sponsored_install: Option<(Uid, Uid)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    virus_offer_resolved: Option<Uid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    install_follow_up: Option<FollowUp>,
}

impl From<Saved> for Terms {
    fn from(s: Saved) -> Self {
        // Older readers see the full allowance in install_discount.
        // Separate the amounts already earned exactly once on reopening.
        let paid = s.paid_install_discounts;
        let grant = if s.free_install {
            Grant::Waive
        } else {
            Grant::Discount(
                s.install_discount
                    .saturating_sub(paid.iter().map(|&(_, n)| n).sum()),
            )
        };
        // Some legacy pauses saved only the copy whose virus offer was
        // already answered. Do not quote that optional reduction again.
        // A paid task can also supply its own origin and leave a sponsor.
        let selected = s
            .install_from
            .or_else(|| s.virus_offer_resolved.map(|_| Location::Other))
            .or_else(|| s.sponsored_install.map(|_| Location::Other))
            .map(|from| {
                let uid = s
                    .install_copy
                    .or(s.virus_offer_resolved)
                    .or_else(|| s.sponsored_install.map(|p| p.1))
                    .or(match from {
                        Location::Discard => s.heap_install,
                        Location::Hand => s.from_grip,
                        _ => None,
                    });
                Selected {
                    uid,
                    from,
                    sponsor: s
                        .sponsored_install
                        .filter(|p| Some(p.1) == uid)
                        .map(|p| p.0),
                    virus_answered: s.virus_offer_resolved.is_some(),
                    follow_up: s.install_follow_up,
                }
            });
        Self {
            grant,
            grant_source: s.install_grant_source,
            paid,
            selected,
        }
    }
}

impl From<Terms> for Saved {
    fn from(terms: Terms) -> Self {
        let mut s = Self {
            install_grant_source: terms.grant_source,
            ..Self::default()
        };
        match terms.grant {
            Grant::Discount(n) => {
                s.install_discount = n.saturating_add(terms.earned());
                s.paid_install_discounts = terms.paid;
            }
            Grant::Waive => s.free_install = true,
        }
        if let Some(p) = terms.selected {
            s.install_copy = p.uid;
            s.install_follow_up = p.follow_up;
            if p.from == Location::Hand {
                s.from_grip = p.uid;
            }
            if p.from == Location::Discard {
                s.heap_install = p.uid;
            }
            if p.virus_answered {
                s.virus_offer_resolved = p.uid;
            }
            s.sponsored_install = p.sponsor.zip(p.uid);
            s.install_from = Some(p.from);
        }
        s
    }
}
