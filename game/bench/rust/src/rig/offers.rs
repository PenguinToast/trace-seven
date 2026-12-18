//! Runner installs that suspend priority or the end of the discard phase.
//! The origin survives a host choice and the entire program review.
use super::{Action, CardId, Game, Kind, Phase, RUNNER, Side, card};

#[derive(Clone, Copy, Debug)]
struct Live {
    slot: usize,
    instance: u32,
}

impl Live {
    fn at(g: &Game, slot: usize) -> Self {
        Self {
            slot,
            instance: g.rig.pieces[slot].instance,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Grip,
    ArissanaPlaced,
    Discarded(usize),
    TrashProgram(Live),
    Heap(Option<usize>),
    Stack(Option<usize>),
    Topan,
    Connection,
    Pantograph,
    Jeitinho,
    Masterwork(Live),
    Barry,
    Artist(Live),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Offer {
    pub(super) source: CardId,
    pub(super) resume: Phase,
    zone: Source,
}

pub(crate) fn jeitinho(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    let source = *g.discard[RUNNER].get(slot).ok_or("Missing Jeitinho")?;
    if card(source).id != "jeitinho" || g.clicks[RUNNER] == 0 || !super::can_install(g, source) {
        return Err("Illegal Jeitinho install");
    }
    if g.rig.offer.is_some() || g.rig.pending.is_some() || g.rig.nested.active() {
        return Err("Unsupported nested Jeitinho installation");
    }
    g.clicks[RUNNER] -= 1;
    super::remove_heap(g, slot);
    g.rig.offer = Some(Offer {
        source,
        resume: Phase::EncounterIce,
        zone: Source::Jeitinho,
    });
    super::begin_install(g, source, None, 0)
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

/// Bind the physical install before its own triggers can install a child.
/// Removing earlier programs rebases temporary_program in remove_source.
/// If the original leaves play, a later install must not inherit its mark.
pub(super) fn placed(g: &mut Game, id: CardId) {
    if let Some(offer) = &mut g.rig.offer
        && matches!(offer.zone, Source::Grip)
    {
        offer.zone = Source::ArissanaPlaced;
        if !super::programs::matches(id, "trojan") {
            g.rig.temporary_program = Some(g.rig.pieces.len() - 1);
        }
    }
}

pub(crate) fn discarded(g: &mut Game, start: usize) {
    let source = g.identities[RUNNER];
    if card(source).id == "magdalene_keino_chemutai_cryptarchitect" {
        crate::reactions::immediate(g, "discard", source);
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

pub(super) fn artist_equipment(g: &Game, id: CardId) -> bool {
    matches!(card(id).kind, Kind::Hardware | Kind::Program)
        && (card(id).id != "time_bomb" || g.rig.successful_centrals != 0)
        && super::can_install_discount(g, id, 1)
}

fn equipment(g: &Game, id: CardId) -> bool {
    matches!(
        card(id).kind,
        Kind::Resource | Kind::Program | Kind::Hardware
    ) && (card(id).id != "time_bomb" || g.rig.successful_centrals != 0)
        && super::can_install_discount(g, id, 2)
}

pub(crate) fn can_topan(g: &Game) -> bool {
    g.hand(Side::Runner).iter().any(|&id| equipment(g, id))
}

pub(crate) fn topan(g: &mut Game) {
    Offer {
        source: g.identities[RUNNER],
        resume: Phase::Response,
        zone: Source::Topan,
    }
    .begin(g);
}

pub(super) fn via_topan(g: &Game) -> bool {
    g.rig.offer.is_some_and(|o| matches!(o.zone, Source::Topan))
}

pub(super) fn artist(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    if !g.deal.runner.hand.iter().any(|&id| artist_equipment(g, id)) {
        return Err("No equipment for The Artist");
    }
    Offer {
        source: g.rig.pieces[slot].id,
        resume: Phase::Response,
        zone: Source::Artist(Live::at(g, slot)),
    }
    .begin(g);
    Ok(())
}

pub(super) fn masterwork(g: &mut Game, slot: usize) {
    Offer {
        source: g.rig.pieces[slot].id,
        resume: Phase::Initiation,
        zone: Source::Masterwork(Live::at(g, slot)),
    }
    .begin(g);
}

pub(crate) const BARRY: &str = "barry_baz_wong_tri_maf_veteran";

/// The shared rez frame has already captured both players' listeners.
/// Check the current grip and credits only once Barry's turn arrives.
pub(crate) fn barry_reaction(g: &mut Game, _: Action) -> Result<(), &'static str> {
    if g.rig.offer.is_some() || g.rig.pending.is_some() || g.rig.nested.active() {
        return Err("Unsupported overlapping Barry installs");
    }
    Offer {
        source: g.identities[RUNNER],
        resume: g.phase,
        zone: Source::Barry,
    }
    .begin(g);
    if g.rig.offer.is_some() {
        g.side = Side::Runner;
    }
    Ok(())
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
        zone: Source::TrashProgram(Live::at(g, slot)),
    };
    if g.rig.trashed_program == Some(g.serial) {
        offer.pay_hardware(g, slot);
    } else {
        offer.begin(g);
    }
}

pub(super) fn search(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    let offer = Offer {
        source: g.rig.pieces[slot].id,
        resume: g.phase,
        zone: Source::Stack(super::trash_for_prompt(g, slot)),
    };
    // Retain Shuffle only even without a legal target. Automatically skipping
    // the prompt would disclose the contents of the stack to the Corp.
    g.rig.offer = Some(offer);
    g.phase = Phase::RigChoice;
    Ok(())
}

impl Offer {
    pub(super) fn heap_source(&mut self) -> Option<&mut Option<usize>> {
        match &mut self.zone {
            Source::Heap(slot) | Source::Stack(slot) => Some(slot),
            _ => None,
        }
    }

    pub(super) fn focus_source(self, g: &Game) -> Option<crate::tensor::focus::Source> {
        use crate::tensor::focus::Source as Focus;
        match self.zone {
            Source::Heap(slot) | Source::Stack(slot) => slot.map(Focus::Heap),
            Source::TrashProgram(live) | Source::Artist(live) | Source::Masterwork(live) => g
                .rig
                .pieces
                .iter()
                .position(|p| p.instance == live.instance)
                .map(Focus::Rig),
            _ => None,
        }
    }

    pub(super) fn connection(self) -> bool {
        matches!(self.zone, Source::Connection)
    }

    pub(super) fn focus(self, g: &Game) -> serde_json::Value {
        match self.zone {
            // A live source still shows the counters on this installation.
            // Simulchip transitions to Heap after paying its trash cost.
            Source::TrashProgram(live) | Source::Artist(live) | Source::Masterwork(live) => {
                super::credits::installed_focus(g, live.slot)
            }
            _ => serde_json::json!({"id":card(self.source).id}),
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
        let heap = super::trash_for_prompt(g, slot);
        Self {
            zone: Source::Heap(heap),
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
        let masterwork = matches!(self.zone, Source::Masterwork(_));
        let barry = matches!(self.zone, Source::Barry);
        let grip = matches!(
            self.zone,
            Source::Grip
                | Source::Topan
                | Source::Connection
                | Source::Pantograph
                | Source::Masterwork(_)
                | Source::Barry
                | Source::Artist(_)
        );
        let stack = matches!(self.zone, Source::Stack(_));
        let (start, discount) = match self.zone {
            Source::Discarded(i) => (i, 0),
            Source::Heap(_) => (0, 3),
            Source::Connection | Source::Topan => (0, 2),
            Source::Masterwork(_) => (0, -1),
            Source::Artist(_) => (0, 1),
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
            let eligible = if matches!(self.zone, Source::Artist(_)) {
                artist_equipment(g, id)
            } else if matches!(self.zone, Source::Topan) {
                equipment(g, id)
            } else if masterwork {
                card(id).kind == Kind::Hardware
            } else if barry {
                matches!(card(id).kind, Kind::Resource | Kind::Hardware)
                    && (card(id).id != "time_bomb"
                        || (g.active == Side::Runner && g.rig.successful_centrals != 0))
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
            super::private_install(out);
        } else if connection
            || pantograph
            || masterwork
            || barry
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
        if let Source::TrashProgram(Live { slot, .. }) = self.zone {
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
                Source::Connection | Source::Pantograph | Source::Masterwork(_) | Source::Barry
            ) {
                return self.complete(g);
            }
            if matches!(self.zone, Source::Stack(_)) {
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
            Source::Heap(_) => 3,
            Source::Connection | Source::Topan => 2,
            Source::Masterwork(_) => -1,
            Source::Artist(_) => 1,
            _ => 0,
        };
        super::begin_install(g, id, None, discount)
    }

    pub(super) fn complete(self, g: &mut Game) -> Result<(), &'static str> {
        if g.phase == Phase::Trigger || g.phase == Phase::Effect {
            return Err("Unsupported additional trigger after interrupted install");
        }
        if matches!(self.zone, Source::ArissanaPlaced) && g.rig.temporary_program.is_some() {
            g.run
                .as_mut()
                .ok_or("Missing temporary install run")?
                .deferred
                .push(super::run_end::Deferred::Temporary(g.identities[RUNNER]));
        }
        g.rig.offer = None;
        if matches!(self.zone, Source::Jeitinho) && g.winner.is_none() {
            return crate::reactions::resume(g);
        }
        if matches!(self.zone, Source::Connection) && g.winner.is_none() {
            return super::tags::complete(g);
        }
        if matches!(self.zone, Source::Pantograph) && g.winner.is_none() {
            return crate::corp::agendas::resume_steal(g);
        }
        if g.winner.is_none() {
            g.phase = self.resume;
            if let Source::Barry = self.zone {
                // Restoring the interrupted phase unwinds the rez frame.
                // It alone may finish the parent, even after a decline.
                return crate::reactions::restore_interrupt(g, "rez");
            }
        }
        Ok(())
    }
}
