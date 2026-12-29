//! A pump, a private choice from the grip and an optional final break.
//! Never persist the Runner's list of unspent cards. Recheck the active
//! encounter and the live costs after every payment and reaction.
use super::super::{Input, Point, quota};
use super::Action;
use super::{Choice, INVALID, ManualMatch, Match, Plan, Result, Side::Runner};
use std::collections::HashSet;
use tokio_postgres::Transaction;
use trace7_live::manual::priority::PaidWindow;
use trace7_live::manual::{Game, GripFollow, GripPump, RowId, Source};

#[derive(Clone, PartialEq, Eq)]
pub(in super::super) struct Selection {
    pub(super) ice: Option<String>,
    pub(super) cards: Vec<String>,
    pub(super) subs: Vec<String>,
}

/// Physical targets for the lifetime of this request. The server never
/// reinterprets a numeric position after an intervening trigger.
struct Encounter {
    pump: Action,
    ice: Source,
    server: String,
    rows: Vec<RowId>,
}

impl Encounter {
    fn indices(&self, g: &Game, first: &GripPump) -> Option<Vec<usize>> {
        let run = g.run.as_ref()?;
        if !first.current(g)
            || g.paid_window() != Some(PaidWindow::EncounterIce)
            || self.server != run.server
            || run.ice != Some(self.ice.uid)
            || !g
                .piece(self.ice.uid)
                .is_some_and(|p| p.rezzed && Source::from(p) == self.ice)
        {
            return None;
        }
        self.rows
            .iter()
            .map(|&id| {
                let index = run.row_index(id)?;
                let row = run.subs.get(index)?;
                (!row.broken && !row.fired).then_some(index)
            })
            .collect()
    }
}

fn holds(g: &Game, cards: &[String]) -> bool {
    if cards.is_empty() || cards.len() > g.runner.hand.len() {
        return false;
    }
    let mut hand: HashSet<_> = g.runner.hand.iter().map(|p| g.handle(p)).collect();
    cards.iter().all(|c| hand.remove(c))
}

impl Selection {
    fn activation(&self, g: &Game, action: &Action) -> Result<Box<GripPump>> {
        let first = g.action_terms(action).grip_pump.ok_or(INVALID)?;
        if !first.current(g) || !holds(g, &self.cards) {
            return Err(INVALID.into());
        }
        Ok(first)
    }

    fn validate(
        &self,
        game: &ManualMatch,
        action: &Action,
    ) -> Result<(Box<GripPump>, Option<Encounter>)> {
        let g = game.trusted_game();
        let first = self.activation(g, action)?;
        if self.single() {
            return Ok((first, None));
        }
        let run = g.run.as_ref().ok_or(INVALID)?;
        let ice = g.piece(run.ice.ok_or(INVALID)?).ok_or(INVALID)?;
        let intent = Encounter {
            pump: action.clone(),
            ice: Source::from(ice),
            server: run.server.clone(),
            rows: game.break_rows(&self.subs).ok_or(INVALID)?,
        };
        let indices = intent.indices(g, &first).ok_or(INVALID)?;
        if !first.accepts(
            g,
            self.ice.as_deref().ok_or(INVALID)?,
            self.cards.len(),
            &indices,
        ) {
            return Err(INVALID.into());
        }
        Ok((first, Some(intent)))
    }

    fn single(&self) -> bool {
        self.cards.len() == 1 && self.subs.is_empty() && self.ice.is_none()
    }

    /// An off-turn response can pay for one activation only.
    pub(super) fn payment(self, game: &Game, action: &Action) -> Result<(Box<GripPump>, String)> {
        if !self.single() {
            return Err(INVALID.into());
        }
        Ok((
            self.activation(game, action)?,
            self.cards.into_iter().next().ok_or(INVALID)?,
        ))
    }

    fn follow(
        &self,
        game: &ManualMatch,
        first: &GripPump,
        intent: &Encounter,
        remaining: &[String],
    ) -> Option<Choice> {
        let g = game.trusted_game();
        if !remaining.is_empty() && !holds(g, remaining) {
            return None;
        }
        let indices = intent.indices(g, first)?;
        game.menu(Runner)
            .iter()
            .enumerate()
            .find_map(|(index, action)| {
                // The combo's count and price change as the pump resolves.
                // Only the original ability can spend another chosen card.
                if !remaining.is_empty() && *action != intent.pump {
                    return None;
                }
                match first.follow(g, action, remaining.len(), &indices)? {
                    GripFollow::Activate => Some(index.into()),
                    GripFollow::PickRows => Some(Choice {
                        index,
                        plan: Plan::Break {
                            ice: self.ice.clone()?,
                            subs: self.subs.clone(),
                        },
                    }),
                }
            })
    }

    pub(super) fn check(&self, game: &ManualMatch, index: usize) -> Result<()> {
        self.validate(game, game.menu(Runner).get(index).ok_or(INVALID)?)?;
        Ok(())
    }

    pub(super) async fn play(
        self,
        m: &mut Match,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        index: usize,
    ) -> Result<Point> {
        let mut sequence = Sequence::new(game, self, index)?;
        let reserve =
            2 * sequence.selection.cards.len() - usize::from(sequence.encounter.is_none());
        quota::recording(m.revision, u8::try_from(reserve).map_err(|_| INVALID)?)?;
        let mut point = m
            .advance_one(tx, game, previous, Runner, Input::Move(index.into()))
            .await?;
        while let Some(choice) = sequence.next(game) {
            point = m
                .advance_one(tx, game, &point, Runner, Input::Move(choice))
                .await?;
        }
        Ok(point)
    }
}

/// A selected pump alternates payment with the next activation or break.
/// The editor, demonstration and live timeline stop at the same interruption.
pub(super) struct Sequence {
    selection: Selection,
    first: Box<GripPump>,
    encounter: Option<Encounter>,
    paid: usize,
    awaiting_payment: bool,
}

impl Sequence {
    pub(super) fn new(game: &ManualMatch, selection: Selection, index: usize) -> Result<Self> {
        let action = game.menu(Runner).get(index).ok_or(INVALID)?;
        let (first, encounter) = selection.validate(game, action)?;
        Ok(Self {
            selection,
            first,
            encounter,
            paid: 0,
            awaiting_payment: true,
        })
    }

    pub(super) fn next(&mut self, game: &ManualMatch) -> Option<Choice> {
        if self.awaiting_payment {
            let card = self.selection.cards.get(self.paid)?;
            let pick = payment_index(game, &self.first, card)?;
            self.paid += 1;
            self.awaiting_payment = false;
            return Some(pick.into());
        }
        let intent = self.encounter.as_ref()?;
        self.awaiting_payment = true;
        self.selection.follow(
            game,
            &self.first,
            intent,
            &self.selection.cards[self.paid..],
        )
    }
}

pub(super) fn payment_index(game: &ManualMatch, first: &GripPump, card: &str) -> Option<usize> {
    let g = game.trusted_game();
    game.menu(Runner)
        .iter()
        .position(|action| first.payment(g, action, card))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use trace7_live::manual::view;

    // Keep the visit, server, installation, printed rows and menu intact.
    // Only the active encounter has changed in the saved run.
    fn repeat_encounter(g: &Game) -> Game {
        let mut repeated = g.clone();
        let run = repeated.run.as_mut().unwrap();
        let mut saved = serde_json::to_value(&*run).unwrap();
        saved["encounter_index"] = json!(run.encounters + 1);
        saved["encounters"] = json!(run.encounters + 1);
        *run = serde_json::from_value(saved).unwrap();
        repeated
    }

    #[test]
    fn grip_pump_revalidates_rows_and_selects_the_exact_copy_before_spending_a_counter() {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"grip","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble","sure_gamble"]},
            "rig":[{"id":"audrey_v2","counters":{"virus":1}}],
            "servers":[{"id":"remote1","root":["nico_campaign"],"ice":[{"id":"enigma","rezzed":true}]}]
        })).unwrap();
        for _ in 0..16 {
            let g = game.trusted_game();
            if g.paid_window() == Some(PaidWindow::EncounterIce) && g.side == Runner {
                break;
            }
            let side = g.side;
            let menu = game.menu(side);
            let i = menu
                .iter()
                .position(|a| *a == Action::Run("remote1".into()))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(side, game.revision(), i).unwrap();
        }
        let g = game.trusted_game();
        let (i, row) = game
            .menu(Runner)
            .iter()
            .enumerate()
            .map(|(i, a)| (i, view::action(g, a)))
            .find(|(_, row)| row["gripBreak"].is_object())
            .unwrap();
        let action = &game.menu(Runner)[i];
        let uid = g.runner.hand[1].uid;
        let card = g.uid(uid);
        let run = g.run.as_ref().unwrap();
        let rows: Vec<_> = (0..2)
            .map(|index| g.row_handle(run.row_id(index).unwrap()))
            .collect();
        let mut pick = Selection {
            cards: vec![card.clone()],
            ice: row["gripBreak"]["ice"].as_str().map(str::to_owned),
            subs: vec![rows[1].clone(), rows[0].clone()],
        };
        assert!(pick.validate(&game, action).is_err());
        pick.subs = vec![rows[0].clone(); 2];
        assert!(pick.validate(&game, action).is_err());
        pick.subs = vec!["stale".into()];
        assert!(pick.validate(&game, action).is_err());
        pick.subs = rows;
        pick.cards.push(card.clone());
        assert!(pick.validate(&game, action).is_err());
        pick.cards.pop();
        let (first, intent) = pick.validate(&game, action).unwrap();
        let intent = intent.unwrap();
        // A heap reinstall can reuse the handle on the same turn. The
        // private shortcut must expire even if the same offer comes back.
        let reinstall = |g: &Game| {
            let mut later = g.clone();
            let mut saved = serde_json::to_value(&later.rig[0]).unwrap();
            saved["incarnation"] = json!(1);
            later.rig[0] = serde_json::from_value(saved).unwrap();
            later
        };
        let later = reinstall(g);
        assert_eq!(intent.indices(&later, &first), None);
        let fresh = later.action_terms(action).grip_pump.unwrap();
        assert!(fresh.current(&later));
        assert_eq!(json!(first), json!(fresh));
        // Same turn, server, cards and row IDs, but a new visit. A game
        // running without the journal must also drop the old shortcut.
        let mut later = g.clone();
        let run = later.run.as_mut().unwrap();
        let mut saved = serde_json::to_value(&*run).unwrap();
        saved["owner"]["visit"] = json!(2);
        *run = serde_json::from_value(saved).unwrap();
        assert_eq!(intent.indices(&later, &first), None);
        assert_eq!(intent.indices(&repeat_encounter(g), &first), None);
        // Inserting another row can move the original targets. A replacement
        // at the same position may look identical but cannot inherit a pick.
        let mut changed = g.clone();
        let replaced = changed.run.as_mut().unwrap();
        replaced.subs.insert(0, Default::default());
        assert_eq!(intent.indices(&changed, &first), Some(vec![1, 2]));
        changed.run.as_mut().unwrap().subs.remove(1);
        assert_eq!(intent.indices(&changed, &first), None);
        game.apply(Runner, game.revision(), i).unwrap();
        let picker = game.acting_view(Runner).unwrap();
        assert_eq!(picker["focus"]["uid"], row["card"]);
        let second = picker["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| a["card"] == card && a["pickPurpose"] == "trash")
            .unwrap();
        assert_eq!(payment_index(&game, &first, &card), Some(second));
        let pending = game.trusted_game();
        let action = &game.menu(Runner)[second];
        assert!(!first.payment(&repeat_encounter(pending), action, &card));
        assert!(!first.payment(&reinstall(pending), action, &card));
        let mut changed = pending.clone();
        changed.rig[0].handle += 1;
        assert!(!first.payment(&changed, action, &card));
        game.apply(Runner, game.revision(), second).unwrap();
        assert_eq!(game.trusted_game().runner.discard[0].uid, uid);
        assert_eq!(game.trusted_game().rig[0].virus, 1);
        let choice = pick.follow(&game, &first, &intent, &[]).unwrap();
        choice.apply(&mut game, Runner).unwrap();
        let g = game.trusted_game();
        assert_eq!(g.rig[0].virus, 0);
        assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
    }
}

#[cfg(test)]
mod cases;
