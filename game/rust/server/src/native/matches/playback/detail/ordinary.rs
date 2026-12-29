//! Browser facts for one recorded action. The actor's pre-move slots decide
//! whether a reference can name a physical copy. A look or central access
//! can disclose a print without authorizing a handle in a private pile.
use super::super::Reference;
use super::{Action, CardRef, RunChoice as Encounter};
use serde::Serialize;
use trace7_live::manual::{
    CorpChoice as Corp, FundingSource as Source, Game, RunWindow as Window, RunnerChoice as Runner,
    Side, cards::Effect, view::visit_slots,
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
        let (account, source) = match source {
            Source::Run => ("run", None),
            Source::Pool => ("pool", None),
            Source::Card(uid) => ("card", Some(self.card(uid))),
        };
        Contribution {
            account,
            credits,
            source,
        }
    }
}

#[derive(Clone, Serialize)]
pub(in super::super::super) struct Contribution {
    account: &'static str,
    credits: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<Reference>,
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
    Choice {
        #[serde(skip_serializing_if = "Option::is_none")]
        mode: Option<&'static str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        answer: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        amount: Option<i16>,
        #[serde(skip_serializing_if = "Option::is_none")]
        server: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        purpose: Option<&'static str>,
    },
}

#[derive(Clone, Serialize)]
pub(in super::super::super) struct Price {
    #[serde(skip_serializing_if = "Option::is_none")]
    credits: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clicks: Option<u8>,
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
            }
        };
        let pick = |target| Self::Select {
            targets: [target],
            purpose: g.selection_purpose(action),
        };
        let answer = |yes| Self::Choice {
            mode: None,
            answer: Some(yes),
            amount: None,
            server: None,
            purpose: None,
        };
        let amount = |n| Self::Choice {
            mode: None,
            amount: Some(n),
            answer: None,
            server: None,
            purpose: None,
        };
        let access = || Some(card(g.accessed_card()?));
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
                mode: Some(area.name()),
                answer: None,
                amount: None,
                server: None,
                purpose: None,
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
            Action::CorpChoice(Corp::Subroutine(index)) => Self::Subroutine {
                ice: card(g.external_firing_ice()?),
                index: usize::from(*index),
                effect: "fire",
            },
            Action::Answer(yes)
            | Action::Both(yes)
            | Action::Runner(Runner::Confirm(yes) | Runner::Install(yes)) => answer(*yes),
            Action::Runner(Runner::Pass | Runner::Decline)
            | Action::CorpChoice(Corp::Decline)
            | Action::Encounter(Encounter::Decline) => answer(false),
            Action::Runner(Runner::Amount(n))
            | Action::CorpChoice(Corp::Amount(n) | Corp::Pay(n))
            | Action::Deposit(n) => amount(*n),
            Action::Prevent(n) => amount(i16::try_from(*n).ok()?),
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
                Encounter::Central => Self::Choice {
                    mode: None,
                    server: Some(g.run.as_ref()?.breach_server().into()),
                    purpose: Some("access"),
                    answer: None,
                    amount: None,
                },
                Encounter::Leave => Self::Leave { card: access()? },
                Encounter::HostAccess { uid, .. } => Self::Ability {
                    source: card(*uid),
                    target: Some(access()?),
                    index: None,
                    mode: None,
                    price: price(),
                },
                Encounter::Steal => Self::Steal {
                    card: access()?,
                    price: price(),
                },
                Encounter::TrashWithGrip { uid, .. }
                | Encounter::FreeTrash(uid)
                | Encounter::TrashWithVirus(uid)
                | Encounter::TrashWithStealth { uid, .. } => Self::Trash {
                    card: access()?,
                    source: Some(card(*uid)),
                    price: price(),
                },
                Encounter::Trash(_) => Self::Trash {
                    source: None,
                    card: access()?,
                    price: price(),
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
                Encounter::Sub(i) => {
                    let run = g.run.as_ref()?.displayed_encounter();
                    let (ice, effect) = if run.phase == Window::CopyRow {
                        (run.focus?, "fire")
                    } else if g
                        .prompt
                        .is_some_and(|p| p.effect == Effect::ChooseFiringOrder)
                    {
                        (run.ice?, "fire")
                    } else {
                        (run.ice?, "break")
                    };
                    Self::Subroutine {
                        ice: card(ice),
                        index: *i,
                        effect,
                    }
                }
                Encounter::Done => Self::Pass,
                _ => return None,
            },
            _ => return None,
        })
    }
}
