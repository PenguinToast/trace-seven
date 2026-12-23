//! Some archived commands omit a decision resolved within the same move.
//! Use only a uniquely bound legal answer supported by fresh facts. Keep
//! the ordinary path and check both against the full recorded successor.
use super::{
    Action, Bindings, Boundary, ManualMatch, Match,
    Side::{Corp, Runner},
    Timing, Value,
};
use trace7_rules::{
    cards::Cost,
    runner::{self, Choice, Pending},
};

pub(super) fn answer(
    m: &Match,
    prior: &ManualMatch,
    path: &ManualMatch,
    timing: &Timing,
    links: &Bindings,
    played: &Value,
    boundary: &Boundary,
) -> Option<(ManualMatch, Timing)> {
    // A change of policy may reopen a window. It cannot complete an
    // already pending prompt, even if an alleged successor credits it.
    if played["kind"] == "preference" {
        return None;
    }
    if played["actor"] == "corp" {
        return Some((
            identity_income(path, links, &boundary.board)?,
            timing.clone(),
        ));
    }
    if played["actor"] != "runner" {
        return None;
    }
    match played["kind"].as_str()? {
        "ability" => Some((
            free_install(path, links, played, &boundary.board)?,
            timing.clone(),
        )),
        "approach" if prior.trusted_game().continue_approaches() => {
            let timing = prepared(m, prior, timing, links, &boundary.board)?;
            Some((path.clone(), timing))
        }
        "pass" if !prior.trusted_game().continue_approaches() => {
            let timing = removal(m, prior, timing, links, boundary)?;
            Some((path.clone(), timing))
        }
        _ => None,
    }
}

/// Older recordings could pay a terminal action's identity reward without
/// an intervening prompt. Recover only a proved gain from a current legal
/// gain-or-decline question. The original resolution remains a candidate.
fn identity_income(path: &ManualMatch, links: &Bindings, board: &Value) -> Option<ManualMatch> {
    use trace7_live::manual::CorpChoice::{Decline, Gain};
    use trace7_rules::Phase;
    let g = path.trusted_game();
    let prompt = g.prompt?;
    let identity = &g.corp.identity;
    if g.active != Corp
        || g.side != Corp
        || prompt.source != identity.uid
        || !matches!(prompt.resume, Phase::Discard | Phase::End)
        || board["active"] != "runner"
        || board["corp"]["identity"]["id"] != identity.id.name()
    {
        return None;
    }
    let mut gains = board["resources"]
        .as_array()?
        .iter()
        .filter(|r| r["side"] == "corp" && r["kind"] == "credits");
    let reward = gains.next()?;
    links.fresh_line(board, &reward["owner"])?;
    let amount = i16::try_from(reward["amount"].as_i64()?).ok()?;
    let options = path.menu(Corp);
    if gains.next().is_some()
        || amount <= 0
        || reward["sourceId"] != identity.id.name()
        || reward["identity"] != identity.id.name()
        || board["corp"]["credits"] != g.corp.credits.checked_add(amount)?
        || options.len() != 2
        || !options.contains(&Action::CorpChoice(Decline))
    {
        return None;
    }
    let index = options
        .iter()
        .position(|a| *a == Action::CorpChoice(Gain(amount)))?;
    let mut candidate = path.clone();
    candidate
        .apply_automatic(Corp, path.revision(), index)
        .ok()?;
    Some(candidate)
}

/// A private preparation isn't itself a saved command. The subsequent
/// approach can contain its effect. Require the earlier physical handle,
/// a matching receipt, and an unambiguous forecast at the original price.
fn prepared(
    m: &Match,
    prior: &ManualMatch,
    timing: &Timing,
    links: &Bindings,
    board: &Value,
) -> Option<Timing> {
    let [receipt] = board["boardReceipts"].as_array()?.as_slice() else {
        return None;
    };
    let [credits] = board["resources"].as_array()?.as_slice() else {
        return None;
    };
    let before = prior.trusted_game();
    let gain = credits["amount"].as_i64()?;
    if credits["side"] != "corp"
        || credits["kind"] != "credits"
        || credits
            .get("sourceUid")
            .is_some_and(|uid| uid != &receipt["uid"])
        || board["corp"]["credits"] != i64::from(before.corp.credits).checked_add(gain)?
    {
        return None;
    }
    match links.fresh(board)? {
        [rez]
            if receipt["kind"] == "rez"
                && rez["kind"] == "effect"
                && rez["type"] == "board"
                && rez["cause"]["kind"] == "rule"
                && rez["cause"]["rule"] == "rez"
                && rez["at"] == receipt["at"]
                && receipt["event"].is_number()
                && receipt["event"] == board["eventCount"]
                && credits["cause"]["kind"] == "event"
                && credits["cause"]["event"] == receipt["event"]
                && credits["reason"] == "paid"
                && gain < 0
                && receipt["uid"] == board["focus"]["uid"]
                && receipt["uid"] == board["run"]["ice"]
                && credits["sourceId"] == board["focus"]["id"] =>
        {
            let target = links.bound_copy(before, &board["focus"])?;
            timing.recorded_preparation(m, prior, |g, action, terms| {
                g.run.as_ref().is_some_and(|r| r.ice == Some(target))
                    && matches!(action, Action::Rez{uid, ..} if *uid == target)
                    && terms.credits.is_some_and(|cost| -i64::from(cost) == gain)
            })
        }
        [trash, success]
            if trash["kind"] == "trash"
                && trash["side"] == "corp"
                && trash["zone"] == "installed"
                && success["kind"] == "successfulRun"
                && credits.get("sourceId").is_none_or(|id| id == &trash["id"])
                && credits.get("identity").is_none()
                && receipt["kind"] == "counter"
                && receipt["counter"] == "advancement"
                && receipt["uid"] == trash["uid"]
                && gain > 0 =>
        {
            let target = links.bound_copy(before, trash)?;
            // Older receipts predate event links. The source must have
            // been at the recorded site, and its counter payment and gain
            // must fall in this move, on opposite sides of the trash.
            let site = before.server(trash["from"].as_str()?)?;
            let paid = links.fresh_line(board, &receipt["at"])?;
            let left = links.fresh_line(board, &trash["at"])?;
            let gained = links.fresh_line(board, &credits["owner"])?;
            let succeeded = links.fresh_line(board, &success["at"])?;
            if !site.root.iter().any(|p| p.uid == target)
                || !(paid < left && left < gained && gained < succeeded)
            {
                return None;
            }
            timing.recorded_preparation(m, prior, |g, action, terms| {
                g.active_run().is_some_and(|run| {
                    let server = board["run"].get("server");
                    server.is_none_or(|s| s == &run.server)
                        && success.get("outcome").is_none_or(|outcome| {
                            outcome["kind"] == "success" && outcome["server"] == run.server
                        })
                }) && matches!(action, Action::Ability { uid, .. } if *uid == target)
                    && matches!(terms.ability_cost(), Some(Cost::TrashAndAdvance(n))
                        if n > 0 && receipt["amount"] == -i64::from(n))
            })
        }
        _ => None,
    }
}

/// A prepared ability can remove its source without appending a log line.
/// Require the removal event itself and its explicit causal references.
/// The following selection confirms the open question but is a separate
/// command. Its targets must still resolve from that question.
fn removal(
    m: &Match,
    prior: &ManualMatch,
    timing: &Timing,
    links: &Bindings,
    b: &Boundary,
) -> Option<Timing> {
    let g = prior.trusted_game();
    let board = &b.board;
    let [event] = links.fresh(board)? else {
        return None;
    };
    if event["kind"] != "remove"
        || event["side"] != "corp"
        || event["zone"] != "installed"
        || event["cause"]["kind"] != "card"
        || event["action"]["kind"] != "ability"
        || b.actor() != Some("corp")
        || b.phase() != Some("choice")
        || board["focus"]["otherZone"] != "removed"
        || b.following["actor"] != "corp"
        || b.following["kind"] != "select"
    {
        return None;
    }
    let source = links.bound_copy(g, event)?;
    let same = |card: &Value| card["uid"] == event["uid"] && card["id"] == event["id"];
    let site = g.server(event["from"].as_str()?)?;
    if !site.root.iter().any(|p| p.uid == source && p.rezzed)
        || !same(&event["cause"])
        || !same(&event["action"])
        || !same(&board["focus"])
        || !same(&b.following["source"])
        || !board["corp"]["other"]
            .as_array()?
            .iter()
            .any(|p| same(p) && p["otherZone"] == "removed")
    {
        return None;
    }
    if let Some(run) = g.active_run() {
        let shown = &board["run"];
        if shown["server"] != run.server
            || shown["position"] != run.position
            || shown["phase"] != g.phase_name()
            || run.ice.is_some_and(|uid| {
                shown["ice"].as_str().and_then(|key| links.account(key)) != Some(g.uid(uid))
            })
        {
            return None;
        }
    }
    timing.recorded_preparation(m, prior, |_, action, terms| {
        matches!(action, Action::Ability { uid, .. } if *uid == source)
            && terms.ability_cost() == Some(Cost::RemoveSelf)
    })
}

/// Before the install picker gained explicit target review, Smart could
/// resolve a lone free program directly from the grip. A host, payment or
/// replacement decision must still resolve through normal settlement.
fn free_install(
    path: &ManualMatch,
    links: &Bindings,
    played: &Value,
    board: &Value,
) -> Option<ManualMatch> {
    let g = path.trusted_game();
    let Pending::Discount {
        source,
        review_target: true,
        ..
    } = g.runner_pending.as_ref()?
    else {
        return None;
    };
    let source = g.piece(*source)?;
    let [Action::Runner(Choice::Pick(uid))] = path.menu(Runner) else {
        return None;
    };
    let target = g.runner.hand.iter().find(|p| p.uid == *uid)?;
    let event = links.fresh(board)?.first()?;
    if !g.automation().smart(Runner)
        || g.legal_actions() != path.menu(Runner)
        || played["source"]["uid"] != g.handle(source)
        || played["source"]["id"] != source.id.name()
        || event["kind"] != "install"
        || event["side"] != "runner"
        || event["source"] != source.id.name()
        || event["zone"] != "hand"
        || event["handUid"] != event["uid"]
        || links.bound_copy(g, event) != Some(*uid)
        || runner::cost(g, target) != 0
        || runner::conflicts(g, target).next().is_some()
        || runner::needs_memory(g, target, &[])
    {
        return None;
    }
    let mut candidate = path.clone();
    candidate.apply_automatic(Runner, path.revision(), 0).ok()?;
    Some(candidate)
}

#[cfg(test)]
mod tests {
    use super::super::bindings::{duplicate_deal, snapshot};
    use super::*;
    use serde_json::json;
    use trace7_rules::{Phase, id};

    #[test]
    fn omitted_terminal_income_requires_a_fresh_receipt_from_the_right_identity() {
        use trace7_rules::{Deck, Game, Server};
        let identity = "mirrormorph_endless_iteration";
        let deck = |print, card| Deck {
            identity: id(print).unwrap(),
            format: "starter".into(),
            copies: vec![id(card).unwrap(); 14],
        };
        let mut g = Game::new(
            "terminal",
            [
                deck(identity, "hedge_fund"),
                deck("the_catalyst_convention_breaker", "sure_gamble"),
            ],
        )
        .unwrap();
        g.active = Corp;
        g.side = Corp;
        g.phase = Phase::Action;
        g.manual_windows = [true; 2];
        g.corp.clicks = 3;
        g.corp.credits = 20;
        g.corp.hand[0].id = id("big_deal").unwrap();
        let operation = g.corp.hand[0].uid;
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("midnight_3_arcology").unwrap();
        let target = agenda.uid;
        let mut remote = Server::new("remote1".into());
        remote.root.push(agenda);
        g.servers.push(remote);
        let mut game = ManualMatch::opened(g);
        for chosen in [
            Action::Credit,
            Action::Draw,
            Action::Play {
                uid: operation,
                cost: 17,
            },
            Action::Select(target),
            Action::Answer(true),
        ] {
            while game.trusted_game().phase == Phase::Response {
                let side = game.trusted_game().side;
                let slot = game
                    .menu(side)
                    .iter()
                    .position(|a| *a == Action::Continue)
                    .unwrap();
                game.apply(side, game.revision(), slot).unwrap();
            }
            let index = game.menu(Corp).iter().position(|a| *a == chosen).unwrap();
            game.apply(Corp, game.revision(), index).unwrap();
        }
        let mut links = Bindings::default();
        let mut before = snapshot(game.trusted_game());
        before["logCount"] = 7.into();
        links.verify(game.trusted_game(), &before).unwrap();
        let shown = json!({
            "active":"runner", "logCount":9, "corp":{"identity":{"id":identity},"credits":5},
            "resources":[{"owner":8,"kind":"credits","side":"corp","identity":identity,"sourceId":identity,"amount":1}]
        });
        let m = movement(false).0;
        let b = Boundary {
            board: shown.clone(),
            following: Value::Null,
        };
        assert!(
            answer(
                &m,
                &game,
                &game,
                &Timing::smart(),
                &links,
                &json!({"kind":"preference","actor":"corp"}),
                &b
            )
            .is_none()
        );
        let earned = identity_income(&game, &links, &shown).unwrap();
        assert_eq!(earned.trusted_game().corp.credits, 5);
        assert_eq!(game.trusted_game().corp.credits, 4);
        assert_eq!(game.menu(Corp).len(), 2);
        for (field, value) in [
            ("/resources/0/owner", json!(7)),
            ("/resources/0/sourceId", json!("big_deal")),
            ("/resources/0/amount", json!(2)),
            ("/corp/credits", json!(4)),
            ("/active", json!("corp")),
        ] {
            let mut stale = shown.clone();
            *stale.pointer_mut(field).unwrap() = value;
            assert!(identity_income(&game, &links, &stale).is_none());
        }
    }

    fn room() -> Match {
        serde_json::from_value(json!({
            "id":"audit", "room":"test", "title":"approach", "seed":"audit", "at":1,
            "revision":1,"branch":0,"head":1,"score":{},
            "seats":crate::native::matches::test_seats()
        }))
        .unwrap()
    }

    fn movement(rez: bool) -> (Match, ManualMatch, Bindings, String) {
        use trace7_rules::{Server, run};

        let mut g = duplicate_deal();
        g.phase = Phase::Action;
        g.side = Runner;
        g.active = Runner;
        g.runner.clicks = 4;
        g.corp.credits = 8;
        g.manual_windows = [false; 2];
        run::set_smart(&mut g, true, [true; 2]);
        let mut asset = g.corp.hand.pop().unwrap();
        asset.id = id("charlotte_cacador").unwrap();
        asset.rezzed = true;
        asset.advancement = 1;
        let mut outer = g.corp.hand.pop().unwrap();
        outer.id = id("ice_wall").unwrap();
        let mut ice = vec![outer];
        let mut source = asset.uid;
        if rez {
            let mut inner = g.corp.hand.pop().unwrap();
            inner.id = id("unsmiling_tsarevna").unwrap();
            source = inner.uid;
            ice.insert(0, inner);
        }
        g.servers.push(Server {
            id: "remote1".into(),
            root: vec![asset],
            ice,
        });
        let mut game = ManualMatch::opened(g);
        let run = game
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Run("remote1".into()))
            .unwrap();
        game.apply(Runner, game.revision(), run).unwrap();
        for _ in 0..12 {
            let g = game.trusted_game();
            if run::combined_movement(g) {
                break;
            }
            let side = g.side;
            let pass = game
                .menu(side)
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap();
            game.apply(side, game.revision(), pass).unwrap();
        }
        let g = game.trusted_game();
        assert!(run::combined_movement(g));
        let mut links = Bindings::default();
        let mut prior = snapshot(g);
        prior["eventCount"] = 3.into();
        prior["logCount"] = 4.into();
        links.verify(g, &prior).unwrap();
        let handle = g.uid(source);
        (room(), game, links, handle)
    }

    fn approach(mut game: ManualMatch, mut timing: Timing) -> ManualMatch {
        let i = game
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        game.apply(Runner, game.revision(), i).unwrap();
        timing.settle(&mut game).unwrap();
        game
    }

    #[test]
    fn encounter_pass_can_remove_a_prepared_source_but_cannot_pick_the_cards_for_it() {
        let mut g = duplicate_deal();
        g.phase = Phase::Action;
        g.active = Runner;
        g.side = Runner;
        g.runner.clicks = 4;
        g.runner.credits = 1;
        let mut doctor = g.corp.hand.pop().unwrap();
        doctor.id = id("spin_doctor").unwrap();
        doctor.rezzed = true;
        let source = doctor.uid;
        let mut site = trace7_rules::Server::new("remote1".into());
        site.root.push(doctor);
        g.servers.push(site);
        let mut ice = g.corp.hand.pop().unwrap();
        ice.id = id("virtual_service_agent").unwrap();
        ice.rezzed = true;
        g.server_mut("hq").unwrap().ice.push(ice);
        for _ in 0..3 {
            let mut card = g.corp.hand.pop().unwrap();
            card.id = id("nihilo_agent").unwrap();
            g.corp.discard.push(card);
        }
        let mut game = ManualMatch::opened(g);
        let mut policy = Timing::smart();
        policy.configure(&mut game);
        let run = game
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Run("hq".into()))
            .unwrap();
        game.apply(Runner, game.revision(), run).unwrap();
        for _ in 0..12 {
            let g = game.trusted_game();
            if g.side == Runner && g.window() == Some("encounter-ice") {
                break;
            }
            let side = g.side;
            let pass = game
                .menu(side)
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap();
            game.apply(side, game.revision(), pass).unwrap();
        }
        let g = game.trusted_game();
        assert_eq!(g.window(), Some("encounter-ice"));
        let mut links = Bindings::default();
        let mut prior = snapshot(g);
        prior["eventCount"] = 3.into();
        prior["logCount"] = 4.into();
        links.verify(g, &prior).unwrap();
        let uid = g.uid(source);
        let face = json!({"uid":uid,"id":"spin_doctor","otherZone":"removed"});
        let board = json!({
            "eventCount":4,"logCount":4,"phase":"choice","decision":"corp",
            "focus":face,"corp":{"other":[face]},"run":prior["run"],
            "events":[{"kind":"remove","side":"corp","uid":uid,"id":"spin_doctor",
                "zone":"installed","from":"remote1","at":4,
                "cause":{"kind":"card","uid":uid,"id":"spin_doctor"},
                "action":{"kind":"ability","uid":uid,"id":"spin_doctor"}}]
        });
        let following = json!({"kind":"select","actor":"corp","purpose":"recycle",
            "source":{"uid":uid,"id":"spin_doctor"}});
        let m = room();
        let replay = |board: Value| {
            removal(
                &m,
                &game,
                &policy,
                &links,
                &Boundary {
                    board,
                    following: following.clone(),
                },
            )
        };
        let timing = replay(board.clone()).unwrap();
        for (field, value) in [
            ("/eventCount", json!(3)),
            ("/events/0/from", json!("hq")),
            ("/events/0/cause/uid", json!("other")),
            ("/events/0/action/kind", json!("play")),
            ("/corp/other/0/otherZone", json!("resolving")),
            ("/run/ice", json!("other")),
            ("/run/position", json!(99)),
        ] {
            let mut stale = board.clone();
            *stale.pointer_mut(field).unwrap() = value;
            assert!(replay(stale).is_none());
        }
        let mut next = approach(game, timing);
        let g = next.trusted_game();
        assert_eq!(g.prompt.unwrap().source, source);
        assert!(g.corp.removed.iter().any(|p| p.uid == source));
        assert_eq!(g.corp.discard.len(), 3);
        let cards = &g.corp.discard;
        let picks = vec![cards[2].uid, cards[0].uid];
        let left = cards[1].uid;
        next.apply_picks(Corp, next.revision(), picks).unwrap();
        policy
            .settle_until(&mut next, Some(Corp), |m| {
                let g = m.trusted_game();
                g.side == Runner && g.window() == Some("encounter-ice")
            })
            .unwrap();
        let g = next.trusted_game();
        assert_eq!(g.corp.discard.len(), 1);
        assert_eq!(g.corp.discard[0].uid, left);
        assert_eq!(g.runner.credits, 1);
        assert_eq!(g.window(), Some("encounter-ice"));
        assert_eq!(g.side, Runner);
    }

    #[test]
    fn a_prepared_rez_needs_the_prior_ice_and_the_same_payment_and_leaves_the_question_open() {
        let (m, game, links, uid) = movement(true);
        let mut board = json!({
            "eventCount":4, "corp":{"credits":4},
            "focus":{"id":"unsmiling_tsarevna","uid":uid}, "run":{"ice":uid},
            "events":[{"kind":"effect","type":"board","cause":{"kind":"rule","rule":"rez"},"at":5}],
            "resources":[{"side":"corp","kind":"credits","amount":-4,"reason":"paid",
                "cause":{"kind":"event","event":4},"sourceId":"unsmiling_tsarevna"}],
            "boardReceipts":[{"kind":"rez","uid":uid,"at":5,"event":4}]
        });
        let replay = |b: &Value| prepared(&m, &game, &Timing::smart(), &links, b);
        let timing = replay(&board).unwrap();
        board["resources"][0]["cause"]["event"] = 3.into();
        assert!(replay(&board).is_none());
        board["resources"][0]["cause"]["event"] = 4.into();
        board["resources"][0]["amount"] = (-3).into();
        board["corp"]["credits"] = 5.into();
        assert!(replay(&board).is_none());
        let next = approach(game, timing);
        let g = next.trusted_game();
        assert_eq!(g.corp.credits, 4);
        assert!(g.server("remote1").unwrap().ice[0].rezzed);
        assert_eq!(g.side, trace7_rules::Side::Corp);
        assert_eq!(g.phase_name(), "choice");
    }

    #[test]
    fn a_prepared_ability_requires_a_matching_cost_on_the_bound_departing_copy() {
        let (m, game, links, uid) = movement(false);
        let mut board = json!({
            "eventCount":5,"logCount":8,"corp":{"credits":11},
            "events":[{"kind":"trash","side":"corp","zone":"installed","id":"charlotte_cacador","uid":uid,"at":6,"from":"remote1"},
                {"kind":"successfulRun","at":8}],
            "resources":[{"side":"corp","kind":"credits","amount":3,"owner":7}],
            "boardReceipts":[{"kind":"counter","uid":uid,"counter":"advancement","amount":-1,"at":5}]
        });
        let replay = |b: &Value| prepared(&m, &game, &Timing::smart(), &links, b);
        let timing = replay(&board).unwrap();
        for (field, value) in [
            ("sourceUid", json!("other")),
            ("sourceId", json!("ice_wall")),
            ("identity", json!("the_syndicate_profit_over_principle")),
        ] {
            let mut changed = board.clone();
            changed["resources"][0][field] = value;
            assert!(replay(&changed).is_none());
        }
        let mut changed = board.clone();
        changed["events"][1]["outcome"] = json!({"kind":"success","server":"hq"});
        assert!(replay(&changed).is_none());
        changed["events"][1]["outcome"]["server"] = "remote1".into();
        assert!(replay(&changed).is_some());
        board["boardReceipts"][0]["amount"] = (-2).into();
        assert!(replay(&board).is_none());
        board["boardReceipts"][0]["amount"] = (-1).into();
        board["boardReceipts"][0]["at"] = 4.into();
        assert!(replay(&board).is_none());
        board["boardReceipts"][0]["at"] = 5.into();
        board["events"][0]["uid"] = "different".into();
        board["boardReceipts"][0]["uid"] = "different".into();
        assert!(replay(&board).is_none());
        let next = approach(game, timing);
        let g = next.trusted_game();
        assert_eq!(g.corp.credits, 11);
        assert!(g.server("remote1").unwrap().root.is_empty());
    }

    #[test]
    fn old_free_grip_install_needs_the_only_legal_pick_and_its_bound_hand_event() {
        for (name, extra) in [
            ("self_modifying_code", false),
            ("self_modifying_code", true),
            ("cleaver", false),
        ] {
            let mut g = duplicate_deal();
            g.side = Runner;
            g.active = Runner;
            g.phase = Phase::Action;
            g.runner.clicks = 4;
            g.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
            g.runner.hand[0].id = id(name).unwrap();
            if extra {
                g.runner.hand[1].id = id(name).unwrap();
            }
            let source = g.runner.identity.uid;
            let target = g.runner.hand[0].uid;
            let handle = g.uid(target);
            let mut m = ManualMatch::opened(g);
            let mut timing = Timing::smart();
            timing.configure(&mut m);
            let run = m
                .menu(Runner)
                .iter()
                .position(|a| *a == Action::Run("hq".into()))
                .unwrap();
            m.apply(Runner, m.revision(), run).unwrap();
            timing.settle(&mut m).unwrap();
            let g = m.trusted_game();
            let mut links = Bindings::default();
            let mut prior = snapshot(g);
            prior["logCount"] = 2.into();
            prior.as_object_mut().unwrap().remove("eventCount");
            links.verify(g, &prior).unwrap();
            let played = json!({"kind":"ability","actor":"runner",
                "source":{"uid":g.uid(source),"id":g.runner.identity.id.name()}});
            let mut board = json!({"logCount":3,"events":[{
                "kind":"install","side":"runner","source":g.runner.identity.id.name(),
                "id":name,"zone":"hand","uid":handle,"handUid":handle,"at":3
            }]});
            let activate = m
                .menu(Runner)
                .iter()
                .position(|a| matches!(a, Action::Ability {uid, ..} if *uid == source))
                .unwrap();
            m.apply(Runner, m.revision(), activate).unwrap();
            assert!(m.trusted_game().runner.hand.iter().any(|p| p.uid == target));
            let candidate = free_install(&m, &links, &played, &board);
            if extra || name == "cleaver" {
                assert!(candidate.is_none());
                continue;
            }
            assert!(
                candidate
                    .unwrap()
                    .trusted_game()
                    .rig
                    .iter()
                    .any(|p| p.uid == target)
            );
            board["events"][0]["handUid"] = "other".into();
            assert!(free_install(&m, &links, &played, &board).is_none());
            board["events"][0]["handUid"] = handle.into();
            board["events"][0]["at"] = 2.into();
            assert!(free_install(&m, &links, &played, &board).is_none());
        }
    }
}
