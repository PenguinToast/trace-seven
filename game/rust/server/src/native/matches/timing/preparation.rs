//! Private, one-use answers. An offer is signed for one live seat, branch
//! and position. Store digests of the exact offer and paid window so a
//! resumed decision never depends on an old menu index or ability slot.
use super::super::signing_key;
use super::{
    INVALID, ManualMatch, Match, Offer, Result, SIDES, Side, Timing, approach, priority::Decision,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use trace7_entropy::tag;
use trace7_live::manual::priority::PaidWindow;
use trace7_live::manual::{Action, Game, view};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum When {
    Continue,
    Pass,
    Act,
    Rez(u32),
    Resolve,
    Direct,
}

impl When {
    fn label(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Pass => "pass",
            Self::Act => "act",
            Self::Rez(_) => "rez",
            Self::Resolve => "resolve",
            Self::Direct => "respond",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Play {
    Pass,
    Activate(Offer),
}

impl Play {
    fn resolve(self, g: &Game, menu: &[Action]) -> Option<usize> {
        let mut matches = menu.iter().enumerate().filter(|(_, action)| match self {
            Self::Pass => **action == Action::Continue,
            Self::Activate(quote) => **action != Action::Continue && Offer::new(g, action) == quote,
        });
        let (i, _) = matches.next()?;
        matches.next().is_none().then_some(i)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Prepared {
    when: When,
    window: PaidWindow,
    serial: u32,
    quote: Option<[u8; 32]>,
    // None means explicitly request priority, including as a bluff.
    play: Option<Play>,
    follow_up: bool,
}

impl Prepared {
    pub(super) fn window(&self) -> PaidWindow {
        self.window
    }

    fn key(&self, m: &Match, side: Side) -> String {
        let terms = serde_json::to_vec(self).expect("typed preparation");
        let sig = tag(
            signing_key(),
            b"prepare",
            &[
                m.id.as_bytes(),
                &m.branch.to_be_bytes(),
                &m.head.to_be_bytes(),
                side.name().as_bytes(),
                &terms,
            ],
        );
        format!("prepare/{}.{}", m.head, URL_SAFE_NO_PAD.encode(sig))
    }

    fn same(&self, candidate: &Self) -> bool {
        self.window == candidate.window
            && self.play == candidate.play
            && (self.play.is_none() || self.quote == candidate.quote)
    }

    // A play is only valid after intervening passes. If the opponent
    // changes the board, preserve the chance to respond, never the spend.
    fn retain(&mut self, g: &Game, owner: Side, pass: bool) -> bool {
        if self.follow_up && g.paid_window().is_none() {
            return true;
        }
        if g.side == owner {
            return false;
        }
        if g.movement_decision() && self.when == When::Continue {
            return pass;
        }
        let Some(window) = g.paid_window() else {
            return false;
        };
        if pass {
            return self.when != When::Act;
        }
        if window != self.window || self.play == Some(Play::Pass) {
            return false;
        }
        self.follow_up = true;
        if !matches!(self.when, When::Rez(_)) {
            self.play = None;
            self.quote = None;
        }
        true
    }
}

struct Menu {
    when: When,
    prompt: Value,
    selected: Option<String>,
    options: Vec<(String, Prepared)>,
}

fn button(kind: &str, label: &str) -> Value {
    json!({"kind":kind,"labelMessage":{"key":label}})
}

fn ice(g: &Game, window: PaidWindow) -> Option<u32> {
    let run = g.run.as_ref()?;
    if window == PaidWindow::Inward {
        return Some(
            g.server(&run.server)?
                .ice
                .get(run.position.checked_sub(1)?)?
                .uid,
        );
    }
    run.ice
}

fn target(g: &Game, side: Side, pending: Option<&Prepared>) -> Option<(Game, PaidWindow, When)> {
    if g.side == side || g.is_finished() || g.combined() || g.queued_answer_for(side) {
        return None;
    }
    if g.paid_window().is_none()
        && let Some(p) = pending.filter(|p| p.follow_up)
    {
        return Some((g.clone(), p.window, When::Resolve));
    }
    if g.movement_decision()
        && g.paid_window() != Some(PaidWindow::Inward)
        && g.side == Side::Runner
        && let Some(next) = g.prepare_approach()
    {
        let window = next.paid_window()?;
        return Some((next, window, When::Continue));
    }
    let window = g.paid_window()?;
    if window == PaidWindow::EncounterIce
        && (g.encounter_target().is_none()
            && g.run
                .as_ref()
                .and_then(|r| r.replacement_in_place(g))
                .is_none())
    {
        return None;
    }
    if window == PaidWindow::Inward
        && (side == Side::Runner && g.passed
            || pending.is_some_and(|p| p.window == PaidWindow::ApproachIce))
        && let Some(next) = g
            .prepare_approach()
            .filter(|n| n.paid_window() == Some(PaidWindow::ApproachIce))
    {
        return Some((next, PaidWindow::ApproachIce, When::Pass));
    }
    let rez = ice(g, window).filter(|&uid| {
        side == Side::Runner
            && window == PaidWindow::ApproachIce
            && g.piece(uid).is_some_and(|p| !p.rezzed)
    });
    let when = if let Some(uid) =
        rez.filter(|&uid| g.passed || pending.is_some_and(|p| p.when == When::Rez(uid)))
    {
        When::Rez(uid)
    } else if g.passed {
        When::Act
    } else {
        When::Pass
    };
    Some((g.clone(), window, when))
}

impl Timing {
    /// A branch change restores the menu and preferences, never a private
    /// intent made against the old line. Override the saved point if needed.
    pub(in super::super) fn after_rewind(&mut self) -> Option<Self> {
        let mut changed = false;
        for s in &mut self.0 {
            changed |= s.prepared.take().is_some();
            changed |= s.approach.take().is_some();
        }
        changed.then(|| self.clone())
    }

    pub(in super::super) fn can_request(&self, side: Side) -> bool {
        !self.0[side as usize].closed && !self.requested()
    }

    pub(in super::super) fn requested(&self) -> bool {
        self.responding().is_some()
    }

    fn responding(&self) -> Option<Side> {
        SIDES.into_iter().find(|&side| {
            self.0[side as usize]
                .prepared
                .as_ref()
                .is_some_and(|p| p.when == When::Direct)
        })
    }

    /// Resolve the window and quote its legal actions before signing or
    /// rendering. Conditional questions can only request priority.
    fn forecast(
        &self,
        m: &Match,
        game: &ManualMatch,
        side: Side,
    ) -> Option<(Game, Prepared, Vec<Action>)> {
        if !m.can_respond() || self.requested() || m.queued_for(side) {
            return None;
        }
        let seat = &self.0[side as usize];
        let pending = seat.prepared.as_ref();
        let (mut g, window, when) = target(game.trusted_game(), side, pending)?;
        if !seat.smart(window)
            || (when == When::Continue
                && window == PaidWindow::ApproachIce
                && !seat.smart(PaidWindow::Inward))
        {
            return None;
        }
        g.side = side;
        g.passed = side != g.active;
        let conditional = matches!(when, When::Rez(_) | When::Act | When::Resolve);
        let actions = if conditional { vec![] } else { g.actions() };
        let quote = if conditional {
            None
        } else {
            Some(approach::signature(&g, &actions)?)
        };
        let template = Prepared {
            when,
            window,
            serial: g.serial,
            quote,
            play: None,
            follow_up: false,
        };
        Some((g, template, actions))
    }

    fn menu(&self, m: &Match, game: &ManualMatch, side: Side) -> Option<Menu> {
        let (g, template, actions) = self.forecast(m, game, side)?;
        let pending = self.0[side as usize].prepared.as_ref();
        let when = template.when;
        let window = template.window;
        let uid = ice(&g, window);
        let mut options = vec![];
        let mut rows = vec![];
        let mut selected = None;
        let mut add = |play, mut row: Value| {
            let p = Prepared {
                play,
                ..template.clone()
            };
            let key = p.key(m, side);
            if pending.is_some_and(|prior| prior.same(&p)) {
                selected = Some(key.clone());
            }
            row["key"] = key.clone().into();
            options.push((key, p));
            rows.push(row);
        };
        if template.quote.is_some() {
            let live_subs = side == Side::Runner
                && window == PaidWindow::EncounterIce
                && g.run
                    .as_ref()
                    .is_some_and(|r| r.subs.iter().any(|s| !s.broken && !s.fired));
            if !live_subs && actions.contains(&Action::Continue) {
                let leave = side == Side::Corp
                    && window == PaidWindow::ApproachIce
                    && uid.and_then(|u| g.piece(u)).is_some_and(|p| !p.rezzed);
                add(
                    Some(Play::Pass),
                    button(
                        "continue",
                        if leave {
                            "Leave unrezzed"
                        } else {
                            "Pass priority"
                        },
                    ),
                );
            }
            for a in actions {
                if !g.action_terms(&a).preparable(&g) {
                    continue;
                }
                // A prepared action is a single activation. The ordinary
                // encounter menu owns all voluntary batch plans.
                let mut row = view::action(&g, &a);
                row.as_object_mut()?.remove("breakQuote");
                add(Some(Play::Activate(Offer::new(&g, &a))), row);
            }
        }
        add(None, button("ask", "Ask me"));
        if when == When::Resolve && selected.is_none() {
            return None;
        }
        let mut prompt = json!({"window":window,"when":when.label(),"actions":rows});
        if let Some(uid) = uid {
            prompt["ice"] = g.uid(uid).into();
        }
        Some(Menu {
            when,
            prompt,
            selected,
            options,
        })
    }

    pub(in super::super) fn expose_preparation(
        &self,
        m: &Match,
        game: &ManualMatch,
        side: Side,
        out: &mut Value,
    ) {
        if let Some(responder) = self.responding()
            && game.trusted_game().paid_window() == Some(PaidWindow::Response)
        {
            out["responding"] = responder.name().into();
        }
        if let Some(menu) = self.menu(m, game, side) {
            out["prepare"] = menu.prompt;
            if let Some(key) = menu.selected {
                out["prepared"] = key.into();
            }
        }
    }

    pub(in super::super) fn prepare(
        &mut self,
        m: &Match,
        game: &ManualMatch,
        side: Side,
        key: &str,
    ) -> Result<()> {
        let menu = self.menu(m, game, side).ok_or(INVALID)?;
        let choice = if key == "prepare/cancel" && menu.selected.is_some() {
            None
        } else {
            if menu.when == When::Resolve {
                return Err(INVALID.into());
            }
            let mut matched = menu
                .options
                .into_iter()
                .filter(|(k, _)| bool::from(k.as_bytes().ct_eq(key.as_bytes())));
            let (_, p) = matched.next().ok_or(INVALID)?;
            if matched.next().is_some() {
                return Err(INVALID.into());
            }
            Some(p)
        };
        self.0[side as usize].prepared = choice;
        Ok(())
    }

    /// A private preference update may arrive while the opponent still
    /// holds priority. Withdraw a stale activation for good, but keep the
    /// owner's request to stop. Never apply the change to a prepared pass.
    pub(in super::super) fn recheck_preparation(
        &mut self,
        m: &Match,
        game: &ManualMatch,
        side: Side,
    ) {
        let Some(p) = &self.0[side as usize].prepared else {
            return;
        };
        let Some(play @ Play::Activate(_)) = p.play else {
            return;
        };
        let valid = if p.when == When::Direct {
            // A response has already reopened this window. Project just
            // the remaining pass as in the original combined menu.
            let mut g = game.trusted_game().clone();
            g.side = side;
            g.passed = true;
            play.resolve(&g, &g.actions())
        } else {
            self.forecast(m, game, side)
                .and_then(|(g, _, menu)| play.resolve(&g, &menu))
        };
        if valid.is_none()
            && let Some(p) = &mut self.0[side as usize].prepared
        {
            p.play = None;
            p.quote = None;
        }
    }

    pub(in super::super) fn respond(
        &mut self,
        game: &mut ManualMatch,
        side: Side,
        play: Option<Offer>,
    ) -> Result<()> {
        if !self.can_request(side) {
            return Err(INVALID.into());
        }
        game.reopen_response(side)?;
        let g = game.trusted_game();
        let active = g.active;
        self.0[side as usize].prepared = Some(Prepared {
            when: When::Direct,
            window: PaidWindow::Response,
            serial: g.serial,
            quote: None,
            play: play.map(Play::Activate),
            follow_up: false,
        });
        if self.0[active as usize].smart(PaidWindow::Response) {
            let pass = game
                .menu(active)
                .iter()
                .position(|a| *a == Action::Continue)
                .ok_or(INVALID)?;
            game.apply_automatic(active, game.revision(), pass)?;
        }
        self.settle(game)?;
        if game.trusted_game().combined() {
            self.0[side as usize].closed = true;
        }
        Ok(())
    }

    pub(in super::super) fn before_choice(
        &mut self,
        game: &ManualMatch,
        index: usize,
    ) -> Result<()> {
        let g = game.trusted_game();
        if self.0.iter().all(|s| s.prepared.is_none()) {
            return Ok(());
        }
        let a = game.menu(g.side).get(index).ok_or(INVALID)?;
        let pass = *a == Action::Continue || g.early_answer(a);
        for owner in SIDES {
            let seat = &mut self.0[owner as usize];
            if let Some(p) = &mut seat.prepared
                && !p.retain(g, owner, pass)
            {
                seat.prepared = None;
            }
        }
        Ok(())
    }

    // Resolve only at the quoted window. A changed menu must stop and let
    // the seat decide, never guess which physical card a label referred to.
    pub(super) fn prepared_step(&mut self, game: &ManualMatch) -> Option<Decision> {
        let g = game.trusted_game();
        let mut answer = None;
        for owner in SIDES {
            let seat = &mut self.0[owner as usize];
            let Some(p) = seat.prepared.take() else {
                continue;
            };
            if g.serial != p.serial || g.is_finished() {
                continue;
            }
            if p.follow_up && g.paid_window().is_none()
                || owner == Side::Corp
                    && g.paid_window() == Some(PaidWindow::Movement)
                    && p.when == When::Continue
                || g.paid_window() == Some(PaidWindow::Inward)
                    && p.window == PaidWindow::ApproachIce
            {
                seat.prepared = Some(p);
                continue;
            }
            if g.paid_window() != Some(p.window) {
                continue;
            }
            if g.side != owner {
                seat.prepared = Some(p);
                continue;
            }
            if p.when != When::Direct && !seat.smart(p.window) {
                continue;
            }
            if let When::Rez(uid) = p.when
                && !(ice(g, p.window) == Some(uid) && g.piece(uid).is_some_and(|x| x.rezzed))
            {
                continue;
            }
            let menu = game.menu(owner);
            let selected = p
                .play
                .filter(|_| {
                    p.when == When::Direct
                        || p.quote
                            .is_some_and(|quote| Some(quote) == approach::signature(g, menu))
                })
                .and_then(|play| play.resolve(g, menu))
                // A stored activation can outlive an older timing policy.
                // A direct response is a manual choice made in this window.
                .filter(|&i| {
                    p.when == When::Direct
                        || menu[i] == Action::Continue
                        || g.action_terms(&menu[i]).preparable(g)
                });
            answer = Some(selected.map_or(Decision::Stop, Decision::Pass));
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Side::{Corp, Runner};

    #[test]
    fn saved_preparations_keep_the_exact_signed_bytes_for_every_paid_window() {
        use PaidWindow::*;
        for (name, expected) in [
            ("start-window", Start),
            ("response", Response),
            ("end-window", End),
            ("initiation", Initiation),
            ("approach-ice", ApproachIce),
            ("encounter-ice", EncounterIce),
            ("movement", Movement),
            ("inward", Inward),
            ("approach-server", ApproachServer),
        ] {
            // Prepared::key signs these exact bytes. Old writers used a
            // String for the window, including direct response requests.
            let when = if expected == Response {
                "Direct"
            } else {
                "Pass"
            };
            let prior = format!(
                r#"{{"when":"{when}","window":"{name}","serial":3,"quote":null,"play":"Pass","follow_up":false}}"#
            );
            let saved: Prepared = serde_json::from_str(&prior).unwrap();
            assert_eq!(saved.window, expected);
            assert_eq!(serde_json::to_vec(&saved).unwrap(), prior.as_bytes());
        }
    }

    #[test]
    fn a_prepared_rez_follows_the_copy_through_reordering_and_rejects_ambiguity() {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"rez","side":"corp","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "servers":[{"id":"remote1","root":["nico_campaign"]},{"id":"remote2","root":["nico_campaign"]}]
        })).unwrap();
        let g = game.trusted_game();
        let uid = g.server("remote1").unwrap().root[0].uid;
        let mut menu = game.menu(Corp).to_vec();
        let i = menu
            .iter()
            .position(|a| matches!(a, Action::Rez {uid: u,..} if *u == uid))
            .unwrap();
        let choice = Play::Activate(Offer::new(g, &menu[i]));
        let window = approach::signature(g, &menu).unwrap();
        menu.rotate_left(1);
        let moved = choice.resolve(g, &menu).unwrap();
        assert_ne!(moved, i);
        assert_eq!(approach::signature(g, &menu), Some(window));
        let mut replaced = g.clone();
        replaced.piece_mut(uid).unwrap().handle = g.next_handle();
        assert_ne!(approach::signature(&replaced, &menu), Some(window));
        assert_eq!(choice.resolve(&replaced, &menu), None);
        menu.push(menu[moved].clone());
        assert_eq!(choice.resolve(g, &menu), None);
    }

    #[test]
    fn a_signed_copied_boost_must_still_be_preparable_after_reopening() {
        use trace7_live::manual::RunChoice;
        use trace7_rules::run::Grant;
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"copied","side":"runner","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "rig":[{"id":"baba_yaga","hosted":["corroder"]},"cybersolutions_mem_chip"],
            "servers":[{"id":"rd","ice":["ice_wall"]}]
        })).unwrap();
        let mut timing = Timing::smart();
        timing.configure(&mut game);
        let mut checked = Vec::new();
        for _ in 0..12 {
            let g = game.trusted_game();
            let side = g.side;
            let menu = game.menu(side);
            if side == Runner
                && let Some(window @ ("initiation" | "approach-ice" | "encounter-ice")) = g.window()
            {
                let i = menu
                    .iter()
                    .position(|a| {
                        matches!(
                            a,
                            Action::Encounter(RunChoice::Granted {
                                grant: Grant::Boost { .. },
                                ..
                            })
                        )
                    })
                    .unwrap();
                let expected = approach::signature(g, menu);
                let mut without = menu.to_vec();
                without.remove(i);
                let useful = window == "encounter-ice";
                assert_eq!(expected != approach::signature(g, &without), useful);
                timing.0[Runner as usize].prepared = Some(Prepared {
                    when: When::Pass,
                    window: PaidWindow::parse(window).unwrap(),
                    serial: g.serial,
                    quote: expected,
                    play: Some(Play::Activate(Offer::new(g, &menu[i]))),
                    follow_up: false,
                });
                let mut restored: Timing =
                    serde_json::from_value(serde_json::to_value(&timing).unwrap()).unwrap();
                let decision = if useful {
                    Decision::Pass(i)
                } else {
                    Decision::Stop
                };
                assert_eq!(restored.prepared_step(&game), Some(decision));
                assert_eq!(restored.prepared_step(&game), None);
                checked.push(window);
                if useful {
                    break;
                }
            }
            let i = menu
                .iter()
                .position(|a| *a == Action::Run("rd".into()))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(side, game.revision(), i).unwrap();
        }
        assert_eq!(checked, ["initiation", "approach-ice", "encounter-ice"]);
    }

    #[test]
    fn prepare_rez_persists_without_a_button_and_waits_for_an_uninterrupted_pass() {
        crate::native::KEY.get_or_init(|| [42; 32]);
        let mut m: Match = serde_json::from_value(json!({
            "id":"plan","title":"Plan","seed":"seed","at":10,"room":"abc",
            "revision":7,"branch":1,"head":7,"score":{},"seats":crate::native::matches::test_seats()
        }))
        .unwrap();
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"plan","side":"runner","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"arissana_rocha_nahu_street_artist","credits":5,"hand":["unity"]},
            "servers":[{"id":"remote1","ice":[{"id":"tithe","rezzed":false}],"root":["superconducting_hub"]}]
        })).unwrap();
        let mut timing = Timing::smart();
        timing.configure(&mut game);
        for _ in 0..10 {
            let g = game.trusted_game();
            if g.window() == Some("approach-ice") && g.side == Runner {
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
        let ice = game.trusted_game().run.as_ref().unwrap().ice.unwrap();
        let prompt = timing.menu(&m, &game, Corp).unwrap().prompt;
        let rez = prompt["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["kind"] == "rez" && o["id"] == "tithe")
            .unwrap();
        let key = rez["key"].as_str().unwrap();
        assert!(timing.prepare(&m, &game, Runner, key).is_err());
        m.branch += 1;
        assert!(timing.prepare(&m, &game, Corp, key).is_err());
        m.branch -= 1;
        timing.prepare(&m, &game, Corp, key).unwrap();
        assert!(timing.menu(&m, &game, Runner).is_none());
        assert!(!game.trusted_game().piece(ice).unwrap().rezzed);
        let saved = serde_json::to_string(&timing).unwrap();
        assert!(!saved.contains("prepare/"));
        let mut restart: Timing = serde_json::from_str(&saved).unwrap();
        assert_eq!(
            restart.menu(&m, &game, Corp).unwrap().selected.as_deref(),
            Some(key)
        );
        let restored = restart.clone().after_rewind().unwrap();
        assert!(restored.menu(&m, &game, Corp).unwrap().selected.is_none());
        let mut cancelled = restart.clone();
        cancelled
            .prepare(&m, &game, Corp, "prepare/cancel")
            .unwrap();
        let mut interrupted = restart.clone();
        let install = game
            .menu(Runner)
            .iter()
            .position(|a| matches!(a, Action::Ability { .. }))
            .unwrap();
        interrupted.before_choice(&game, install).unwrap();
        assert!(
            interrupted.0[Corp as usize]
                .prepared
                .as_ref()
                .unwrap()
                .play
                .is_none()
        );
        let pass = game
            .menu(Runner)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        // Other stops can change without withdrawing this preparation.
        // A funding change converts the rez to a request for priority.
        let mut branch = game.clone();
        let mut changed = restart.clone();
        for setting in [
            "stop/end-window/always",
            "stop/payment/always",
            "stop/payment/smart",
        ] {
            let preference = changed.preference(Corp, setting).unwrap().unwrap();
            changed
                .apply_private(&mut m, &mut branch, Corp, preference)
                .unwrap();
            let selected = changed.menu(&m, &branch, Corp).unwrap().selected;
            assert_eq!(
                selected.as_deref() == Some(key),
                setting == "stop/end-window/always"
            );
            if setting == "stop/payment/always" {
                assert!(changed.prepare(&m, &branch, Corp, key).is_err());
            }
        }
        let mut changed: Timing =
            serde_json::from_value(serde_json::to_value(changed).unwrap()).unwrap();
        changed.before_choice(&branch, pass).unwrap();
        branch.apply(Runner, branch.revision(), pass).unwrap();
        changed.settle(&mut branch).unwrap();
        assert_eq!(branch.trusted_game().side, Corp);
        assert!(
            branch
                .menu(Corp)
                .iter()
                .any(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice))
        );
        assert!(!branch.trusted_game().piece(ice).unwrap().rezzed);
        assert_eq!(branch.trusted_game().corp.credits, 10);
        assert!(changed.0[Corp as usize].prepared.is_none());
        for (timing, expect) in [(&mut cancelled, false), (&mut restart, true)] {
            let mut branch = game.clone();
            timing.before_choice(&branch, pass).unwrap();
            branch.apply(Runner, branch.revision(), pass).unwrap();
            timing.settle(&mut branch).unwrap();
            assert_eq!(branch.trusted_game().piece(ice).unwrap().rezzed, expect);
            assert_eq!(branch.trusted_game().corp.credits, 10 - i16::from(expect));
            assert!(timing.0[Corp as usize].prepared.is_none());
        }
    }
}
