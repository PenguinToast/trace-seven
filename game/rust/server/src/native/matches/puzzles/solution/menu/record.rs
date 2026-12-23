//! Record commands directly from a filtered decision. The reader below uses
//! the same operands to check that a proposed script identifies exactly one
//! offer before an author can save it.
use super::super::{PumpCounter, author};
use super::{
    Action, Card, Command, CounterCost, FundingSource, Menu, Offer, Print, RunnerChoice, Side,
    Step, Target, variant_token,
};
use trace7_live::manual::{Kind, RunChoice, cards, combined_movement};

impl Step {
    fn new(actor: Side, command: Command) -> Self {
        Self {
            actor,
            command,
            bundle: None,
            credits: None,
            clicks: None,
            resume_timing: None,
            variant: None,
        }
    }
}

impl CounterCost {
    fn from_terms((name, n): (&str, usize)) -> Option<Self> {
        let kind = match name {
            "power" => PumpCounter::Power,
            "virus" => PumpCounter::Virus,
            _ => return None,
        };
        Some(Self {
            kind,
            count: u16::try_from(n).ok()?.try_into().ok()?,
        })
    }
}

impl Menu<'_> {
    // A batched plan may reference these keys repeatedly. Sign the
    // immutable menu only once and reject ambiguous keys on resolution.
    pub(in super::super) fn offer_keys(&self) -> &[String] {
        self.keys.get_or_init(|| {
            self.actions()
                .iter()
                .map(author::offer_keys(self.game, self.seat.side))
                .collect()
        })
    }

    pub(in super::super) fn key_index(&self, key: &str) -> Option<usize> {
        let mut hits = self
            .offer_keys()
            .iter()
            .enumerate()
            .filter_map(|(i, k)| (k == key).then_some(i));
        let i = hits.next()?;
        hits.next().is_none().then_some(i)
    }
    pub(in super::super) fn archives_quote(&self) -> String {
        author::archives_quote(self.game, self.seat.side)
    }
    pub(in super::super) fn requires_plan(&self) -> bool {
        let g = self.game.trusted_game();
        self.seat.offers.iter().zip(self.actions()).any(|(o, a)| {
            if g.discard_count(a).is_some()
                || g.server_install(a).is_some()
                || g.program_review(a).is_some()
                || o.break_quote.is_some()
                || !o.run_targets.is_empty()
                || g.action_terms(a).grip_pump.is_some()
            {
                return true;
            }
            if let Action::Install {
                uid, server: None, ..
            } = a
                && let Some(p) = g.piece(*uid)
            {
                let plan = g.rig_placement(p, true);
                return plan.ice_hosts.is_some() || !plan.rig_hosts.is_empty();
            }
            false
        })
    }
    /// Use an explicit copy address if needed. An offered choice in a
    /// private search is addressed by its revealed position or by the rank
    /// of its offer, never the physical deck identifier.
    fn pick_slot(&self, i: usize) -> Option<String> {
        let offer = &self.seat.offers[i];
        if let Some(n) = offer.deck_position {
            return Some(format!("top.{n}"));
        }
        let n = self
            .pick_ranks(i)?
            .iter()
            .position(|(_, position)| *position == i)?;
        Some(format!("pick.{}", n + 1))
    }

    pub(in super::super) fn record(&self, i: usize) -> Option<Step> {
        let simple = self.command(i, false)?;
        if self.index(&simple) == Some(i) {
            return Some(simple);
        }
        let mut detailed = self.command(i, true)?;
        if self.index(&detailed) == Some(i) {
            return Some(detailed);
        }
        // Some offers (including name choices) have no physical copy.
        // Disambiguate only if the typed offers themselves are distinct.
        let count = self.candidates(&detailed).count();
        if count < 2 {
            return None;
        }
        detailed.variant = Some(variant_token(count, &self.signed(i)));
        (self.index(&detailed) == Some(i)).then_some(detailed)
    }

    pub(in super::super) fn partial_break(
        &self,
        i: usize,
        ice: &str,
        rows: Vec<usize>,
    ) -> Option<Step> {
        if self.seat.run.as_ref()?.ice.as_ref()?.uid != ice {
            return None;
        }
        self.break_command(i, Some(rows))
    }

    fn break_command(&self, i: usize, rows: Option<Vec<usize>>) -> Option<Step> {
        let g = self.game.trusted_game();
        let terms = g.action_terms(self.actions().get(i)?);
        let ice = self.seat.run.as_ref()?.ice.as_ref()?;
        let (source, subroutines, cost) = if let Some(rows) = rows {
            let quote = terms.breaks?;
            let cost = quote.cost(&rows)?;
            (quote.source, rows, cost)
        } else {
            let q = terms.full_break?;
            let r = g.run.as_ref()?.displayed();
            let rows = q
                .rows
                .iter()
                .map(|row| r.row_index(*row))
                .collect::<Option<Vec<_>>>()?;
            (q.source, rows, q.cost)
        };
        let breaker = self.visible_print(&g.uid(source))?;
        let counter = |c| match c {
            Some(part) => Some(Some(CounterCost::from_terms(part)?)),
            None => Some(None),
        };
        let mut step = Step::new(
            self.seat.side,
            Command::Break {
                ice: Print {
                    id: ice.id?,
                    uid: None,
                },
                breaker,
                subroutines,
                break_counter: counter(cost.break_counter)?,
                counter_boost: counter(cost.counter_boost)?,
            },
        );
        step.credits = Some(cost.credits);
        step.clicks = Some(cost.clicks.try_into().ok()?);
        Some(step)
    }

    fn target(&self, i: usize, distinguish: bool) -> Option<Print> {
        let offer = &self.seat.offers[i];
        let uid = distinguish
            .then(|| {
                offer
                    .card
                    .as_deref()
                    .and_then(|uid| self.slot_of(uid))
                    .or_else(|| {
                        (offer.card_pick || offer.kind == "select")
                            .then(|| self.pick_slot(i))
                            .flatten()
                    })
            })
            .flatten();
        Some(Print { id: offer.id?, uid })
    }

    fn hidden_slot(&self, o: &Offer) -> Option<Target> {
        let uid = o.card.as_deref()?;
        for site in &self.seat.servers {
            for (zone, cards) in [("ice", &site.ice), ("root", &site.root)] {
                if let Some(i) = cards.iter().position(|p| p.uid == uid) {
                    return Some(Target::Slot {
                        server: site.id.clone(),
                        zone: zone.into(),
                        position: i + 1,
                    });
                }
            }
        }
        None
    }

    pub(in super::super) fn summary_card(&self, i: Option<usize>) -> Option<super::PrintId> {
        let o = i.and_then(|i| self.seat.offers.get(i));
        o.and_then(|o| o.id)
            .or_else(|| self.seat.focus.as_ref()?.id)
            .or_else(|| {
                let uid = self.game.trusted_game().uid(self.early_source(o?)?);
                self.visible_face(&uid)?.print
            })
            .or_else(|| self.seat.run.as_ref()?.ice.as_ref()?.id)
    }

    fn command(&self, i: usize, distinguish: bool) -> Option<Step> {
        use Command::*;
        let v = &self.seat;
        let o = v.offers.get(i)?;
        let g = self.game.trusted_game();
        let a = &self.actions()[i];
        if o.auto_break {
            return self.break_command(i, None);
        }
        let command = self.portable_command(i, distinguish)?;
        let mut step = Step::new(v.side, command);
        let terms = g.action_terms(a);
        match &step.command {
            Pay { .. } | Bid { .. } => step.credits = Some(o.amount?.try_into().ok()?),
            Install { .. }
            | Advance { .. }
            | Rez { .. }
            | Score { .. }
            | Expend { .. }
            | Play { .. }
            | Run { .. }
            | Ability { .. }
            | Choice { .. }
            | Trash { .. }
            | Steal { .. } => {
                // Corp click-then-pay actions commit only a click until
                // a target is selected. The activation does not spend credits.
                let deferred = v.side == Side::Corp
                    && o.direct_ability()
                        .is_some_and(|a| matches!(a.cost, cards::Cost::ClickThenPay(_)));
                if !deferred
                    && (terms.credits.is_some()
                        || o.credit_cost != 0
                        || matches!(step.command, Install { .. } | Steal { .. }))
                {
                    step.credits = Some(self.price(i, o, &step.command).try_into().ok()?);
                }
                // The portable format leaves a single ordinary action click
                // implicit. Partial breaks quote their clicks separately.
                step.clicks = terms.clicks.filter(|&n| n != 1);
                if matches!(a, Action::Run(_)) && step.credits == Some(0) {
                    step.credits = None;
                }
            }
            _ => {}
        }
        Some(step)
    }

    fn portable_command(&self, i: usize, distinguish: bool) -> Option<Command> {
        use Command::*;
        let v = &self.seat;
        let o = v.offers.get(i)?;
        let g = self.game.trusted_game();
        let a = &self.actions()[i];
        let face = |p: &Card| {
            Some(Print {
                id: p.id?,
                uid: if distinguish {
                    self.slot_of(&p.uid)
                } else {
                    None
                },
            })
        };
        let target = || self.target(i, distinguish);
        let visible = |uid| {
            let mut print = self.visible_print(&g.uid(uid))?;
            if !distinguish {
                print.uid = None;
            }
            Some(print)
        };
        let focus = || {
            v.focus
                .as_ref()
                .and_then(face)
                .or_else(|| visible(self.early_source(o)?))
        };
        let access = || face(v.accessing.as_ref().or(v.focus.as_ref())?);
        let purpose = self.purpose(a, o);
        let site = || {
            o.server
                .clone()
                .or_else(|| g.server_install(a).map(|(_, s, _)| s.to_owned()))
        };
        let tool = || visible(self.access_source(a)?);

        let command = if let Some(subject) = g.ordered_trigger_subject(a) {
            Ability {
                source: target()?,
                target: Some(self.visible_print(&g.uid(subject.uid))?),
                index: None,
                mode: None,
            }
        } else if let Action::Encounter(RunChoice::HostAccess { .. }) = a {
            Ability {
                source: target()?,
                target: Some(access()?),
                index: None,
                mode: None,
            }
        } else if o.access == Some("steal") {
            Steal { card: access()? }
        } else if o.access == Some("leave") {
            Leave { card: access()? }
        } else if o.access == Some("trash") {
            Trash {
                card: access()?,
                source: tool(),
            }
        } else if let Action::Runner(RunnerChoice::Subtype(t)) = a {
            Subtypes {
                source: focus(),
                types: vec![t.as_ref().to_owned()],
            }
        } else if let Some(mask) = o.ice_types {
            Subtypes {
                source: focus(),
                types: cards::ice::declared_types(mask)
                    .map(str::to_owned)
                    .collect(),
            }
        } else if let Action::Bid(_) = a {
            Bid {
                contest: if v.psi.is_some() { "psi" } else { "trace" }.into(),
                source: focus(),
            }
        } else if let Action::Funding(_) = a {
            let (kind, source) = match self.accounts().next()? {
                FundingSource::Pool => ("pool", None),
                FundingSource::Run => ("run", None),
                FundingSource::Card(uid) => {
                    // Zero explicitly skips this account. Preserve the copy
                    // even when its name alone would suffice for a spend.
                    let source = if o.amount == Some(0) {
                        self.visible_print(&g.uid(uid))?
                    } else {
                        visible(uid)?
                    };
                    ("card", Some(source))
                }
            };
            Pay {
                account: kind.into(),
                source,
                remaining: None,
            }
        } else if let Action::Runner(RunnerChoice::Run(server)) = a {
            Run {
                server: server.clone(),
            }
        } else if purpose == Some("run") && o.mode.is_some() {
            Run {
                server: o.mode.clone()?,
            }
        } else if matches!(a, Action::Install { .. })
            || purpose == Some("install") && (o.id.is_some() || site().is_some())
        {
            Install {
                card: target().or_else(focus)?,
                server: site(),
            }
        } else if let Some(index) = o.sub_index {
            let fire = purpose == Some("fireSub");
            let ice = if fire {
                v.focus
                    .as_ref()
                    .filter(|p| p.id.is_some_and(|id| id.card().kind == Kind::Ice))
            } else {
                None
            };
            let ice = ice.or_else(|| v.run.as_ref()?.ice.as_ref())?;
            Subroutine {
                ice: face(ice)?,
                index,
                effect: if fire { "fire" } else { "break" }.into(),
            }
        } else {
            match o.kind {
                "credit" => Credit {},
                "draw" => Draw {},
                "end-turn" => EndTurn {},
                "purge" => Purge {},
                "remove-tag" => RemoveTag {},
                "jack-out" => JackOut {},
                "continue" if combined_movement(g) && v.phase == "movement" => {
                    let r = v.run.as_ref()?;
                    let ice = self.approaching().map(|(position, c)| {
                        face(c).map(Target::Card).unwrap_or_else(|| Target::Slot {
                            server: r.server.clone(),
                            zone: "ice".into(),
                            position,
                        })
                    });
                    Approach {
                        server: r.server.clone(),
                        ice,
                    }
                }
                "continue" => Pass {},
                "trash-resource" => Trash {
                    card: target()?,
                    source: None,
                },
                "run" => Run {
                    server: o.server.clone()?,
                },
                "score" => Score { card: target()? },
                "advance" => Advance { card: target()? },
                "rez" => Rez { card: target()? },
                "play" => Play { card: target()? },
                "expend" => Expend { card: target()? },
                "ability" | "runner-ability" | "dynamic-ability" => Ability {
                    source: target()?,
                    target: None,
                    index: None,
                    mode: self.ability_mode(a, o).map(str::to_owned),
                },
                "choice" | "select" if o.card.is_some() || o.card_pick || o.id.is_some() => {
                    let t = target().map(Target::Card).or_else(|| self.hidden_slot(o))?;
                    let source = focus().filter(|p| {
                        // A local advancement points at its destination.
                        // Keep the source only for an ice instruction.
                        p.id.card().kind == Kind::Ice
                            || !matches!(
                                g.prompt.map(|q| q.effect),
                                Some(cards::Effect::Corp(cards::CorpEffect::Orders(
                                    cards::Orders::AdvanceLocal
                                )))
                            )
                    });
                    Select {
                        source,
                        purpose: purpose.map(str::to_owned),
                        targets: [t],
                    }
                }
                "choice" => self.choice(a, o, focus())?,
                _ => return None,
            }
        };
        Some(command)
    }
    fn choice(&self, a: &Action, o: &Offer, focus: Option<Print>) -> Option<Command> {
        let purpose = self.purpose(a, o);
        let v = &self.seat;

        let (kind, tag, answer) = self.answer(a, o, purpose);
        let source = if tag.as_deref() == Some("skip-faceup") {
            self.access_source(a)
                .and_then(|uid| self.visible_print(&self.game.trusted_game().uid(uid)))
        } else {
            focus
        };
        let amount = o
            .amount
            .filter(|_| answer.is_none())
            .and_then(|n| n.try_into().ok())
            .or_else(|| tag.as_deref()?.parse::<u16>().ok());
        let (server, mode) = if amount.is_some() {
            (None, None)
        } else if let Some(s) = &o.server {
            (Some(s.clone()), None)
        } else if kind == Some("access") && matches!(a, Action::Encounter(RunChoice::Central)) {
            (Some(v.run.as_ref()?.server.clone()), None)
        } else if tag
            .as_deref()
            .is_some_and(|s| s == "new" || crate::native::puzzles::valid_server(s))
        {
            (tag, None)
        } else {
            (None, tag)
        };
        Some(Command::Choice {
            source,
            purpose: kind.map(str::to_owned),
            answer,
            amount,
            server,
            mode,
        })
    }
}
