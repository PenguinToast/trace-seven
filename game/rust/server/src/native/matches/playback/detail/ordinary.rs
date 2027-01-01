//! Browser facts for one recorded action. The actor's pre-move slots decide
//! whether a reference can name a physical copy. A look or central access
//! can disclose a print without authorizing a handle in a private pile.
use super::super::Reference;
use super::{Action, CardRef, RunChoice as Encounter};
use crate::native::matches::portable::{Access, Destination, Operation, Price, central};
use serde::Serialize;
use trace7_live::manual::ReplyValue;
use trace7_live::manual::{
    AccessReply, CorpChoice as Corp, FundingSource as Source, Game, Reply, RowOperation,
    RunnerChoice as Runner, Side, view::visit_slots,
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
            if let Some(position) = site.installation_number(uid) {
                return Reference::Position {
                    server: site.id.clone(),
                    zone: if target.id.card().kind == trace7_live::manual::Kind::Ice {
                        "ice"
                    } else {
                        "root"
                    },
                    position,
                };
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
    Purge,
    RemoveTag,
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
    Expend {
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
        price: serde_json::Value,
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
        contest: trace7_live::manual::Contest,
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

impl Intent {
    pub(super) fn capture(g: &Game, actor: Side, selected: &super::Selected) -> Option<Self> {
        let audience = Audience { g, actor };
        let card = |uid| audience.card(uid);
        let action = &selected.action;
        let price = || Price::ordinary(g, action);
        let pick = |target| Self::Select {
            targets: [target],
            purpose: g.recorded_selection(action),
        };
        if let Some((uid, site, _)) = g.fixed_install(action) {
            return Some(Self::Install {
                card: audience.picked(action, uid),
                host: None,
                server: Some(site.to_owned()),
                price: price(),
            });
        }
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
        if let Some(Access {
            target,
            operation,
            price,
        }) = Access::capture(g, action)
        {
            let target = card(target);
            return Some(match operation {
                Operation::Steal => Self::Steal {
                    card: target,
                    price: price.replay_steal(),
                },
                Operation::Trash(source) => Self::Trash {
                    card: target,
                    source: source.map(card),
                    price,
                },
                Operation::Leave => Self::Leave { card: target },
                Operation::Ability { source, mode } => Self::Ability {
                    source: card(source),
                    target: Some(target),
                    index: None,
                    mode: Some(mode),
                    price,
                },
            });
        }
        if let Some(bid) = g.bid(action) {
            return Some(Self::Bid {
                contest: bid.contest,
                credits: bid.credits,
                source: card(bid.source),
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
            // These replay commands carry no price fields. Receipts
            // disclose the actual payment. A puzzle selector can bind it.
            Action::RemoveTag => Self::RemoveTag,
            Action::Purge => Self::Purge,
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
                let (site, host) = match server {
                    Some(key) => match Destination::resolve(g, key)? {
                        Destination::Host(uid) => (None, Some(card(uid))),
                        Destination::Server(site) => (Some(site.to_owned()), None),
                    },
                    None => (None, None),
                };
                Self::Install {
                    card: card(*uid),
                    server: site,
                    host,
                    price: price(),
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
            Action::Ability { uid, index } => {
                let text = g.printed_ability(g.piece(*uid)?, *index)?;
                if text.ability.is_expend() {
                    Self::Expend {
                        card: card(*uid),
                        price: price(),
                    }
                } else {
                    Self::Ability {
                        source: card(*uid),
                        target: None,
                        index: Some(*index),
                        mode: text.ability.mode.and_then(|m| m.id),
                        price: price(),
                    }
                }
            }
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
                    server: central(g, action)?.into(),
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
