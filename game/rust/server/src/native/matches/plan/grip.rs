//! A pump, a private choice from the grip and an optional final break.
//! Never persist the Runner's list of unspent cards. Recheck the active
//! encounter and the live costs after every payment and reaction.
use super::super::{Input, Point, quota};
use super::{Choice, INVALID, ManualMatch, Match, Plan, Result, Side::Runner};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;
use tokio_postgres::Transaction;
use trace7_live::manual::{Game, Occurrence, PrintId, view};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct Selection {
    ice: Option<String>,
    cards: Vec<String>,
    subs: Vec<usize>,
}

#[derive(PartialEq)]
struct Encounter {
    source: u32,
    print: PrintId,
    server: String,
    ice: u32,
    rows: Vec<(bool, Option<PrintId>)>,
}

impl Encounter {
    fn current(g: &Game, first: &Value, plan: &Selection) -> Option<Self> {
        let run = g.run.as_ref()?;
        let ice = run.ice?;
        let card = first["card"].as_str()?;
        let source = g.rig.iter().find(|p| g.handle(p) == card && p.faceup)?;
        if g.window() != Some("encounter-ice")
            || plan.ice.as_ref()? != &g.uid(ice)
            || !g.piece(ice)?.rezzed
        {
            return None;
        }
        let mut rows = Vec::with_capacity(plan.subs.len());
        for &i in &plan.subs {
            let row = run.subs.get(i)?;
            if row.broken || row.fired {
                return None;
            }
            rows.push((row.granted, row.replacement));
        }
        Some(Self {
            source: source.uid,
            print: source.id,
            server: run.server.clone(),
            ice,
            rows,
        })
    }
}

fn holds(g: &Game, cards: &[String]) -> bool {
    if cards.is_empty() || cards.len() > g.runner.hand.len() {
        return false;
    }
    let mut hand: HashSet<_> = g.runner.hand.iter().map(|p| g.handle(p)).collect();
    cards.iter().all(|c| hand.remove(c))
}

fn accepts(q: &Value, subs: &[usize]) -> bool {
    let n = subs.len() as u64;
    if n == 0
        || !subs.windows(2).all(|w| w[0] < w[1])
        || q["max"].as_u64().unwrap_or(0) < n
        || q["exact"].as_u64().is_some_and(|exact| exact != n)
        || q["fixedBatch"] == true
            && q["max"] != n
            && !q["per"]
                .as_u64()
                .is_some_and(|per| per != 0 && n.is_multiple_of(per))
    {
        return false;
    }
    let contains = |rows: &Value, i: usize| {
        rows.as_array()
            .is_some_and(|rows| rows.iter().any(|row| row.as_u64() == Some(i as u64)))
    };
    subs.iter().all(|&i| contains(&q["eligible"], i))
        && q["nativeLimit"].as_u64().is_none_or(|limit| {
            subs.iter().filter(|&&i| contains(&q["native"], i)).count() as u64 <= limit
        })
}

impl Selection {
    fn validate(&self, game: &ManualMatch, first: &Value) -> Result<Option<Encounter>> {
        let g = game.trusted_game();
        if !holds(g, &self.cards)
            || !first["gripPump"].is_number()
            || !g
                .rig
                .iter()
                .any(|p| p.faceup && first["card"] == g.handle(p))
        {
            return Err(INVALID.into());
        }
        if self.subs.is_empty() {
            return if self.cards.len() == 1 && self.ice.is_none() {
                Ok(None)
            } else {
                Err(INVALID.into())
            };
        }
        let q = &first["gripBreak"];
        if q["ice"].as_str() != self.ice.as_deref()
            || !q["breakCounter"].is_object()
            || q["cards"].as_u64() != Some(self.cards.len() as u64)
            || !accepts(q, &self.subs)
        {
            return Err(INVALID.into());
        }
        Encounter::current(g, first, self)
            .map(Some)
            .ok_or_else(|| INVALID.into())
    }

    pub(super) fn payment(self, game: &ManualMatch, offer: &Value) -> Result<(String, String)> {
        if self.validate(game, offer)?.is_some() {
            return Err(INVALID.into());
        }
        Ok((
            offer["card"].as_str().ok_or(INVALID)?.to_owned(),
            self.cards.into_iter().next().ok_or(INVALID)?,
        ))
    }

    fn same_terms(&self, q: &Value, original: &Value) -> bool {
        q["ice"] == original["ice"]
            && q["per"] == original["per"]
            && q["breakCounter"] == original["breakCounter"]
            && q["boost"] == 0
            && q["price"] == 0
            && (q["clicks"].is_null() || q["clicks"] == 0)
            && q["otherCost"].is_null()
            && q["otherCostMessage"].is_null()
            && q["counterBoost"].is_null()
            && accepts(q, &self.subs)
    }

    fn follow(&self, game: &ManualMatch, first: &Value, remaining: &[String]) -> Option<Choice> {
        if !remaining.is_empty() && !holds(game.trusted_game(), remaining) {
            return None;
        }
        let original = &first["gripBreak"];
        for (i, action) in game.menu(Runner).iter().enumerate() {
            let offer = view::action(game.trusted_game(), action);
            if offer["card"] != first["card"] {
                continue;
            }
            if !remaining.is_empty() {
                if offer["gripPump"] == first["gripPump"]
                    && offer["gripBreak"]["cards"].as_u64() == Some(remaining.len() as u64)
                    && self.same_terms(&offer["gripBreak"], original)
                {
                    return Some(i.into());
                }
            } else if self.same_terms(&offer["breakQuote"], original) {
                return Some(Choice {
                    index: i,
                    plan: Plan::Break {
                        ice: self.ice.clone()?,
                        subs: self.subs.clone(),
                    },
                });
            } else if game.trusted_game().run.as_ref()?.subs.len() == 1
                && offer["dynamic"] == "auto-pump-and-break"
                && offer["creditCost"].as_i64().unwrap_or(0) == 0
                && offer["clickCost"].as_i64().unwrap_or(0) == 0
                && offer["counterBoost"].is_null()
                && offer["breakCounter"] == original["breakCounter"]
            {
                return Some(i.into());
            }
        }
        None
    }

    pub(super) async fn play(
        self,
        m: &mut Match,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        index: usize,
    ) -> Result<Point> {
        let first = view::action(
            game.trusted_game(),
            game.menu(Runner).get(index).ok_or(INVALID)?,
        );
        let encounter = self.validate(game, &first)?;
        let reserve = 2 * self.cards.len() - usize::from(encounter.is_none());
        quota::recording(m.revision, u8::try_from(reserve).map_err(|_| INVALID)?)?;
        let mut point = m
            .advance_one(tx, game, previous, Runner, Input::Move(index.into()))
            .await?;
        for (i, card) in self.cards.iter().enumerate() {
            let Some(pick) = payment_index(game, first["card"].as_str().ok_or(INVALID)?, card)
            else {
                break;
            };
            point = m
                .advance_one(tx, game, &point, Runner, Input::Move(pick.into()))
                .await?;
            if encounter.is_none()
                || game.trusted_game().activity().events.iter().any(|e| {
                    matches!(
                        e.fact,
                        Occurrence::RunStarted(_) | Occurrence::RunEnded { .. }
                    )
                })
                || Encounter::current(game.trusted_game(), &first, &self) != encounter
            {
                break;
            }
            let Some(next) = self.follow(game, &first, &self.cards[i + 1..]) else {
                break;
            };
            point = m
                .advance_one(tx, game, &point, Runner, Input::Move(next))
                .await?;
        }
        Ok(point)
    }
}

pub(super) fn payment_index(game: &ManualMatch, source: &str, card: &str) -> Option<usize> {
    let picker = game.acting_view(Runner)?;
    if picker["focus"]["uid"] != source {
        return None;
    }
    picker["actions"]
        .as_array()?
        .iter()
        .position(|a| a["pickPurpose"] == "trash" && a["card"] == card)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use trace7_live::manual::Action;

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
            if g.window() == Some("encounter-ice") && g.side == Runner {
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
        let (i, first) = game
            .menu(Runner)
            .iter()
            .enumerate()
            .map(|(i, a)| (i, view::action(g, a)))
            .find(|(_, row)| row["gripBreak"].is_object())
            .unwrap();
        let uid = g.runner.hand[1].uid;
        let card = g.uid(uid);
        let mut pick = Selection {
            cards: vec![card.clone()],
            ice: first["gripBreak"]["ice"].as_str().map(str::to_owned),
            subs: vec![1, 0],
        };
        assert!(pick.validate(&game, &first).is_err());
        pick.subs = vec![0, 1];
        pick.cards.push(card.clone());
        assert!(pick.validate(&game, &first).is_err());
        pick.cards.pop();
        assert!(pick.validate(&game, &first).unwrap().is_some());
        game.apply(Runner, game.revision(), i).unwrap();
        let picker = game.acting_view(Runner).unwrap();
        assert_eq!(picker["focus"]["uid"], first["card"]);
        let second = picker["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| a["card"] == card && a["pickPurpose"] == "trash")
            .unwrap();
        game.apply(Runner, game.revision(), second).unwrap();
        assert_eq!(game.trusted_game().runner.discard[0].uid, uid);
        assert_eq!(game.trusted_game().rig[0].virus, 1);
        let choice = pick.follow(&game, &first, &[]).unwrap();
        let offer = view::action(game.trusted_game(), &game.menu(Runner)[choice.index]);
        choice.apply(&mut game, Runner, &offer).unwrap();
        let g = game.trusted_game();
        assert_eq!(g.rig[0].virus, 0);
        assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
    }
}
