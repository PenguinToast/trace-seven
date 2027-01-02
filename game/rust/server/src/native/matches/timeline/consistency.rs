//! Check every offer in the native fixture corpus, including choices the
//! script did not take. A signed key identifies a command. Only the public
//! operands shared by two projections are required to agree.
use super::{Command, ManualMatch, Match, Resolution, Side, Timing, Value, board};
use trace7_live::manual::{AccessDecision, Action, Reply, RowOperation, observation::Offer};

pub(in crate::native::matches) fn check(
    table: &Match,
    game: &ManualMatch,
    seat: Side,
    timing: &Timing,
    view: &Value,
) -> Vec<Value> {
    let actions = game.menu(seat);
    let g = game.trusted_game();
    let displayed = view["actions"].as_array().expect("seat menu");
    if seat != g.side || g.is_finished() {
        assert!(
            actions.is_empty() && displayed.is_empty(),
            "peer received actor menu"
        );
        return Vec::new();
    }
    assert!(game.observation(seat.other()).is_err());
    let observation = game.observation(seat).unwrap();
    assert_eq!(observation.offers.len(), actions.len());
    let signed = board::SignedMenu::new(table, game, seat);
    let peer = board::SignedMenu::new(table, game, seat.other());
    // Use a different presentation of this exact parent. The same authorization
    // must still name the same action and the same observed terms.
    let reverse: Vec<_> = actions.iter().rev().cloned().collect();
    let reordered = board::SignedMenu::reordered(table, game, seat, &reverse);
    let reversed = g.observe(seat, &reverse).unwrap();
    let indices = timing.player_indices(game, seat).collect::<Vec<_>>();
    assert_eq!(indices.len(), displayed.len());
    for (offer, i) in displayed.iter().zip(indices) {
        let key = offer["key"].as_str().unwrap();
        assert_eq!(signed.authorize(key).unwrap(), i);
        assert!(peer.authorize(key).is_err());
    }
    let rows = board::menu(table, game, seat);
    assert_eq!(rows.len(), actions.len());
    let mut moves = Vec::new();
    for (i, action) in actions.iter().enumerate() {
        let key = rows[i]["key"].as_str().unwrap();
        let resolved = signed.authorize(key).expect("signed choice ambiguous");
        assert_eq!(action, &actions[resolved]);
        let other = reordered.authorize(key).unwrap();
        assert_eq!(action, &reverse[other]);
        assert_eq!(
            observation.offers[i], reversed.offers[other],
            "observation depends on ordering of {action:?}"
        );
        let command =
            Command::select(&super::super::plan::Choice::single(game, seat, resolved).unwrap())
                .unwrap();
        let saved = serde_json::to_vec(&command).unwrap();
        let recorded: Command = serde_json::from_slice(&saved).unwrap();
        let live = command.describe(seat, game, None);
        let replay = recorded.materialize(seat, game, None, Resolution::RecordedMove);
        assert_eq!(live.actor_message(), replay.actor_message(), "{action:?}");
        let movement = replay.recorded_movement();
        if let Some(detail) = live.recorded_movement() {
            assert_eq!(Some(&detail), movement.as_ref(), "{action:?}");
        }
        if let Some(m) = &movement {
            assert_eq!(m["actor"], seat.name());
            assert!(m.get("key").is_none() && m.get("menu").is_none());
        }
        terms(
            g,
            action,
            &observation.offers[i],
            &rows[i],
            movement.as_ref().unwrap_or(&Value::Null),
        );
        moves.extend(movement);
    }
    moves
}

fn terms(g: &trace7_live::manual::Game, a: &Action, o: &Offer, live: &Value, m: &Value) {
    use trace7_live::manual::{RunChoice, observation::Toll};
    if g.reply(a).is_some()
        || matches!(
            a,
            Action::Select(_)
                | Action::Runner(_)
                | Action::CorpChoice(_)
                | Action::Encounter(RunChoice::Spend(_) | RunChoice::Pay(_))
        )
    {
        let (credits, clicks) = g.selected_price(a);
        // A fixed destination can advertise an install estimate until
        // the replacement review commits its final charge.
        let shown = g.fixed_install(a).map(|(_, _, fee)| fee).or(credits);
        assert_eq!(o.credit_cost, i64::from(shown.unwrap_or_default()), "{a:?}");
        assert_eq!(o.click_cost, i64::from(clicks.unwrap_or_default()), "{a:?}");
        if g.prevention.is_none()
            && let Some(branch) = g.answer_branch(a)
        {
            assert_eq!(o.credit_cost, i64::from(branch.price.credits), "{a:?}");
            assert_eq!(o.click_cost, i64::from(branch.price.clicks), "{a:?}");
            assert_eq!(o.counters_spent, i64::from(branch.price.power), "{a:?}");
        }
        if let Some(Toll::LoseClicks(n)) = o.toll {
            assert_eq!(clicks, None, "{a:?}");
            match a {
                Action::Encounter(RunChoice::Spend(count)) => {
                    assert_eq!(n, *count);
                    assert!(g.encounter_click_loss(n));
                    assert!(live.get("clickCost").is_none());
                }
                _ => assert_eq!(g.answer_branch(a).unwrap().click_loss(), n, "{a:?}"),
            }
        }
    }
    // Replay records the commitment on this edge. The offer may also
    // advertise a later bill for a proposed move or a split install allowance.
    if matches!(
        a,
        Action::Play { .. }
            | Action::Rez { .. }
            | Action::Advance(_)
            | Action::Trash { .. }
            | Action::Run(_)
            | Action::Runner(trace7_live::manual::RunnerChoice::Run(_))
            | Action::Ability { .. }
            | Action::Install { .. }
    ) && !matches!(m["kind"].as_str(), Some("break" | "counter-pump"))
    {
        let (credits, clicks) = g.selected_price(a);
        assert_eq!(m["credits"], serde_json::json!(credits), "{a:?}");
        assert_eq!(m["clicks"], serde_json::json!(clicks), "{a:?}");
    }
    if let Some(row) = g.row_choice(a) {
        assert_eq!(o.sub_operation, Some(row.operation.public()));
        match row.operation {
            RowOperation::Fire | RowOperation::Break => {
                assert_eq!(m["effect"], row.operation.key(), "{a:?}");
                assert_eq!(m["index"], row.index);
            }
            op => {
                assert_eq!(m["mode"], op.key());
                assert_eq!(m["amount"], row.index + 1);
            }
        }
        match row.operation {
            RowOperation::Order => assert_eq!(live["orderSub"], row.index),
            RowOperation::Break => assert_eq!(live["subIndex"], row.index),
            RowOperation::Keep(uid) => {
                assert_eq!(live["exceptSub"], row.index);
                let handle = g.handle(g.piece(uid).unwrap());
                assert_eq!(m["rowBreaker"]["uid"], handle);
                assert_eq!(o.card.as_ref(), Some(&handle));
            }
            RowOperation::Fire | RowOperation::Copy => {
                assert_eq!(live.get("subIndex").unwrap_or(&live["mode"]), row.index)
            }
            RowOperation::KeepPaid(_) => {}
        }
    }
    if let Action::Encounter(c) = a
        && let Some(q) = g.access_quote(*c)
    {
        assert_eq!(live["access"], q.kind(), "{a:?}");
        assert_eq!(m["kind"], q.kind(), "{a:?}");
        if let Some(n) = q.credits() {
            assert_eq!(live["creditCost"], n);
            assert_eq!(o.credit_cost, i64::from(n));
            assert_eq!(m["credits"], n);
        }
        if let AccessDecision::Steal(q) = q {
            assert_eq!(o.click_cost, i64::from(q.due.clicks()));
            assert_eq!(
                m["clicks"].as_u64().unwrap_or_default(),
                u64::from(q.due.clicks())
            );
        }
    }
    if let Some(trace7_rules::cards::behavior::BranchChoice::Purpose(purpose, _)) =
        g.answer_branch(a).map(|b| b.choice)
    {
        assert_eq!(o.pick_purpose, Some(purpose.into()), "{a:?}");
        assert_eq!(live["pickPurpose"], purpose.key(), "{a:?}");
    }
    if let Some((_, scope)) = g.decline_scope(a) {
        assert_eq!(o.decline_scope(), Some(scope));
        assert_eq!(o.mode.as_deref(), Some(scope.mode()));
        assert_eq!(live["mode"], scope.mode());
        assert_eq!(m["mode"], scope.mode());
    }
    if let Some(bid) = g.bid(a) {
        assert_eq!(o.contest, Some(bid.contest));
        assert_eq!(o.amount, Some(i64::from(bid.credits)));
        assert_eq!(m["kind"], "bid");
        assert_eq!(m["contest"], serde_json::json!(bid.contest));
        assert_eq!(m["credits"], bid.credits);
    } else if let Some((mode, _)) = g.printed_choice(a) {
        assert_eq!(m["mode"], mode, "{a:?}");
    } else if let Some(reply) = g.reply(a) {
        let (key, value) = match reply.value().unwrap() {
            trace7_live::manual::ReplyValue::Answer(x) => ("answer", Value::from(x)),
            trace7_live::manual::ReplyValue::Amount(x) => ("amount", Value::from(x)),
            trace7_live::manual::ReplyValue::Mode(x) => ("mode", Value::from(x)),
        };
        assert_eq!(m[key], value, "{a:?}");
        if matches!(reply, Reply::Access(_) | Reply::Deposit(_)) {
            assert!(m.get("instruction").is_none());
            if key == "amount" {
                assert_eq!(o.amount, value.as_i64());
                assert_eq!(live["mode"], value);
            } else {
                assert_eq!(o.answer, value.as_bool());
                assert_eq!(live["answer"], value);
            }
        }
    }
}
