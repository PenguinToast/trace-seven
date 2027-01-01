//! The action chosen in the pre-move position. Replay can disclose a live
//! reference while a puzzle needs a stable coordinate in the actor's view.
//! Keep physical IDs here, before either projection, never on the wire.
use serde::{Deserialize, Serialize};
use trace7_live::manual::{
    AccessDecision, Action, Game, RunChoice, TrashMethod, cards::StealCards,
};

/// A central pick selects the pile being breached. The run can be against
/// a different server, e.g. Archives when Eru grants an R&D breach.
pub(super) fn central<'a>(g: &'a Game, action: &Action) -> Option<&'a str> {
    match action {
        Action::Encounter(RunChoice::Central) => Some(g.run.as_ref()?.breach_server()),
        _ => None,
    }
}

pub(super) enum Destination<'a> {
    Server(&'a str),
    Host(u32),
}

impl<'a> Destination<'a> {
    pub(super) fn resolve(g: &Game, key: &'a str) -> Option<Self> {
        if key.starts_with("host/") {
            return Some(Self::Host(g.install_host(key)?.0.uid));
        }
        Some(Self::Server(key))
    }
}

pub(super) struct Access {
    pub target: u32,
    pub operation: Operation,
    pub price: Price,
}

pub(super) enum Operation {
    Leave,
    Steal,
    Trash(Option<u32>),
    Ability { source: u32, mode: &'static str },
}

impl Access {
    pub(super) fn capture(g: &Game, action: &Action) -> Option<Self> {
        use AccessDecision as D;
        let Action::Encounter(choice) = action else {
            return None;
        };
        let decision = g.access_quote(*choice)?;
        let target = g.accessed_card()?;
        let operation = match decision {
            D::Leave => Operation::Leave,
            D::Steal(_) => Operation::Steal,
            D::Trash { .. } => Operation::Trash(decision.source()),
            D::Host { source, .. } => Operation::Ability {
                source,
                mode: "host",
            },
            D::Remove { source, .. } => Operation::Ability {
                source,
                mode: "remove-access",
            },
            D::DiscardOnly { source, .. } => Operation::Ability {
                source,
                mode: "discard-only",
            },
        };
        Some(Self {
            target,
            operation,
            price: Price::access(&decision),
        })
    }
}

#[derive(Clone, Serialize)]
pub(super) struct Price {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credits: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clicks: Option<u8>,
    #[serde(rename = "accessCost", skip_serializing_if = "Option::is_none")]
    pub access_cost: Option<AccessCost>,
}

/// Old puzzle selectors include the serialized price. Preserve their exact
/// bytes for verification and compare the decoded obligation to the live
/// quote. These frozen spellings are independent of the rendering catalog.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Requirement {
    Cards(StealCards),
    Legacy { key: Historical },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum Historical {
    #[serde(rename = "trash 1 installed program")]
    Program,
    #[serde(rename = "Trash a card from the grip")]
    Grip,
    #[serde(rename = "Shuffle 2 installed cards into the stack")]
    ShuffleTwo,
}

impl Requirement {
    // Until both release and rollback slots can open typed selectors,
    // record the three previous commands exactly as before.
    fn record(cards: StealCards) -> Self {
        let key = match cards {
            StealCards::TrashInstalledProgram {} => Historical::Program,
            StealCards::TrashGrip {} => Historical::Grip,
            StealCards::ShuffleInstalled { count: 2 } => Historical::ShuffleTwo,
            StealCards::ShuffleInstalled { .. } => return Self::Cards(cards),
        };
        Self::Legacy { key }
    }

    fn cards(self) -> StealCards {
        match self {
            Self::Cards(cards) => cards,
            Self::Legacy { key } => match key {
                Historical::Program => StealCards::TrashInstalledProgram {},
                Historical::Grip => StealCards::TrashGrip {},
                Historical::ShuffleTwo => StealCards::ShuffleInstalled { count: 2 },
            },
        }
    }
}

impl PartialEq for Requirement {
    fn eq(&self, other: &Self) -> bool {
        self.cards() == other.cards()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum AccessCost {
    Steal {
        net: u8,
        returned: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        requirement: Option<Requirement>,
    },
    Return {
        returned: u8,
    },
    PowerAndStealth {
        returned: u8,
    },
    Virus {
        count: u8,
        returned: u8,
    },
    Grip {
        count: u8,
        returned: u8,
    },
    Sacrifice {
        draw: u8,
        returned: u8,
    },
    DiscardOnly {
        count: u8,
    },
}

impl Price {
    /// Preserve an explicit zero and a single click. Printed amounts for
    /// a future choice (a swap target, X, a split install allowance) are
    /// not a debit authorized by this selection. A later choice can carry
    /// a signed payment without a printed activation, e.g. a run toll.
    pub(super) fn ordinary(g: &Game, action: &Action) -> Self {
        let (credits, clicks) = g.selected_price(action);
        Self {
            credits,
            clicks,
            access_cost: None,
        }
    }

    /// Replay moves expose a translated message like other visible labels.
    /// Keep that projection out of both selector input and durable commands.
    pub(super) fn replay_steal(&self) -> serde_json::Value {
        let mut price = serde_json::json!(self);
        if let Some(AccessCost::Steal {
            requirement: Some(requirement),
            ..
        }) = &self.access_cost
        {
            price["accessCost"]["requirement"] =
                trace7_live::manual::view::steal_card_message(requirement.cards());
        }
        price
    }

    fn access(decision: &AccessDecision) -> Self {
        use AccessDecision as D;
        use TrashMethod as T;
        let access_cost = match *decision {
            D::Steal(ref q)
                if q.due.net() > 0 || q.due.taxes.grip > 0 || q.due.card_cost().is_some() =>
            {
                Some(AccessCost::Steal {
                    net: q.due.net(),
                    returned: q.due.taxes.grip,
                    requirement: q.due.card_cost().map(Requirement::record),
                })
            }
            D::Trash {
                method,
                return_grip: returned,
            } => match method {
                T::PowerAndStealth { .. } => Some(AccessCost::PowerAndStealth { returned }),
                T::Virus { count, .. } => Some(AccessCost::Virus { count, returned }),
                T::Grip { count, .. } => Some(AccessCost::Grip { count, returned }),
                T::Sacrifice { draw, .. } => Some(AccessCost::Sacrifice { draw, returned }),
                T::Free(_) | T::Basic(_) => {
                    (returned > 0).then_some(AccessCost::Return { returned })
                }
            },
            D::DiscardOnly { count, .. } => Some(AccessCost::DiscardOnly { count }),
            D::Host { .. } | D::Remove { .. } | D::Leave | D::Steal(_) => None,
        };
        Self {
            credits: decision.credits(),
            clicks: match decision {
                D::Steal(q) => (q.due.clicks() > 0).then_some(q.due.clicks()),
                _ => None,
            },
            access_cost,
        }
    }
}
