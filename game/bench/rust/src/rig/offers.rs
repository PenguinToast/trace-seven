//! Runner installs that suspend priority or the end of the discard phase.
//! The origin survives a host choice and the entire program review.
use super::{Action, CardId, Game, Kind, Phase, RUNNER, Side, card};

#[derive(Clone, Copy, Debug)]
enum Source {
    Grip,
    Discarded(usize),
    TrashProgram(usize),
    Heap,
    Stack,
    Connection,
    Pantograph,
    Masterwork,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Offer {
    pub(super) source: CardId,
    pub(super) resume: Phase,
    zone: Source,
}

pub(crate) fn activate_identity(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut legal = Vec::new();
    super::arissana(g, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid Arissana activation");
    }
    g.rig.arissana_used = Some(g.serial);
    g.passed = false;
    let offer = Offer {
        source: g.identities[RUNNER],
        resume: g.phase,
        zone: Source::Grip,
    };
    offer.begin(g);
    Ok(())
}

pub(crate) fn discarded(g: &mut Game, start: usize) {
    let source = g.identities[RUNNER];
    if card(source).id == "magdalene_keino_chemutai_cryptarchitect" {
        Offer {
            source,
            resume: Phase::End,
            zone: Source::Discarded(start),
        }
        .begin(g);
    }
}

pub(super) fn connection(g: &mut Game) {
    g.side = Side::Runner;
    g.phase = Phase::RigChoice;
    g.rig.offer = Some(Offer {
        source: g.identities[RUNNER],
        resume: Phase::Response,
        zone: Source::Connection,
    });
}

pub(super) fn masterwork(g: &mut Game, source: CardId) {
    Offer {
        source,
        resume: Phase::Initiation,
        zone: Source::Masterwork,
    }
    .begin(g);
}

pub(crate) fn pantograph(g: &mut Game, source: CardId) -> bool {
    g.credits[RUNNER] += 1;
    let offer = Offer {
        source,
        resume: Phase::Access,
        zone: Source::Pantograph,
    };
    let mut menu = Vec::new();
    offer.options(g, &mut menu);
    if menu.iter().any(|a| a.kind == "select") {
        g.rig.offer = Some(offer);
        return true;
    }
    false
}

pub(super) fn simulchip(g: &mut Game, slot: usize) {
    let offer = Offer {
        source: g.rig.pieces[slot].id,
        resume: g.phase,
        zone: Source::TrashProgram(slot),
    };
    if g.rig.trashed_program == Some(g.serial) {
        offer.pay_hardware(g, slot);
    } else {
        offer.begin(g);
    }
}

pub(super) fn search(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if g.run.as_ref().is_some_and(|r| r.credits > 0) {
        return Err("Unsupported run funding for Self-modifying Code");
    }
    let offer = Offer {
        source: g.rig.pieces[slot].id,
        resume: g.phase,
        zone: Source::Stack,
    };
    g.credits[RUNNER] -= 2;
    super::trash_source(g, slot);
    // Retain Shuffle only even without a legal target. Automatically skipping
    // the prompt would disclose the contents of the stack to the Corp.
    g.rig.offer = Some(offer);
    g.phase = Phase::RigChoice;
    Ok(())
}

impl Offer {
    pub(super) fn focus(self, g: &Game) -> serde_json::Value {
        if let Source::TrashProgram(slot) = self.zone {
            // Before paying, this is the specific installed Simulchip,
            // including any advancement counters. Once trashed it is a print.
            super::credits::installed_focus(g, slot)
        } else {
            serde_json::json!({"id":card(self.source).id})
        }
    }
    fn begin(self, g: &mut Game) {
        let mut menu = Vec::new();
        self.options(g, &mut menu);
        // The engine skips an optional selection if there is no target.
        if menu.first().is_some_and(|a| a.kind == "select") {
            g.rig.offer = Some(self);
            g.phase = Phase::RigChoice;
        } else {
            g.rig.offer = None;
            g.phase = self.resume;
        }
    }

    fn pay_hardware(self, g: &mut Game, slot: usize) {
        super::trash_source(g, slot);
        Self {
            zone: Source::Heap,
            ..self
        }
        .begin(g);
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        if matches!(self.zone, Source::TrashProgram(_)) {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if card(p.id).kind == Kind::Program {
                    out.push(Action {
                        kind: "select",
                        id: Some(p.id),
                        rig: Some(i),
                        purpose: Some("trash"),
                        ..Action::default()
                    });
                }
            }
            return;
        }
        let connection = matches!(self.zone, Source::Connection);
        let pantograph = matches!(self.zone, Source::Pantograph);
        let masterwork = matches!(self.zone, Source::Masterwork);
        let grip = matches!(
            self.zone,
            Source::Grip | Source::Connection | Source::Pantograph | Source::Masterwork
        );
        let stack = matches!(self.zone, Source::Stack);
        let (start, discount) = match self.zone {
            Source::Discarded(i) => (i, 0),
            Source::Heap => (0, 3),
            Source::Connection => (0, 2),
            Source::Masterwork => (0, -1),
            _ => (0, 0),
        };
        let cards = if grip {
            g.hand(Side::Runner)
        } else if stack {
            &g.deal.runner.deck
        } else {
            &g.discard[RUNNER]
        };
        for (i, &id) in cards.iter().enumerate().skip(start) {
            let eligible = if masterwork {
                card(id).kind == Kind::Hardware
            } else if pantograph {
                matches!(
                    card(id).kind,
                    Kind::Program | Kind::Hardware | Kind::Resource
                ) && (card(id).id != "time_bomb"
                    || (g.active == Side::Runner && g.rig.successful_centrals != 0))
            } else if connection {
                super::programs::matches(id, "connection")
            } else {
                card(id).kind == Kind::Program
                    || (matches!(self.zone, Source::Discarded(_))
                        && card(id).kind == Kind::Hardware)
            };
            let pool = super::credits::money(g, super::credits::Purpose::Install(id));
            if eligible && super::can_pay_install(g, id, pool + discount) {
                let fee = (super::price(g, id) - discount).max(0);
                let review = card(id).id == "principia"
                    && g.rig.memory() + card(id).memory.unwrap_or(0) > g.rig.max_memory();
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    hand: grip.then_some(i),
                    heap: (!grip && !stack).then_some(i),
                    stack_slot: stack.then_some(i),
                    credit_cost: (!review).then_some(fee),
                    purpose: Some("install"),
                    ..Action::default()
                });
            }
        }
        if stack {
            // Only the private permutation reference retains the stack slot.
            out.sort_by_key(|a| a.id);
        }
        if stack
            || connection
            || pantograph
            || masterwork
            || matches!(self.zone, Source::Discarded(_))
        {
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                purpose: Some("install"),
                ..Action::default()
            });
        }
    }

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut menu = Vec::new();
        self.options(g, &mut menu);
        if g.side != Side::Runner || !menu.contains(&a) {
            return Err("Invalid Runner installation choice");
        }
        if let Source::TrashProgram(slot) = self.zone {
            let i = a.rig.unwrap();
            // Trashing Muse also removes its hosted program. Track the
            // chosen hardware across both removals, even with duplicates.
            let child = g.rig.nested.child(i);
            let removed = usize::from(i < slot) + usize::from(child.is_some_and(|j| j < slot));
            super::trash_source(g, i);
            let hardware = slot.checked_sub(removed).ok_or("Missing Simulchip")?;
            if g.rig.pieces.get(hardware).map(|p| p.id) != Some(self.source) {
                return Err("Missing Simulchip after program trash");
            }
            self.pay_hardware(g, hardware);
            return Ok(());
        }
        if a.mode == Some("decline") {
            if matches!(
                self.zone,
                Source::Connection | Source::Pantograph | Source::Masterwork
            ) {
                return self.complete(g);
            }
            if matches!(self.zone, Source::Stack) {
                crate::effects::shuffle_stack(g);
            }
            g.phase = self.resume;
            g.rig.offer = None;
            return Ok(());
        }
        let id = if let Some(i) = a.hand {
            g.deal.runner.hand.remove(i)
        } else if let Some(i) = a.stack_slot {
            let id = g.deal.runner.deck.remove(i);
            crate::effects::shuffle_stack(g);
            id
        } else {
            super::remove_heap(g, a.heap.unwrap())
        };
        let discount = match self.zone {
            Source::Heap => 3,
            Source::Connection => 2,
            Source::Masterwork => -1,
            _ => 0,
        };
        super::begin_install(g, id, None, discount)
    }

    pub(super) fn complete(self, g: &mut Game) -> Result<(), &'static str> {
        if g.phase == Phase::Trigger || g.phase == Phase::Effect {
            return Err("Unsupported additional trigger after interrupted install");
        }
        if matches!(self.zone, Source::Grip) {
            let i = g.rig.pieces.len() - 1;
            if !super::programs::matches(g.rig.pieces[i].id, "trojan") {
                g.rig.temporary_program = Some(i);
            }
        }
        g.rig.offer = None;
        if matches!(self.zone, Source::Connection) && g.winner.is_none() {
            return super::tags::complete(g);
        }
        if matches!(self.zone, Source::Pantograph) && g.winner.is_none() {
            return crate::corp::agendas::resume_steal(g);
        }
        if g.winner.is_none() {
            g.phase = self.resume;
            if matches!(self.zone, Source::Masterwork) && g.rig.starting_run {
                return super::resume_triggers(g);
            }
        }
        Ok(())
    }
}
