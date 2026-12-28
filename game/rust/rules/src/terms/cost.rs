//! Fixed amounts in a quoted ability. These measure the resources required
//! without deciding eligibility, funding, timing, or which physical copy pays.
//! Keep the printed Cost for instructions such as choosing a payment target.
use trace7_cards::Cost;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "count")]
pub enum CardPayment {
    TrashSelf,
    TrashGrip(usize),
    FlipHostedCopy,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivationCost {
    pub credits: Option<i16>,
    pub clicks: Option<u8>,
    pub counter: Option<(&'static str, usize)>,
    pub card: Option<CardPayment>,
}

impl ActivationCost {
    pub fn printed(cost: Cost) -> Self {
        Self {
            credits: cost.credits(),
            clicks: cost.clicks(),
            counter: cost.counter().map(|(kind, n)| (kind, usize::from(n))),
            card: match cost {
                Cost::TrashGrip => Some(CardPayment::TrashGrip(1)),
                _ if cost.trashes_self() => Some(CardPayment::TrashSelf),
                _ => None,
            },
        }
    }
}
