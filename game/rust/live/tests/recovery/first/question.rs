//! Bind the existing prompt directly to its native effect. No rules run
//! here for actions whose costs or answers predate the checkpoint.
use super::*;
impl Question<'_> {
    pub(super) fn select(&self, g: &mut Game, selection: Selection) {
        self.ask(g, Effect::Corp(CorpEffect::SelectCards(selection)));
    }
    pub(super) fn ask(&self, g: &mut Game, effect: Effect) {
        let owner = g.piece(self.source).unwrap().id.card().side;
        g.ask(self.actor, owner, self.source, effect).unwrap();
    }
    pub(super) fn order(&self, g: &mut Game, action: Orders) {
        g.ask(
            Corp,
            Corp,
            self.source,
            Effect::Corp(CorpEffect::Orders(action)),
        )
        .unwrap()
    }

    pub(super) fn open(&self, g: &mut Game) {
        let Self {
            source,
            spec,
            instruction,
            archive,
            ..
        } = *self;
        let selection = &archive.runtime.resolution.selection;
        let print = g.piece(source).unwrap().id;
        match instruction {
            "charge" => runner(
                g,
                Pending::ChargeInstalled {
                    source,
                    target: g.piece(self.pick("q")).unwrap().installation_id(),
                },
            ),
            "stack-copy" => {
                let search = match selection.get("t") {
                    Some(t) => {
                        StackChoice::RevealCopy(g.piece(physical_copy(archive, t)).unwrap().id)
                    }
                    None => StackChoice::InstallCopy(print),
                };
                runner(
                    g,
                    Pending::Stack {
                        source,
                        search,
                        offer: spec["offer"] == true,
                    },
                );
            }
            "bottom" => {
                let ids = selection
                    .get("drawn")
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| physical_copy(archive, p))
                    .collect::<Vec<_>>();
                let first = g.piece(ids[0]).unwrap().handle;
                for (i, id) in ids.iter().enumerate() {
                    assert_eq!(g.piece(*id).unwrap().handle, first + i as u64)
                }
                self.ask(
                    g,
                    Effect::RunnerPile(RunnerPile::BottomDrawn {
                        first,
                        count: ids.len().try_into().unwrap(),
                    }),
                );
            }
            "wager" => self.ask(
                g,
                Effect::Wager(Some(
                    selection
                        .get("amount")
                        .unwrap()
                        .as_i64()
                        .unwrap()
                        .try_into()
                        .unwrap(),
                )),
            ),
            "bonus" => runner(g, Pending::Reward { source }),
            "transfer" => self.select(
                g,
                Selection::Transfer {
                    from: Some(self.pick("from")),
                    to: Some(self.pick("t")),
                },
            ),
            "move" => g
                .ask(
                    Corp,
                    Corp,
                    source,
                    Effect::Corp(CorpEffect::Orders(Orders::MoveUpgrade)),
                )
                .unwrap(),
            "host" => runner(
                g,
                Pending::MoveHost {
                    source,
                    program: self.pick("q"),
                    optional: false,
                    price: None,
                },
            ),
            "trash-limit" => self.select(
                g,
                Selection::TrashRunnerUpTo(
                    selection
                        .get("cost")
                        .unwrap()
                        .as_i64()
                        .unwrap()
                        .try_into()
                        .unwrap(),
                ),
            ),
            "power" => g
                .ask(
                    Corp,
                    Corp,
                    self.pick("t"),
                    Effect::Corp(CorpEffect::Orders(Orders::PlaceCounters(
                        trace7_rules::cards::orders::Counter::Power,
                        2,
                    ))),
                )
                .unwrap(),
            "swap-ice" => self.order(g, Orders::SwapIce(Some(1))),
            "hand" => self.select(g, Selection::TrashFromHq),
            "remote" => self.ask(
                g,
                Effect::KeepRemotes(spec["limit"].as_u64().unwrap().try_into().unwrap()),
            ),
            "enforce" => self.order(
                g,
                Orders::Recover(
                    selection
                        .get("agendaPoints")
                        .unwrap()
                        .as_i64()
                        .unwrap()
                        .try_into()
                        .unwrap(),
                ),
            ),
            "deva" => runner(
                g,
                Pending::MoveProgram {
                    source,
                    filter: trace7_rules::cards::selection::Program::Deva,
                    swap_cost: Some(2),
                },
            ),
            "recycle" => self.ask(
                g,
                Effect::RunnerPile(RunnerPile::RecycleTrash(
                    selection
                        .get("remaining")
                        .unwrap()
                        .as_i64()
                        .unwrap()
                        .try_into()
                        .unwrap(),
                )),
            ),
            "recycle-rd" => self.ask(g, Effect::Corp(CorpEffect::Recycle(3))),
            "protect" => {
                let amount = selection.get("cost").unwrap().as_i64().unwrap();
                let target = self.pick("protectedCard");
                let q = serde_json::from_value(json!({"Protection":{
                    "step":{"Fund":target},
                    "cost":{"Hardware":amount},
                    "source":source,
                    "batch":{"actor":Corp,"targets":[target],"skipped":[]},
                    "resume":[Phase::Response,g.active]
                }}))
                .unwrap();
                runner(g, q);
            }
            "virus" => {
                let count = selection.get("n").unwrap().as_i64().unwrap();
                let q = serde_json::from_value(json!({"SpendVirus":{
                    "source":source,"count":count,"then":"Done"
                }}))
                .unwrap();
                runner(g, q);
            }
            "placed" => g
                .ask(
                    Corp,
                    Corp,
                    self.pick("q"),
                    Effect::Corp(CorpEffect::Orders(Orders::ChooseAdvancement(2))),
                )
                .unwrap(),
            "reward" => runner(g, Pending::Reward { source }),
            "buy" => {
                let index = g
                    .runner
                    .resolving
                    .iter()
                    .position(|p| p.uid == source)
                    .unwrap();
                let incoming = g.runner.resolving.remove(index);
                let (rate, draw) = definition(print)
                    .unwrap()
                    .modifiers
                    .iter()
                    .find_map(|m| match m {
                        trace7_rules::cards::Modifier::BuyPower {
                            per_credit,
                            prefer_draw,
                        } => Some((*per_credit, *prefer_draw)),
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(selection.get("discount").unwrap().as_i64(), Some(0));
                let price = trace7_rules::runner::PowerPrice {
                    adjustment: 0,
                    minimum: 0,
                    maximum: g.runner.credits,
                    rate,
                    draw,
                };
                runner(g, Pending::VariableInstall { incoming, price })
            }
            "derez" => runner(
                g,
                Pending::DerezPower {
                    source,
                    grantor: source,
                    target: self.pick("t"),
                    index: 0,
                },
            ),
            "aside" => {
                let held = selection
                    .get("held")
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| physical_copy(archive, p))
                    .collect::<Vec<_>>();
                let mut state = json!(g.runner_state);
                state["free_install"] = json!(true);
                state["held_install"] = json!(held);
                g.runner_state = serde_json::from_value(state).unwrap();
                let kind =
                    serde_json::from_value(json!(selection.get("type").unwrap().as_str().unwrap()))
                        .unwrap();
                runner(g, Pending::ChooseSetAside { source, kind })
            }
            "wake" => self.select(g, Selection::WakeIce(7)),
            "reduce" => {
                // Disrupter has its own cost branch. Only Flip Switch asks
                // for a copy from the group bound to this trace.
                let mut effects =
                    trace7_rules::cards::effects(print, trace7_rules::Event::BeforeTrace);
                self.ask(g, effects.next().unwrap());
                assert!(effects.next().is_none());
            }
            "expose" => {
                g.expose(self.pick("t")).unwrap();
                g.apply(trace7_rules::Action::Continue).unwrap()
            }
            "install-order" => self.order(
                g,
                Orders::InstallFrom(trace7_rules::cards::Origin::HandOrArchives),
            ),
            "offer-rez" => self.order(g, Orders::OfferRez),
            "faceup" => self.select(g, Selection::OfferFaceup),
            _ => self.run(g),
        }
    }
}
