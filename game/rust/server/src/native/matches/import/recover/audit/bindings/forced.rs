//! Old Smart recordings could resolve a lone trash target within the
//! operation's play. Current players always get the loss review. Reconcile
//! only the archived step, using its pre-existing physical card bindings.
use super::{Bindings, Side, Value};
use trace7_live::manual::ManualMatch;
use trace7_rules::{Action, Phase};

impl Bindings {
    pub(in super::super) fn forced_trash(
        &self,
        game: &ManualMatch,
        actor: Side,
        board: &Value,
    ) -> Option<usize> {
        let g = game.trusted_game();
        let prompt = g.prompt?;
        let [Action::Select(target)] = game.menu(actor) else {
            return None;
        };
        if actor != Side::Corp
            || g.side != actor
            || g.phase != Phase::Choice
            || !g.automation().smart(actor)
            || prompt.owner != actor
            || prompt.event.is_some()
            || g.legal_actions() != game.menu(actor)
            || board["phase"] != "action"
            || board["active"] != actor.name()
            || board["decision"] != actor.name()
        {
            return None;
        }

        // Only this transaction can supply the answer. Bind the active
        // installation before trashing changes its zone and handle.
        let [play, loss, resolve] = self.fresh(board)? else {
            return None;
        };
        if play["kind"] != "play"
            || play["side"] != actor.name()
            || play["zone"] != "hand"
            || self.active_copy(play, &g.corp.resolving)? != prompt.source
            || loss["kind"] != "trash"
            || loss["side"] != Side::Runner.name()
            || loss["zone"] != "installed"
            || self.active_copy(loss, &g.rig)? != *target
            || resolve["kind"] != "resolve"
            || resolve["side"] != actor.name()
            || resolve["destination"] != "discard"
            || resolve["uid"] != play["uid"]
            || resolve["id"] != play["id"]
        {
            return None;
        }
        // The only legal action targets the exact recorded loss. The
        // forced-pick caption can be reworded or absent. The candidate
        // still has to settle and pass the full position comparison.
        Some(0)
    }
}

#[test]
fn an_omitted_loss_review_requires_the_exact_play_target_and_fresh_events() {
    use super::{duplicate_deal, snapshot};
    use Side::Corp;
    use serde_json::json;
    use trace7_rules::id;

    let mut g = duplicate_deal();
    g.side = Corp;
    g.active = Corp;
    g.phase = Phase::Action;
    g.corp.clicks = 3;
    g.runner.tags = 1;
    g.corp.hand[0].id = id("retribution").unwrap();
    let source = g.handle(&g.corp.hand[0]);
    let mut rig = g.runner.hand.pop().unwrap();
    rig.id = id("corroder").unwrap();
    rig.faceup = true;
    let target = g.handle(&rig);
    let copy = rig.uid;
    // Same title in another zone is not evidence for this installation.
    g.runner.hand[0].id = rig.id;
    let other = g.handle(&g.runner.hand[0]);
    g.rig.push(rig);
    let mut links = Bindings::default();
    let mut before = snapshot(&g);
    before["logCount"] = 10.into();
    before.as_object_mut().unwrap().remove("eventCount");
    links.verify(&g, &before).unwrap();
    let operation = g.corp.hand[0].uid;
    let play = |state| {
        let mut m = ManualMatch::opened(state);
        let index = m
            .menu(Corp)
            .iter()
            .position(|a| matches!(a, Action::Play { uid, .. } if *uid == operation))
            .unwrap();
        m.apply(Corp, m.revision(), index).unwrap();
        m
    };
    let mut m = play(g.clone());
    assert_eq!(m.menu(Corp), [Action::Select(copy)]);
    let board = json!({
        "phase":"action","decision":"corp","active":"corp","logCount":13,
        "events":[
            {"kind":"play","zone":"hand","side":"corp","id":"retribution","uid":source,"at":11},
            {"kind":"trash","zone":"installed","side":"runner","id":"corroder","uid":target,"at":13},
            {"kind":"resolve","destination":"discard","side":"corp","id":"retribution","uid":source,"at":13}
        ]
    });
    let mut manual = m.clone();
    manual.set_priority([true, false], false, false);
    assert_eq!(links.forced_trash(&manual, Corp, &board), None);
    let mut duplicate = g.runner.hand.remove(0);
    duplicate.faceup = true;
    g.rig.push(duplicate);
    let multi = play(g);
    assert_eq!(multi.menu(Corp).len(), 2);
    assert_eq!(links.forced_trash(&multi, Corp, &board), None);

    let mut translated = board.clone();
    translated["logMessages"] = json!([{"message":{"key":"Reworded"}}]);
    assert_eq!(links.forced_trash(&m, Corp, &translated), Some(0));
    for (path, value) in [
        ("/events/0/uid", "another operation".into()),
        ("/events/1/zone", "hand".into()),
        ("/events/1", Value::Null),
        ("/events/1/uid", other.into()),
        ("/events/1/at", 10.into()),
        ("/events/2/uid", "different operation".into()),
        ("/phase", "choice".into()),
    ] {
        let mut wrong = board.clone();
        *wrong.pointer_mut(path).unwrap() = value;
        assert_eq!(links.forced_trash(&m, Corp, &wrong), None, "{path}");
    }
    assert_eq!(m.menu(Corp), [Action::Select(copy)]);
    let i = links.forced_trash(&m, Corp, &board).unwrap();
    m.apply_automatic(Corp, m.revision(), i).unwrap();
    assert!(
        m.trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == copy)
    );
    assert_eq!(links.forced_trash(&m, Corp, &board), None);
}
