use super::*;

impl Writer<'_> {
    pub(super) fn parent_of(&self, entry: &JournalEntry) -> Option<&JournalEntry> {
        let journal = &self.events.journal;
        let i = journal
            .binary_search_by_key(&entry.parent?, |e| e.id)
            .ok()?;
        Some(&journal[i])
    }

    /// Only the credit accounts attached to this exact click receipt
    /// form a single payment. Costs in later reactions stay separate.
    pub(in crate::native::matches) fn activation_price(
        &self,
        parent: &JournalEntry,
    ) -> Option<u16> {
        let mut total = 0u16;
        for entry in self.events.journal {
            if entry.parent == Some(parent.id)
                && entry.origin == parent.origin
                && let Occurrence::Credits(t) = entry.fact
                && t.purpose == Some(PaymentReason::Activation)
            {
                total = total.saturating_add(t.delta.unsigned_abs());
            }
        }
        (total != 0).then_some(total)
    }

    pub(in crate::native::matches) fn activation_debit(&mut self, entry: &JournalEntry) -> bool {
        if !matches!(entry.fact, Occurrence::Credits(t) if t.purpose==Some(PaymentReason::Activation))
            || !self.parent_of(entry).is_some_and(|p| {
                p.origin == entry.origin && matches!(p.fact, Occurrence::Clicks { spent: true, .. })
            })
        {
            return false;
        }
        self.use_owner(entry, entry.parent);
        self.current.is_some()
    }

    fn use_owner(&mut self, entry: &JournalEntry, anchor: Option<EventId>) {
        self.current =
            anchor.and_then(|id| self.report.links.active.get(&Receipt::Event(id)).copied());
        if let Some(link) = self.current {
            self.report
                .links
                .active
                .insert(Receipt::Event(entry.id), link);
        }
        self.action = self
            .origin(entry)
            .and_then(|source| outcome::action(self.g, entry.origin, self.uid(source)));
    }

    pub(in crate::native::matches) fn expire_run_credits(
        &mut self,
        entry: &JournalEntry,
        amount: i16,
    ) {
        self.use_owner(entry, entry.parent);
        self.resource(
            entry,
            Side::Runner,
            "runCredits",
            -i32::from(amount),
            None,
            false,
        );
    }

    /// A card leaving play takes its remaining balance with it. A run
    /// event can also top up its own reserve without a board announcement.
    /// Link by physical movement or the run which resolved the play.
    pub(in crate::native::matches) fn silent_balance(
        &mut self,
        entry: &JournalEntry,
        card: Source,
        delta: i16,
    ) -> bool {
        let fact = |id| {
            let journal = &self.events.journal;
            let i = journal.binary_search_by_key(&id, |e| e.id).ok()?;
            Some(&journal[i].fact)
        };
        let (anchor, expired) = match entry.parent.and_then(fact) {
            Some(Occurrence::Trash { card: lost, .. }) if *lost == card && delta < 0 => {
                (entry.parent, false)
            }
            Some(Occurrence::Resolved { card: lost, by, .. }) if *lost == card && delta < 0 => {
                let end = by.filter(|id| matches!(fact(*id), Some(Occurrence::RunEnded { .. })));
                (end, true)
            }
            // Deposits without an explicit matching load receipt belong
            // to the bank. No extra board event is announced.
            _ if delta > 0 => (None, false),
            _ => return false,
        };
        self.use_owner(entry, anchor);
        self.resource(
            entry,
            card.print.card().side,
            "storedCredits",
            delta.into(),
            Some(card),
            false,
        );
        if expired && let Some(row) = self.report.resources.last_mut() {
            row["reason"] = "expired".into();
        }
        true
    }
}
