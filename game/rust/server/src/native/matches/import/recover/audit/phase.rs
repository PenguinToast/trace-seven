//! A compacted TS board can say "choice" for a paid window that displayed
//! a disabled preview. Retain the paid window. The next recorded pass or
//! purchase still has to match and execute through the ordinary move reader.
use super::{Action, Boundary, Check, ManualMatch, Position, actor_move};
use trace7_rules::{Game, replay_audit::dormant_start};

impl Boundary {
    /// A queued approach can give the Corp priority twice under the same
    /// "movement" caption. Passing the first window commits that exact
    /// approach, clears the passed ice and steps one slot inward. Require
    /// both the actual queued intent and evidence of that step on this run.
    pub(super) fn before_inward(&self, g: &Game) -> bool {
        use trace7_rules::{
            Side,
            run::{Movement, MovementChoice},
        };
        let Some(r) = &g.run else { return false };
        let recorded = &self.board["run"];
        g.side == Side::Corp
            && g.window() == Some("movement")
            && matches!(
                g.movement_choice(Side::Runner),
                Some(MovementChoice::Queued {
                    choice: Movement::Continue
                })
            )
            && self.phase() == Some("movement")
            && recorded["phase"] == "movement"
            && recorded["server"] == r.server
            && r.position > 1
            && recorded["position"] == r.position - 1
            && recorded["ice"].is_null()
    }

    /// A compacted frame omits timing preferences. A recorded Runner
    /// pass followed by a distinct destination choice on the same server
    /// proves this was paid priority, not a combined movement answer.
    pub(super) fn separate_movement(
        &self,
        pass: Option<&Position>,
        destination: Option<&Position>,
    ) -> Check<bool> {
        // An observed Corp paid window is also conclusive. Keep the
        // Runner's preceding automatic pass distinct from a destination
        // so the archived Corp pass or purchase still has to be played.
        if self.phase() == Some("movement")
            && self.actor() == Some("corp")
            && self.board["run"]["phase"] == "movement"
            && self.following["actor"] == "corp"
            && matches!(
                self.following["kind"].as_str(),
                Some("pass" | "ability" | "rez")
            )
        {
            return Ok(true);
        }
        if self.phase() != Some("movement")
            || self.actor() != Some("runner")
            || self.following["kind"] != "pass"
            || self.following["actor"] != "runner"
        {
            return Ok(false);
        }
        let (Some(pass), Some(destination)) = (pass, destination) else {
            return Ok(false);
        };
        let (_, choice) = actor_move(destination)?;
        if choice["actor"] != "runner"
            || !matches!(choice["kind"].as_str(), Some("approach" | "jack-out"))
        {
            return Ok(false);
        }
        let after = pass.trusted_omni().map_err(|_| "movement pass")?;
        let server = &self.board["run"]["server"];
        Ok(after["phase"] == "movement"
            && after["decision"] == "runner"
            && server.is_string()
            && &after["run"]["server"] == server
            && (choice["kind"] == "jack-out" || &choice["server"] == server))
    }

    /// The same approach question can appear before or after paid priority.
    /// A following pass, rez or activation is evidence the window was still
    /// open. Never interpret an answer as a pass or apply a move here.
    pub(super) fn before_approach_resolution(&self, m: &ManualMatch) -> bool {
        use trace7_rules::visibility::Board;

        let g = m.trusted_game();
        let Some(source) = (Board { g, seat: g.side }).approach_preview() else {
            return false;
        };
        g.run.as_ref().is_some_and(|r| {
            self.board["run"]["server"] == r.server && self.board["run"]["phase"] == r.phase.name()
        }) && self.priority_before_answer(m, source)
    }

    pub(super) fn dormant_start(&self, m: &ManualMatch) -> bool {
        dormant_start(m.trusted_game()).is_some_and(|source| self.priority_before_answer(m, source))
    }

    fn priority_before_answer(&self, m: &ManualMatch, source: &trace7_rules::Piece) -> bool {
        let g = m.trusted_game();
        if !matches!(
            self.following["kind"].as_str(),
            Some("pass" | "rez" | "ability")
        ) {
            return false;
        }
        // Rebind the archived aliases using actual slots. The branch's
        // persistent bindings are checked independently after settlement.
        let mut links = super::Bindings::default();
        let mut paid = self.following.clone();
        let focus = &self.board["focus"];
        focus["id"] == source.id.name()
            && links.verify(g, &self.board).is_ok()
            && focus["uid"]
                .as_str()
                .and_then(|uid| links.account(uid))
                .is_some_and(|uid| uid == g.handle(source))
            && if paid["kind"] == "pass" {
                paid["actor"] == g.side.name() && m.menu(g.side).contains(&Action::Continue)
            } else {
                links.resolve(&mut paid).is_ok()
                    && trace7_live::manual::import::playback_priority_offer(m, &paid)
            }
    }

    /// A compacted "choice" can show either a paid-window preview or the
    /// actual question after both passes. An already refilled, public bank
    /// distinguishes those positions even when the source is identical.
    /// This only lets settlement reach the real question. The move must
    /// still bind every handle and reproduce the exact counters there.
    pub(super) fn before_start_resolution(&self, g: &Game) -> bool {
        use trace7_rules::{Phase, Piece, Side, cards::bonuses::Balance, definition};

        let Some(q) = g.start_question() else {
            return false;
        };
        if g.phase != Phase::Start
            || !matches!(self.following["kind"].as_str(), Some("select" | "choice"))
            || !g.piece(q.source).is_some_and(|p| {
                self.board["focus"]["id"] == p.id.name()
                    && self.following["source"]["id"] == p.id.name()
            })
        {
            return true;
        }
        let refilled = |p: &Piece, face: &serde_json::Value| {
            if face["id"] != p.id.name() || g.suppressed(p.uid) {
                return false;
            }
            let Some(Balance::Fixed(limit)) = definition(p.id).and_then(|d| d.recurring_credits())
            else {
                return false;
            };
            p.credits < limit && face["counters"]["credit"] == limit
        };
        match g.active {
            Side::Runner => !g
                .rig
                .iter()
                .filter(|p| p.host.is_none())
                .enumerate()
                .any(|(i, p)| p.faceup && refilled(p, &self.board["rig"][i])),
            Side::Corp => !g.servers.iter().enumerate().any(|(i, s)| {
                let server = &self.board["servers"][i];
                server["id"] == s.id
                    && s.root
                        .iter()
                        .filter(|p| p.host.is_none())
                        .enumerate()
                        .any(|(j, p)| {
                            p.rezzed
                                && server["root"][j]["rezzed"] == true
                                && refilled(p, &server["root"][j])
                        })
            }),
        }
    }
}

#[test]
fn a_queued_approach_can_reach_an_inward_rez_only_after_committing_its_destination() {
    use serde_json::json;
    use trace7_rules::{Phase, Side, id, run};

    let mut g = super::bindings::duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.manual_windows = [false; 2];
    run::set_smart(&mut g, true, [true; 2]);
    for _ in 0..2 {
        let mut p = g.corp.hand.pop().unwrap();
        p.id = id("ice_wall").unwrap();
        g.server_mut("hq").unwrap().ice.push(p);
    }
    let mut root = g.corp.hand.pop().unwrap();
    root.id = id("anoetic_void").unwrap();
    let uid = root.uid;
    g.server_mut("hq").unwrap().root.push(root);
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..12 {
        if run::combined_movement(&g) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert!(run::combined_movement(&g));
    let mut b = Boundary {
        board: json!({"phase":"movement", "decision":"corp",
            "run":{"phase":"movement", "server":"hq", "position":1}}),
        following: json!({"actor":"corp", "kind":"rez", "card":{"id":"anoetic_void"}}),
    };
    assert!(!b.before_inward(&g));
    g.apply(Action::Continue).unwrap();
    let rez = |a: &Action| matches!(a, Action::Rez { uid: target, .. } if *target == uid);
    assert!(!g.actions().iter().any(rez));
    assert!(b.before_inward(&g));
    assert!(!b.stop(&ManualMatch::opened(g.clone())));
    b.board["run"]["position"] = json!(2);
    assert!(!b.before_inward(&g));
    assert!(b.stop(&ManualMatch::opened(g.clone())));
    b.board["run"]["position"] = json!(1);
    b.board["run"]["server"] = json!("rd");
    assert!(!b.before_inward(&g));
    b.board["run"]["server"] = json!("hq");
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.window(), Some("inward"));
    g.apply(Action::Continue).unwrap();
    assert!(b.stop(&ManualMatch::opened(g.clone())));
    assert!(g.actions().iter().any(rez));
}

#[test]
fn only_a_refilled_public_account_distinguishes_a_real_question_from_its_preview() {
    use serde_json::json;
    use trace7_rules::{Phase, Side::Corp, id};
    let mut g = super::bindings::duplicate_deal();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Start;
    g.manual_windows = [false; 2];
    g.set_start_smart([true; 2]);
    for name in ["descent", "mahkota_langit_grid"] {
        let mut p = g.corp.hand.pop().unwrap();
        p.id = id(name).unwrap();
        p.rezzed = true;
        let server = g.server_mut("hq").unwrap();
        if name == "descent" {
            server.ice.push(p);
        } else {
            server.root.push(p);
        }
    }
    let mut b = Boundary {
        board: super::bindings::snapshot(&g),
        following: json!({"kind":"choice", "source":{"id":"descent"}}),
    };
    b.board["focus"] = json!({"id":"descent"});
    let i = g.servers.iter().position(|s| s.id == "hq").unwrap();
    assert!(b.before_start_resolution(&g));
    b.board["servers"][i]["root"][0]["counters"] = json!({"credit": 2});
    assert!(!b.before_start_resolution(&g));
    b.board["servers"][i]["root"][0]["counters"]["credit"] = json!(1);
    assert!(b.before_start_resolution(&g));
    b.board["servers"][i]["root"][0]["counters"]["credit"] = json!(2);
    b.following = json!({"kind":"pass"});
    assert!(b.before_start_resolution(&g));
}

#[test]
fn a_paid_action_keeps_the_approach_preview_without_answering_the_question() {
    use super::bindings::{duplicate_deal, snapshot};
    use serde_json::json;
    use trace7_rules::{Phase, Server, Side, id, run};

    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.manual_windows = [false; 2];
    run::set_smart(&mut g, true, [true; 2]);
    // A visible question may still be unaffordable. The Corp can take
    // other actions, including a free rez, before deciding or passing.
    g.corp.credits = 0;
    g.servers.push(Server {
        id: "remote1".into(),
        root: vec![],
        ice: vec![],
    });
    for (name, rezzed) in [("anoetic_void", true), ("spin_doctor", false)] {
        let mut p = g.corp.hand.pop().unwrap();
        p.id = id(name).unwrap();
        p.rezzed = rezzed;
        g.server_mut("remote1").unwrap().root.push(p);
    }
    let mut m = ManualMatch::opened(g);
    let act = |m: &mut ManualMatch, action| {
        let seat = m.trusted_game().side;
        let i = m.menu(seat).iter().position(|a| *a == action).unwrap();
        m.apply(seat, m.revision(), i).unwrap();
    };
    act(&mut m, Action::Run("remote1".into()));
    for _ in 0..12 {
        if run::early(m.trusted_game()).is_some() {
            break;
        }
        act(&mut m, Action::Continue);
    }

    let g = m.trusted_game();
    let mut board = snapshot(g);
    let site = board["servers"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["id"] == "remote1")
        .unwrap();
    site["root"][1]["uid"] = "recorded".into();
    let paid = json!({"actor":"corp","kind":"rez","credits":0,
        "card":{"id":"spin_doctor","uid":"recorded"}});
    let mut b = Boundary {
        board,
        following: paid.clone(),
    };
    assert_eq!(g.side, Side::Corp);
    assert_eq!(b.phase(), Some("choice"));
    assert!(b.stop(&m));
    b.following["credits"] = 1.into();
    assert!(!b.stop(&m));
    b.following = paid.clone();
    b.following["card"]["uid"] = "absent".into();
    assert!(!b.stop(&m));
    b.following["card"].as_object_mut().unwrap().remove("uid");
    assert!(!b.stop(&m));
    b.following = json!({"actor":"corp","kind":"choice","answer":false});
    assert!(!b.stop(&m));
    b.following = paid;
    b.board["focus"]["uid"] = "other".into();
    assert!(!b.stop(&m));
    assert!(!g.server("remote1").unwrap().root[1].rezzed);
}

#[test]
fn a_disabled_early_preview_cannot_authorize_an_answer_or_a_different_source() {
    use serde_json::json;
    use trace7_rules::{Phase, Side::Corp, id};
    let mut g = super::bindings::duplicate_deal();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Start;
    let name = "au_co_the_gold_standard_in_clones";
    g.corp.identity.id = id(name).unwrap();
    let mut doctor = g.corp.hand.pop().unwrap();
    doctor.id = id("spin_doctor").unwrap();
    doctor.rezzed = true;
    let ability = json!({"actor":"corp", "kind":"ability",
        "source":{"id":"spin_doctor","uid":g.handle(&doctor)}});
    g.servers.push(trace7_rules::Server {
        id: "remote1".into(),
        root: vec![doctor],
        ice: vec![],
    });
    g.corp.discard.push(g.corp.hand.pop().unwrap());
    let mut board = super::bindings::snapshot(&g);
    board["focus"] = board["corp"]["identity"].clone();
    let pass = json!({"actor":"corp", "kind":"pass"});
    let mut b = Boundary {
        board,
        following: pass.clone(),
    };
    let game = ManualMatch::opened(g.clone());
    assert!(b.dormant_start(&game));
    b.following = ability;
    assert!(b.dormant_start(&game));
    b.following = json!({"actor":"corp","kind":"choice","answer":true});
    assert!(!b.dormant_start(&game));
    b.following = pass;
    b.board["focus"]["uid"] = json!("b");
    assert!(!b.dormant_start(&game));
    g.corp.identity.power = 2;
    assert!(dormant_start(&g).is_none());
}
