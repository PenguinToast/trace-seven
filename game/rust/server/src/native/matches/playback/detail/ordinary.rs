//! Browser facts for one recorded action. The actor's pre-move slots decide
//! whether a reference can name a physical copy. A look or central access
//! can disclose a print without authorizing a handle in a private pile.
use super::super::Reference;
use super::{Action, CardRef, RunChoice as Encounter};
use serde::Serialize;
use trace7_live::manual::ReplyValue;
use trace7_live::manual::{
    AccessDecision, AccessReply, CorpChoice as Corp, FundingSource as Source, Game, Reply,
    RowOperation, RunnerChoice as Runner, Side, TrashMethod, cards::Effect, view::visit_slots,
};

struct Audience<'a> {
    g: &'a Game,
    actor: Side,
}

impl Audience<'_> {
    fn card(&self, uid: u32) -> Reference {
        let g = self.g;
        let hidden = Reference::Hidden { hidden: true };
        let Some(target) = g.piece(uid) else {
            return hidden;
        };
        let access = self.actor == Side::Runner && g.accessed_card() == Some(uid);
        if access && g.anonymous_contest(target) {
            return Reference::print(target.id);
        }
        let mut visible = None;
        visit_slots(g, self.actor, |handle, _, print, _| {
            if target.handle == handle {
                visible = print;
            }
        });
        if let Some(id) = visible {
            return Reference::Card(CardRef {
                id,
                uid: Some(g.handle(target)),
                face: (target.face > 0).then_some(u64::from(target.face)),
            });
        }
        if access {
            return Reference::print(target.id);
        }
        for site in &g.servers {
            for (zone, cards) in [("root", &site.root), ("ice", &site.ice)] {
                if let Some(index) = cards.iter().position(|p| p.uid == uid) {
                    return Reference::Position {
                        server: site.id.clone(),
                        zone,
                        position: index + 1,
                    };
                }
            }
        }
        hidden
    }

    fn picked(&self, action: &Action, uid: u32) -> Reference {
        let visible = self.card(uid);
        // A private inspection or search can authorize a print without
        // exposing its hidden physical slot. Use only the actor's offer.
        if self.actor == self.g.side
            && matches!(visible, Reference::Hidden { .. })
            && let Some(id) = trace7_live::manual::view::action(self.g, action)["id"]
                .as_str()
                .and_then(|name| name.parse().ok())
        {
            return Reference::print(id);
        }
        visible
    }

    fn payment(&self, source: Source, credits: i16) -> Contribution {
        match source {
            Source::Run => Contribution::Run { credits },
            Source::Pool => Contribution::Pool { credits },
            Source::Card(uid) => Contribution::Card {
                credits,
                source: self.card(uid),
            },
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "account", rename_all = "camelCase")]
pub(in super::super::super) enum Contribution {
    Run { credits: i16 },
    Pool { credits: i16 },
    Card { credits: i16, source: Reference },
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(in super::super::super) enum Intent {
    Pass,
    Approach {
        server: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ice: Option<Reference>,
    },
    Run {
        server: String,
        #[serde(flatten)]
        price: Price,
    },
    Play {
        card: Reference,
        #[serde(flatten)]
        price: Price,
    },
    Rez {
        card: Reference,
        #[serde(flatten)]
        price: Price,
    },
    Advance {
        card: Reference,
        #[serde(flatten)]
        price: Price,
    },
    Score {
        card: Reference,
    },
    Trash {
        card: Reference,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Reference>,
        #[serde(flatten)]
        price: Price,
    },
    Leave {
        card: Reference,
    },
    Steal {
        card: Reference,
        #[serde(flatten)]
        price: Price,
    },
    Subtypes {
        types: Vec<String>,
    },
    Install {
        card: Reference,
        #[serde(skip_serializing_if = "Option::is_none")]
        host: Option<Reference>,
        #[serde(skip_serializing_if = "Option::is_none")]
        server: Option<String>,
        #[serde(flatten)]
        price: Price,
    },
    Ability {
        source: Reference,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<Reference>,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
        #[serde(skip_serializing_if = "Option::is_none")]
        mode: Option<&'static str>,
        #[serde(flatten)]
        price: Price,
    },
    Select {
        targets: [Reference; 1],
        #[serde(skip_serializing_if = "Option::is_none")]
        purpose: Option<trace7_live::manual::view::PickPurpose>,
    },
    Subroutine {
        ice: Reference,
        index: usize,
        effect: &'static str,
    },
    Bid {
        contest: &'static str,
        credits: i16,
        source: Reference,
    },
    Pay {
        #[serde(flatten)]
        first: Contribution,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        remaining: Vec<Contribution>,
    },
    // Older clients can still display the choice as an amount. The
    // operation names the instruction, not the outcome of that instruction.
    #[serde(rename = "choice")]
    Row {
        source: Reference,
        #[serde(rename = "rowBreaker", skip_serializing_if = "Option::is_none")]
        breaker: Option<Reference>,
        amount: usize,
        mode: &'static str,
    },
    // A reply always has a value. A central access chooses a server
    // instead. Both retain the shared "choice" wire kind.
    Choice {
        #[serde(flatten)]
        value: ReplyValue,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Reference>,
        #[serde(skip_serializing_if = "Option::is_none")]
        instruction: Option<serde_json::Value>,
    },
    #[serde(rename = "choice")]
    Answer {
        reply: &'static str,
        #[serde(flatten)]
        value: ReplyValue,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Reference>,
    },
    #[serde(rename = "choice")]
    Central {
        server: String,
        purpose: &'static str,
    },
}

#[derive(Clone, Serialize)]
pub(in super::super::super) struct Price {
    #[serde(skip_serializing_if = "Option::is_none")]
    credits: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clicks: Option<u8>,
    #[serde(rename = "accessCost", skip_serializing_if = "Option::is_none")]
    access_cost: Option<AccessCost>,
}

/// The part of a quote that cannot be expressed by ordinary credits and
/// clicks. No hidden target or funding source enters the portable format.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum AccessCost {
    Steal {
        net: u8,
        returned: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        requirement: Option<serde_json::Value>,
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
    fn access(decision: &AccessDecision) -> Self {
        use AccessDecision as D;
        use TrashMethod as T;
        let access_cost = match *decision {
            D::Steal(ref q) if q.due.net() > 0 || q.due.taxes.grip > 0 || q.due.has_card_cost() => {
                Some(AccessCost::Steal {
                    net: q.due.net(),
                    returned: q.due.taxes.grip,
                    requirement: q.due.card_cost().map(|key| serde_json::json!({"key":key})),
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

impl Intent {
    pub(super) fn capture(g: &Game, actor: Side, selected: &super::Selected) -> Option<Self> {
        let audience = Audience { g, actor };
        let card = |uid| audience.card(uid);
        let action = &selected.action;
        let price = || {
            let terms = g.action_terms(action);
            Price {
                credits: terms.credits.filter(|&v| v >= 0),
                clicks: terms.clicks,
                access_cost: None,
            }
        };
        let pick = |target| Self::Select {
            targets: [target],
            purpose: g.recorded_selection(action),
        };
        if let Some(pick) = g.row_choice(action) {
            let ice = card(pick.ice);
            return Some(match pick.operation {
                RowOperation::Break | RowOperation::Fire => Self::Subroutine {
                    ice,
                    index: pick.index,
                    effect: pick.operation.key(),
                },
                operation => Self::Row {
                    source: ice,
                    breaker: match operation {
                        RowOperation::Keep(uid) => Some(card(uid)),
                        _ => None,
                    },
                    amount: pick.index + 1,
                    mode: operation.key(),
                },
            });
        }
        if let Action::Encounter(c) = action
            && let Some(decision) = g.access_quote(*c)
        {
            use AccessDecision as D;
            let price = Price::access(&decision);
            let target = card(g.accessed_card()?);
            let source = decision.source().map(card);
            return Some(match decision {
                D::Steal(_) => Self::Steal {
                    card: target,
                    price,
                },
                D::Trash { .. } => Self::Trash {
                    card: target,
                    source,
                    price,
                },
                D::Leave => Self::Leave { card: target },
                D::Host { .. } | D::Remove { .. } | D::DiscardOnly { .. } => Self::Ability {
                    source: source?,
                    target: Some(target),
                    index: None,
                    mode: match decision {
                        D::Host { .. } => Some("host"),
                        D::Remove { .. } => Some("remove-access"),
                        D::DiscardOnly { .. } => Some("discard-only"),
                        _ => None,
                    },
                    price,
                },
            });
        }
        if let Some(reply) = g.reply(action) {
            let source = g
                .reply_source(action)
                .map(card)
                .filter(|r| matches!(r, Reference::Card(_)));
            let kind = match reply {
                Reply::Access(AccessReply::Power(_)) => Some("powerAccess"),
                Reply::Access(AccessReply::Virus(_)) => Some("virusAccess"),
                Reply::Access(AccessReply::Free(_)) => Some("freeAccess"),
                Reply::Deposit(_) => Some("deposit"),
                _ => None,
            };
            let value = reply.value()?;
            return Some(match kind {
                Some(reply) => Self::Answer {
                    reply,
                    value,
                    source,
                },
                None => Self::Choice {
                    value,
                    source,
                    instruction: trace7_live::manual::view::reply_instruction(g, action),
                },
            });
        }
        Some(match action {
            Action::Continue => {
                if g.continue_approaches()
                    && let Some(run) = &g.run
                {
                    let ice = run
                        .ice_ahead(g)
                        .checked_sub(1)
                        .and_then(|index| g.server(&run.server)?.ice.get(index))
                        .map(|p| card(p.uid));
                    Self::Approach {
                        server: run.server.clone(),
                        ice,
                    }
                } else {
                    Self::Pass
                }
            }
            Action::Run(server) | Action::Runner(Runner::Run(server)) => Self::Run {
                server: server.clone(),
                price: price(),
            },
            Action::Play { uid, .. } => Self::Play {
                card: card(*uid),
                price: price(),
            },
            Action::Rez { uid, .. } => Self::Rez {
                card: card(*uid),
                price: price(),
            },
            Action::Advance(uid) => Self::Advance {
                card: card(*uid),
                price: price(),
            },
            Action::Score(uid) => Self::Score { card: card(*uid) },
            Action::Trash { uid, .. } => Self::Trash {
                source: None,
                card: card(*uid),
                price: price(),
            },
            Action::Install { uid, server, .. } => {
                // A hosted install uses an internal destination key keyed by
                // physical copy. Export only its authorized card reference.
                let host = server
                    .as_deref()
                    .and_then(|key| g.install_host(key))
                    .map(|(p, _)| card(p.uid));
                let mut price = price();
                if server.is_some()
                    && let Some(cost) = price.credits
                {
                    price.credits = g.install_charge(g.piece(*uid)?, cost);
                }
                Self::Install {
                    card: card(*uid),
                    server: server.as_ref().filter(|_| host.is_none()).cloned(),
                    host,
                    price,
                }
            }
            Action::Runner(Runner::Subtype(kind)) => Self::Subtypes {
                types: vec![kind.as_ref().to_owned()],
            },
            Action::Runner(Runner::Area(area)) => Self::Choice {
                value: ReplyValue::Mode(area.name()),
                source: None,
                instruction: None,
            },
            Action::CorpChoice(Corp::GainTypes(mask)) => Self::Subtypes {
                types: trace7_live::manual::cards::ice::declared_types(*mask)
                    .map(str::to_owned)
                    .collect(),
            },
            Action::Ability { uid, index } => Self::Ability {
                source: card(*uid),
                target: None,
                index: Some(*index),
                mode: g
                    .piece(*uid)
                    .and_then(|p| g.printed_ability(p, *index))
                    .and_then(|text| text.ability.mode?.id),
                price: price(),
            },
            Action::Discard(uid)
            | Action::Select(uid)
            | Action::Runner(
                Runner::Pick(uid)
                | Runner::Trash(uid)
                | Runner::Replace(uid)
                | Runner::Host(uid)
                | Runner::Resource(trace7_live::manual::ResourceChoice::Card(uid)),
            ) => pick(audience.picked(action, *uid)),
            Action::Name(id) | Action::CorpChoice(Corp::Reverse(id)) => pick(Reference::print(*id)),
            Action::Runner(Runner::Reveal(uid)) | Action::CorpChoice(Corp::Revealed(uid)) => {
                pick(Reference::print(g.piece(*uid)?.id))
            }
            Action::Bid(n) => {
                let prompt = g.prompt?;
                let contest = if matches!(prompt.effect, Effect::Psi(_)) {
                    "psi"
                } else {
                    "trace"
                };
                Self::Bid {
                    contest,
                    credits: *n,
                    source: card(prompt.source),
                }
            }
            Action::Funding(n) => {
                let funding = g.funding.as_ref()?;
                if let Some(parts) = selected.funding() {
                    let mut paid = funding
                        .plan(g, *n, parts)
                        .ok()?
                        .contributions
                        .into_iter()
                        .map(|(source, amount)| audience.payment(source, amount));
                    Self::Pay {
                        first: paid.next()?,
                        remaining: paid.collect(),
                    }
                } else {
                    let account = funding.sources.get(funding.assigned.len())?;
                    Self::Pay {
                        first: audience.payment(account.source, *n),
                        remaining: Vec::new(),
                    }
                }
            }
            Action::Encounter(choice) => match choice {
                Encounter::InstallIce(uid) | Encounter::Root(uid) | Encounter::Archives(uid) => {
                    pick(card(*uid))
                }
                Encounter::Central => Self::Central {
                    server: g.run.as_ref()?.breach_server().into(),
                    purpose: "access",
                },
                Encounter::ClickBreak(_) | Encounter::CreditBreak(_) | Encounter::GripBreak => {
                    Self::Ability {
                        source: card(g.run.as_ref()?.displayed_encounter().ice?),
                        target: None,
                        index: None,
                        mode: Some("break"),
                        price: price(),
                    }
                }
                Encounter::Pump { uid, .. } => Self::Ability {
                    source: card(*uid),
                    target: None,
                    index: None,
                    mode: Some("pump"),
                    price: price(),
                },
                Encounter::Break { uid, .. } | Encounter::PerRow { uid, .. } => Self::Ability {
                    source: card(*uid),
                    target: None,
                    index: None,
                    mode: Some("break"),
                    price: price(),
                },
                Encounter::Done => Self::Pass,
                _ => return None,
            },
            _ => return None,
        })
    }
}
