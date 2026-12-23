//! The TS basic action spent its clicks and removed its copy from the
//! grip before presenting the credit split. Native funding reserves the
//! whole action and commits it exactly once when the split is complete.
//! Compare the same committed progress without mutating either position.
use super::{Checkpoint, ManualMatch, refs};
use serde_json::Value;
use trace7_archive::{
    Error, Node,
    pieces::Pieces,
    resolution::{Owner, Resolution},
};
use trace7_rules::{
    Action, Game, Phase, Piece, Player, Side,
    pay::{FundingKind, Source},
    visibility::Board,
};

/// Each pump and break bills the Runner separately. A historical automatic
/// allocation can require consent today (and vice versa). Re-open only the
/// actual bill for the recorded copy, then let the engine spend the money
/// and run its reactions. The caller still verifies every surviving branch.
pub(super) fn recover(
    game: &ManualMatch,
    played: &Value,
    cp: &Checkpoint<'_>,
    apply: impl Fn(&ManualMatch) -> Result<Option<Vec<ManualMatch>>, Error>,
) -> Result<Option<Vec<ManualMatch>>, Error> {
    let ordinary = apply(game)?;
    if game.game.side != Side::Runner
        || game.game.funding.is_some()
        || !matches!(played["kind"].as_str(), Some("break" | "install"))
        || played["credits"] == 0
    {
        return Ok(ordinary);
    }
    let evidence = Balances {
        pieces: &cp.runtime.pieces,
        resolution: &cp.runtime.resolution,
        pool: cp.runner.credits,
        run: cp
            .root
            .get("run")
            .and_then(|r| r.get("credits"))
            .and_then(Node::as_i64),
    };
    if ordinary
        .as_ref()
        .is_none_or(|batch| batch.iter().all(|m| evidence.matches(&m.game)))
    {
        return Ok(ordinary);
    }
    let mut start = game.clone();
    start.game.manual_funding[Side::Runner as usize] = true;
    let Some(work) = apply(&start)? else {
        return Ok(ordinary);
    };
    // An unrelated continuation (for example, an install charged by a
    // trigger) is outside the payment authorized by this command.
    if !work.iter().any(|m| bill_for(&m.game, played)) {
        return Ok(ordinary);
    }
    Ok(Some(resolve(
        work,
        played,
        &evidence,
        game.game.manual_funding,
    )?))
}

fn bill_for(g: &Game, played: &Value) -> bool {
    let Some(pending) = g.funding.as_deref() else {
        return false;
    };
    let target = match (played["kind"].as_str(), pending.kind()) {
        (Some("break"), FundingKind::Ability | FundingKind::Stealth) => &played["breaker"],
        (Some("install"), FundingKind::Install) => &played["card"],
        _ => return false,
    };
    g.side == Side::Runner
        && pending
            .target(g)
            .is_some_and(|p| refs::matches(g, target, p))
}

fn resolve(
    mut work: Vec<ManualMatch>,
    played: &Value,
    evidence: &Balances<'_>,
    manual: [bool; 2],
) -> Result<Vec<ManualMatch>, Error> {
    let mut results = Vec::new();
    let mut remaining: usize = 512;
    let retained = evidence.resolution.choice.choose == "funding-source";
    while let Some(mut next) = work.pop() {
        let g = &next.game;
        // Passing the ice can itself change balances. The enclosing
        // verifier checks those after its permitted automatic passes.
        if g.funding.is_none() || retained && evidence.matches(g) {
            if retained == g.funding.is_some() {
                next.set_manual_funding(manual);
                results.push(next);
                if results.len() > 64 {
                    return Err(Error::Unsupported);
                }
            }
            continue;
        }
        if !bill_for(g, played) {
            continue;
        }
        // A single bill with a known balance on every account has exactly
        // one possible decomposition. Across multiple activations the same
        // net spend need not imply the same individual payments. Retain
        // alternatives for the physical inventory and run verifier.
        let allocation = (played["kind"] == "install")
            .then(|| evidence.split(g))
            .flatten();
        let menu = next.menu(Side::Runner);
        for (i, action) in menu.iter().enumerate() {
            let Action::Funding(amount) = action else {
                continue;
            };
            if allocation.is_some_and(|expected| expected != *amount) {
                continue;
            }
            remaining = remaining.checked_sub(1).ok_or(Error::Unsupported)?;
            let mut branch = next.clone();
            if branch
                .apply_automatic(Side::Runner, next.revision(), i)
                .is_ok()
            {
                work.push(branch);
            }
        }
    }
    Ok(results)
}

struct Balances<'a> {
    pieces: &'a Pieces<'a>,
    resolution: &'a Resolution<'a>,
    pool: i64,
    run: Option<i64>,
}

impl Balances<'_> {
    fn card(&self, g: &Game, p: &Piece) -> Option<i64> {
        let uid = g.handle(p);
        let saved = self.pieces.piece(&uid)?;
        if saved.id != p.id.name() || saved.uid != uid {
            return None;
        }
        match self.pieces.counters(saved)?.get("credit") {
            Some(n) => n.as_i64(),
            None => Some(0),
        }
    }

    fn split(&self, g: &Game) -> Option<i16> {
        let bill = g.funding.as_ref()?;
        let parts = bill.sources[bill.assigned.len()..]
            .iter()
            .map(|a| {
                let balance = match a.source {
                    Source::Card(uid) => self.card(g, g.piece(uid)?)?,
                    Source::Run => self.run?,
                    Source::Pool => self.pool,
                };
                Some((
                    a.name(g),
                    a.total.checked_sub(i16::try_from(balance).ok()?)?,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        let amount = parts.first()?.1;
        bill.plan(g, amount, &parts).ok()?;
        Some(amount)
    }

    fn matches(&self, g: &Game) -> bool {
        let retained = self.resolution.choice.choose == "funding-source";
        if retained != g.funding.is_some()
            || self.pool != i64::from(g.runner.credits)
            || g.run
                .as_ref()
                .is_some_and(|r| self.run.is_some_and(|n| n != i64::from(r.credits)))
        {
            return false;
        }
        if retained && !same_question(g, self.resolution) {
            return false;
        }
        g.rig
            .iter()
            .chain(&g.runner.resolving)
            .chain([&g.runner.identity])
            .all(|p| {
                self.card(g, p)
                    .is_some_and(|amount| amount == i64::from(p.credits))
            })
    }
}

fn same_question(g: &Game, r: &Resolution<'_>) -> bool {
    let Some(funding) = g.funding.as_deref() else {
        return false;
    };
    let Some(target) = funding.target(g) else {
        return false;
    };
    let purpose = match funding.kind() {
        FundingKind::Ability => "ability",
        FundingKind::Stealth => "stealth",
        FundingKind::Install => "install",
        _ => return false,
    };
    check_question(g, r, &g.handle(target), purpose).is_ok()
}

pub(super) fn staged(g: &Game) -> Option<(&Piece, &'static str)> {
    if g.side != Side::Runner || g.phase != Phase::Action {
        return None;
    }
    let pending = g.funding.as_ref()?;
    let (uid, zone) = match (pending.committed_action()?, pending.kind()) {
        (
            Action::Install {
                uid, server: None, ..
            },
            FundingKind::Install,
        ) => (*uid, "installing"),
        (Action::Play { uid, .. }, FundingKind::Play) => (*uid, "other"),
        _ => return None,
    };
    let piece = g.runner.hand.iter().find(|p| p.uid == uid)?;
    let board = Board {
        g,
        seat: Side::Runner,
    };
    (pending.target(g)?.uid == uid && !board.placements().any(|(p, _)| p.uid == uid))
        .then_some((piece, zone))
}

pub(super) fn clicks(g: &Game, cp: &Checkpoint<'_>, seat: &Player) -> Result<i64, &'static str> {
    checked_clicks(g, &cp.runtime.resolution, seat)
}

fn checked_clicks(g: &Game, r: &Resolution<'_>, seat: &Player) -> Result<i64, &'static str> {
    let clicks = i64::from(seat.clicks);
    if !std::ptr::eq(seat, &g.runner) {
        return Ok(clicks);
    }
    if g.side == Side::Runner
        && g.funding
            .as_ref()
            .is_some_and(|p| matches!(p.kind(), FundingKind::Ability | FundingKind::Stealth))
        && !same_question(g, r)
    {
        return Err("funding-ability");
    }
    let Some((piece, _)) = staged(g) else {
        return Ok(clicks);
    };
    let funding = g.funding.as_ref().ok_or("funding")?;
    let (purpose, owner, step) = match funding.kind() {
        FundingKind::Play => ("play", "play", "playing"),
        FundingKind::Install => ("install", "installation", "cost"),
        _ => return Err("funding-kind"),
    };
    let action = r.active.last().ok_or("funding-owner")?;
    let target = g.handle(piece);
    // Mirror the TS interruption contract. A valid account selection still
    // cannot complete a different play or a later stage of the same card.
    if action.owner != Owner::Mechanic(owner)
        || action.progress.get(step).and_then(Node::as_str) != Some("credits")
        || action.progress.get("p").and_then(link) != Some(target.as_str())
        || action
            .progress
            .get("fee")
            .is_some_and(|fee| fee.as_i64() != Some(i64::from(funding.cost)))
    {
        return Err("funding-owner");
    }
    check_question(g, r, &target, purpose)?;
    // Same typed cost as runner::play, including Double discounts.
    seat.clicks
        .checked_sub(g.play_clicks(piece.id))
        .map(i64::from)
        .ok_or("funding-clicks")
}

fn check_question(
    g: &Game,
    r: &Resolution<'_>,
    target: &str,
    purpose: &str,
) -> Result<(), &'static str> {
    let funding = g.funding.as_ref().ok_or("funding")?;
    let read = |field| {
        r.resolve(r.selection.get(field).ok_or("funding")?)
            .map_err(|_| "funding")
    };
    let payment = read("payment")?;
    if r.choice.choose != "funding-source"
        || payment.get("side").and_then(Node::as_str) != Some("runner")
        || payment.get("purpose").and_then(Node::as_str) != Some(purpose)
        || payment.get("amount").and_then(Node::as_i64) != Some(i64::from(funding.cost))
        || payment.get("target").and_then(link) != Some(target)
    {
        return Err("funding-commitment");
    }

    // Previously assigned amounts and the remaining question must refer
    // to the actual accounts. A list of matching numbers isn't sufficient.
    let assigned = array(read("assigned")?).ok_or("funding-assigned")?;
    let remaining = array(read("remaining")?).ok_or("funding-remaining")?;
    if assigned.len() != funding.assigned.len()
        || assigned.len() + remaining.len() != funding.sources.len()
    {
        return Err("funding-sources");
    }
    for (i, account) in funding.sources.iter().enumerate() {
        let source = if i < assigned.len() {
            let payment = r.resolve(&assigned[i]).map_err(|_| "funding-assigned")?;
            if payment.get("used").and_then(Node::as_i64) != Some(i64::from(funding.assigned[i])) {
                return Err("funding-assigned");
            }
            payment.get("source").ok_or("funding-source")?
        } else {
            &remaining[i - assigned.len()]
        };
        let matches = match account.source {
            Source::Pool => source.as_str() == Some("pool"),
            Source::Run => source.as_str() == Some("run"),
            Source::Card(uid) => link(source) == Some(g.uid(uid).as_str()),
        };
        if !matches {
            return Err("funding-source");
        }
    }
    Ok(())
}

fn array(n: &Node) -> Option<&[Node]> {
    n.get("$array").unwrap_or(n).as_array()
}

fn link(n: &Node) -> Option<&str> {
    n.get("$piece")?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::tests::starter;
    use serde_json::{Value, json};
    use trace7_rules::id;

    #[test]
    fn a_previously_automatic_install_spends_only_the_proved_companion_credit() {
        let mut game = starter("recorded-install-source");
        game.set_priority([false, true], false, false);
        let g = &mut game.game;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.credits = 7;
        let mut bank = g.runner.deck.pop().unwrap();
        bank.id = id("paladin_poemu").unwrap();
        bank.faceup = true;
        bank.credits = 1;
        let uid = bank.uid;
        let key = g.handle(&bank);
        g.rig.push(bank);
        g.runner.hand[0].id = id("keiko").unwrap();
        let incoming = g.runner.hand[0].uid;
        let played = json!({"kind":"install","actor":"runner","credits":3,
            "card":{"id":"keiko","uid":g.uid(incoming)}});
        game.menu = g.actions();
        let index = game
            .menu
            .iter()
            .position(|a| matches!(a,Action::Install { uid,.. } if *uid==incoming))
            .unwrap();
        game.apply(Side::Runner, game.revision(), index).unwrap();
        assert_eq!(game.game.funding.as_ref().unwrap().cost, 3);
        let saved: Node = serde_json::from_value(json!({
            "schema":2,"root":{},"pieces":{(key):{
                "owner":"runner","id":"paladin_poemu","zone":"installed","installed":1,
                "faceup":true,"rezzed":false,"marks":{},"counters":{}
            }},"resolution":{"choice":{"choose":"paid-ability"}}
        }))
        .unwrap();
        let evidence = Balances {
            pieces: &Pieces::load(&saved).unwrap(),
            resolution: &Resolution::load(&saved).unwrap(),
            pool: 5,
            run: None,
        };
        assert_eq!(evidence.split(&game.game), Some(1));
        let mut paths = resolve(vec![game.clone()], &played, &evidence, [false; 2]).unwrap();
        assert_eq!(paths.len(), 1);
        let done = paths.pop().unwrap();
        assert_eq!(done.game.runner.credits, 5);
        assert_eq!(done.game.runner.clicks, 3);
        assert_eq!(done.game.piece(uid).unwrap().credits, 0);
        assert!(done.game.rig.iter().any(|p| p.uid == incoming));
        assert_eq!(game.game.piece(uid).unwrap().credits, 1);
        assert!(game.game.funding.is_some());
    }

    #[test]
    fn a_planned_break_preserves_the_open_bill_after_its_pump_was_already_paid() {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"saved-split","side":"runner","clicks":3,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "hand":["hedge_fund"],"deck":["offworld_office"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
                "hand":["sure_gamble"],"deck":["creative_commission"]},
            "rig":["sang_kancil",{"id":"penumbral_toolkit","counters":{"credit":4}}],
            "servers":[{"id":"rd","root":[],"ice":[{"id":"scatter_field","rezzed":true}]}]
        }))
        .unwrap();
        game.set_manual_funding([false, true]);
        for _ in 0..24 {
            let g = game.trusted_game();
            if g.side == Side::Runner && g.phase_name() == "encounter-ice" {
                break;
            }
            let menu = game.menu(g.side);
            let i = menu
                .iter()
                .position(|a| matches!(a, Action::Run(s) if s == "rd"))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(g.side, game.revision(), i).unwrap();
        }
        let g = game.trusted_game();
        let breaker = g.rig.iter().find(|p| p.id.name() == "sang_kancil").unwrap();
        let bank = g
            .rig
            .iter()
            .find(|p| p.id.name() == "penumbral_toolkit")
            .unwrap();
        let tool = g.handle(bank);
        let ice = &g.server("rd").unwrap().ice[0];
        let played = json!({"actor":"runner","kind":"break","credits":5,"clicks":0,
            "subroutines":[0,1],"breaker":{"id":"sang_kancil","uid":g.handle(breaker)},
            "ice":{"id":"scatter_field","uid":g.handle(ice)}});
        let mut pieces = json!({});
        for p in g.rig.iter().chain([&g.runner.identity]) {
            pieces[g.handle(p)] = json!({"id":p.id.name(),"owner":"runner",
                "zone":if p.uid == g.runner.identity.uid {"identity"} else {"installed"},
                "installed":1, "faceup":true, "rezzed":false,"marks":{},
                "counters":{"credit":p.credits}});
        }
        let saved: Node = serde_json::from_value(json!({
            "schema":2,"root":{},"pieces":pieces,
            "resolution":{"choice":{"choose":"funding-source"},
                "selection":{"payment":{"purpose":"ability","side":"runner","amount":1,
                    "target":{"$piece":g.handle(breaker)},"receipt":"included"},
                    "assigned":[],"remaining":[{"$piece":tool},"pool"]}}
        }))
        .unwrap();
        let evidence = Balances {
            pieces: &Pieces::load(&saved).unwrap(),
            resolution: &Resolution::load(&saved).unwrap(),
            pool: 1,
            run: Some(0),
        };
        let mut opened = game.clone();
        let action = game
            .menu(Side::Runner)
            .iter()
            .position(|a| {
                g.action_terms(a)
                    .full_break
                    .is_some_and(|q| q.source == breaker.uid)
            })
            .unwrap();
        opened
            .apply(Side::Runner, opened.revision(), action)
            .unwrap();
        assert_eq!(opened.game.funding.as_ref().unwrap().cost, 3);
        let mut candidates = resolve(vec![opened.clone()], &played, &evidence, [false; 2]).unwrap();
        assert_eq!(candidates.len(), 1);
        let found = candidates.pop().unwrap();
        assert_eq!(found.game.funding.as_ref().unwrap().cost, 1);
        assert_eq!(found.game.runner.credits, 1);
        assert_eq!(found.game.piece(bank.uid).unwrap().credits, 4);
        assert_eq!(found.game.manual_funding, [false; 2]);
        assert!(checked_clicks(&found.game, evidence.resolution, &found.game.runner).is_ok());
        assert_eq!(
            checked_clicks(&opened.game, evidence.resolution, &opened.game.runner),
            Err("funding-ability")
        );
        assert!(
            found
                .game
                .run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .all(|s| !s.broken)
        );
        assert_eq!(opened.game.runner.credits, 4);
        let mut stale = played;
        stale["breaker"]["uid"] = json!(tool);
        assert!(
            resolve(vec![opened], &stale, &evidence, [false; 2])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn direct_runner_reservations_match_a_prepaid_click_once_even_after_restore() {
        const SEED: &str = "held-grip-payment";
        for (card, purpose, zone, amount, after) in [
            ("the_twinning", "install", "installing", 3, 3),
            ("the_class_act", "install", "installing", 4, 3),
            ("lie_low", "play", "other", 1, 2),
        ] {
            let mut game = starter(SEED);
            game.set_manual_funding([false, true]);
            let g = &mut game.game;
            g.side = Side::Runner;
            g.active = Side::Runner;
            g.phase = Phase::Action;
            g.runner.clicks = 4;
            g.runner.credits = 7;
            let mut source = g.runner.deck.pop().unwrap();
            source.id = id("net_mercur").unwrap();
            source.faceup = true;
            source.credits = 1;
            let bank = g.handle(&source);
            g.rig.push(source);
            g.runner.hand[0].id = id(card).unwrap();
            let copy = g.runner.hand[0].uid;
            let target = g.uid(copy);
            game.menu = g.actions();
            let action = game
                .menu
                .iter()
                .position(|a| {
                    matches!(a,
                Action::Play {uid,..} | Action::Install {uid,..} if *uid==copy)
                })
                .unwrap();
            game.apply(Side::Runner, 0, action).unwrap();
            game.set_manual_funding([false; 2]);
            let (staged_card, staged_zone) = staged(&game.game).unwrap();
            super::super::verify::check_staged_inventory(game.trusted_game(), zone);
            assert_eq!((staged_card.uid, staged_zone), (copy, zone));
            let check = |payment: &Value| {
                let data: Node = serde_json::from_value(payment.clone()).unwrap();
                let r = Resolution::load(&data).unwrap();
                checked_clicks(&game.game, &r, &game.game.runner)
            };
            let (owner, stage) = if purpose == "play" {
                ("play", "playing")
            } else {
                ("installation", "cost")
            };
            let image = json!({"schema":2,"root":{},"pieces":{(target.clone()):{}, (bank.clone()):{}},
                "resolution":{"choice":{"choose":"funding-source"},
                "active":[{"mechanic":owner,"progress":{"subject":{"$piece":target},(stage):"credits"}}],
                "selection":{
                "payment":{"purpose":purpose,"side":"runner","amount":amount,"target":{"$piece":target}},
                "assigned":[],"remaining":[{"$piece":bank},"pool"]
            }}});
            assert_eq!(check(&image), Ok(after));
            let mut stale = image.clone();
            stale["resolution"]["active"][0]["progress"][stage] = json!("payment");
            assert_eq!(check(&stale), Err("funding-owner"));
            let mut retarget = image.clone();
            retarget["resolution"]["selection"]["payment"]["target"]["$piece"] = json!(bank);
            assert_eq!(check(&retarget), Err("funding-commitment"));
            let mut repriced = image.clone();
            repriced["resolution"]["selection"]["payment"]["amount"] = json!(amount + 1);
            assert_eq!(check(&repriced), Err("funding-commitment"));
            let mut swapped = image;
            swapped["resolution"]["selection"]["remaining"][0]["$piece"] = json!(target);
            assert_eq!(check(&swapped), Err("funding-source"));

            // Comparing the private image must never actually spend a click,
            // move the card or settle the credit split in the pending game.
            assert_eq!(game.game.runner.clicks, 4);
            assert_eq!(game.game.runner.credits, 7);
            assert_eq!(game.game.runner.hand[0].uid, copy);
            #[cfg(feature = "checkpoint")]
            let mut game = {
                let binding = crate::manual::Binding {
                    key: &[18; 32],
                    id: SEED,
                    seed: SEED,
                    formats: ["starter"; 2],
                    step: 1,
                };
                let (_, frame) = binding.save_step(&game, &(), None).unwrap();
                let (restored, ()) = binding.resume_step(&frame).unwrap();
                restored
            };
            let index = game
                .menu
                .iter()
                .position(|a| *a == Action::Funding(0))
                .unwrap();
            game.apply(Side::Runner, game.revision(), index).unwrap();
            assert_eq!(i64::from(game.game.runner.clicks), after);
            assert_eq!(game.game.runner.credits, 7 - amount);
            assert!(!game.game.runner.hand.iter().any(|p| p.uid == copy));
            assert!(game.game.funding.is_none());
        }
    }
}
