use super::*;

impl Writer<'_> {
    pub(in crate::native::matches) fn parent_of(
        &self,
        entry: &JournalEntry,
    ) -> Option<&JournalEntry> {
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
        let owner =
            anchor.and_then(|id| self.report.links.active.get(&Receipt::Event(id)).copied());
        if let Some(link) = owner {
            self.report
                .links
                .active
                .insert(Receipt::Event(entry.id), link);
        }
        self.current = owner.map(|link| Emission {
            entry: entry.id,
            link,
            activation: self.disclosure(entry).activation(),
        });
    }

    pub(in crate::native::matches) fn expire_run_credits(&mut self, entry: &JournalEntry) {
        self.use_owner(entry, entry.parent);
        self.resource(entry, entry);
    }

    /// Only an exact trash or run resolution claims the debit. Moving a
    /// bank into hand, the score area, or out of play also clears it, but
    /// its enclosing action need not include a separate board receipt.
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
            _ if matches!(
                entry.fact,
                Occurrence::Counter {
                    purpose: Some(CounterPurpose::RetiredBalance | CounterPurpose::PrivateBalance),
                    ..
                }
            ) =>
            {
                (None, false)
            }
            // Deposits without an explicit matching load receipt belong
            // to the bank. No extra board event is announced.
            _ if delta > 0 => (None, false),
            _ => return false,
        };
        self.use_owner(entry, anchor);
        self.balance(entry, expired);
        true
    }
}
