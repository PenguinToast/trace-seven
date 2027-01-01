//! tests/engine/auditProgramBreakers.test.ts
use super::*;

// The original tests edit an ice print in place. Use a single end-the-run
// instruction and grant additional copies, subtypes and strength through
// the run instead. Aghora also checks the printed rez cost (five).
struct EncounterCase {
    b: Board,
    source: Uid,
    ice: Uid,
}

fn encounter(print: &str, kind: &str, rows: usize) -> EncounterCase {
    let mut b = fixture();
    let ice = live(
        &mut b,
        if print == "aghora" {
            "fire_wall"
        } else {
            "mother_goddess"
        },
        "hq",
    );
    if print == "begemot" {
        hand(&mut b, "sure_gamble");
    }
    let source = put(&mut b, print);
    let g = &mut b.game;
    play(g, Action::Run("hq".into()));
    reach(g, Window::EncounterIce);
    for _ in 1..rows {
        run::grant(g, ice, id("sub_boost").unwrap()).unwrap();
    }
    assert_eq!(g.run.as_ref().unwrap().subs.len(), rows, "{print}");
    let mut case = EncounterCase { b, source, ice };
    case.subtypes(&[kind]);
    case.ice_strength(0);
    case
}

impl EncounterCase {
    fn subtypes(&mut self, kinds: &[&str]) {
        self.b
            .game
            .run
            .as_mut()
            .unwrap()
            .run_effects_mut()
            .run_types = kinds.iter().map(|&s| (self.ice, s.into())).collect();
    }
    fn ice_strength(&mut self, n: i16) {
        let g = &mut self.b.game;
        g.run
            .as_mut()
            .unwrap()
            .run_effects_mut()
            .ice_strength
            .clear();
        let base = strength(g, self.ice);
        g.run
            .as_mut()
            .unwrap()
            .run_effects_mut()
            .ice_strength
            .push((self.ice, n - base));
        assert_eq!(strength(g, self.ice), n);
    }
    fn name(&self) -> &str {
        piece(&self.b, self.source).id.name()
    }
    fn broken(&self) -> usize {
        self.b
            .game
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .filter(|row| row.broken && row.by == Some(self.source))
            .count()
    }
    fn pump(&self) -> Option<Action> {
        self.b
            .game
            .actions()
            .into_iter()
            .find(|a| matches!(*a, Encounter(Choice::Pump { uid, .. }) if uid == self.source))
    }
    fn offer(&self, check: impl Fn(&Value) -> bool) -> Option<Action> {
        let g = &self.b.game;
        g.actions().into_iter().find(|a| {
            let row = view::action(g, a);
            row["id"] == self.name() && check(&row)
        })
    }
    fn priced_break(&self, price: i16) -> Option<Action> {
        self.offer(|o| {
            o["breakCount"].is_number()
                && o["creditCost"].as_i64().unwrap_or_default() == i64::from(price)
        })
    }
    fn activate(&mut self, a: Action) {
        let g = &mut self.b.game;
        play(g, a);
        reach(g, Window::EncounterIce);
    }
}

#[test]
fn printed_pumps_charge_the_exact_price_and_expire_at_the_stated_boundary() {
    for &(print, fee, amount, retained) in printed::PUMPS {
        let mut c = encounter(print, "barrier", 5);
        let base = strength(&c.b.game, c.source);
        c.b.game.runner.credits = fee - 1;
        assert!(c.pump().is_none(), "{print}");
        c.b.game.runner.credits = fee;
        let a = c
            .pump()
            .unwrap_or_else(|| panic!("{print}: {:?}", c.b.game.actions()));
        c.activate(a);
        assert_eq!(c.b.game.runner.credits, 0, "{print}");
        assert_eq!(strength(&c.b.game, c.source), base + amount, "{print}");
        leave(&mut c.b.game);
        assert_eq!(
            strength(&c.b.game, c.source),
            base + if retained { amount } else { 0 },
            "{print}"
        );
    }
}

#[test]
fn printed_interfaces_check_strength_subtype_funds_and_the_size_of_one_activation() {
    for &(print, fee, count, kind) in printed::INTERFACES {
        let design = print.strip_prefix("reboot_").unwrap_or(print);
        let mut c = encounter(
            print,
            if kind.is_empty() { "barrier" } else { kind },
            if design == "vamadeva" { 1 } else { 5 },
        );
        match design {
            "tunnel_vision" => c.b.game.runner_state.this_turn.mark = Some("hq".into()),
            "ika" | "knight" => edit(&mut c.b, c.source).host = Some(c.ice),
            "sadyojata" => c.subtypes(&["barrier", "sentry", "code gate"]),
            "umbrella" => {
                put(&mut c.b, "botulus");
            }
            _ => {}
        }
        if piece(&c.b, c.source).id.card().has_subtype("klesha") {
            edit(&mut c.b, c.ice).virus = 1;
        }
        let power = strength(&c.b.game, c.source);
        c.ice_strength(power + 1);
        assert!(c.priced_break(fee).is_none(), "{print} over strength");
        c.ice_strength(if design == "wyrm" { 0 } else { power });
        if !kind.is_empty() {
            c.subtypes(&[]);
            assert!(c.priced_break(fee).is_none(), "{print} wrong subtype");
            c.subtypes(&[kind]);
        }
        if fee > 0 {
            c.b.game.runner.credits = fee - 1;
            assert!(
                c.priced_break(fee).is_none(),
                "{print} insufficient credits"
            );
        }
        c.b.game.runner.credits = fee;
        let a = c
            .priced_break(fee)
            .unwrap_or_else(|| panic!("{print} {kind}: {:?}", c.b.offers()));
        c.activate(a);
        assert_eq!(c.broken(), count, "{print}");
        assert_eq!(c.b.game.runner.credits, 0, "{print}");
    }
}

impl EncounterCase {
    fn manual(&self) -> Option<Action> {
        self.offer(|o| o["breakCount"].is_number())
    }

    fn selected(&mut self, picks: &[usize]) {
        let a = self
            .offer(|o| {
                o["breakQuote"]["max"]
                    .as_u64()
                    .is_some_and(|n| n >= picks.len() as u64)
            })
            .unwrap_or_else(|| panic!("{}: {:?}", self.name(), self.b.offers()));
        let g = &mut self.b.game;
        let quote = view::action(g, &a);
        let ice = quote["breakQuote"]["ice"].as_str().unwrap();
        g.apply_break(a, ice, picks.to_vec()).unwrap();
        reach(g, Window::EncounterIce);
        for (i, row) in g.run.as_ref().unwrap().subs.iter().enumerate() {
            assert_eq!(row.broken, picks.contains(&i));
            assert_eq!(row.by, picks.contains(&i).then_some(self.source));
        }
    }

    fn activate_manual(&mut self) {
        let a = self
            .manual()
            .unwrap_or_else(|| panic!("{}: {:?}", self.name(), self.b.game.actions()));
        self.activate(a);
    }
}

#[test]
fn panchatantra_needs_a_distinct_third_subtype_to_enable_the_break() {
    for (kind, broken) in [("next", false), ("bioroid", true)] {
        let mut b = fixture();
        let ice = live(&mut b, "next_bronze", "hq");
        put(&mut b, "panchatantra");
        let p = put(&mut b, "sadyojata");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        let mut chose = false;
        for _ in 0..100 {
            if g.run.is_none() {
                break;
            }
            let menu = g.actions();
            let a = if let Some(a) = menu
                .iter()
                .find(|a| matches!(a, Action::Runner(runner::Choice::Subtype(s)) if s == kind))
            {
                chose = true;
                a.clone()
            } else if let Some(a) = menu
                .iter()
                .find(|a| matches!(a, Encounter(Choice::Break { uid, .. }) if *uid == p))
            {
                a.clone()
            } else {
                next(g)
            };
            play(g, a);
        }
        assert!(chose && g.run.is_none());
        assert_eq!(g.runner.credits, if broken { 29 } else { 30 });
        assert_eq!(g.this_turn.successful.servers() == ["hq"], broken);
        assert!(!g.ice_has_type(g.piece(ice).unwrap(), "bioroid"));
    }
}

#[test]
fn a_self_trashed_source_still_breaks_its_complete_batch() {
    for (print, kind, rows) in [
        ("crowbar", "code gate", 3),
        ("spike", "barrier", 3),
        ("shiv", "sentry", 3),
        ("sharpshooter", "destroyer", 5),
        ("deus_x", "ap", 5),
        ("revolver", "sentry", 1),
    ] {
        let mut c = encounter(print, kind, 5);
        if print == "revolver" {
            edit(&mut c.b, c.source).power = 0;
        }
        c.activate_manual();
        assert!(
            c.b.game.runner.discard.iter().any(|p| p.uid == c.source),
            "{print}"
        );
        assert_eq!(c.broken(), rows, "{print}");
        assert_eq!(c.b.game.runner.credits, 30, "{print}");
    }
}

#[test]
fn the_last_counter_pays_for_one_batch_and_cannot_be_spent_again() {
    for (print, kind, virus, batch, loaded) in [
        ("cerberus_cuj_0_h3", "sentry", false, 2, 4),
        ("cerberus_lady_h1", "barrier", false, 2, 4),
        ("cerberus_rex_h2", "code gate", false, 2, 4),
        ("overmind", "barrier", false, 1, 3),
        ("mammon", "mythic", false, 1, 0),
        ("god_of_war", "mythic", true, 1, 0),
        ("audrey_v2", "mythic", true, 2, 0),
        ("yusuf", "barrier", true, 1, 0),
        ("musaazi", "sentry", true, 1, 0),
    ] {
        let mut c = encounter(print, kind, 5);
        let p = edit(&mut c.b, c.source);
        let counter = if virus { &mut p.virus } else { &mut p.power };
        assert_eq!(*counter, loaded, "{print}");
        *counter = 1;
        c.activate_manual();
        let p = piece(&c.b, c.source);
        assert_eq!(if virus { p.virus } else { p.power }, 0, "{print}");
        assert_eq!(c.broken(), batch, "{print}");
        assert_eq!(c.b.game.runner.credits, 30, "{print}");
        assert!(c.manual().is_none(), "{print}");
    }
}

#[test]
fn stealth_only_activations_refuse_pool_credits_and_spend_the_printed_cost() {
    for (print, kind, amount) in [
        ("dagger", "sentry", 5),
        ("switchblade", "sentry", 7),
        ("afterimage", "sentry", 2),
        ("refractor", "code gate", 3),
        ("penrose", "code gate", 3),
    ] {
        let mut c = encounter(print, kind, 5);
        let start = strength(&c.b.game, c.source);
        assert!(c.pump().is_none(), "{print}");
        let cloak = put(&mut c.b, "cloak");
        c.activate(c.pump().unwrap());
        assert_eq!(strength(&c.b.game, c.source), start + amount, "{print}");
        assert_eq!(piece(&c.b, cloak).credits, 0, "{print}");
        assert_eq!(c.b.game.runner.credits, 30, "{print}");
    }
    for (print, kind, cost) in [("dai_v", "mythic", 2), ("switchblade", "sentry", 1)] {
        let mut c = encounter(print, kind, 5);
        let bank = put(&mut c.b, "penumbral_toolkit");
        edit(&mut c.b, bank).credits = cost - 1;
        assert!(c.manual().is_none(), "{print}");
        edit(&mut c.b, bank).credits += 1;
        c.activate_manual();
        assert_eq!(c.broken(), 5, "{print}");
        assert_eq!(piece(&c.b, bank).credits, 0, "{print}");
        assert_eq!(c.b.game.runner.credits, 30, "{print}");
    }
}

#[test]
fn free_memory_grants_strength_and_the_encounter_type_sets_the_batch() {
    for (print, kind, base, batch) in [
        ("adept", "sentry", 2, 1),
        ("adept", "barrier", 2, 1),
        ("sage", "code gate", 0, 1),
        ("sage", "barrier", 0, 1),
        ("savant", "code gate", 1, 2),
        ("savant", "sentry", 1, 1),
    ] {
        let mut c = encounter(print, kind, 5);
        assert_eq!(strength(&c.b.game, c.source), base + 2, "{print}");
        put(&mut c.b, "magnum_opus");
        assert_eq!(strength(&c.b.game, c.source), base, "{print}");
        c.activate_manual();
        assert_eq!(c.broken(), batch, "{print}");
        assert_eq!(c.b.game.runner.credits, 28, "{print}");
    }
}

#[test]
fn automatic_funding_reserves_stealth_for_a_different_program() {
    for print in [
        "afterimage",
        "baker",
        "corsair",
        "lampades",
        "penrose",
        "mu_safecracker",
        "blackat",
        "blackstone",
        "dagger",
        "dai_v",
        "fawkes",
        "houdini",
        "refractor",
        "switchblade",
    ] {
        let mut c = encounter("corroder", "barrier", 5);
        put(&mut c.b, print);
        let bank = put(&mut c.b, "cloak");
        let a = c.pump().unwrap();
        let g = &mut c.b.game;
        play(g, a);
        if let Some(p) = &g.funding {
            let amount = p.suggested(g)[0];
            play(g, Action::Funding(amount));
        }
        assert_eq!(g.runner.credits, 29, "{print}");
        assert_eq!(piece(&c.b, bank).credits, 1, "{print}");
    }
}

#[test]
fn counter_plans_round_the_last_partial_activation_up() {
    for (print, kind, virus, batch) in [
        ("cerberus_cuj_0_h3", "sentry", false, 2),
        ("cerberus_lady_h1", "barrier", false, 2),
        ("cerberus_rex_h2", "code gate", false, 2),
        ("overmind", "barrier", false, 1),
        ("mammon", "mythic", false, 1),
        ("god_of_war", "mythic", true, 1),
        ("audrey_v2", "mythic", true, 2),
        ("botulus", "barrier", true, 1),
    ] {
        let mut c = encounter(print, kind, 5);
        let p = edit(&mut c.b, c.source);
        if virus {
            p.virus = 3
        } else {
            p.power = 3
        }
        c.selected(&[1, 2, 4]);
        let p = piece(&c.b, c.source);
        assert_eq!(
            if virus { p.virus } else { p.power },
            if batch == 2 { 1 } else { 0 },
            "{print}"
        );
    }
}

#[test]
fn selective_plans_repeat_the_secondary_mode_at_its_own_price() {
    for (print, kind, price) in [
        ("adept", "barrier", 2),
        ("sage", "barrier", 2),
        ("savant", "sentry", 2),
        ("penrose", "barrier", 1),
    ] {
        let mut c = encounter(print, kind, 5);
        c.selected(&[0, 2, 4]);
        assert_eq!(c.b.game.runner.credits, 30 - 3 * price, "{print}");
    }
}

#[test]
fn every_cloud_breaker_toggles_its_exemption_on_the_second_link() {
    for print in [
        "creeper",
        "crowbar",
        "gs_sherman_m3",
        "gs_shrike_m2",
        "gs_striker_m1",
        "shiv",
        "spike",
        "zu_13_key_master",
        "reboot_zu_13_key_master",
        "reboot_creeper",
        "reboot_spike",
        "reboot_crowbar",
        "reboot_gs_striker_m1",
        "reboot_gs_shrike_m2",
        "reboot_gs_sherman_m3",
    ] {
        let mut b = fixture();
        put(&mut b, print);
        assert_eq!(runner::memory(&b.game), 1, "{print}");
        put(&mut b, "access_to_globalsec");
        assert_eq!(runner::memory(&b.game), 1, "{print}");
        let second = put(&mut b, "access_to_globalsec");
        assert_eq!(runner::memory(&b.game), 0, "{print}");
        b.game.trash(second).unwrap();
        b.game.settle().unwrap();
        assert_eq!(runner::memory(&b.game), 1, "{print}");
    }
}

#[test]
fn program_and_icebreaker_counts_change_strength_independently() {
    for print in ["maven", "echelon", "crowbar", "shiv", "spike"] {
        let mut b = fixture();
        let source = put(&mut b, print);
        assert_eq!(strength(&b.game, source), 1, "{print}");
        let breaker = put(&mut b, "corroder");
        put(&mut b, "fermenter");
        let n = if print == "maven" { 3 } else { 2 };
        assert_eq!(strength(&b.game, source), n, "{print}");
        b.game.trash(breaker).unwrap();
        b.game.settle().unwrap();
        assert_eq!(strength(&b.game, source), n - 1, "{print}");
    }
}

#[test]
fn returning_breakers_pay_two_and_derez_only_after_breaking_every_row() {
    for (print, kind) in [
        ("golden", "sentry"),
        ("peregrine", "code gate"),
        ("saker", "barrier"),
    ] {
        let mut c = encounter(print, kind, 2);
        c.selected(&[0]);
        assert!(ability(&c.b.game, c.source).is_none(), "{print}");
        c.activate_manual();
        let a = ability(&c.b.game, c.source).unwrap();
        play(&mut c.b.game, a);
        assert!(c.b.game.runner.hand.iter().any(|p| p.uid == c.source));
        assert!(!piece(&c.b, c.ice).rezzed);
        assert_eq!(
            c.b.game.runner.credits,
            if print == "golden" { 24 } else { 26 },
            "{print}"
        );
    }
}

#[test]
fn an_optional_success_virus_can_be_kept_while_another_program_pays_to_pump() {
    for (print, power) in [("musaazi", 2), ("yusuf", 4)] {
        let mut b = fixture();
        let source = put(&mut b, print);
        let bank = put(&mut b, "cache");
        run_to_end(&mut b.game, "archives", |g| {
            g.actions().contains(&Answer(true)).then_some(Answer(true))
        });
        assert_eq!(piece(&b, source).virus, 1);
        live(&mut b, "ice_wall", "hq");
        let g = &mut b.game;
        play(g, Action::Run("hq".into()));
        reach(g, Window::EncounterIce);
        let a = pump_offer(g, source).unwrap();
        play(g, a);
        play(g, pick(bank));
        assert_eq!(strength(g, source), power);
        assert_eq!(piece(&b, bank).virus, 2);
        assert_eq!(piece(&b, source).virus, 1);
    }
}

#[test]
fn three_virtual_resources_enable_repeatable_singles_independently_of_the_once_per_run_batch() {
    let mut c = encounter("utae", "code gate", 5);
    for print in ["amelia_earhart", "trickster_taka"] {
        put(&mut c.b, print);
    }
    let single = |o: &Value| o["abilityMode"] == "virtual";
    assert!(c.offer(single).is_none());
    put(&mut c.b, "fencer_fueno");
    for _ in 0..2 {
        c.activate(c.offer(single).unwrap());
    }
    assert_eq!(c.broken(), 2);
    assert_eq!(c.b.game.runner.credits, 28);
    let a = c
        .offer(|o| o["abilityMode"] == "paid" && o["breakCount"] == 2)
        .unwrap();
    c.activate(a);
    assert_eq!(c.broken(), 4);
    assert_eq!(c.b.game.runner.credits, 26);
    assert!(c.offer(|o| o["abilityMode"] == "paid").is_none());
    assert!(c.offer(single).is_some());
}

#[test]
fn a_hosted_console_retains_variable_and_stealth_boosts_bought_during_movement() {
    for (print, price, stealth, gain) in [
        ("blackat", 2, false, 1),
        ("blackat", 1, true, 2),
        ("switchblade", 0, true, 7),
    ] {
        let mut c = encounter(print, "barrier", 1);
        let console = put(&mut c.b, "gamedragon_pro");
        assert_eq!(piece(&c.b, console).host, Some(c.source));
        let keep = hand(&mut c.b, "sure_gamble");
        let cloak = stealth.then(|| put(&mut c.b, "cloak"));
        let g = &mut c.b.game;
        g.runner.credits = price;
        g.run.as_mut().unwrap().phase = Window::Movement;
        let before = strength(g, c.source);
        let pumps = g
            .actions()
            .into_iter()
            .filter(|a| {
                let o = view::action(g, a);
                o["id"] == print && o["dynamic"] == "pump"
            })
            .collect::<Vec<_>>();
        assert_eq!(pumps.len(), 1, "{print}");
        play(g, pumps[0].clone());
        if let Some(p) = &g.funding {
            let n = p.suggested(g)[0];
            play(g, Action::Funding(n));
        }
        assert_eq!(g.runner.credits, 0, "{print}");
        if let Some(uid) = cloak {
            assert_eq!(g.piece(uid).unwrap().credits, 0);
        }
        assert!(g.runner.hand.iter().any(|p| p.uid == keep));
        let r = g.run.as_mut().unwrap();
        assert!(!r.subs[0].broken);
        r.boosts.clear();
        r.phase = Window::EncounterIce;
        assert_eq!(strength(g, c.source), before + gain, "{print}");
    }
}

#[test]
fn system_seizure_allows_discarding_one_selected_card_to_boost_between_encounters() {
    let mut b = fixture();
    let source = put(&mut b, "faust");
    live(&mut b, "ice_wall", "hq");
    let event = hand(&mut b, "system_seizure");
    let a = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
        .unwrap();
    play(&mut b.game, a);
    drain(&mut b.game, |_| None);
    let payment = hand(&mut b, "sure_gamble");
    let keep = hand(&mut b, "corroder");
    let g = &mut b.game;
    play(g, Action::Run("hq".into()));
    reach(g, Window::EncounterIce);
    g.run.as_mut().unwrap().phase = Window::Movement;
    let options = g
        .actions()
        .into_iter()
        .filter(|a| view::action(g, a)["id"] == "faust")
        .collect::<Vec<_>>();
    assert_eq!(options.len(), 1);
    play(g, options[0].clone());
    play(g, pick(payment));
    assert_eq!(
        g.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [keep]
    );
    assert!(g.runner.discard.iter().any(|p| p.uid == payment));
    assert_eq!(strength(g, source), 4);
    assert!(!g.run.as_ref().unwrap().subs[0].broken);
}

#[test]
fn inherited_subtypes_are_live_and_morph_replaces_its_printed_subtype() {
    let mut b = fixture();
    let p = put(&mut b, "sadyojata");
    let goddess = live(&mut b, "mother_goddess", "hq");
    let wall = live(&mut b, "ice_wall", "hq");
    put(&mut b, "panchatantra");
    let g = &mut b.game;
    play(g, Action::Run("hq".into()));
    let virtual_type = Action::Runner(runner::Choice::Subtype("virtual".into()));
    for _ in 0..16 {
        if g.actions().contains(&virtual_type) {
            break;
        }
        let a = next(g);
        play(g, a)
    }
    play(g, virtual_type);
    reach(g, Window::EncounterIce);
    g.run.as_mut().unwrap().ice = Some(goddess);
    g.run.as_mut().unwrap().boosts.push((p, 5));
    let allowed = |g: &Game| {
        g.actions()
            .into_iter()
            .any(|a| matches!(a, Encounter(Choice::Break { uid, .. }) if uid == p))
    };
    assert!(g.ice_has_type(g.piece(goddess).unwrap(), "virtual"));
    assert!(allowed(g));
    g.piece_mut(wall).unwrap().rezzed = false;
    assert!(!g.ice_has_type(g.piece(goddess).unwrap(), "virtual"));
    assert!(!allowed(g));
    let types = &mut g.run.as_mut().unwrap().run_effects_mut().run_types;
    types.extend([(goddess, "virtual".into()), (goddess, "virtual".into())]);
    assert!(g.ice_has_type(g.piece(goddess).unwrap(), "virtual"));
    assert!(!allowed(g), "repeated grants count as one subtype");
    let morph = live(&mut b, "changeling", "hq");
    edit(&mut b, morph).advancement = 1;
    let g = &mut b.game;
    g.run.as_mut().unwrap().ice = Some(morph);
    assert!(!allowed(g));
    g.run
        .as_mut()
        .unwrap()
        .run_effects_mut()
        .run_types
        .push((morph, "virtual".into()));
    assert!(allowed(g));
}

#[test]
fn invalidated_targets_block_both_manual_and_complete_breaks() {
    for (print, kind) in [
        ("breach", "barrier"),
        ("passport", "code gate"),
        ("alias", "sentry"),
        ("tunnel_vision", "mythic"),
        ("cyber_cypher", "code gate"),
        ("knight", "barrier"),
        ("ika", "sentry"),
        ("living_mural", "sentry"),
        ("umbrella", "code gate"),
        ("alpha", "mythic"),
        ("omega", "mythic"),
        ("wyrm", "mythic"),
        ("atman", "mythic"),
        ("aghora", "mythic"),
        ("penrose", "barrier"),
        ("vamadeva", "mythic"),
    ] {
        let mut c = encounter(print, kind, 5);
        match print {
            "tunnel_vision" => c.b.game.runner_state.this_turn.mark = Some("rd".into()),
            "cyber_cypher" => c.b.game.run.as_mut().unwrap().server = "rd".into(),
            "ika" | "knight" | "living_mural" => {
                let host = live(&mut c.b, "ice_wall", "rd");
                edit(&mut c.b, c.source).host = Some(host);
            }
            "umbrella" => {}
            "alpha" => {
                live(&mut c.b, "ice_wall", "hq");
            }
            "omega" | "vamadeva" => {
                let uid = live(
                    &mut c.b,
                    if print == "omega" {
                        "ice_wall"
                    } else {
                        "enigma"
                    },
                    "hq",
                );
                c.b.game.run.as_mut().unwrap().ice = Some(uid);
            }
            "wyrm" => c.ice_strength(1),
            "atman" => edit(&mut c.b, c.source).power = 1,
            "aghora" => {
                edit(&mut c.b, c.ice).id = id("bastion").unwrap();
                c.ice_strength(0);
            }
            "penrose" => c.b.game.serial += 1,
            _ => {
                let g = &mut c.b.game;
                let mut site = g.server("hq").unwrap().clone();
                site.id = "remote1".into();
                site.ice = std::mem::take(&mut g.server_mut("hq").unwrap().ice);
                g.servers.push(site);
                g.run.as_mut().unwrap().server = "remote1".into();
            }
        }
        assert!(
            c.offer(|o| o["breakCount"].is_number() || o["dynamic"] == "auto-pump-and-break")
                .is_none(),
            "{print}"
        );
    }
}

#[test]
fn a_mixed_payment_needs_stealth_and_retains_its_boost_for_the_run_only() {
    for (print, cost, gain) in [("blackstone", 3, 4), ("houdini", 2, 4), ("fawkes", 3, 3)] {
        let mut c = encounter(print, "barrier", 5);
        assert!(c.pump().is_none());
        let bank = put(&mut c.b, "cloak");
        c.b.game.runner.credits = cost - 1;
        let start = strength(&c.b.game, c.source);
        let a = c.pump().unwrap();
        let g = &mut c.b.game;
        play(g, a);
        if print == "fawkes" {
            play(g, Action::Runner(runner::Choice::Amount(cost)));
        }
        assert_eq!(g.piece(bank).unwrap().credits, 0);
        assert_eq!(g.runner.credits, 0);
        assert_eq!(strength(g, c.source), start + gain);
        leave(g);
        assert_eq!(strength(g, c.source), start + gain);
        g.run = None;
        assert_eq!(strength(g, c.source), start);
    }
}

#[test]
fn stealth_weakens_only_the_encountered_barrier_and_never_the_program() {
    let mut c = encounter("corsair", "sentry", 5);
    c.ice_strength(3);
    let bank = put(&mut c.b, "cloak");
    let weaken = |o: &Value| o["dynamic"] == "pump";
    assert!(c.offer(weaken).is_none());
    c.subtypes(&["barrier"]);
    c.activate(c.offer(weaken).unwrap());
    assert_eq!(strength(&c.b.game, c.ice), 0);
    assert_eq!(strength(&c.b.game, c.source), 0);
    assert_eq!(piece(&c.b, bank).credits, 0);
    assert_eq!(c.b.game.runner.credits, 30);
    assert!(c.offer(weaken).is_none());
    assert!(c.manual().is_some());
    leave(&mut c.b.game);
    assert_eq!(strength(&c.b.game, c.ice), 3);
}

#[test]
fn a_derez_by_self_trash_requires_the_final_subroutine_to_be_broken() {
    let mut c = encounter("corroder", "barrier", 2);
    let tool = put(&mut c.b, "crescentus");
    c.selected(&[0]);
    assert!(ability(&c.b.game, tool).is_none());
    c.activate_manual();
    let a = ability(&c.b.game, tool).unwrap();
    play(&mut c.b.game, a);
    assert!(c.b.game.runner.discard.iter().any(|p| p.uid == tool));
    assert!(!piece(&c.b, c.ice).rezzed);
    assert_eq!(c.b.game.runner.credits, 28);
}

#[test]
fn savant_requires_pairs_except_for_the_final_lone_row() {
    let mut c = encounter("savant", "code gate", 5);
    let q = c.offer(|o| o["breakQuote"].is_object()).unwrap();
    let g = &c.b.game;
    let target = g.uid(c.ice);
    for (rows, allowed) in [
        (vec![1], false),
        (vec![1, 2], true),
        (vec![1, 2, 4], false),
        (vec![0, 1, 2, 3, 4], true),
    ] {
        assert_eq!(run::Batch::new(g, &q, &target, rows).is_ok(), allowed);
    }
    for count in [2, 4, 5] {
        let a = c.manual().unwrap();
        let g = &mut c.b.game;
        play(g, a);
        for _ in 0..2 {
            if g.run.as_ref().unwrap().phase != Window::Break {
                break;
            }
            assert!(!g.actions().contains(&Encounter(Choice::Done)));
            let a = next(g);
            play(g, a);
        }
        assert_eq!(c.broken(), count);
    }
    assert_eq!(c.b.game.runner.credits, 24);
}

#[test]
fn buying_two_rows_commits_two_distinct_targets_and_consumes_the_use() {
    for (print, kind) in [
        ("lobisomem", "barrier"),
        ("utae", "code gate"),
        ("matryoshka", "sentry"),
    ] {
        let mut c = encounter(print, kind, 5);
        if print == "lobisomem" {
            edit(&mut c.b, c.source).power = 1;
        }
        if print == "matryoshka" {
            let card = super::super::identity::copy(&mut c.b, print);
            c.b.game.host_card(card, c.source, true).unwrap();
        }
        let a = c.offer(|o| o["breakCount"] == 2).unwrap();
        play(&mut c.b.game, a);
        for i in [1, 2] {
            let menu = c.b.game.actions();
            assert!(!menu.contains(&Encounter(Choice::Done)));
            assert_eq!(menu[1], Encounter(Choice::Sub(i)));
            play(&mut c.b.game, menu[1].clone());
        }
        assert_eq!(c.broken(), 2, "{print}");
        let r = c.b.game.run.as_ref().unwrap();
        assert!(r.subs[1].broken && r.subs[2].broken);
        assert_eq!(c.b.game.runner.credits, 28);
        assert!(c.manual().is_none());
    }
}

const COMBINED: &[(&str, &str, i16, i16)] = &[
    ("black_orchestra", "code gate", 3, 2),
    ("paperclip", "barrier", 1, 1),
    ("mkultra", "sentry", 3, 2),
];

#[test]
fn a_combined_pump_needs_matching_ice_and_may_leave_all_rows_unbroken() {
    for &(print, kind, cost, gain) in COMBINED {
        let mut c = encounter(print, "mythic", 1);
        let console = put(&mut c.b, "gamedragon_pro");
        assert_eq!(piece(&c.b, console).host, Some(c.source));
        assert!(c.offer(|_| true).is_none());
        c.subtypes(&[kind]);
        c.b.game.run.as_mut().unwrap().phase = Window::Movement;
        assert!(c.offer(|_| true).is_none());
        c.b.game.run.as_mut().unwrap().phase = Window::EncounterIce;
        let base = strength(&c.b.game, c.source);
        c.ice_strength(base + 1);
        let a = c.pump().unwrap();
        let g = &mut c.b.game;
        g.begin_recording();
        play(g, a);
        if print == "paperclip" {
            play(g, Action::Runner(runner::Choice::Amount(1)));
        }
        assert!(g.activity().events.iter().any(|e| {
            matches!(&e.fact, crate::Occurrence::Boost { matched: Some(n), source, .. }
                if *n == base + 1 && source.uid == c.source)
        }));
        play(g, Encounter(Choice::Done));
        assert_eq!(c.broken(), 0);
        assert_eq!(c.b.game.runner.credits, 30 - cost);
        leave(&mut c.b.game);
        assert_eq!(strength(&c.b.game, c.source), base + gain);
    }
}

#[test]
fn a_dual_subtype_savant_can_choose_singles_and_the_full_break_buys_pairs() {
    let mut c = encounter("savant", "code gate", 4);
    c.subtypes(&["code gate", "sentry"]);
    let full = c.offer(|o| o["dynamic"] == "auto-pump-and-break").unwrap();
    for n in [1, 2] {
        assert!(c.offer(|o| o["breakCount"] == n).is_some());
    }
    assert_eq!(view::action(&c.b.game, &full)["creditCost"], 4);
    c.activate(full);
    assert_eq!(c.broken(), 4);
    assert_eq!(c.b.game.runner.credits, 26);
}

#[test]
fn a_resumed_older_pool_cannot_buy_combined_boosts_in_movement() {
    // The old test granted a pre-v6 movement exception by card pool. A
    // resumed position retains the catalog pin but uses today's legality.
    for &(print, _, _, _) in COMBINED {
        let mut c = encounter(print, "barrier", 1);
        c.b.game.pool_version = 5;
        let console = put(&mut c.b, "gamedragon_pro");
        assert_eq!(piece(&c.b, console).host, Some(c.source));
        c.b.game.run.as_mut().unwrap().phase = Window::Movement;
        c.b = c.b.reopen();
        let before = strength(&c.b.game, c.source);
        assert!(c.pump().is_none());
        assert!(
            c.b.game
                .apply(Encounter(Choice::Pump {
                    uid: c.source,
                    cost: 0,
                    amount: 0
                }))
                .is_err()
        );
        c.b.game.run.as_mut().unwrap().phase = Window::EncounterIce;
        assert_eq!(strength(&c.b.game, c.source), before);
        assert_eq!(c.b.game.runner.credits, 30);
        assert_eq!(c.broken(), 0);
    }
}
