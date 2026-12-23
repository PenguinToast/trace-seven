//! The old wire format encoded the caller of each nested invocation implicitly.
//! Bind it once to the authenticated record, before recovering any progress.
//! Two invocations can have the same print, source, or even the same trigger.
//! The references here never escape this immutable decoded image.
use super::{Control, Facts, Node, Owner, Resolution, Source};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(super) struct Call<'a> {
    record: &'a Node,
    source: Option<&'a str>,
}

fn source<'a>(control: Option<&Control<'a>>) -> Option<&'a str> {
    match control?.source.as_ref()? {
        Source::Card { piece, .. } => Some(piece),
        Source::Named(_) => None,
    }
}

impl<'a> Call<'a> {
    pub(super) fn bind(record: &'a Node, control: Option<&Control<'a>>) -> Self {
        Self {
            record,
            source: source(control),
        }
    }

    fn issued_by(self, owner: Owner<'_>) -> bool {
        let (field, key) = match owner {
            Owner::Card(print) => ("card", print),
            Owner::Mechanic(name) => ("mechanic", name),
        };
        self.record.get(field).and_then(Node::as_str) == Some(key)
    }
}

impl PartialEq for Call<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.record, other.record)
    }
}

#[derive(PartialEq, Debug)]
pub(crate) enum InvalidOwner {
    Opening,
    Duplicate,
    Caller,
    Source,
    Commitment,
}

impl<'a> Resolution<'a> {
    fn subject(&self, facts: &Facts<'a>) -> Option<&'a str> {
        self.resolve(facts.get("p")?).ok()?.get("$piece")?.as_str()
    }

    /// Check an interrupted decision without regenerating historical legal
    /// moves. Actor identity and a planned break are prior commitments.
    pub(crate) fn validate_owners(&self, planned: bool) -> Result<(), InvalidOwner> {
        use InvalidOwner::*;
        if self.choice.choose == "mulligan" && !self.active.is_empty() {
            return Err(Opening);
        }
        let mut previous = None;
        for (i, frame) in self.active.iter().enumerate() {
            if previous == Some(frame.call) {
                return Err(Duplicate);
            }
            if previous != frame.caller || !frame.call.issued_by(frame.owner) {
                return Err(Caller);
            }
            if i > 0
                && matches!(
                    frame.owner,
                    Owner::Mechanic("opening" | "turn-start" | "action-phase" | "turn-end")
                )
            {
                return Err(Opening);
            }

            previous = Some(frame.call);
        }
        if self.requested_by != previous {
            return Err(Caller);
        }

        // An omitted caller can leave two unrelated instructions adjacent.
        // Read a child's role only after all links have been authenticated.
        let mut has_plan = false;
        for (i, frame) in self.active.iter().enumerate() {
            let actor = source(frame.control.as_ref());
            if frame.owner == Owner::Mechanic("trigger") {
                let next = self.active.get(i + 1);
                let subject = self.subject(next.map_or(&self.selection, |f| &f.progress));
                // Printed instructions and shared modes name the acting
                // card. Installation and access can name a different target.
                let acting = match next.map(|f| f.owner) {
                    Some(Owner::Card(_) | Owner::Mechanic("card-modes" | "psi" | "trace")) => true,
                    None => self.choice.card.is_some() || self.choice.mechanic == Some("ice"),
                    _ => false,
                };
                if (acting || subject == frame.call.source) && subject.is_some() && actor != subject
                {
                    return Err(Source);
                }
            }
            if actor != frame.call.source {
                return Err(Source);
            }
            if frame.owner == Owner::Mechanic("priority")
                && frame.progress.get("interrupt").and_then(Node::as_str) == Some("planned-break")
            {
                has_plan = true;
            }
        }
        if planned != has_plan {
            return Err(Commitment);
        }
        Ok(())
    }
}
