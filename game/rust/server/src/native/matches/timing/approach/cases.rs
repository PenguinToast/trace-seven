//! tests/engine/approachPass.test.ts. Exercise the signed timing annotation
//! together with the real move menu. No shortcut is inferred from a caption.
use super::*;
use crate::native::matches::selective::binding;
use serde_json::{Value, json};
use trace7_live::manual::{
    RunChoice,
    Side::{Corp, Runner},
    board,
};
use trace7_rules::runner::Choice;

const ARTIST: &str = "arissana_rocha_nahu_street_artist";
const YAGI: &str = "project_yagi_uda";
const PROGRAM: &str = "malandragem";
const BLUFF: &str = "sure_gamble";

fn position(hand: &str, inner: &str, swap: bool) -> Value {
    let hand: Vec<_> = (!hand.is_empty()).then_some(hand).into_iter().collect();
    let mut pos = json!({
        "id":"quoted", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"jinteki_restoring_humanity","credits":20,"deck":["hedge_fund","palisade"]},
        "runner":{"identity":ARTIST,"credits":20,"hand":hand,"deck":["hush"]},
        "rig":["cleaver"],
        "servers":[{"id":"rd","ice":[{"id":inner,"rezzed":false},"palisade"]}]
    });
    if swap {
        pos["corp"]["hand"] = json!(["diviner"]);
        pos["corp"]["scored"] = json!([{"id":YAGI,"counters":{"agenda":1}}]);
    }
    pos
}

struct Table {
    game: ManualMatch,
    timing: Timing,
}

impl Table {
    fn opening(pos: Value, configure: impl FnOnce(&mut Game)) -> Self {
        let mut g = ManualMatch::from_puzzle(&pos)
            .unwrap()
            .trusted_game()
            .clone();
        configure(&mut g);
        let mut t = Self {
            game: ManualMatch::opened(g),
            timing: Timing::smart(),
        };
        t.timing.configure(&mut t.game);
        t.timing.settle(&mut t.game).unwrap();
        t.take(Action::Credit);
        t
    }

    fn movement(hand: &str, swap: bool, inner: &str) -> Self {
        Self::reach(position(hand, inner, swap), "rd", |_| {})
    }

    fn ordinary() -> Self {
        Self::movement(PROGRAM, false, "palisade")
    }

    fn reach(pos: Value, server: &str, configure: impl FnOnce(&mut Game)) -> Self {
        let mut t = Self::opening(pos, configure);
        t.take(Action::Run(server.into()));
        for _ in 0..8 {
            if t.can_break() {
                break;
            }
            t.take(Action::Continue);
        }
        t.break_all();
        t
    }

    fn g(&self) -> &Game {
        self.game.trusted_game()
    }
    fn change_position(&mut self, change: impl FnOnce(&mut Game)) {
        let mut g = self.g().clone();
        change(&mut g);
        g.generation = 0;
        self.game = ManualMatch::opened(g);
    }
    fn menu(&self) -> &[Action] {
        self.game.menu(self.g().side)
    }
    fn window(&self, side: Side, name: &str) {
        assert_eq!(
            (self.g().side, self.g().window()),
            (side, Some(name)),
            "{:?}",
            self.menu()
        );
    }
    fn frame(&self) -> Vec<u8> {
        binding(&self.game)
            .save_step(&self.game, &self.timing, None)
            .unwrap()
            .0
    }
    fn restore(&self) -> Self {
        let b = binding(&self.game);
        let frame = b.open_step(&self.frame(), None).unwrap();
        let (game, timing) = b.resume_step::<Timing>(&frame).unwrap();
        assert_eq!(self.menu(), game.menu(self.g().side));
        Self { game, timing }
    }

    fn corp(&self) -> Value {
        let mut v = board(&self.game, Corp);
        self.timing.expose(Corp, &mut v);
        if self.g().side == Corp
            && let Some((i, _)) = self.timing.approach_offer(&self.game)
        {
            v["actions"][i]["passOnApproach"] = true.into();
        }
        v
    }

    fn stop(&mut self, side: Side, key: &str) {
        self.timing.update(side, key).unwrap();
        self.timing.reconfigure(&mut self.game, side, key).unwrap();
    }
    #[track_caller]
    fn index(&self, pick: impl Fn(&Action) -> bool) -> usize {
        self.menu().iter().position(pick).unwrap_or_else(|| {
            panic!(
                "missing action for {:?} at {} {:?}",
                self.g().side,
                self.g().phase_name(),
                self.menu()
            )
        })
    }
    #[track_caller]
    fn play(&mut self, index: usize, shortcut: bool) {
        let actor = self.g().side;
        self.timing.configure(&mut self.game);
        self.timing
            .plan_approach(&self.game, index, shortcut)
            .unwrap();
        self.game.apply(actor, self.game.revision(), index).unwrap();
        self.timing
            .settle_move(&mut self.game, Some(actor))
            .unwrap();
    }
    #[track_caller]
    fn take(&mut self, action: Action) {
        let i = self.index(|a| *a == action);
        self.play(i, false)
    }
    #[track_caller]
    fn shortcut(&mut self) {
        let (index, _) = self.timing.approach_offer(&self.game).unwrap_or_else(|| {
            panic!(
                "missing {:?} shortcut at {} {:?}",
                self.g().side,
                self.g().phase_name(),
                self.menu()
            )
        });
        assert!(matches!(
            (self.g().side, &self.menu()[index]),
            (Runner, Action::Continue) | (Corp, Action::Rez { .. })
        ));
        self.play(index, true);
    }
    fn can_break(&self) -> bool {
        self.menu()
            .iter()
            .any(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })))
    }
    #[track_caller]
    fn break_all(&mut self) {
        let i = self.index(|a| matches!(a, Action::Encounter(RunChoice::FullBreak { .. })));
        self.play(i, false);
        assert_eq!(self.g().phase_name(), "movement");
    }
    fn ability(&self, print: &str) -> bool {
        self.menu().iter().any(|a| matches!(a,Action::Ability{uid,..} if self.g().piece(*uid).unwrap().id.name()==print))
    }
    #[track_caller]
    fn rez(&mut self, print: &str) {
        let i = self.index(
            |a| matches!(a,Action::Rez{uid,..} if self.g().piece(*uid).unwrap().id.name()==print),
        );
        self.play(i, false)
    }
    fn install(&mut self) {
        let artist = self.g().runner.identity.uid;
        let card = self
            .g()
            .runner
            .hand
            .iter()
            .find(|p| p.id.name() == PROGRAM)
            .unwrap()
            .uid;
        let i = self.index(|a| matches!(a,Action::Ability{uid,..} if *uid==artist));
        self.play(i, false);
        self.take(Action::Runner(Choice::Pick(card)));
        assert!(self.g().rig.iter().any(|p| p.uid == card));
    }
    fn pump(&self) -> &Action {
        &self.menu()[self.index(|a| matches!(a,Action::Encounter(RunChoice::Pump{uid,..}) if self.g().piece(*uid).unwrap().id.name()=="cleaver"))]
    }
}

#[test]
fn one_approach_only_and_a_new_rez_reopens_the_install_or_its_bluff() {
    let [mut real, mut bluff] =
        [PROGRAM, BLUFF].map(|hand| Table::movement(hand, false, "palisade"));
    for t in [&mut real, &mut bluff] {
        let jack = t.index(|a| *a == Action::Encounter(RunChoice::JackOut));
        assert_ne!(t.timing.approach_offer(&t.game).unwrap().0, jack);
        t.shortcut();
        t.window(Corp, "approach-ice");
    }
    assert_eq!(real.corp(), bluff.corp());
    for (t, available) in [(&mut real, true), (&mut bluff, false)] {
        t.rez("palisade");
        t.window(Runner, "approach-ice");
        assert_eq!(t.ability(ARTIST), available);
        assert!(!t.g().action_terms(t.pump()).counts_for_priority());
    }
    assert_eq!(real.corp(), bluff.corp());
    real.install();
    real.take(Action::Encounter(RunChoice::BypassPower));
    assert!(real.g().run.as_ref().unwrap().bypassed.is_some());
    assert!(real.timing.approach_offer(&real.game).is_none());
    bluff.take(Action::Continue);
    bluff.break_all();
    bluff.shortcut();
    assert_eq!(bluff.g().phase_name(), "access");
}

#[test]
fn yagi_gets_the_same_inward_window_against_hush_or_a_bluff() {
    let mut tables = ["hush", BLUFF].map(|hand| {
        let mut pos = position(hand, "palisade", true);
        pos["servers"] =
            json!([{"id":"remote1","ice":["palisade","palisade"],"root":["superconducting_hub"]}]);
        let mut t = Table::reach(pos, "remote1", |_| {});
        t.shortcut();
        t.window(Corp, "inward");
        assert!(t.ability(YAGI));
        t
    });
    assert_eq!(tables[0].corp(), tables[1].corp());
    for t in &mut tables {
        t.take(Action::Continue);
        t.window(Runner, "encounter-ice");
        assert!(t.can_break());
    }
}

#[test]
fn a_plain_inward_pass_keeps_the_quote_across_an_authenticated_restore() {
    let mut t = Table::ordinary();
    let mut prior = Table::ordinary();
    for p in [&mut t, &mut prior] {
        p.stop(Corp, "stop/inward/always");
    }
    t.shortcut();
    let mut resumed = t.restore();
    t.window(Corp, "inward");
    prior.take(Action::Continue);
    assert_eq!(t.corp(), prior.corp());
    prior.take(Action::Continue);
    prior.window(Runner, "approach-ice");
    for game in [&mut t, &mut resumed] {
        game.take(Action::Continue);
    }
    assert_eq!(t.frame(), resumed.frame());
    t.window(Corp, "approach-ice");
    t.rez("palisade");
    assert!(t.ability(ARTIST));
}

#[test]
fn an_intervening_asset_rez_cancels_even_an_unchanged_install_quote() {
    let mut pos = position(PROGRAM, "palisade", false);
    pos["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","root":["nico_campaign"]}));
    let mut t = Table::reach(pos, "rd", |_| {});
    t.stop(Corp, "stop/inward/always");
    t.shortcut();
    t.rez("nico_campaign");
    if t.g().side == Corp {
        t.take(Action::Continue);
    }
    t.window(Runner, "approach-ice");
    assert!(t.ability(ARTIST));
}

#[test]
fn a_saved_bluff_cannot_decline_a_newly_available_install() {
    let mut t = Table::movement(BLUFF, false, "palisade");
    t.stop(Corp, "stop/inward/always");
    t.shortcut();
    let mut resumed = t.restore();
    // Change the private choice without changing the ice or the Corp menu.
    resumed.change_position(|g| g.runner.hand.push(g.runner.deck.pop().unwrap()));
    resumed.take(Action::Continue);
    resumed.window(Runner, "approach-ice");
    assert!(resumed.ability(ARTIST));
}

#[test]
fn rez_pass_applies_only_to_the_followup_before_a_new_install() {
    let mut t = Table::movement(PROGRAM, true, "palisade");
    t.shortcut();
    let mut restored = t.restore();
    let i = t.timing.approach_offer(&t.game).unwrap().0;
    let Action::Rez { cost, .. } = t.menu()[i] else {
        panic!("expected a rez")
    };
    let before = t.g().corp.credits;
    for table in [&mut t, &mut restored] {
        table.shortcut();
    }
    assert_eq!(t.frame(), restored.frame());
    assert_eq!(t.g().corp.credits, before - cost);
    t.window(Runner, "approach-ice");
    t.install();
    t.window(Corp, "approach-ice");
    assert!(t.ability(YAGI));

    let mut ordinary = Table::movement(PROGRAM, true, "palisade");
    ordinary.take(Action::Continue);
    ordinary.window(Runner, "approach-ice");
    ordinary.take(Action::Continue);
    ordinary.rez("palisade");
    assert_eq!(ordinary.g().side, Corp);
    assert!(ordinary.ability(YAGI));
}

#[test]
fn emp_consumes_the_last_rez_before_previewing_rime() {
    let mut pos = position(PROGRAM, "rime", true);
    pos["servers"][0]["ice"][1] = json!({"id":"palisade","rezzed":false});
    pos["rig"] = json!(["cleaver", "emp_device"]);
    let mut t = Table::opening(pos, |_| {});
    t.take(Action::Run("rd".into()));
    let emp = t
        .g()
        .rig
        .iter()
        .find(|p| p.id.name() == "emp_device")
        .unwrap()
        .uid;
    let i = t.index(|a| matches!(a,Action::Ability{uid,..} if *uid==emp));
    t.play(i, false);
    t.take(Action::Continue);
    t.window(Corp, "approach-ice");
    let site = t.g().server("rd").unwrap();
    let (rime, outer) = (site.ice[0].uid, site.ice[1].uid);
    let can_rez_rime = |t: &Table| {
        t.menu()
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==rime))
    };
    assert!(can_rez_rime(&t));
    let opportunity = t.timing.approach_offer(&t.game).unwrap();
    assert!(matches!(t.menu()[opportunity.0],Action::Rez{uid,..} if uid==outer));
    let mut restored = t.restore();
    for table in [&mut t, &mut restored] {
        assert_eq!(table.timing.approach_offer(&table.game), Some(opportunity));
        table.shortcut();
        table.window(Runner, "approach-ice");
        table.install();
        assert!(table.ability(YAGI));
        assert!(!can_rez_rime(table));
    }
}

#[test]
fn an_unavailable_shortcut_rejects_without_changing_the_position_or_preferences() {
    let empty = Table::movement("", false, "palisade");
    let mut pos = position(PROGRAM, "palisade", false);
    pos["servers"][0]["root"] = json!([{"id":"mitra_aman","rezzed":false}]);
    let mut trigger = Table::reach(pos, "rd", |_| {});
    // Only the inner approach has the trigger in the reference scenario.
    trigger.change_position(|g| g.server_mut("rd").unwrap().root[0].rezzed = true);
    let mut special = Table::movement(PROGRAM, true, "hakarl_1_0");
    special.shortcut();
    let mut plain = Table::ordinary();
    plain.shortcut();
    let [held, manual, inward] =
        ["hold", "stop/approach-ice/always", "stop/inward/always"].map(|key| {
            let mut t = Table::ordinary();
            t.stop(Runner, key);
            t
        });
    for (name, mut t) in [
        ("empty", empty),
        ("trigger", trigger),
        ("special", special),
        ("plain", plain),
        ("hold", held),
        ("manual", manual),
        ("inward", inward),
    ] {
        assert!(t.timing.approach_offer(&t.game).is_none(), "{name}");
        let i = t.index(|a| {
            if t.g().side == Corp {
                matches!(a, Action::Rez { .. })
            } else {
                *a == Action::Continue
            }
        });
        let before = t.frame();
        assert!(t.timing.plan_approach(&t.game, i, true).is_err(), "{name}");
        assert_eq!(t.frame(), before, "{name}");
    }
}

#[test]
fn a_gamedragon_hosted_boost_stays_available_after_rez() {
    let mut pos = position(PROGRAM, "palisade", false);
    pos["rig"] = json!(["cleaver", "gamedragon_pro"]);
    let mut t = Table::reach(pos, "rd", |g| g.rig[1].host = Some(g.rig[0].uid));
    t.shortcut();
    assert_eq!(t.g().side, Corp);
    t.rez("palisade");
    t.pump();
}

#[test]
fn chromatophores_on_the_rezzing_ice_preserves_the_rime_bluff() {
    let mut pos = position("", "palisade", false);
    pos["runner"]["identity"] = json!("zahya_sadeghi_versatile_smuggler");
    pos["rig"] = json!(["unity", "chromatophores"]);
    pos["servers"][0]["ice"][1] = json!({"id":"tithe","rezzed":false});
    let mut t = Table::opening(pos, |g| {
        g.rig[1].host = Some(g.server("rd").unwrap().ice[1].uid)
    });
    t.take(Action::Run("rd".into()));
    assert_eq!(t.g().side, Corp);
    t.shortcut();
    t.window(Runner, "encounter-ice");
}
