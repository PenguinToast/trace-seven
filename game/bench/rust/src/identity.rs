//! Identity effects use the same suspend/resume convention as printed plays.
//! A declined optional ability does not consume its once-per-turn limit.
use crate::catalog::{Side, card};
use crate::game::{Action, Game, Phase};

const PRECISION: &str = "haas_bioroid_precision_design";
const RESTORING: &str = "jinteki_restoring_humanity";
const EARTH: &str = "earth_station_sea_headquarters";
const HYOUBU: &str = "hyoubu_institute_absolute_clarity";
const VIC: &str = "virtual_intelligence_p_i_you_can_call_me_vic";
const ZAHYA: &str = "zahya_sadeghi_versatile_smuggler";
const RENE: &str = "rene_loup_arcemont_party_animal";
const MERCURY: &str = "mercury_chrome_libertador";
const MUSLIHAT: &str = "muslihat_multifarious_marketeer";
const LAT: &str = "lat_ethical_freelancer";
const SABLE: &str = "nyusha_sable_sintashta_symphonic_prodigy";
const NEBULA: &str = "nebula_talent_management_making_stars";
const NUVEM: &str = "nuvem_sa_law_of_the_land";
const REALITY: &str = "nbn_reality_plus";
const HOSHIKO: &str = "hoshiko_shiro_untold_protagonist";

#[derive(Debug, Clone, Default)]
pub struct Abilities {
    pub(crate) accessed: bool,
    pub(crate) digital: bool,
    runner_used: Option<u32>,
    corp_used: Option<u32>,
    played_operation: Option<u32>,
    pub mark: Option<&'static str>,
    resume: Option<Phase>,
    pub flipped: bool,
}

impl Abilities {
    pub fn runner_used_this_turn(&self, serial: u32) -> bool {
        self.runner_used == Some(serial)
    }
}

fn corp(g: &Game) -> &str {
    &card(g.identities[0]).id
}
fn runner(g: &Game) -> &str {
    &card(g.identities[1]).id
}

pub fn turn_end(g: &mut Game) {
    g.identity.mark = None;
    if g.active == Side::Runner && runner(g) == HOSHIKO {
        if !g.identity.digital && g.identity.accessed {
            g.credits[1] += 2;
        }
        g.identity.digital = g.identity.accessed;
    }
    g.identity.accessed = false;
    if g.active.is_corp() && corp(g) == RESTORING && g.archives_public.contains(&false) {
        g.credits[0] += 1;
    }
}

pub(crate) fn lat_draw(g: &Game) -> bool {
    g.active == Side::Runner
        && runner(g) == LAT
        && g.deal.runner.hand.len() == g.deal.corp.hand.len()
}

pub fn runner_start(g: &mut Game) -> Result<(), &'static str> {
    if g.identity.digital {
        // A Class Act interruption must resume both draw and credit loss.
        g.deal.draw(false, 1)?;
        g.credits[1] = (g.credits[1] - 1).max(0);
        return Ok(());
    }
    if !matches!(runner(g), MUSLIHAT | SABLE) {
        return Ok(());
    }
    if g.rig.pieces.iter().any(|p| {
        matches!(card(p.id).id.as_str(), "fermenter" | "rezeki")
            || (p.credit > 0
                && matches!(
                    card(p.id).id.as_str(),
                    "daily_casts" | "smartware_distributor"
                ))
    }) {
        return Err("Unsupported identity and installed turn-start ordering");
    }
    if runner(g) == SABLE {
        if let Some(samples) = &mut g.samples {
            samples.push(3);
        }
        let i = g.deal.chance.random(3);
        g.identity.mark = Some(g.servers.iter().nth(i).unwrap().id);
    } else if let Some(&id) = g.deal.runner.deck.first() {
        let c = card(id);
        if c.subtypes
            .iter()
            .any(|s| s == "icebreaker" || (s == "run" && c.kind == crate::catalog::Kind::Event))
        {
            g.phase = Phase::Identity;
        }
    }
    Ok(())
}

pub fn focus(g: &Game) -> crate::deal::CardId {
    match card(g.identities[g.side as usize]).id.as_str() {
        MUSLIHAT => g.deal.runner.deck[0],
        NUVEM => g.deal.corp.deck[0],
        _ => g.identities[g.side as usize],
    }
}

pub fn before_breach(g: &mut Game) -> bool {
    if runner(g) == MERCURY
        && g.identity.runner_used != Some(g.serial)
        && g.run
            .as_ref()
            .is_some_and(|r| matches!(r.server, "rd" | "hq") && !r.broke)
    {
        g.phase = Phase::Identity;
        return true;
    }
    false
}

pub fn run_phase(g: &Game) -> &'static str {
    if crate::encounter::resolving_pass(g) {
        return "movement";
    }
    if g.run.as_ref().is_some_and(|r| r.stolen_focus.is_some()) {
        return "breach";
    }
    if g.side == Side::Corp
        && corp(g) == REALITY
        && g.run.as_ref().is_some_and(|r| r.encounter.is_some())
    {
        "encounter-ice"
    } else if runner(g) == MERCURY {
        "breach"
    } else {
        "run-end"
    }
}

pub fn operation(g: &mut Game) {
    if corp(g) == NEBULA && g.identity.played_operation != Some(g.serial) {
        g.identity.played_operation = Some(g.serial);
        if g.identity.flipped {
            g.clicks[0] += 1;
        }
    }
    if corp(g) == NUVEM && !g.deal.corp.deck.is_empty() {
        g.phase = Phase::Identity;
    }
}

pub fn action_end(g: &mut Game) {
    if g.side == Side::Corp
        && corp(g) == NEBULA
        && !g.identity.flipped
        && g.identity.played_operation == Some(g.serial)
    {
        g.credits[0] += 1;
        g.identity.flipped = true;
    }
}

pub fn check_tag_install(g: &Game) -> Result<(), &'static str> {
    if g.tags == 0
        && runner(g) == "sebastiao_souza_pessoa_activist_organizer"
        && g.deal.runner.hand.iter().any(|&id| {
            card(id).subtypes.iter().any(|s| s == "connection")
                && crate::rig::price(g, id)
                    <= g.credits[1] + 2 + g.run.as_ref().map_or(0, |r| r.credits)
        })
    {
        return Err("Unsupported Sebastiao connection installation");
    }
    Ok(())
}

pub fn take_tag(g: &mut Game) -> Result<bool, &'static str> {
    check_tag_install(g)?;
    g.tags += 1;
    if corp(g) == REALITY && g.identity.corp_used != Some(g.serial) {
        g.identity.corp_used = Some(g.serial);
        g.side = Side::Corp;
        g.phase = Phase::Identity;
        return Ok(true);
    }
    Ok(false)
}

pub fn after_score(g: &mut Game) -> Result<(), &'static str> {
    if runner(g) == "tao_salonga_telepresence_magician" && g.servers.ice_count() > 1 {
        return Err("Unsupported Tao score swap");
    }
    if corp(g) == PRECISION && !g.discard[0].is_empty() {
        g.identity.resume = Some(g.phase);
        g.phase = Phase::Identity;
        g.side = Side::Corp;
    }
    Ok(())
}

pub fn zahya(g: &Game) -> bool {
    runner(g) == ZAHYA
        && g.identity.runner_used != Some(g.serial)
        && g.run
            .as_ref()
            .is_some_and(|r| r.index > 0 && matches!(r.server, "hq" | "rd"))
}

pub fn ask_zahya(g: &mut Game) {
    g.phase = Phase::Identity;
    g.side = Side::Runner;
}

pub fn access_trash(g: &mut Game) -> Result<(), &'static str> {
    for p in &mut g.rig.pieces {
        if card(p.id).id == "audrey_v2" {
            *p.virus.get_or_insert(0) += 1;
        }
    }
    if runner(g) == RENE && g.identity.runner_used != Some(g.serial) {
        g.identity.runner_used = Some(g.serial);
        g.credits[1] += 1;
        g.deal.draw(false, 1)?;
    }
    Ok(())
}

pub fn abilities(g: &Game, out: &mut Vec<Action>) {
    let available = if g.side.is_corp() {
        match corp(g) {
            EARTH => !g.identity.flipped,
            HYOUBU => true,
            _ => false,
        }
    } else {
        runner(g) == VIC && g.identity.runner_used != Some(g.serial) && g.credits[1] >= 1
    };
    if available {
        out.push(Action {
            kind: "ability",
            id: Some(g.identities[g.side as usize]),
            ..Action::default()
        });
    }
}

pub fn activate(g: &mut Game) -> Result<(), &'static str> {
    let seat = g.side as usize;
    match card(g.identities[seat]).id.as_str() {
        VIC => {
            g.credits[1] -= 1;
            g.identity.runner_used = Some(g.serial);
            g.deal.draw(false, 1)?;
            g.tags = g.tags.saturating_sub(1);
        }
        EARTH => g.identity.flipped = true,
        HYOUBU => return Err("Unsupported Hyoubu reveal"),
        _ => return Err("Unsupported identity ability"),
    }
    g.clicks[seat] -= 1;
    Ok(())
}

pub fn run_cost(g: &Game, server: &str) -> i16 {
    if corp(g) != EARTH {
        return 0;
    }
    if g.identity.flipped {
        if server.starts_with("remote") { 6 } else { 0 }
    } else {
        i16::from(server == "hq")
    }
}

pub fn success(g: &mut Game, server: &str) {
    if (corp(g) == EARTH && server == "hq") || (corp(g) == NEBULA && matches!(server, "hq" | "rd"))
    {
        g.identity.flipped = false;
    }
    if runner(g) == SABLE
        && g.identity.mark == Some(server)
        && g.identity.runner_used != Some(g.serial)
    {
        g.identity.runner_used = Some(g.serial);
        g.clicks[1] += 1;
    }
}

pub fn choices(g: &Game, out: &mut Vec<Action>) {
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    if g.side == Side::Runner || corp(g) == NUVEM {
        out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            ..choice
        }));
    } else if corp(g) == REALITY {
        out.extend(["gain", "draw"].map(|mode| Action {
            mode: Some(mode),
            purpose: Some("mode"),
            ..choice
        }));
    } else {
        let pick = Action {
            purpose: Some("recover"),
            ..choice
        };
        for (i, &id) in g.discard[0].iter().enumerate() {
            out.push(Action {
                kind: "select",
                id: Some(id),
                archives: Some(i),
                ..pick
            });
        }
        out.push(Action {
            mode: Some("decline"),
            ..pick
        });
    }
}

pub fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.side == Side::Runner && runner(g) == LAT {
        if a.answer.ok_or("Missing Lat response")? {
            return crate::rig::draw(g, 1, true);
        }
        g.finish_turn();
        return Ok(());
    }
    if g.side == Side::Runner && runner(g) == MERCURY {
        if a.answer.ok_or("Missing Mercury response")? {
            g.identity.runner_used = Some(g.serial);
            g.run.as_mut().ok_or("Missing Mercury run")?.central += 1;
        }
        return crate::run::begin_access(g);
    } else if g.side == Side::Runner && runner(g) == MUSLIHAT {
        if a.answer.ok_or("Missing Muslihat response")? {
            let q = g.deal.runner.deck.remove(0);
            g.deal.runner.hand.push(q);
        }
        g.after_start();
    } else if g.side == Side::Runner {
        if a.answer.ok_or("Missing Zahya response")? {
            g.credits[1] += g.run.as_ref().ok_or("Missing run")?.index as i16;
            g.identity.runner_used = Some(g.serial);
        }
        crate::run::finish(g);
    } else if corp(g) == NUVEM {
        if a.answer.ok_or("Missing Nuvem response")? {
            let q = g.deal.corp.deck.remove(0);
            g.archive(q, false);
            if g.identity.corp_used != Some(g.serial) {
                g.identity.corp_used = Some(g.serial);
                g.credits[0] += 2;
            }
        }
        g.phase = Phase::Response;
    } else if corp(g) == REALITY {
        match a.mode {
            Some("gain") => g.credits[0] += 2,
            Some("draw") => {
                if g.run.as_ref().is_some_and(|r| {
                    r.stolen_focus.is_some() && r.central > 0 && matches!(r.server, "hq" | "rd")
                }) {
                    return Err("Unsupported Reality Plus draw during central multiaccess");
                }
                if g.deal.draw(true, 2).is_err() {
                    g.phase = Phase::Finished;
                    g.winner = Some(Side::Runner);
                    g.reason = Some("exhaustion");
                    return Ok(());
                }
            }
            _ => return Err("Missing Reality Plus reward"),
        }
        if g.run.as_ref().is_some_and(|r| r.stolen_focus.is_some()) {
            g.side = Side::Runner;
            return crate::run::next(g);
        }
        if g.servers.rez_offer.take().is_some() {
            g.phase = Phase::ApproachIce;
            return Ok(());
        }
        if g.run.as_ref().is_some_and(|r| r.encounter.is_some()) {
            return crate::encounter::after_tag(g);
        }
        crate::effects::finish(g);
    } else {
        if let Some(i) = a.archives {
            g.deal.corp.hand.push(g.discard[0].remove(i));
            g.archives_public.remove(i);
        }
        g.phase = g
            .identity
            .resume
            .take()
            .ok_or("Missing recovery continuation")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    #[test]
    fn hoshiko_flips_on_access_but_gains_only_when_becoming_digital() {
        let mut g = test_game(Side::Runner, &[], 4, 0);
        g.identities[1] = id(HOSHIKO).unwrap();
        g.success = true;
        turn_end(&mut g);
        assert!(!g.identity.digital);
        g.identity.accessed = true;
        turn_end(&mut g);
        assert_eq!(g.credits[1], 2);
        runner_start(&mut g).unwrap();
        assert_eq!((g.credits[1], g.deal.runner.hand.len()), (1, 1));
        g.identity.accessed = true;
        turn_end(&mut g);
        assert_eq!(g.credits[1], 1);
        turn_end(&mut g);
        assert!(!g.identity.digital);
    }

    fn actions(g: &Game) -> Vec<Action> {
        let mut out = Vec::new();
        g.actions(&mut out);
        out
    }

    #[test]
    fn restoring_humanity_checks_face_and_owner_after_both_passes() {
        let mut g = test_game(Side::Corp, &[], 0, 0);
        g.identities[0] = id(RESTORING).unwrap();
        g.archive(id("hedge_fund").unwrap(), true);
        turn_end(&mut g);
        assert_eq!(g.credits[0], 0);
        g.archive(id("tithe").unwrap(), false);
        g.phase = Phase::End;
        for n in 0..2 {
            g.apply(actions(&g).pop().unwrap()).unwrap();
            assert_eq!(g.credits[0], n);
        }
        assert_eq!(g.side, Side::Runner);
        turn_end(&mut g);
        assert_eq!(g.credits[0], 1);
    }

    #[test]
    fn precision_design_recovers_one_physical_copy_without_exposing_the_next() {
        let mut g = test_game(Side::Corp, &[], 1, 0);
        g.identities[0] = id(PRECISION).unwrap();
        assert_eq!(g.hand_limit(Side::Corp), 6);
        let copy = id("hedge_fund").unwrap();
        g.archive(copy, true);
        g.archive(copy, false);
        g.phase = Phase::Response;
        after_score(&mut g).unwrap();
        let options = actions(&g);
        assert_eq!(options.len(), 3);
        assert_eq!(options[2].mode, Some("decline"));
        g.apply(options[0]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.hand(Side::Corp), &[copy]);
        g.side = Side::Runner;
        assert_eq!(
            g.visible_discard(Side::Corp).collect::<Vec<_>>(),
            vec![None]
        );
    }

    #[test]
    fn zahya_uses_actual_access_count_and_only_marks_accepted_runs() {
        let mut g = test_game(Side::Runner, &[], 4, 0);
        g.identities[1] = id(ZAHYA).unwrap();
        for (index, accept) in [(1, false), (2, true), (1, false)] {
            let mut r = crate::run::Run::default();
            r.server = "rd";
            r.index = index;
            g.run = Some(r);
            crate::run::finish(&mut g);
            if g.credits[1] == 0 {
                assert_eq!(g.phase, Phase::Identity);
                let a = actions(&g)
                    .into_iter()
                    .find(|a| a.answer == Some(accept))
                    .unwrap();
                g.apply(a).unwrap();
            }
            assert_eq!(g.phase, Phase::Response);
            assert!(g.run.is_none());
        }
        assert_eq!(g.credits[1], 2);
    }

    #[test]
    fn zahya_does_not_prolong_hq_visibility() {
        let mut g = test_game(Side::Runner, &[], 4, 0);
        g.identities[1] = id(ZAHYA).unwrap();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        let mut r = crate::run::Run::default();
        r.server = "hq";
        r.index = 1;
        r.total = 1;
        g.run = Some(r);
        g.phase = Phase::Access;
        assert!(g.visible_hand(Side::Corp).next().unwrap().is_some());
        crate::run::finish(&mut g);
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(g.visible_hand(Side::Corp).next(), Some(None));
    }

    #[test]
    fn earth_station_requotes_after_flip_and_successful_hq() {
        let mut g = test_game(Side::Corp, &[], 3, 1);
        g.identities[0] = id(EARTH).unwrap();
        assert_eq!(run_cost(&g, "hq"), 1);
        g.apply(*actions(&g).last().unwrap()).unwrap();
        assert_eq!(g.clicks[0], 2);
        assert_eq!(run_cost(&g, "hq"), 0);
        assert_eq!(run_cost(&g, "remote1"), 6);
        success(&mut g, "rd");
        assert_eq!(run_cost(&g, "remote1"), 6);
        success(&mut g, "hq");
        assert_eq!(run_cost(&g, "remote1"), 0);
        assert_eq!(run_cost(&g, "hq"), 1);
    }
}
