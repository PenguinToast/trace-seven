//! Root rez, paid windows and interruptible Corp card choices. A new card
//! can have a safe install, rez or prompt while a later trigger still stops.
use super::{Installed, Site};
use crate::catalog::{Kind, Side, card};
use crate::corp::score_ice::{self, Source};
use crate::corp::yagi;
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use serde_json::{Value, json};

pub(crate) mod agendas;
mod contests;
pub(crate) mod detached;
pub(crate) mod humanoid;
pub(crate) mod nanisivik;
pub(crate) mod rewards;
mod rez;
pub(crate) mod utility;
mod vera;
pub(crate) use contests::{after_letheia, approach_psi, success_psi};
use rez::queue_rez;
pub(crate) use rez::{RezTrigger, continue_rez, mixed_echo};
pub(crate) use utility::{corp_trash, damage_trash, next_central, reduced_service, vovo_discount};

#[derive(Clone, Copy, Debug)]
enum Step {
    AgendaRun(agendas::Choice),
    AdvanceOrder,
    Mahkota(Site, i16),
    Contest(contests::State),
    Nanisivik,
    Detached(detached::Choice),
    Utility(utility::Choice),
    SwapIce,
    Humanoid(humanoid::Choice),
    Mercia,
    MerciaSite(usize),
    Cayambe(i16),
    Leo,
    Hype,
    Trieste,
    Turn(turn::Question),
    InstallOrder,
    Tranquility(AfterGrid),
    PhatOrder(usize),
    Tiered,
    Stegodon(usize),
    Tributary,
    CentralOrder,
    SacrificeOrder,
    Sacrifice,
    PowerOrder(rewards::Agenda),
    Phat(usize),
    RezOrder(Side),
    VeraOrder(vera::Order),
    Vera(bool, vera::Order),
    Divest(usize),
    DivestOrder,
    Recall,
    Basalt(u8),
    Sermon(u8),
    Edition(u8),
    Lotus(u8),
    LotusDestination,
    LotusAdvance,
    Yagi(u8, yagi::Choice),
    ReturnResource,
    Trash,
    Recycle,
    Advance(u8),
    Excavate,
    OfferEnd,
    PayEnd,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Prompt {
    pub id: CardId,
    pub resume: Phase,
    site: Option<Site>,
    step: Step,
    first: Option<usize>,
}

impl Prompt {
    pub(crate) fn resolving_ice(self) -> bool {
        matches!(self.step, Step::Detached(_)) && self.resume == Phase::EncounterIce
    }

    pub(crate) fn ob_install(self) -> bool {
        matches!(self.step, Step::Tranquility(AfterGrid::Ob(_)))
    }

    pub(crate) fn agenda_install(self) -> bool {
        matches!(self.step, Step::Tranquility(AfterGrid::AgendaInstall))
    }

    pub(crate) fn successful(self) -> bool {
        matches!(
            self.step,
            Step::Sacrifice | Step::SacrificeOrder | Step::CentralOrder
        ) || self.success_psi()
    }

    pub fn focus(self, g: &Game) -> Value {
        if let Step::Detached(choice) = self.step
            && let Some(face) = choice.focus(g)
        {
            return face;
        }
        if matches!(self.step, Step::Divest(_) | Step::Stegodon(_)) {
            return json!({"id":card(self.id).id, "advancement":card(self.id).advancement});
        }
        if let Step::AgendaRun(q) = self.step {
            return q.focus(self.id);
        }
        if let Step::Basalt(n)
        | Step::Sermon(n)
        | Step::Lotus(n)
        | Step::Edition(n)
        | Step::Yagi(n, _) = self.step
        {
            return json!({"id":card(self.id).id,"advancement":card(self.id).advancement,"counters":{"agenda":n}});
        }
        if let Step::Contest(state) = self.step {
            return state.focus(g, self);
        }
        if let Step::Utility(utility::Choice::Destination(hand)) = self.step {
            let id = g.deal.corp.hand[hand];
            let mut face = json!({"id":card(id).id});
            if let Some(n) = super::requirement(g, id) {
                face["advancement"] = json!(n);
            }
            return face;
        }
        if matches!(self.step, Step::MerciaSite(_)) {
            return json!({"id":card(self.id).id});
        }
        if matches!(self.step, Step::SwapIce) {
            let site = self.site.unwrap();
            let mut face = g
                .servers
                .get(site)
                .unwrap()
                .projection(site.0.starts_with("remote"), None);
            crate::rig::hosts::attach(g, site, &mut face, &mut g.rig.projection());
            return face;
        }
        if let Step::Humanoid(q) = self.step {
            return humanoid::focus(g, self, q);
        }
        if matches!(
            self.step,
            Step::PhatOrder(_)
                | Step::InstallOrder
                | Step::VeraOrder(_)
                | Step::AdvanceOrder
                | Step::PowerOrder(_)
                | Step::DivestOrder
                | Step::RezOrder(_)
                | Step::Hype
                | Step::Tiered
                | Step::CentralOrder
                | Step::SacrificeOrder
        ) {
            return Value::Null;
        }
        if let Step::Turn(q) = self.step {
            if let turn::Question::WarmDest(i) = q {
                let id = g.deal.corp.hand[i];
                let mut face = json!({"id":card(id).id});
                if let Some(n) = super::requirement(g, id) {
                    face["advancement"] = json!(n);
                }
                return face;
            }
            if matches!(
                q,
                turn::Question::Costa | turn::Question::Holo | turn::Question::Cayambe
            ) {
                return Value::Null;
            }
            if matches!(q, turn::Question::Reveal) {
                if g.side != Side::Corp {
                    return Value::Null;
                }
                let mut face = json!({"id":card(self.id).id});
                if let Some(n) = super::requirement(g, self.id) {
                    face["advancement"] = json!(n);
                }
                return face;
            }
            if self.site.is_none() && !matches!(q, turn::Question::Filter | turn::Question::Top) {
                return json!({"id":card(self.id).id});
            }
            if self.site.is_none() {
                return json!({"id":card(self.id).id,"counters":{"power":g.servers.clone_power}});
            }
        }
        if let Some(site) = self.site {
            g.servers
                .get(site)
                .unwrap()
                .projection(site.0.starts_with("remote"), None)
        } else {
            json!({"id":card(self.id).id})
        }
    }

    fn open(self, g: &mut Game) {
        g.servers.prompt = Some(self);
        g.side = Side::Corp;
        g.phase = Phase::RootChoice;
    }

    fn restore(self, g: &mut Game) {
        g.servers.prompt = None;
        g.phase = self.resume;
    }
}

pub(crate) fn sources(g: &Game) -> impl Iterator<Item = (Site, &Installed)> {
    g.servers
        .iter()
        .filter(|s| !crate::rig::fire::blank(g, s.id))
        .flat_map(|s| {
            s.root
                .iter()
                .enumerate()
                .filter(|(_, p)| p.rezzed)
                .map(move |(i, p)| ((s.id, false, i), p))
        })
}

pub(crate) fn active(g: &Game, server: Option<&str>, name: &str) -> bool {
    sources(g).any(|(site, p)| server.is_none_or(|s| s == site.0) && card(p.id).id == name)
        || (name == "tucana"
            && g.run.as_ref().is_some_and(|r| {
                r.removed_tucana
                    .iter()
                    .any(|grid| server.is_none_or(|id| id == grid.server))
            }))
}

const YAKOV: &str = "yakov_erikovich_avdakov";

// Snapshot before the target leaves play: Yákov can pay for his own trash.
// Moves, cards replaced during install and retirements by game rules bypass this.
pub(crate) fn yakov(g: &mut Game, server: &str) -> bool {
    let pays = active(g, Some(server), YAKOV);
    if pays {
        g.credits[0] += 2;
    }
    pays
}

pub(crate) fn magistrate(g: &Game) -> i16 {
    if active(g, None, "magistrate_revontulet") {
        3
    } else {
        0
    }
}

pub(crate) fn grid_funds(g: &Game, server: &str) -> i16 {
    sources(g)
        .filter(|(site, p)| site.0 == server && card(p.id).id == "mahkota_langit_grid")
        .map(|(_, p)| i16::from(p.credit))
        .sum()
}

pub(crate) fn double_discount(g: &Game) -> bool {
    g.servers.double_turn != Some(g.serial) && active(g, None, "synchrocyclotron")
}

pub(crate) fn echo_listeners(g: &Game) -> impl Iterator<Item = Site> + '_ {
    g.servers.iter().flat_map(move |s| {
        s.ice.iter().enumerate().filter_map(move |(k, p)| {
            let site = (s.id, true, k);
            (p.rezzed && card(p.id).id == "echo" && !crate::rig::hosts::attached(g, site, "hush"))
                .then_some(site)
        })
    })
}

pub(super) fn order_rez(g: &mut Game, site: Site) -> Result<bool, &'static str> {
    if !active(g, None, "working_prototype")
        && (if site.1 {
            !active(g, None, "cybersand_harvester")
        } else {
            echo_listeners(g).next().is_none()
        })
    {
        return Ok(false);
    }
    if site.1 && (g.phase != Phase::ApproachIce || crate::rig::hosts::attached(g, site, "saci")) {
        return Err("Unsupported nested Working Prototype trigger");
    }
    queue_rez(g, Some(site), !site.1)?;
    Ok(true)
}

fn load_nihilo(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let source = g.servers.get_mut(site).ok_or("Missing Nihilo Agent")?;
    source.power = source
        .power
        .checked_add(3)
        .ok_or("Too many Nihilo power counters")?;
    Ok(())
}

pub(crate) fn note_rez(g: &mut Game) -> Result<(), &'static str> {
    queue_rez(g, None, false)
}

fn campaign_credits(name: &str) -> u8 {
    match name {
        "nico_campaign" => 9,
        "anthill_excavation_contract" => 8,
        "otto_campaign" => 6,
        "regolith_mining_license" => 15,
        _ => 0,
    }
}

fn resolve_rez(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if site.1 && g.servers.get(site).is_some_and(|p| card(p.id).id == "echo") {
        return Ok(());
    }
    if site.1 {
        return crate::approach::on_rez(g, site);
    }
    let p = g.servers.get_mut(site).ok_or("Missing rez source")?;
    match card(p.id).id.as_str() {
        "working_prototype" | "perfect_recall" | "dr_vientiane_keeling" => {
            p.power = p.power.checked_add(1).ok_or("Too many power counters")?
        }
        "trieste_model_bioroids" => {
            let id = p.id;
            if trieste_targets(g).next().is_some() {
                Prompt {
                    id,
                    resume: g.phase,
                    site: Some(site),
                    step: Step::Trieste,
                    first: None,
                }
                .open(g);
            }
        }
        "cybersand_harvester" => {
            p.credit = p
                .credit
                .checked_add(2)
                .ok_or("Too many Cybersand credits")?
        }
        "nihilo_agent" => load_nihilo(g, site)?,
        "superdeep_borehole" => utility::borehole(g, site)?,
        "spin_doctor" => draw(g, 2),
        name if campaign_credits(name) > 0 => p.credit += campaign_credits(name),
        _ => return Err("Invalid rez trigger"),
    }
    Ok(())
}

fn draw(g: &mut Game, n: usize) {
    if g.deal.draw(true, n).is_err() {
        if let Some(run) = &mut g.run
            && g.phase.window().is_some()
        {
            run.lost_in_window = Some(g.phase);
        }
        g.winner = Some(Side::Runner);
        g.phase = Phase::Finished;
        g.reason = Some("exhaustion");
    }
}

pub(crate) fn rez(g: &mut Game, site: Site, fee: i16) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let c = card(id);
    if crate::rig::fire::blank(g, site.0) {
        if c.unique && sources(g).any(|(_, p)| p.id == id) {
            return Err("Unsupported unique replacement on a blank root");
        }
        g.credits[0] -= fee;
        g.servers.get_mut(site).unwrap().rezzed = true;
        return queue_rez(g, None, true);
    }
    if c.id == "plutus" {
        return utility::plutus(g, site);
    }
    reveal(g, site, fee)
}

fn reveal(g: &mut Game, site: Site, fee: i16) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let c = card(id);
    if c.kind == Kind::Asset && fee > 0 && grid_funds(g, site.0) > 0 {
        return mahkota(g, site, fee);
    }
    reveal_paid(g, site, fee)
}

fn split(g: &Game, source: Site, fee: i16) -> std::ops::RangeInclusive<i16> {
    let limit = i16::from(g.servers.get(source).unwrap().credit).min(fee);
    (fee - g.credits[0]).max(0)..=limit
}

pub(crate) fn mahkota(g: &mut Game, target: Site, fee: i16) -> Result<(), &'static str> {
    let mut grids = sources(g).filter(|(site, p)| {
        site.0 == target.0 && card(p.id).id == "mahkota_langit_grid" && p.credit > 0
    });
    let (source, p) = grids.next().ok_or("Missing grid credits")?;
    let id = p.id;
    if grids.next().is_some() || g.phase.window().is_none() {
        return Err("Unsupported simultaneous Mahkota funding");
    }
    drop(grids);
    let range = split(g, source, fee);
    if range.is_empty() {
        return Err("Cannot afford Mahkota rez");
    }
    if range.start() == range.end() {
        return pay_grid(g, source, target, fee, *range.start());
    }
    Prompt {
        id,
        site: Some(source),
        first: None,
        resume: g.phase,
        step: Step::Mahkota(target, fee),
    }
    .open(g);
    Ok(())
}

fn pay_grid(
    g: &mut Game,
    source: Site,
    target: Site,
    fee: i16,
    n: i16,
) -> Result<(), &'static str> {
    g.servers.get_mut(source).unwrap().credit -= n as u8;
    if target.1 {
        g.credits[0] -= fee - n;
        crate::approach::finish_rez(g, target, true)
    } else {
        reveal_paid(g, target, fee - n)
    }
}

fn reveal_paid(g: &mut Game, mut site: Site, fee: i16) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let c = card(id);
    let previous = if c.unique {
        sources(g).find(|(_, p)| p.id == id).map(|(s, _)| s)
    } else {
        None
    };
    if let Some(old) = previous {
        if g.phase.window().is_none()
            && g.run.as_ref().is_some_and(|r| r.server == old.0)
            && old.0.starts_with("remote")
            && g.servers
                .iter()
                .any(|s| s.id == old.0 && s.ice.is_empty() && s.root.len() == 1)
        {
            return Err("Unsupported unique replacement removing attacked remote");
        }
        // The game trashes the older active copy. This is not a Corp trash.
        turn::forget(g, old);
        let retired = g.servers.remove_root(old, true);
        g.bad_pub += retired.extra.hosted_bad_pub;
        g.archive(retired.id, true);
        if old.0 == site.0 && old.2 < site.2 {
            site.2 -= 1;
        }
    }
    let stored = match c.id.as_str() {
        "mahkota_langit_grid" => 2,
        name if campaign_credits(name) > 0 => 0,
        // Ambushes still go through supported_access. A paid ability,
        // turn-start effect or other prompt is checked at its own timing.
        "urtica_cipher"
        | "drago_ivanov"
        | "mr_hendrik"
        | "mitra_aman"
        | "nanisivik_grid"
        | "nanoetching_matrix"
        | "plutus"
        | "prana_condenser"
        | "public_health_portal"
        | "reduced_service"
        | "roughneck_repair_squad"
        | "storgotic_resonator"
        | "superdeep_borehole"
        | "ubiquitous_vig"
        | "vaporframe_fabricator"
        | "vera_ivanovna_shuyskaya"
        | "vovo_ozetti"
        | "yakov_erikovich_avdakov"
        | "ganked"
        | "flagship"
        | "front_company"
        | "trieste_model_bioroids"
        | "zato_city_grid"
        | "hype_machine"
        | "esca"
        | "chekist_scion"
        | "magistrate_revontulet"
        | "balanced_coverage"
        | "hearts_and_minds"
        | "clearinghouse"
        | "idiosyncresis"
        | "byte"
        | "letheia_nisei"
        | "mercia_b4ll4rd"
        | "the_red_room"
        | "djupstad_grid"
        | "public_access_plaza"
        | "bass_ch1r180g4"
        | "manegarm_skunkworks"
        | "shackleton_grid"
        | "amaze_amusements"
        | "spin_doctor"
        | "moon_pool"
        | "mavirus"
        | "anoetic_void"
        | "behold"
        | "b_1001"
        | "vladisibirsk_city_grid"
        | "malapert_data_vault"
        | "calvin_b4l3y"
        | "humanoid_resources"
        | "nightmare_archive"
        | "increased_drop_rates"
        | "hostile_architecture"
        | "bladderwort"
        | "refuge_campaign"
        | "svyatogor_excavator"
        | "wall_to_wall"
        | "federal_fundraising"
        | "warm_reception"
        | "la_costa_grid"
        | "cohort_guidance_program"
        | "gaslight"
        | "nihilo_agent"
        | "synchrocyclotron"
        | "cerebral_overwriter"
        | "adrian_seis"
        | "phat_gioan_baotixita"
        | "the_holo_man"
        | "reaper_function"
        | "perfect_recall"
        | "tucana"
        | "the_powers_that_be"
        | "tranquility_home_grid"
        | "tiered_subscription"
        | "janaina_jk_dumont_kindelan"
        | "cold_site_server"
        | "isaac_liberdade"
        | "dr_vientiane_keeling"
        | "cayambe_grid"
        | "cybersand_harvester"
        | "daily_quest"
        | "brasilia_government_grid"
        | "daniela_jorge_inacio"
        | "working_prototype"
        | "wage_workers"
        | "charlotte_cacador"
        | "csr_campaign"
        | "angelique_garza_correa"
        | "luana_campos" => 0,
        _ => return Err("Unsupported rez effect"),
    };
    let p = g.servers.get_mut(site).unwrap();
    p.rezzed = true;
    // Campaigns load additional counters on every rez, even if a
    // derezzed copy is still holding some of the previous payout.
    if c.id == "mahkota_langit_grid" {
        p.credit = p.credit.max(stored);
    } else {
        p.credit += stored;
    }
    p.power = match c.id.as_str() {
        "working_prototype"
        | "nihilo_agent"
        | "perfect_recall"
        | "dr_vientiane_keeling"
        | "cold_site_server"
        | "storgotic_resonator"
        | "prana_condenser"
        | "reduced_service" => p.power,
        _ => 0,
    };
    if c.id == "trieste_model_bioroids" {
        p.extra.trieste = None;
    }
    if c.id == "the_holo_man" {
        g.servers.holo_used = None;
    }
    g.credits[0] -= fee;
    if campaign_credits(&c.id) > 0 {
        if order_rez(g, site)? {
            return Ok(());
        }
        resolve_rez(g, site)?;
    }
    if c.id == "superdeep_borehole" {
        if order_rez(g, site)? {
            return Ok(());
        }
        utility::borehole(g, site)?;
    }
    if c.id == "reduced_service" {
        if active(g, None, "working_prototype") || echo_listeners(g).next().is_some() {
            return Err("Unsupported Reduced Service rez ordering");
        }
        utility::ask(g, site, utility::Choice::Buy, g.phase);
    }
    // The printed ability enters manual order even if Trieste's target
    // list will be empty. Add counters only when that ability resolves.
    if matches!(
        c.id.as_str(),
        "trieste_model_bioroids" | "perfect_recall" | "dr_vientiane_keeling"
    ) {
        return queue_rez(g, Some(site), true);
    }
    if c.id == "nihilo_agent" {
        if order_rez(g, site)? {
            return Ok(());
        }
        load_nihilo(g, site)?;
    }
    if c.id == "spin_doctor" {
        if order_rez(g, site)? {
            return Ok(());
        }
        draw(g, 2)
    }
    if g.winner.is_none() {
        queue_rez(g, None, true)?;
    }
    Ok(())
}

pub(crate) fn click(g: &Game, site: Site, p: &Installed) -> bool {
    match card(p.id).id.as_str() {
        "ezam" => g.servers.ice_count() > 1,
        "regolith_mining_license" => p.credit > 0,
        "storgotic_resonator" => p.power > 0,
        "prana_condenser" => g.clicks[0] >= 2,
        "roughneck_repair_squad" => g.clicks[0] >= 3,
        "nanoetching_matrix" => p.extra.click_used != Some(g.serial),
        "vaporframe_fabricator" => {
            p.extra.click_used != Some(g.serial) && utility::installable(g).next().is_some()
        }
        "bass_ch1r180g4" => true,
        "janaina_jk_dumont_kindelan" | "cold_site_server" => true,
        "calvin_b4l3y" => !g.servers.calvin_used.contains(&(site.0, g.serial)),
        "humanoid_resources" => g.clicks[0] >= 3,
        "the_holo_man" => g.credits[0] >= 4 && g.servers.holo_used != Some(g.serial),
        "working_prototype" => p.power > 0,
        _ => false,
    }
}

fn paid(g: &Game, site: Site, p: &Installed) -> Option<Action> {
    let enabled = match card(p.id).id.as_str() {
        "drago_ivanov" => p.advancement >= 2 && g.active == Side::Corp,
        "moon_pool" | "spin_doctor" | "mavirus" | "cybersand_harvester" => true,
        "perfect_recall" => p.power > 0 && g.run.is_some() && !g.deal.corp.hand.is_empty(),
        "charlotte_cacador" => p.advancement > 0,
        "b_1001" => g.tags > 0 && g.run.as_ref().is_some_and(|r| r.server != site.0),
        "the_red_room" => p.power > 0 && g.run.as_ref().is_some_and(|r| r.server != site.0),
        "vladisibirsk_city_grid" | "hype_machine" => {
            (card(p.id).id == "hype_machine"
                || (p.advancement >= 2 && p.extra.click_used != Some(g.serial)))
                && g.servers
                    .iter()
                    .find(|s| s.id == site.0)
                    .unwrap()
                    .root
                    .iter()
                    .enumerate()
                    .any(|(i, q)| i != site.2 && super::advanceable(q))
        }
        _ => false,
    };
    enabled.then_some(Action {
        kind: "ability",
        site: Some(site),
        id: Some(p.id),
        ..Action::default()
    })
}

pub(crate) fn mercia(g: &mut Game) -> Result<bool, &'static str> {
    let Some((site, id)) = sources(g)
        .find(|(_, p)| card(p.id).id == "mercia_b4ll4rd")
        .map(|(site, p)| (site, p.id))
    else {
        return Ok(false);
    };
    if !g
        .deal
        .corp
        .hand
        .iter()
        .any(|&id| card(id).kind == Kind::Ice)
    {
        return Ok(false);
    }
    if g.servers.witch_turn == Some(g.serial)
        || card(g.identities[0]).id == "nebula_talent_management_making_stars"
        || sources(g).filter(|(_, p)| p.id == id).count() > 1
    {
        return Err("Unsupported simultaneous Mercia triggers");
    }
    Prompt {
        id,
        site: Some(site),
        resume: g.phase,
        first: None,
        step: Step::Mercia,
    }
    .open(g);
    Ok(true)
}

fn bioroids(g: &Game) -> impl Iterator<Item = (Site, CardId)> + '_ {
    installed(g).filter(|&(site, id)| {
        g.run.as_ref().is_some_and(|r| r.server == site.0)
            && g.servers.get(site).unwrap().rezzed
            && card(id).subtypes.iter().any(|s| s == "bioroid")
    })
}

fn leo_ready(g: &Game) -> bool {
    crate::identity::text(g, Side::Corp) == "leo_construction_labor_solutions"
        && g.identity.corp_used != Some(g.serial)
        && bioroids(g).next().is_some()
}

pub(crate) fn leo(g: &mut Game) -> Result<(), &'static str> {
    if !leo_ready(g) {
        return Err("No eligible bioroid for LEO");
    }
    Prompt {
        id: g.identities[0],
        site: None,
        resume: g.phase,
        first: None,
        step: Step::Leo,
    }
    .open(g);
    Ok(())
}

pub(crate) fn paid_options(g: &Game, out: &mut Vec<Action>) {
    if g.side == Side::Corp && g.phase.window().is_some() {
        if leo_ready(g) {
            out.push(Action {
                kind: "ability",
                id: Some(g.identities[0]),
                ..Action::default()
            });
        }
        for s in g.servers.iter() {
            crate::approach::extra_abilities(g, s, out);
            if crate::rig::fire::blank(g, s.id) {
                continue;
            }
            for (i, p) in s.root.iter().enumerate().filter(|(_, p)| p.rezzed) {
                out.extend(paid(g, (s.id, false, i), p));
            }
        }
        for (slot, &id) in g.scored[0].iter().enumerate() {
            if card(id).id == "false_lead"
                || (crate::corp::agendas::can_spend(g, slot)
                    && match card(id).id.as_str() {
                        "remastered_edition" => {
                            !g.rig.pieces.is_empty() || installed(g).next().is_some()
                        }
                        "transport_monopoly" => g.run.is_some(),
                        "proprionegation" => crate::corp::score_ice::available(g),
                        "lotus_haze" => movable_upgrades(g).next().is_some(),
                        "project_yagi_uda" => yagi::available(g),
                        _ => true,
                    })
                || (!g.deal.corp.deck.is_empty()
                    && g.identity
                        .agendas
                        .basalt
                        .iter()
                        .any(|&(i, n, turn)| i == slot && n > 0 && turn != g.serial))
            {
                out.push(Action {
                    kind: "ability",
                    id: Some(id),
                    corp_score: Some(slot),
                    ..Default::default()
                });
            }
        }
    }
}

pub(crate) fn scored_ability(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut legal = Vec::new();
    paid_options(g, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid scored ability");
    }
    let slot = a.corp_score.ok_or("Missing scored source")?;
    if card(g.scored[0][slot]).id == "transport_monopoly" {
        return crate::corp::monopoly::activate(g, slot);
    }
    if card(g.scored[0][slot]).id == "proprionegation" {
        return crate::corp::score_ice::redirect(g, slot);
    }
    if card(g.scored[0][slot]).id == "project_yagi_uda" {
        let left = crate::corp::agendas::spend(g, slot)?;
        g.passed = false;
        Prompt {
            id: g.scored[0][slot],
            site: None,
            resume: g.phase,
            step: Step::Yagi(left, yagi::Choice::Return),
            first: None,
        }
        .open(g);
        return Ok(());
    }
    if matches!(
        card(g.scored[0][slot]).id.as_str(),
        "remastered_edition" | "lotus_haze"
    ) {
        let left = crate::corp::agendas::spend(g, slot)?;
        g.passed = false;
        Prompt {
            id: g.scored[0][slot],
            site: None,
            resume: g.phase,
            step: if card(g.scored[0][slot]).id == "lotus_haze" {
                Step::Lotus(left)
            } else {
                Step::Edition(left)
            },
            first: None,
        }
        .open(g);
        return Ok(());
    }
    if card(g.scored[0][slot]).id == "flower_sermon" {
        let left = crate::corp::agendas::spend(g, slot)?;
        g.passed = false;
        if !g.deal.corp.deck.is_empty() {
            crate::identity::reveal(g);
        }
        draw(g, 2);
        if g.winner.is_none() {
            Prompt {
                id: g.scored[0][slot],
                site: None,
                resume: g.phase,
                step: Step::Sermon(left),
                first: None,
            }
            .open(g);
        }
        return Ok(());
    }
    if card(g.scored[0][slot]).id == "false_lead" {
        // Forfeiting is the cost. The click threshold is tested afterwards,
        // including in Corp windows when the effect can do nothing.
        g.servers.removed.push(g.scored[0].remove(slot));
        g.points[0] -= 1;
        crate::corp::agendas::removed(g, Side::Corp, slot);
        if g.clicks[1] >= 2 {
            g.clicks[1] -= 2;
        }
        g.passed = false;
        return Ok(());
    }
    let (_, counters, used) = g
        .identity
        .agendas
        .basalt
        .iter_mut()
        .find(|(slot, _, _)| Some(*slot) == a.corp_score)
        .ok_or("Missing Basalt Spire")?;
    *used = g.serial;
    *counters -= 1;
    let left = *counters;
    crate::identity::corp_trash_rd(g, 0);
    g.passed = false;
    Prompt {
        id: a.id.unwrap(),
        site: None,
        resume: g.phase,
        step: Step::Basalt(left),
        first: None,
    }
    .open(g);
    Ok(())
}

pub(crate) fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = a.site.ok_or("Missing paid source")?;
    let p = g.servers.get(site).ok_or("Invalid paid source")?;
    if g.phase == Phase::Action && site.1 && p.rezzed && card(p.id).id == "ezam" {
        Prompt {
            id: p.id,
            resume: Phase::Response,
            site: Some(site),
            step: Step::SwapIce,
            first: None,
        }
        .open(g);
        return Ok(());
    }
    if site.1 || !p.rezzed || g.side != Side::Corp {
        return Err("Inactive paid source");
    }
    let id = p.id;
    let name = card(id).id.as_str();
    if g.phase == Phase::Action {
        // Click quotes have already been checked by corp::apply.
        if matches!(
            name,
            "nanoetching_matrix"
                | "roughneck_repair_squad"
                | "prana_condenser"
                | "storgotic_resonator"
                | "vaporframe_fabricator"
        ) {
            return utility::activate(g, site, name);
        }
        if name == "cold_site_server" {
            let power = &mut g.servers.get_mut(site).unwrap().power;
            *power = power.checked_add(1).ok_or("Too many power counters")?;
            g.clicks[0] -= 1;
            return Ok(());
        }
        if name == "janaina_jk_dumont_kindelan" {
            g.clicks[0] -= 1;
            let previous = g.servers.remove_root(site, true);
            g.credits[0] += i16::from(previous.credit);
            g.deal.corp.hand.push(id);
            humanoid::offer(g, id, 0);
            return Ok(());
        }
        if name == "humanoid_resources" {
            g.clicks[0] -= 3;
            trash_installed(g, site);
            if !crate::identity::ob::pause(g, id) {
                humanoid::after_trash(g, id);
            }
            return Ok(());
        }
        if name == "bass_ch1r180g4" {
            trash_installed(g, site);
            g.clicks[0] -= 1;
            if !crate::identity::ob::pause(g, id) {
                g.clicks[0] += 2;
            }
            return Ok(());
        }
        if name == "working_prototype" {
            let big = a.ability_mode == Some("return-resource");
            let source = g.servers.get_mut(site).unwrap();
            source.power -= if big { 5 } else { 1 };
            source.extra.spent_power = true;
            g.clicks[0] -= 1;
            g.credits[0] += if big { 6 } else { 3 };
            if big && g.rig.has_kind(Kind::Resource) {
                Prompt {
                    id,
                    resume: Phase::Response,
                    site: Some(site),
                    step: Step::ReturnResource,
                    first: None,
                }
                .open(g);
            }
            return Ok(());
        }
        if name == "the_holo_man" {
            g.clicks[0] -= 1;
            Prompt {
                id,
                resume: Phase::Response,
                site: Some(site),
                step: Step::Turn(turn::Question::Holo),
                first: None,
            }
            .open(g);
            return Ok(());
        }
        if name != "calvin_b4l3y" {
            return Err("Unsupported Corp click ability");
        }
        g.clicks[0] -= 1;
        g.servers.calvin_used.push((site.0, g.serial));
        draw(g, 2);
        return Ok(());
    }
    if g.phase.window().is_none() || paid(g, site, p) != Some(a) {
        return Err("Invalid paid ability");
    }
    if name == "drago_ivanov" {
        let p = g.servers.get_mut(site).unwrap();
        p.advancement -= 2;
        p.extra.spent_advancement = true;
        g.passed = false;
        let resume = g.phase;
        if crate::identity::take_tag(g)? {
            g.servers.drago = Some(resume);
        }
        return Ok(());
    }
    if matches!(name, "hype_machine" | "vladisibirsk_city_grid") {
        g.passed = false;
        Prompt {
            id,
            resume: g.phase,
            site: Some(site),
            step: Step::Hype,
            first: None,
        }
        .open(g);
        return Ok(());
    }
    if name == "perfect_recall" {
        g.passed = false;
        Prompt {
            id,
            resume: g.phase,
            site: Some(site),
            step: Step::Recall,
            first: None,
        }
        .open(g);
        return Ok(());
    }
    if matches!(name, "b_1001" | "the_red_room") {
        if name == "b_1001" {
            use crate::identity::synapse;
            g.tags -= 1;
            if synapse::removed(g, synapse::Resume::B1001(g.phase))? {
                return Ok(());
            }
        } else {
            let p = g.servers.get_mut(site).unwrap();
            p.power -= 1;
            p.extra.spent_power = true;
        }
        g.side = Side::Runner;
        g.passed = false;
        return crate::rig::Stop::Window(g.phase, Side::Runner).attempt(g);
    }
    let stored = p.credit;
    let step = match name {
        "spin_doctor" => Step::Recycle,
        "moon_pool" => Step::Trash,
        "mavirus" => Step::Recycle, // trashes itself, no selection
        "charlotte_cacador" | "cybersand_harvester" => Step::Recycle,
        _ => return Err("Unsupported Corp paid ability"),
    };
    if matches!(
        name,
        "cybersand_harvester" | "charlotte_cacador" | "mavirus"
    ) {
        yakov(g, site.0);
    }
    g.servers.remove_root(site, true);
    g.passed = false;
    if name == "cybersand_harvester" {
        if (crate::identity::corp(g) == "ob_superheavy_logistics_extract_export_excel"
            && g.identity.corp_used != Some(g.serial))
            || (stored > 0 && crate::identity::corp(g) == "the_zwicky_group_invisible_hands")
        {
            return Err("Unsupported Cybersand trash or income reaction");
        }
        g.archive(id, true);
        g.credits[0] += i16::from(stored);
        return Ok(());
    }
    if name == "charlotte_cacador" {
        g.archive(id, true);
        if crate::identity::ob::pause(g, id) {
            return Ok(());
        }
        g.credits[0] += 3;
        return Ok(());
    }
    if name == "mavirus" {
        g.archive(id, true);
        if crate::identity::ob::pause(g, id) {
            return Ok(());
        }
        crate::rig::purge(g);
        return Ok(());
    }
    g.servers.removed.push(id);
    let prompt = Prompt {
        id,
        resume: g.phase,
        site: None,
        step,
        first: None,
    };
    if name == "moon_pool" && !g.deal.corp.hand.is_empty() {
        prompt.open(g);
        Ok(())
    } else {
        recycle(g, prompt)
    }
}

pub(crate) mod turn;

#[derive(Debug, Clone, Copy)]
enum AfterGrid {
    Yagi(CardId, u8),
    Basic,
    Operation,
    AgendaInstall,
    Encounter,
    Ob(crate::identity::ob::Offer),
    Install(CardId, u8),
}

pub(crate) fn tranquility(g: &mut Game, site: Site) {
    // A retained Grid fires after replacements and before the source of
    // the install continues. Ob's card is installed, no longer set aside.
    let after = if let Some(offer) = g.identity.ob.take() {
        AfterGrid::Ob(offer)
    } else if crate::encounter::placing(g) {
        AfterGrid::Encounter
    } else if crate::corp::agendas::research::free(g) || crate::corp::agendas::poetri_install(g) {
        AfterGrid::AgendaInstall
    } else if let Some(Prompt {
        step: Step::Humanoid(humanoid::Choice::Server { source, count, .. }),
        ..
    }) = g.servers.prompt
    {
        AfterGrid::Install(source, count + 1)
    } else if g
        .resolving
        .is_some_and(|id| card(id).kind == Kind::Operation)
    {
        AfterGrid::Operation
    } else {
        AfterGrid::Basic
    };
    Prompt {
        id: g.servers.get(site).unwrap().id,
        resume: match after {
            AfterGrid::Encounter => Phase::EncounterIce,
            AfterGrid::Ob(offer) => offer.resume,
            AfterGrid::AgendaInstall if crate::corp::agendas::poetri_install(g) => Phase::Agenda,
            _ => Phase::Response,
        },
        site: Some(site),
        step: if g.identity.bangun.is_some() {
            Step::InstallOrder
        } else {
            Step::Tranquility(after)
        },
        first: None,
    }
    .open(g);
}

pub(crate) fn on_agenda(g: &mut Game, server: &str, score: bool) -> Result<bool, &'static str> {
    let phat = g.servers.agenda_turn != Some(g.serial) && active(g, None, "phat_gioan_baotixita");
    if !score && phat && active(g, Some(server), "tucana") {
        return Err("Unsupported simultaneous Phat and Tucana on steal");
    }
    rewards::collect(g, server, score, phat)?;
    Ok(phat)
}

/// The trigger belongs to each scored copy. Send a Message retains its
/// intrinsic reaction even if recovery moves the stolen agenda back to HQ.
#[derive(Clone, Debug)]
pub(crate) struct Divest {
    slots: Vec<usize>,
    message: bool,
}

pub(crate) fn divest(g: &mut Game, stolen: CardId, phat: bool) -> Result<bool, &'static str> {
    let slots: Vec<_> = g.scored[0]
        .iter()
        .enumerate()
        .filter_map(|(i, &id)| (card(id).id == "divested_trust").then_some(i))
        .collect();
    if slots.is_empty() {
        return Ok(false);
    }
    let server = g.run.as_ref().unwrap().access_server();
    if phat
        || !g.servers.power_triggers.is_empty()
        || active(g, Some(server), "tucana")
        || active(g, None, "vera_ivanovna_shuyskaya")
        || matches!(
            card(g.identities[0]).id.as_str(),
            "poetri_luxury_brands_all_the_rage" | "thule_subsea_safety_below"
        )
        || (crate::identity::corp(g) == "epiphany_analytica_nations_undivided"
            && g.identity.corp_used != Some(g.serial))
        || matches!(
            card(stolen).id.as_str(),
            "fujii_asset_retrieval"
                | "sting"
                | "witch_hunt"
                | "the_basalt_spire"
                | "next_big_thing"
                | "tomorrows_headline"
                | "oracle_thinktank"
        )
    {
        return Err("Unsupported simultaneous Divested Trust steal reactions");
    }
    g.servers.agenda_turn = Some(g.serial);
    g.run.as_mut().unwrap().stolen_focus = Some(stolen);
    g.servers.divest = Some(Divest {
        slots,
        message: card(stolen).id == "send_a_message",
    });
    resume_divest(g)?;
    Ok(true)
}

pub(crate) fn resume_divest(g: &mut Game) -> Result<(), &'static str> {
    let stolen = g
        .run
        .as_ref()
        .and_then(|r| r.stolen_focus)
        .ok_or("Missing stolen agenda for Divested Trust")?;
    let state = g
        .servers
        .divest
        .as_ref()
        .ok_or("Missing Divested Trust state")?;
    let step = if state.slots.len() + usize::from(state.message) > 1 {
        Step::DivestOrder
    } else if let Some(&slot) = state.slots.first() {
        Step::Divest(slot)
    } else {
        let message = state.message;
        g.servers.divest = None;
        g.side = Side::Runner;
        g.phase = Phase::Access;
        if message {
            return crate::run::after_steal(g, stolen);
        }
        return crate::run::next(g);
    };
    let id = g.scored[0][state.slots[0]];
    Prompt {
        id,
        site: None,
        resume: Phase::Access,
        step,
        first: None,
    }
    .open(g);
    Ok(())
}

fn recover_stolen(g: &mut Game, p: Prompt, slot: usize) -> Result<(), &'static str> {
    if crate::corp::zwicky(g)
        || !g.delayed.operation_parents.is_empty()
        || g.delayed.lockdown.is_some()
    {
        return Err("Unsupported Divested Trust income or lingering operation");
    }
    let run = g.run.as_mut().unwrap();
    let stolen = run.stolen_focus.ok_or("Missing Divested Trust recovery")?;
    if g.scored[0].get(slot) != Some(&p.id) || g.scored[1].last() != Some(&stolen) {
        return Err("Missing Divested Trust score area card");
    }
    // The same copy cannot be accessed again in the current HQ breach.
    if run.access_server() == "hq" && run.central > 0 {
        return Err("Unsupported Divested Trust during HQ multiaccess");
    }
    let score = g.scored[1].len() - 1;
    let points = if g.identity.agendas.vacheron.iter().any(|&(i, _)| i == score) {
        0
    } else {
        i16::from(card(stolen).points.ok_or("Missing stolen points")?)
            - i16::from(card(stolen).id == "let_them_dream")
    };
    g.servers.removed.push(g.scored[0].remove(slot));
    g.points[0] -= 1;
    crate::corp::agendas::removed(g, Side::Corp, slot);
    g.deal.corp.hand.push(g.scored[1].remove(score));
    g.points[1] -= points;
    crate::corp::agendas::removed(g, Side::Runner, score);
    crate::corp::income(g, 5);
    Ok(())
}

pub(crate) fn vera_score(g: &mut Game, site: Site) {
    Prompt {
        id: g.servers.get(site).unwrap().id,
        site: Some(site),
        resume: g.phase,
        step: Step::Vera(false, vera::Order::default()),
        first: None,
    }
    .open(g);
}

// Vera may inspect the grip only after the Corp accepts the reveal.
// Keep the stolen card as the access source throughout this interruption.
pub(crate) fn vera(g: &mut Game, id: CardId, phat: bool) -> Result<bool, &'static str> {
    let source = {
        let mut live = sources(g).filter(|(_, p)| card(p.id).id == "vera_ivanovna_shuyskaya");
        let Some((site, p)) = live.next() else {
            return Ok(false);
        };
        if live.next().is_some()
            || phat
            || !g.servers.power_triggers.is_empty()
            || active(g, Some(g.run.as_ref().unwrap().server), "tucana")
            || matches!(
                card(g.identities[0]).id.as_str(),
                "poetri_luxury_brands_all_the_rage" | "thule_subsea_safety_below"
            )
            || matches!(
                card(id).id.as_str(),
                "send_a_message"
                    | "fujii_asset_retrieval"
                    | "sting"
                    | "witch_hunt"
                    | "the_basalt_spire"
                    | "next_big_thing"
            )
        {
            return Err("Unsupported simultaneous Vera agenda reactions");
        }
        (site, p.id)
    };
    let order = vera::Order::new(g, id);
    g.servers.agenda_turn = Some(g.serial);
    g.run.as_mut().unwrap().stolen_focus = Some(id);
    let prompt = Prompt {
        id: source.1,
        site: Some(source.0),
        resume: Phase::Access,
        step: Step::VeraOrder(order),
        first: None,
    };
    order.next(g, prompt)?;
    Ok(true)
}

// The agenda is already in the score area. Damage from a stolen agenda is
// a separate event, so the Corp may need to order it before paying power.
pub(crate) fn phat(
    g: &mut Game,
    stolen: Option<CardId>,
    damage: usize,
) -> Result<(), &'static str> {
    let site = {
        let mut matching = sources(g).filter(|(_, p)| card(p.id).id == "phat_gioan_baotixita");
        let site = matching.next().ok_or("Missing Phat")?.0;
        if matching.next().is_some() {
            return Err("Unsupported simultaneous Phat triggers");
        }
        site
    };
    let resume = if let Some(id) = stolen {
        g.run.as_mut().unwrap().stolen_focus = Some(id);
        Phase::Access
    } else {
        g.phase
    };
    let p = Prompt {
        id: g.servers.get(site).unwrap().id,
        resume,
        site: Some(site),
        step: if damage > 0 {
            Step::PhatOrder(damage)
        } else {
            Step::Phat(0)
        },
        first: None,
    };
    if damage > 0 {
        p.open(g);
        Ok(())
    } else {
        phat_offer(g, p, 0)
    }
}

pub(crate) fn phat_offer(g: &mut Game, p: Prompt, later: usize) -> Result<(), &'static str> {
    if g.servers.get(p.site.unwrap()).unwrap().power > 0 {
        Prompt {
            step: Step::Phat(later),
            ..p
        }
        .open(g);
        Ok(())
    } else {
        phat_damage(g, p, 0, later)
    }
}

fn phat_damage(g: &mut Game, p: Prompt, spend: u8, later: usize) -> Result<(), &'static str> {
    p.restore(g);
    if spend > 0 {
        let source = g.servers.get_mut(p.site.unwrap()).unwrap();
        source.power -= spend;
        source.extra.spent_power = true;
    }
    if crate::encounter::take(
        g,
        1 + usize::from(spend),
        false,
        Side::Corp,
        crate::encounter::Resume::Phat(p.resume, later),
    )? {
        return Ok(());
    }
    after_phat(g, p.resume, later)
}

pub(crate) fn after_phat(g: &mut Game, resume: Phase, later: usize) -> Result<(), &'static str> {
    if later > 0
        && crate::encounter::take(
            g,
            later,
            false,
            Side::Corp,
            crate::encounter::Resume::Phat(resume, 0),
        )?
    {
        return Ok(());
    }
    if resume == Phase::Access {
        g.side = Side::Runner;
        if !g.servers.power_triggers.is_empty() {
            return rewards::resume(g, Side::Runner);
        }
        crate::run::next(g)
    } else {
        crate::identity::after_score(g)
    }
}

pub(crate) fn can_run(g: &Game, server: &str) -> bool {
    !server.starts_with("remote")
        || g.servers.first_run == Some(g.serial)
        || !active(g, None, "front_company")
}

pub(crate) fn run_clicks(g: &Game, server: &str) -> u8 {
    sources(g)
        .filter(|(s, p)| s.0 == server && card(p.id).id == "cold_site_server")
        .fold(0u8, |n, (_, p)| n.saturating_add(p.power))
}

pub(crate) fn hand_penalty(g: &Game) -> usize {
    sources(g)
        .filter(|(_, p)| card(p.id).id == "dr_vientiane_keeling")
        .map(|(_, p)| usize::from(p.power))
        .sum()
}

// An earlier reaction can derez or trash the source, or shift the slot of
// a surviving copy. Never transfer the listener to a replacement.
fn active_source(g: &Game, original: Site, instance: u32) -> Option<Site> {
    let same = |s| g.servers.get(s).is_some_and(|p| p.instance == instance);
    let current = if same(original) {
        original
    } else {
        installed(g).find_map(|(s, _)| same(s).then_some(s))?
    };
    (g.servers.get(current)?.rezzed && (current.1 || !crate::rig::fire::blank(g, current.0)))
        .then_some(current)
}

pub(crate) fn run_start(g: &mut Game) -> Result<(), &'static str> {
    score_ice::collect(g)?;
    let first = g.servers.first_run.replace(g.serial) != Some(g.serial);
    let tributary = if first {
        let mut ice = g
            .servers
            .iter()
            .flat_map(|s| {
                s.ice.iter().enumerate().filter_map(move |(i, p)| {
                    (p.rezzed && card(p.id).id == "tributary").then_some((s.id, true, i))
                })
            })
            .filter(|&site| !crate::rig::hosts::attached(g, site, "hush"));
        let site = ice.next();
        if site.is_some()
            && (ice.next().is_some()
                || active(g, None, "tiered_subscription")
                || !g.servers.subscriptions.is_empty())
        {
            return Err("Unsupported simultaneous Tributary run-start triggers");
        }
        site
    } else {
        None
    };
    // Archives is tracked separately, even if the asset was unrezzed or
    // protected at the time of that turn's first Archives run.
    if g.run.as_ref().is_some_and(|r| r.server == "archives")
        && g.servers.first_archives.replace(g.serial) != Some(g.serial)
    {
        let n = sources(g)
            .filter(|(site, p)| {
                card(p.id).id == "front_company"
                    && g.servers.iter().any(|s| s.id == site.0 && s.ice.is_empty())
            })
            .count();
        if n > 0 {
            if n > 1
                || tributary.is_some()
                || !g.servers.subscriptions.is_empty()
                || (first && active(g, None, "tiered_subscription"))
                || g.rig.pieces.iter().any(|p| {
                    matches!(
                        card(p.id).id.as_str(),
                        "side_hustle" | "knickknack_obrian" | "methuselah" | "prognostic_q_loop"
                    )
                })
            {
                return Err("Unsupported simultaneous Front Company run start");
            }
            crate::encounter::damage(g, 2)?;
        }
    }
    if !first {
        return Ok(());
    }
    let mut listeners: Vec<_> = sources(g)
        .filter(|(_, p)| card(p.id).id == "tiered_subscription")
        .map(|(site, p)| Source::Installed(site, p.instance))
        .collect();
    if let Some(site) = tributary {
        listeners.push(Source::Installed(
            site,
            g.servers.get(site).unwrap().instance,
        ));
    }
    listeners.append(&mut g.servers.subscriptions);
    g.servers.subscriptions = listeners;
    Ok(())
}

pub(super) fn advance_order(g: &mut Game, site: Site) {
    Prompt {
        id: g.servers.get(site).unwrap().id,
        site: Some(site),
        step: Step::AdvanceOrder,
        resume: Phase::Response,
        first: None,
    }
    .open(g)
}

pub(crate) fn subscription_order(g: &mut Game) -> Result<(), &'static str> {
    // Laboratory can rez Hákarl and derez a pending Tiered Subscription.
    // Validate even the final source before resolving it automatically.
    let mut pending = std::mem::take(&mut g.servers.subscriptions);
    pending.retain_mut(|source| {
        let Source::Installed(site, instance) = source else {
            return true;
        };
        let Some(current) = active_source(g, *site, *instance) else {
            return false;
        };
        *site = current;
        !current.1 || !crate::rig::hosts::attached(g, current, "hush")
    });
    g.servers.subscriptions = pending;
    if g.servers.subscriptions.len() > 1 {
        if g.phase != Phase::Initiation {
            return Err("Unsupported Runner run-start choice before Tiered Subscriptions");
        }
        let first = g.servers.subscriptions[0].order(g);
        Prompt {
            id: first.id.unwrap(),
            site: None,
            resume: Phase::Initiation,
            first: None,
            step: Step::Tiered,
        }
        .open(g);
    } else if let Some(source) = g.servers.subscriptions.pop() {
        start_source(g, source)?;
    }
    Ok(())
}

fn start_source(g: &mut Game, source: Source) -> Result<(), &'static str> {
    match source {
        Source::Installed(site, _) if site.1 => {
            Prompt {
                id: g.servers.get(site).unwrap().id,
                site: Some(site),
                resume: Phase::Initiation,
                first: None,
                step: Step::Tributary,
            }
            .open(g);
        }
        Source::Installed(_, _) => g.credits[0] += 1,
        Source::Stegodon(slot) => stegodon(g, slot),
        Source::Laboratory(slot) => return agendas::start(g, slot),
        Source::Sync(_) => return crate::run::sync_start(g),
    }
    Ok(())
}

fn stegodon(g: &mut Game, slot: usize) {
    if score_ice::targets(g).next().is_some() {
        Prompt {
            id: g.scored[0][slot],
            site: None,
            resume: Phase::Initiation,
            first: None,
            step: Step::Stegodon(slot),
        }
        .open(g);
    }
}

pub(crate) fn cayambe(g: &mut Game) -> Result<(), &'static str> {
    use crate::rig::credits::{Purpose, money};
    let server = g.run.as_ref().ok_or("Missing approach")?.server;
    let Some((site, id)) = sources(g)
        .find(|(s, p)| s.0 == server && card(p.id).id == "cayambe_grid")
        .map(|(s, p)| (s, p.id))
    else {
        return Ok(());
    };
    let s = g.servers.iter().find(|s| s.id == server).unwrap();
    let toll = 2 * s.ice.iter().filter(|p| p.advancement > 0).count() as i16;
    if money(g, Purpose::Other) < toll {
        return crate::rig::Stop::Toll.attempt(g);
    }
    Prompt {
        id,
        site: Some(site),
        first: None,
        resume: Phase::ApproachServer,
        step: Step::Cayambe(toll),
    }
    .open(g);
    g.side = Side::Runner;
    Ok(())
}

/// Sacrifice Zone Expansion is faceup without being rezzed. A decline does
/// not consume its once-per-turn payment. Track each installed copy.
pub(crate) fn collect_sacrifices(g: &mut Game) -> Result<(), &'static str> {
    let run = g.run.as_mut().unwrap();
    let server = run.server;
    for s in g.servers.iter().filter(|s| s.id != server) {
        for (i, p) in s.root.iter().enumerate() {
            if p.advancement > 0
                && p.extra.sacrifice != Some(g.serial)
                && card(p.id).id == "sacrifice_zone_expansion"
            {
                run.sacrifices.push((s.id, false, i));
            }
        }
    }
    if run.sacrifices.is_empty() {
        return Ok(());
    }
    if !run.central_order.is_empty()
        || active(g, Some(server), "adrian_seis")
        || active(g, Some(server), "daily_quest")
        || crate::identity::campus_trigger(g, server)
        || (card(g.identities[0]).id == "pravdivost_consulting_political_solutions"
            && g.identity.corp_used != Some(g.serial))
        || g.delayed
            .lockdown
            .is_some_and(|id| card(id).id == "argus_crackdown")
    {
        return Err("Unsupported simultaneous Sacrifice Zone Expansion success triggers");
    }
    Ok(())
}

pub(crate) fn next_sacrifice(g: &mut Game) -> Result<bool, &'static str> {
    let pending = &mut g.run.as_mut().unwrap().sacrifices;
    let Some(&site) = pending.first() else {
        return Ok(false);
    };
    for &s in pending.iter() {
        if !g
            .servers
            .get(s)
            .is_some_and(|p| card(p.id).id == "sacrifice_zone_expansion" && p.advancement > 0)
        {
            return Err("Missing pending Sacrifice Zone Expansion");
        }
    }
    let ordering = pending.len() > 1;
    Prompt {
        id: g.servers.get(site).unwrap().id,
        site: if ordering { None } else { pending.pop() },
        first: None,
        step: if ordering {
            Step::SacrificeOrder
        } else {
            Step::Sacrifice
        },
        resume: Phase::ApproachServer,
    }
    .open(g);
    Ok(true)
}

pub(crate) fn success(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    if crate::identity::campus_trigger(g, server)
        && (active(g, Some(server), "daily_quest")
            || g.delayed.manifold == Some(server)
            || g.delayed
                .lockdown
                .is_some_and(|id| card(id).id == "argus_crackdown"))
    {
        return Err("Unsupported simultaneous campus success triggers");
    }
    utility::central_success(g, server)?;
    if active(g, Some(server), "adrian_seis") && active(g, Some(server), "daily_quest") {
        return Err("Unsupported simultaneous Adrian Seis success triggers");
    }
    if active(g, Some(server), "daily_quest") && !crate::identity::defer_quest(g, server)? {
        g.run.as_mut().unwrap().quest_payout = true;
    }
    g.servers
        .last_success
        .retain(|&(s, serial)| s != server && serial == g.serial);
    g.servers.last_success.push((server, g.serial));
    Ok(())
}

pub(crate) fn anoetic(g: &mut Game, site: Site) -> Result<bool, &'static str> {
    let id = g.servers.get(site).ok_or("Missing Anoetic Void")?.id;
    if g.deal.corp.hand.len() < 2 || g.credits[0] < 2 {
        return Ok(false);
    }
    Prompt {
        id,
        resume: Phase::ApproachServer,
        site: Some(site),
        step: Step::OfferEnd,
        first: None,
    }
    .open(g);
    Ok(true)
}

pub(crate) fn installed(g: &Game) -> impl Iterator<Item = (Site, CardId)> + '_ {
    g.servers.iter().flat_map(|s| {
        [(true, &s.ice), (false, &s.root)]
            .into_iter()
            .flat_map(move |(ice, row)| {
                row.iter()
                    .enumerate()
                    .map(move |(i, p)| ((s.id, ice, i), p.id))
            })
    })
}

fn destinations(g: &Game, from: Site, id: CardId) -> impl Iterator<Item = &'static str> + '_ {
    let c = card(id);
    let region = super::has_subtype(c, "region");
    g.servers
        .iter()
        .filter(move |s| {
            s.id != from.0
                && super::location(c, s.id)
                && (!region
                    || !s
                        .root
                        .iter()
                        .any(|p| super::has_subtype(card(p.id), "region")))
        })
        .map(|s| s.id)
}

fn movable_upgrades(g: &Game) -> impl Iterator<Item = Action> + '_ {
    installed(g)
        .filter(|&(site, id)| {
            card(id).kind == Kind::Upgrade
                && g.servers.get(site).unwrap().rezzed
                && destinations(g, site, id).next().is_some()
        })
        .map(|(site, id)| Action {
            kind: "select",
            site: Some(site),
            id: Some(id),
            ..Default::default()
        })
}

fn trieste_targets(g: &Game) -> impl Iterator<Item = Action> + '_ {
    installed(g)
        .filter(|(site, id)| {
            site.1
                && g.servers.get(*site).unwrap().rezzed
                && super::has_subtype(card(*id), "bioroid")
        })
        .map(|(site, id)| Action {
            kind: "select",
            site: Some(site),
            id: Some(id),
            ..Action::default()
        })
}

pub(crate) fn choices(g: &Game, out: &mut Vec<Action>) {
    let p = g.servers.prompt.unwrap();
    let mut pick = Action {
        kind: "select",
        ..Action::default()
    };
    match p.step {
        Step::Contest(s) => return s.choices(g, p, out),
        Step::Nanisivik => return nanisivik::choices(g, p, out),
        Step::Detached(q) => return q.options(g, out),
        Step::Mahkota(_, fee) => {
            out.extend(split(g, p.site.unwrap(), fee).rev().map(|n| Action {
                kind: "choice",
                contribution: Some(n),
                ..Default::default()
            }));
            return;
        }
        Step::CentralOrder => {
            for &site in &g.run.as_ref().unwrap().central_order {
                out.push(Action {
                    kind: "choice",
                    purpose: Some("order"),
                    trigger: Some("success"),
                    site,
                    id: Some(site.map_or(g.identities[0], |s| g.servers.get(s).unwrap().id)),
                    ..Default::default()
                });
            }
            out.extend(crate::identity::argus_order(g));
            return;
        }
        Step::SacrificeOrder => {
            for &site in &g.run.as_ref().unwrap().sacrifices {
                out.push(Action {
                    kind: "choice",
                    purpose: Some("order"),
                    trigger: Some("success"),
                    site: Some(site),
                    id: Some(p.id),
                    ..Default::default()
                });
            }
            return;
        }
        Step::Tributary | Step::Sacrifice => {
            out.extend([true, false].map(|b| Action {
                kind: "choice",
                answer: Some(b),
                ..Default::default()
            }));
            return;
        }
        Step::Utility(q) => return utility::choices(g, p, q, out),
        Step::Yagi(_, choice) => return choice.options(g, out),
        Step::SwapIce => {
            for s in g.servers.iter() {
                for (i, q) in s.ice.iter().enumerate() {
                    let site = (s.id, true, i);
                    if Some(site) != p.site {
                        out.push(Action {
                            id: Some(q.id),
                            site: Some(site),
                            ..pick
                        });
                    }
                }
            }
            return;
        }
        Step::Humanoid(q) => return humanoid::choices(g, p, q, out),
        Step::MerciaSite(_) => {
            super::quotes(
                g,
                Action {
                    kind: "choice",
                    purpose: Some("install"),
                    id: Some(p.id),
                    ..Default::default()
                },
                out,
            );
            for a in out {
                a.id = None;
                a.credit_cost = a.credit_cost.map(|c| (c - 1).max(0));
            }
            return;
        }
        Step::Mercia => {
            pick.purpose = Some("install");
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if card(id).kind == Kind::Ice {
                    out.push(Action {
                        hand: Some(i),
                        id: Some(id),
                        ..pick
                    });
                }
            }
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..pick
            });
            return;
        }
        Step::Leo => {
            out.extend(bioroids(g).map(|(site, id)| Action {
                id: Some(id),
                site: Some(site),
                purpose: Some("trash"),
                ..pick
            }));
            return;
        }
        Step::DivestOrder => {
            let state = g.servers.divest.as_ref().unwrap();
            let base = Action {
                kind: "choice",
                purpose: Some("order"),
                trigger: Some("steal"),
                ..Action::default()
            };
            if state.message {
                out.push(Action {
                    id: g.run.as_ref().unwrap().stolen_focus,
                    runner_score: Some(g.scored[1].len() - 1),
                    ..base
                });
            }
            out.extend(state.slots.iter().map(|&i| Action {
                id: Some(g.scored[0][i]),
                corp_score: Some(i),
                ..base
            }));
            return;
        }
        Step::Divest(_) => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                purpose: Some("forfeit"),
                ..Action::default()
            }));
            return;
        }
        Step::VeraOrder(order) => return order.options(g, p, out),
        Step::Vera(choose, _) => {
            if choose {
                // Identical titles can occupy distinct places in the grip.
                // The slot is private to the simulator and never encoded.
                out.extend(
                    g.deal
                        .runner
                        .hand
                        .iter()
                        .enumerate()
                        .map(|(slot, &id)| Action {
                            kind: "choice",
                            id: Some(id),
                            stack_slot: Some(slot),
                            ..Default::default()
                        }),
                );
            } else {
                out.extend([true, false].map(|answer| Action {
                    kind: "choice",
                    answer: Some(answer),
                    ..Default::default()
                }));
            }
            return;
        }
        Step::Lotus(_) => {
            out.extend(movable_upgrades(g));
            return;
        }
        Step::LotusDestination => {
            out.extend(destinations(g, p.site.unwrap(), p.id).map(|dest| Action {
                kind: "choice",
                mode: Some(dest),
                purpose: Some("moveUpgrade"),
                ..Default::default()
            }));
            return;
        }
        Step::LotusAdvance => return turn::choices(g, p, turn::Question::Isaac, out),
        Step::Turn(q) => return turn::choices(g, p, q, out),
        Step::Trieste => {
            out.extend(trieste_targets(g));
            return;
        }
        Step::Hype => {
            let source = p.site.unwrap();
            out.extend(
                installed(g)
                    .filter(|(site, _)| {
                        site.0 == source.0
                            && !site.1
                            && *site != source
                            && super::advanceable(g.servers.get(*site).unwrap())
                    })
                    .map(|(site, id)| Action {
                        purpose: Some("advance"),
                        site: Some(site),
                        id: Some(id),
                        ..pick
                    }),
            );
            return;
        }
        Step::RezOrder(_) => {
            out.extend(rez::choices(g).map(|(_, choice)| choice));
            return;
        }
        Step::AgendaRun(q) => return q.choices(g, out),
        Step::AdvanceOrder => {
            let a = Action {
                kind: "choice",
                purpose: Some("order"),
                trigger: Some("advance"),
                id: Some(g.identities[0]),
                ..Action::default()
            };
            out.push(a);
            out.push(Action {
                id: Some(p.id),
                site: p.site,
                ..a
            });
            return;
        }
        Step::PowerOrder(agenda) => return rewards::choices(g, p, agenda, out),
        Step::Tiered => {
            out.extend(g.servers.subscriptions.iter().map(|source| source.order(g)));
            return;
        }
        Step::Stegodon(_) => {
            out.extend(score_ice::targets(g));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..Default::default()
            });
            return;
        }
        Step::PhatOrder(_) => {
            let option = Action {
                kind: "choice",
                purpose: Some("order"),
                trigger: Some("steal"),
                ..Action::default()
            };
            out.push(Action {
                id: g.scored[1].last().copied(),
                runner_score: Some(g.scored[1].len() - 1),
                ..option
            });
            out.push(Action {
                id: Some(p.id),
                site: p.site,
                ..option
            });
            return;
        }
        Step::Phat(_) => {
            let power = g.servers.get(p.site.unwrap()).unwrap().power;
            out.extend((0..=power.min(2)).map(|n| Action {
                kind: "choice",
                contribution: Some(i16::from(n)),
                ..Action::default()
            }));
            return;
        }
        Step::Cayambe(_) => {
            out.extend([true, false].map(|yes| Action {
                kind: "choice",
                answer: Some(yes),
                ..Default::default()
            }));
            return;
        }
        Step::InstallOrder => {
            for site in [None, p.site] {
                out.push(Action {
                    kind: "choice",
                    purpose: Some("order"),
                    trigger: Some("install"),
                    site,
                    id: Some(if site.is_some() {
                        p.id
                    } else {
                        g.identities[0]
                    }),
                    ..Default::default()
                });
            }
            return;
        }
        Step::Tranquility(_) => {
            out.extend([true, false].map(|first| Action {
                kind: "choice",
                first_option: Some(first),
                ..Action::default()
            }));
            return;
        }
        Step::ReturnResource => {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if card(p.id).kind == Kind::Resource {
                    out.push(Action {
                        rig: Some(i),
                        id: Some(p.id),
                        ..pick
                    });
                }
            }
            return;
        }
        Step::Sermon(_) => {
            out.extend(g.deal.corp.hand.iter().enumerate().map(|(i, &id)| Action {
                hand: Some(i),
                id: Some(id),
                purpose: Some("returnToDeck"),
                ..pick
            }));
            return;
        }
        Step::Basalt(_) => {
            for (i, &id) in g.discard[0].iter().enumerate() {
                out.push(Action {
                    id: Some(id),
                    archives: Some(i),
                    purpose: Some("recover"),
                    ..pick
                });
            }
            return;
        }
        Step::Recall => {
            out.extend(g.deal.corp.hand.iter().enumerate().map(|(i, &id)| Action {
                hand: Some(i),
                id: Some(id),
                ..pick
            }));
            return;
        }
        Step::OfferEnd => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Action::default()
            }));
            return;
        }
        Step::Excavate | Step::Advance(_) | Step::Edition(_) => {
            let counters = matches!(p.step, Step::Advance(_) | Step::Edition(_));
            pick.purpose = Some(if counters { "advance" } else { "trash" });
            for (site, id) in installed(g) {
                if Some(site) != p.site {
                    out.push(Action {
                        id: Some(id),
                        site: Some(site),
                        ..pick
                    });
                }
            }
            if counters {
                out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
                    id: Some(p.id),
                    rig: Some(i),
                    ..pick
                }));
                if matches!(p.step, Step::Edition(_)) {
                    return;
                }
            }
        }
        Step::Trash | Step::PayEnd => {
            pick.purpose = Some("trash");
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if Some(i) != p.first {
                    out.push(Action {
                        id: Some(id),
                        hand: Some(i),
                        ..pick
                    });
                }
            }
            if matches!(p.step, Step::PayEnd) {
                return;
            }
        }
        Step::Recycle => {
            pick.purpose = Some("recycle");
            for (i, &id) in g.discard[0].iter().enumerate() {
                if Some(i) != p.first && recyclable(g, p, i) {
                    out.push(Action {
                        id: Some(id),
                        archives: Some(i),
                        ..pick
                    });
                }
            }
        }
    }
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: pick.purpose,
        ..Action::default()
    });
}

fn recyclable(g: &Game, p: Prompt, i: usize) -> bool {
    card(p.id).id == "spin_doctor" || !g.archives_public[i]
}

fn recycle(g: &mut Game, p: Prompt) -> Result<(), &'static str> {
    let p = Prompt {
        step: Step::Recycle,
        first: None,
        ..p
    };
    if (0..g.discard[0].len()).any(|i| recyclable(g, p, i)) {
        p.open(g);
        Ok(())
    } else {
        shuffle(g, p, None)
    }
}

// Both cards shuffle even when no card was picked. Each selected copy
// moves to the top of R&D before the shared Fisher-Yates shuffle.
fn shuffle(g: &mut Game, p: Prompt, second: Option<usize>) -> Result<(), &'static str> {
    let moon = card(p.id).id == "moon_pool";
    if moon && (p.first.is_some() || second.is_some()) {
        crate::identity::reveal(g);
    }
    let mut agendas = 0;
    for i in selected(p.first, second) {
        let id = g.discard[0].remove(i);
        g.archives_public.remove(i);
        if card(id).kind == Kind::Agenda {
            agendas += 1
        }
        g.deal.corp.deck.insert(0, id);
    }
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
    if moon && agendas > 0 && (installed(g).next().is_some() || !g.rig.pieces.is_empty()) {
        Prompt {
            step: Step::Advance(agendas),
            first: None,
            ..p
        }
        .open(g);
    } else {
        p.restore(g);
    }
    Ok(())
}

fn selected(first: Option<usize>, second: Option<usize>) -> impl Iterator<Item = usize> {
    first
        .into_iter()
        .chain(second.map(|i| i - usize::from(first.is_some_and(|n| n < i))))
}

pub(crate) fn uninstall(g: &mut Game, site: Site) -> Installed {
    let old = if site.1 {
        crate::rig::hosts::edit_ice(g, site.0, &[site.2], None);
        let i = g.servers.sites.iter().position(|s| s.id == site.0).unwrap();
        let s = &mut g.servers.sites[i];
        let p = s.ice.remove(site.2);
        if i >= 3 && s.root.is_empty() && s.ice.is_empty() {
            g.servers.sites.remove(i);
        }
        p
    } else {
        g.servers.remove_root(site, true)
    };
    g.bad_pub += old.extra.hosted_bad_pub;
    old
}

pub(crate) fn trash_installed(g: &mut Game, site: Site) -> Installed {
    yakov(g, site.0);
    archive_installed(g, site)
}

pub(crate) type YakovSource = (CardId, Option<Site>);

// Snapshot the active listener before trashing. Its address in the Ob order
// menu is the resulting root slot, or the latest Archives card for self-trash.
pub(crate) fn trash_for_ob(g: &mut Game, site: Site) -> (Installed, Option<YakovSource>) {
    let yakov = sources(g)
        .find(|(s, p)| s.0 == site.0 && card(p.id).id == YAKOV)
        .map(|(mut s, p)| {
            if s == site {
                return (p.id, None);
            }
            if !site.1 && s.2 > site.2 {
                s.2 -= 1;
            }
            (p.id, Some(s))
        });
    (archive_installed(g, site), yakov)
}

fn archive_installed(g: &mut Game, site: Site) -> Installed {
    let old = uninstall(g, site);
    g.archive(old.id, old.rezzed || old.faceup());
    old
}

// The search and installation triggered by Ob may have shifted or removed
// the selected copy. An incoming replacement never inherits the counter.
pub(crate) fn hype_advance(g: &mut Game, instance: u32) -> Result<(), &'static str> {
    if let Some(p) = g
        .servers
        .sites
        .iter_mut()
        .flat_map(|s| &mut s.root)
        .find(|p| p.instance == instance)
    {
        p.advancement = p.advancement.checked_add(1).ok_or("Too many counters")?;
    }
    Ok(())
}

pub(crate) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let p = g.servers.prompt.ok_or("Missing root prompt")?;
    let mut menu = Vec::new();
    choices(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid root choice");
    }
    match p.step {
        Step::Contest(s) => return s.answer(g, p, a),
        Step::Yagi(left, choice) => {
            p.restore(g);
            match choice.resolve(g, a)? {
                yagi::Next::Choose(next) => {
                    let prompt = Prompt {
                        step: Step::Yagi(left, next),
                        ..p
                    };
                    if let yagi::Choice::Replace(site) = choice {
                        return super::after_swap(g, site, super::AfterSwap::Yagi(prompt));
                    }
                    prompt.open(g);
                }
                yagi::Next::Grid(site) => Prompt {
                    id: g.servers.get(site).unwrap().id,
                    site: Some(site),
                    step: Step::Tranquility(AfterGrid::Yagi(p.id, left)),
                    ..p
                }
                .open(g),
                yagi::Next::Done => {}
            }
            return Ok(());
        }
        Step::Nanisivik => return nanisivik::answer(g, p, a),
        Step::Detached(q) => return q.answer(g, p, a),
        Step::Mahkota(target, fee) => {
            p.restore(g);
            return pay_grid(g, p.site.unwrap(), target, fee, a.contribution.unwrap());
        }
        Step::CentralOrder => {
            p.restore(g);
            g.side = Side::Runner;
            if a.corp_other.is_some() {
                return crate::run::after_manifold(g);
            }
            utility::resolve_central(g, a.site)?;
            if next_central(g)? {
                return Ok(());
            }
            return crate::run::after_sacrifice(g);
        }
        Step::SacrificeOrder => {
            let pending = &mut g.run.as_mut().unwrap().sacrifices;
            pending.retain(|&site| Some(site) != a.site);
            Prompt {
                step: Step::Sacrifice,
                site: a.site,
                ..p
            }
            .open(g);
            return Ok(());
        }
        Step::Sacrifice => {
            p.restore(g);
            g.side = Side::Runner;
            if a.answer == Some(true) {
                let card = g
                    .servers
                    .get_mut(p.site.unwrap())
                    .ok_or("Missing Sacrifice Zone Expansion")?;
                card.extra.sacrifice = Some(g.serial);
                card.advancement -= 1;
                card.extra.spent_advancement = true;
                crate::encounter::reactions::meat(g, 1, crate::encounter::Resume::SacrificeZone)?;
            }
            if g.winner.is_some() || g.phase == Phase::Damage {
                return Ok(());
            }
            return crate::run::after_sacrifice(g);
        }
        Step::Tributary => {
            p.restore(g);
            g.side = Side::Runner;
            if a.answer == Some(true) {
                crate::approach::outermost(g, p.site.unwrap())?;
            }
        }
        Step::Utility(q) => return utility::answer(g, p, q, a),
        Step::SwapIce => {
            g.clicks[0] -= 1;
            crate::approach::swap_ice(g, p.site.unwrap(), a.site.unwrap());
            p.restore(g);
        }
        Step::Humanoid(q) => return humanoid::answer(g, p, q, a),
        Step::Trieste => {
            let instance = g.servers.get(a.site.unwrap()).unwrap().instance;
            g.servers.get_mut(p.site.unwrap()).unwrap().extra.trieste = Some(instance);
            p.restore(g);
            return rez::after_trigger(g, p.resume);
        }
        Step::Mercia => {
            if let Some(hand) = a.hand {
                Prompt {
                    id: g.deal.corp.hand[hand],
                    step: Step::MerciaSite(hand),
                    ..p
                }
                .open(g);
            } else {
                p.restore(g);
                g.after_action_end();
            }
        }
        Step::MerciaSite(hand) => {
            p.restore(g);
            g.phase = Phase::Effect;
            return super::install_from_pile(
                g,
                Action {
                    id: Some(p.id),
                    hand: Some(hand),
                    ..a
                },
                false,
                p.site,
                false,
            );
        }
        Step::Leo => {
            p.restore(g);
            trash_installed(g, a.site.unwrap());
            g.identity.corp_used = Some(g.serial);
            g.side = Side::Runner;
            g.passed = false;
            return crate::rig::Stop::Window(g.phase, Side::Runner).attempt(g);
        }
        Step::DivestOrder => {
            p.restore(g);
            if let Some(i) = a.corp_score {
                Prompt {
                    step: Step::Divest(i),
                    ..p
                }
                .open(g);
                return Ok(());
            }
            g.servers.divest.as_mut().unwrap().message = false;
            g.side = Side::Runner;
            return crate::run::after_steal(g, a.id.unwrap());
        }
        Step::Divest(slot) => {
            p.restore(g);
            let state = g.servers.divest.as_mut().unwrap();
            state.slots.retain(|&i| i != slot);
            if a.answer.ok_or("Missing Divested Trust answer")? {
                if state.slots.len() + usize::from(state.message) > 1 {
                    return Err("Unsupported ordering remaining Divested Trust reactions");
                }
                state.slots.clear();
                recover_stolen(g, p, slot)?;
            }
            return resume_divest(g);
        }
        Step::VeraOrder(order) => return order.resolve(g, p, a),
        Step::Vera(choose, order) => {
            if !choose && a.answer == Some(true) {
                Prompt {
                    step: Step::Vera(true, order),
                    ..p
                }
                .open(g);
                return Ok(());
            }
            p.restore(g);
            let resume = if p.resume == Phase::Access {
                g.side = Side::Runner;
                crate::encounter::Resume::Access
            } else {
                crate::encounter::Resume::Score(p.resume)
            };
            if choose {
                let slot = a
                    .stack_slot
                    .filter(|&i| {
                        g.deal
                            .runner
                            .hand
                            .get(i)
                            .is_some_and(|&id| Some(id) == a.id)
                    })
                    .ok_or("Missing revealed card")?;
                let heap = g.discard[1].len();
                g.discard[1].push(g.deal.runner.hand.remove(slot));
                if crate::encounter::reactions::grip_trash(g, heap, resume)? {
                    if order.pending() {
                        return Err("Unsupported grip trash before remaining steal effects");
                    }
                    return Ok(());
                }
            }
            if p.resume == Phase::Access {
                return order.next(g, p);
            }
            return crate::identity::after_score(g);
        }
        Step::Lotus(_) => {
            Prompt {
                id: a.id.unwrap(),
                site: a.site,
                step: Step::LotusDestination,
                ..p
            }
            .open(g);
        }
        Step::LotusDestination => {
            p.restore(g);
            turn::move_upgrade(g, p, a.mode.unwrap(), Step::LotusAdvance);
        }
        Step::LotusAdvance => {
            p.restore(g);
            if let Some(site) = a.site {
                crate::encounter::place_advancement(g, site)?;
            }
        }
        Step::Turn(q) => return turn::answer(g, p, q, a),
        Step::Hype => {
            p.restore(g);
            if card(p.id).id == "vladisibirsk_city_grid" {
                let source = g.servers.get_mut(p.site.unwrap()).unwrap();
                source.advancement -= 2;
                source.extra.spent_advancement = true;
                source.extra.click_used = Some(g.serial);
                let q = g.servers.get_mut(a.site.unwrap()).unwrap();
                q.advancement = q
                    .advancement
                    .checked_add(2)
                    .ok_or("Too many advancement counters")?;
                return Ok(());
            }
            let target = g.servers.get(a.site.unwrap()).unwrap().instance;
            let old = trash_installed(g, p.site.unwrap());
            if !crate::identity::ob::pause_hype(g, old.id, target) {
                hype_advance(g, target)?;
            }
        }
        Step::RezOrder(side) => return rez::select(g, p, side, a),
        Step::AgendaRun(q) => return q.answer(g, p, a),
        Step::AdvanceOrder => {
            // Built to Last and Sacrifice Zone grant fixed payouts without
            // a decision between them. Either order resolves both once.
            g.credits[0] += 5;
            p.restore(g);
        }
        Step::PowerOrder(agenda) => return rewards::resolve(g, p, agenda, a),
        Step::Stegodon(slot) => {
            score_ice::resolve(g, slot, a)?;
            p.restore(g);
            g.side = Side::Runner;
            return subscription_order(g);
        }
        Step::Tiered => {
            let i = g
                .servers
                .subscriptions
                .iter()
                .position(|s| s.order(g) == a)
                .ok_or("Missing run-start source")?;
            p.restore(g);
            g.side = Side::Runner;
            let source = g.servers.subscriptions.remove(i);
            start_source(g, source)?;
            if g.phase == Phase::Initiation {
                return subscription_order(g);
            }
        }
        Step::PhatOrder(n) => {
            p.restore(g);
            if a.runner_score.is_some() {
                if crate::encounter::take(
                    g,
                    n,
                    false,
                    Side::Corp,
                    crate::encounter::Resume::PhatOffer(p),
                )? {
                    return Ok(());
                }
                return phat_offer(g, p, 0);
            }
            return phat_offer(g, p, n);
        }
        Step::Phat(later) => return phat_damage(g, p, a.contribution.unwrap() as u8, later),
        Step::Cayambe(toll) => {
            p.restore(g);
            if a.answer == Some(false) {
                return crate::rig::Stop::Toll.attempt(g);
            } else if toll > 0 && !crate::rig::credits::pay_toll(g, toll, None)? {
                return Err("Unsupported split Cayambe Grid toll");
            }
            return crate::run::breach(g);
        }
        Step::InstallOrder => {
            // Only ordinary installs reach this order. Both matches were
            // collected after replacement, so the chosen root is stable.
            if a.site == p.site {
                Prompt {
                    step: Step::Tranquility(AfterGrid::Basic),
                    resume: Phase::Identity,
                    ..p
                }
                .open(g);
            } else {
                p.restore(g);
                g.identity.after_bangun = p.site;
                g.phase = Phase::Identity;
            }
        }
        Step::Tranquility(after) => {
            p.restore(g);
            if a.first_option == Some(true) {
                g.credits[0] += 2;
            } else {
                let hand = g.deal.corp.hand.len();
                draw(g, 1);
                // Poétri can interrupt a breach. The newly drawn card can
                // fill a pending HQ access or shift the next R&D slot.
                if g.winner.is_none()
                    && matches!(after, AfterGrid::AgendaInstall)
                    && crate::corp::agendas::poetri_install(g)
                    && !g.effect.aside_access
                    && let Some(run) = &mut g.run
                {
                    run.central_draw(hand..g.deal.corp.hand.len(), g.deal.corp.deck.len());
                }
            }
            if g.winner.is_none() {
                match after {
                    AfterGrid::Basic => {}
                    AfterGrid::Yagi(id, left) => {
                        Prompt {
                            id,
                            site: None,
                            step: Step::Yagi(left, yagi::Choice::Jack),
                            ..p
                        }
                        .open(g);
                        g.side = Side::Runner;
                    }
                    AfterGrid::Encounter => return crate::encounter::resume_install(g),
                    AfterGrid::Operation => return crate::effects::after_corp_install(g),
                    AfterGrid::AgendaInstall => return crate::corp::agendas::after_install(g),
                    AfterGrid::Install(source, count) => humanoid::offer(g, source, count),
                    AfterGrid::Ob(offer) => return crate::identity::ob::after_install(g, offer),
                }
            }
        }
        Step::ReturnResource => {
            let i = a.rig.unwrap();
            if card(g.rig.pieces[i].id).id == "madani" {
                return Err("Unsupported Working Prototype hosted cards");
            }
            crate::rig::lose_to_corp(g, i);
            let id = g.discard[1].pop().unwrap();
            g.deal.runner.deck.insert(0, id);
            p.restore(g);
        }
        Step::Sermon(_) => {
            g.deal
                .corp
                .deck
                .insert(0, g.deal.corp.hand.remove(a.hand.unwrap()));
            p.restore(g);
        }
        Step::Basalt(_) => {
            let slot = a.archives.unwrap();
            g.archives_public.remove(slot);
            g.deal.corp.hand.push(g.discard[0].remove(slot));
            p.restore(g);
        }
        Step::Recall => {
            crate::identity::reveal(g);
            let source = g.servers.get_mut(p.site.unwrap()).unwrap();
            source.power -= 1;
            source.extra.spent_power = true;
            g.run.as_mut().unwrap().protected.push(a.id.unwrap());
            p.restore(g);
        }
        Step::Excavate => {
            p.restore(g);
            if let Some(site) = a.site {
                turn::trash(g, site, turn::AfterTrash::Excavate)?;
            }
            return turn::resume(g);
        }
        Step::OfferEnd => {
            if a.answer == Some(true) {
                g.credits[0] -= 2;
                Prompt {
                    step: Step::PayEnd,
                    ..p
                }
                .open(g);
            } else {
                g.servers.prompt = None;
                g.side = Side::Runner;
                crate::run::breach(g)?;
            }
        }
        Step::Trash | Step::PayEnd | Step::Recycle => {
            let index = a.hand.or(a.archives);
            // The hand and Archives stay unchanged between the two picks.
            if p.first.is_none()
                && index.is_some()
                && menu.iter().filter(|a| a.kind == "select").count() > 1
            {
                Prompt { first: index, ..p }.open(g);
                return Ok(());
            }
            if matches!(p.step, Step::Recycle) {
                return shuffle(g, p, index);
            }
            if (p.first.is_some() || index.is_some())
                && crate::identity::corp(g) == "au_co_the_gold_standard_in_clones"
            {
                // A simultaneous hand trash grants one power for the batch.
                g.servers.clone_power += 1;
            }
            for i in selected(p.first, index) {
                let id = g.deal.corp.hand.remove(i);
                g.archive(id, false);
            }
            if matches!(p.step, Step::PayEnd) {
                p.restore(g);
                g.side = Side::Runner;
                return crate::rig::Stop::Toll.attempt(g);
            } else {
                return recycle(g, p);
            }
        }
        Step::Advance(_) | Step::Edition(_) => {
            if let Some(site) = a.site {
                crate::encounter::place_advancement(g, site)?;
            } else if let Some(i) = a.rig {
                let c = &mut g.rig.pieces[i].advancement;
                *c = c.checked_add(1).ok_or("Too many counters")?;
            }
            if let Step::Advance(n) = p.step
                && n > 1
            {
                Prompt {
                    step: Step::Advance(n - 1),
                    ..p
                }
                .open(g);
            } else {
                p.restore(g);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    fn options(g: &Game) -> Vec<Action> {
        let mut out = vec![];
        g.actions(&mut out);
        out
    }

    fn pick(g: &mut Game, kind: &str) {
        let a = options(g).into_iter().find(|a| a.kind == kind).unwrap();
        g.apply(a).unwrap();
    }

    fn remote(hand: &[&str]) -> Game {
        let mut g = test_game(Side::Corp, hand, 3, 12);
        let a = options(&g)
            .into_iter()
            .find(|a| a.hand == Some(0) && a.server == Some("new"))
            .unwrap();
        g.apply(a).unwrap();
        pick(&mut g, "rez");
        g
    }

    fn answer(g: &mut Game, test: impl Fn(&Action) -> bool) {
        let menu = options(g);
        let action = menu
            .iter()
            .find(|a| test(a))
            .unwrap_or_else(|| panic!("{menu:?}"));
        g.apply(*action).unwrap();
    }

    #[test]
    fn daily_quest_pays_after_nga_resolves() {
        let mut g = remote(&["daily_quest"]);
        let mut runner = test_game(Side::Runner, &["nga"], 4, 12);
        pick(&mut runner, "play");
        g.rig = runner.rig;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        let run = g.run.insert(Default::default());
        run.server = "remote1";
        run.successful = true;
        let credits = g.credits[1];
        crate::rig::success(&mut g, "remote1").unwrap();
        success(&mut g, "remote1").unwrap();
        assert_eq!((g.phase, g.credits[1]), (Phase::RigChoice, credits));
        answer(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.credits[1], credits + 2);
        assert!(g.run.is_none());
    }

    #[test]
    fn working_prototypes_charge_once_each_and_keep_power_when_rezzed_again() {
        let mut g = remote(&["working_prototype", "working_prototype"]);
        let first = ("remote1", false, 0);
        let second = ("remote2", false, 0);
        assert_eq!(g.servers.get(first).unwrap().power, 1);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        answer(&mut g, |a| a.server == Some("new"));
        pick(&mut g, "rez");
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].site, Some(first));
        assert_eq!(order[1].site, Some(second));
        for choice in order {
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!(branch.servers.get(first).unwrap().power, 2);
            assert_eq!(branch.servers.get(second).unwrap().power, 1);
            branch.servers.get_mut(first).unwrap().rezzed = false;
            rez(&mut branch, first, 1).unwrap();
            answer(&mut branch, |a| a.site == Some(second));
            assert_eq!(branch.servers.get(first).unwrap().power, 3);
            assert_eq!(branch.servers.get(second).unwrap().power, 2);
        }
    }

    #[test]
    fn yakov_pays_only_for_active_local_trash_including_himself() {
        let mut g = remote(&["yakov_erikovich_avdakov"]);
        let site = ("remote1", false, 0);
        let before = g.credits[0];
        assert!(!yakov(&mut g, "hq"));
        let mut dormant = g.clone();
        dormant.servers.get_mut(site).unwrap().rezzed = false;
        trash_installed(&mut dormant, site);
        assert_eq!(dormant.credits[0], before);
        let mut moved = g.clone();
        uninstall(&mut moved, site);
        assert_eq!(moved.credits[0], before);
        trash_installed(&mut g, site);
        assert_eq!(g.credits[0], before + 2);
        assert_eq!(g.discard[0].len(), 1);
    }

    #[test]
    fn plutus_alternatives_hide_nonforfeitable_cards_and_resolve_greenmail_first() {
        let mut g = test_game(
            Side::Corp,
            &["plutus", "hedge_fund", "ping", "ballista"],
            3,
            12,
        );
        let agenda = id("greenmail").unwrap();
        g.scored[0] = vec![id(crate::rig::companions::WORD).unwrap(), agenda];
        g.points[0] = 1 + i16::from(card(agenda).points.unwrap());
        answer(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        pick(&mut g, "rez");
        let mut trash = g.clone();
        answer(&mut trash, |a| a.answer == Some(false));
        assert_eq!(options(&trash).len(), 3);
        let before = g.credits[0];
        answer(&mut g, |a| a.answer == Some(true));
        assert_eq!(options(&g).len(), 1);
        assert!(!g.servers.get(("remote1", false, 0)).unwrap().rezzed);
        answer(&mut g, |a| a.corp_score == Some(1));
        assert_eq!((g.credits[0], g.points[0]), (before + 4, 1));
        assert!(g.servers.get(("remote1", false, 0)).unwrap().rezzed);
        assert_eq!(g.servers.removed, [agenda]);
        assert_eq!(g.deal.corp.hand.len(), 3);
    }

    #[test]
    fn plutus_stays_facedown_until_three_distinct_slots_are_paid_in_chosen_order() {
        let mut g = remote(&["plutus", "hedge_fund", "ping", "ballista", "ping"]);
        let site = ("remote1", false, 0);
        for i in [3, 0] {
            answer(&mut g, |a| a.hand == Some(i));
            assert!(!g.servers.get(site).unwrap().rezzed);
            assert!(g.discard[0].is_empty());
            assert!(!options(&g).iter().any(|a| a.hand == Some(i)));
        }
        answer(&mut g, |a| a.hand == Some(2));
        assert!(g.servers.get(site).unwrap().rezzed);
        assert_eq!(g.deal.corp.hand, [id("ping").unwrap()]);
        assert_eq!(
            g.discard[0],
            ["ping", "hedge_fund", "ballista"].map(|k| id(k).unwrap())
        );
        assert_eq!(g.archives_public, [true; 3]);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn storgotic_counts_one_matching_corp_trash_batch_per_turn_even_before_rez() {
        let mut g = remote(&["storgotic_resonator"]);
        let site = ("remote1", false, 0);
        g.identities[1] = id("zahya_sadeghi_versatile_smuggler").unwrap();
        g.deal.runner.hand = vec![id("carmen").unwrap(); 5];
        crate::encounter::runner_damage(&mut g, 1).unwrap();
        assert_eq!(g.servers.get(site).unwrap().power, 0);
        crate::encounter::damage(&mut g, 2).unwrap();
        assert_eq!(g.servers.get(site).unwrap().power, 1);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "ability");
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(g.servers.get(site).unwrap().power, 0);
        g.serial += 1;
        g.servers.get_mut(site).unwrap().rezzed = false;
        crate::encounter::damage(&mut g, 1).unwrap();
        pick(&mut g, "rez");
        g.deal.runner.hand.push(id("carmen").unwrap());
        crate::encounter::damage(&mut g, 1).unwrap();
        assert_eq!(g.servers.get(site).unwrap().power, 0);
    }

    #[test]
    fn vovo_discount_moves_with_its_source_and_threshold_only_expands_root_coverage() {
        let mut g = remote(&["vovo_ozetti"]);
        assert_eq!(vovo_discount(&g, "remote1", true), 2);
        assert_eq!(vovo_discount(&g, "remote1", false), 0);
        g.phase = Phase::End;
        turn::end(&mut g).unwrap();
        answer(&mut g, |a| a.mode == Some("hq"));
        assert_eq!(vovo_discount(&g, "remote1", true), 0);
        assert_eq!(vovo_discount(&g, "hq", true), 2);
        g.points[1] = 4;
        assert_eq!(vovo_discount(&g, "hq", false), 2);
    }

    #[test]
    fn reduced_service_charges_the_selected_server_and_loses_power_only_on_central_success() {
        let mut g = remote(&["reduced_service"]);
        assert_eq!(options(&g).len(), 5);
        answer(&mut g, |a| a.contribution == Some(3));
        assert_eq!(g.credits[0], 9);
        assert_eq!(crate::identity::run_cost(&g, "remote1"), 6);
        assert_eq!(crate::identity::run_cost(&g, "hq"), 0);
        success(&mut g, "remote1").unwrap();
        assert_eq!(crate::identity::run_cost(&g, "remote1"), 6);
        g.run.insert(Default::default()).server = "archives";
        success(&mut g, "archives").unwrap();
        assert!(!next_central(&mut g).unwrap());
        assert_eq!(crate::identity::run_cost(&g, "remote1"), 4);
    }

    #[test]
    fn central_order_waits_for_the_runner_then_offers_either_corp_trigger_first() {
        for (name, server) in [
            ("earth_station_sea_headquarters", "hq"),
            ("nebula_talent_management_making_stars", "rd"),
        ] {
            let mut g = remote(&["reduced_service"]);
            answer(&mut g, |a| a.contribution == Some(2));
            let site = ("remote1", false, 0);
            let mut runner = test_game(Side::Runner, &["nga"], 4, 12);
            pick(&mut runner, "play");
            g.rig = runner.rig;
            g.identities[0] = id(name).unwrap();
            g.identity.flipped = true;
            g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
            g.deal.corp.deck = g.deal.corp.hand.clone();
            g.side = Side::Runner;
            g.active = Side::Runner;
            g.phase = Phase::ApproachServer;
            g.run.insert(Default::default()).server = server;
            crate::run::breach(&mut g).unwrap();
            assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
            assert!(g.identity.flipped);
            assert_eq!(g.servers.get(site).unwrap().power, 2);
            answer(&mut g, |a| a.answer == Some(false));
            assert_eq!((g.phase, g.side), (Phase::RootChoice, Side::Corp));
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                "success"
            );
            let menu = options(&g);
            assert_eq!(menu.len(), 2);
            assert_eq!(menu[0].id, Some(g.identities[0]));
            assert_eq!(menu[1].site, Some(site));
            for a in menu {
                assert_eq!((a.purpose, a.trigger), (Some("order"), Some("success")));
                let mut branch = g.clone();
                branch.apply(a).unwrap();
                assert!(!branch.identity.flipped);
                assert_eq!(branch.servers.get(site).unwrap().power, 1);
                assert_eq!((branch.side, branch.phase), (Side::Runner, Phase::Access));
                assert!(branch.run.unwrap().central_order.is_empty());
            }
        }
    }

    #[test]
    fn central_order_tracks_each_reduced_service_once_and_ignores_empty_copies() {
        let mut g = remote(&["reduced_service"]);
        answer(&mut g, |a| a.contribution == Some(2));
        let mut copy = g.servers.sites[3].root[0].clone();
        copy.instance += 1;
        g.servers.sites[1].root.push(copy.clone());
        copy.instance += 1;
        copy.power = 0;
        g.servers.sites[2].root.push(copy);
        g.run.insert(Default::default()).server = "hq";
        success(&mut g, "hq").unwrap();
        assert!(next_central(&mut g).unwrap());
        let menu = options(&g);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].site, Some(("rd", false, 0)));
        assert_eq!(menu[1].site, Some(("remote1", false, 0)));
        g.apply(menu[1]).unwrap();
        assert_eq!(g.servers.sites[1].root[0].power, 1);
        assert_eq!(g.servers.sites[2].root[0].power, 0);
        assert_eq!(g.servers.sites[3].root[0].power, 1);
    }

    #[test]
    fn borehole_transfers_publicity_and_wins_before_the_last_mandatory_draw() {
        let mut g = remote(&["superdeep_borehole"]);
        let site = ("remote1", false, 0);
        for n in 1..=6 {
            g.phase = Phase::Start;
            if n == 6 {
                g.deal.corp.deck.clear();
            }
            turn::start(&mut g).unwrap();
            assert_eq!(g.bad_pub, n);
            assert_eq!(g.servers.get(site).unwrap().extra.borehole, Some(6 - n));
            assert_eq!(g.winner, (n == 6).then_some(Side::Corp));
        }
        assert_eq!(g.reason, Some("superdeep_borehole"));
    }

    #[test]
    fn hostile_architecture_can_flatline_from_its_own_trash_only_on_the_first_trash() {
        let mut g = remote(&["hostile_architecture"]);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.credits[1] = 12;
        g.deal.runner.hand.truncate(1);
        answer(&mut g, |a| a.kind == "run" && a.server == Some("remote1"));
        for _ in 0..7 {
            pick(&mut g, "continue");
        }
        let mut later = g.clone();
        later.servers.installed_trash = Some(g.serial);
        answer(&mut later, |a| a.access == Some("trash"));
        assert!(later.winner.is_none() && later.run.is_none());
        answer(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.reason, Some("flatline"));
        assert_eq!(g.discard[0], [id("hostile_architecture").unwrap()]);
        assert_eq!(g.servers.sites.len(), 3);
    }

    #[test]
    fn vanished_remote_waits_for_the_ability_and_both_passes_before_run_end() {
        for (asset, window, passes) in [
            ("spin_doctor", Phase::Initiation, 1),
            ("moon_pool", Phase::Movement, 3),
            ("spin_doctor", Phase::ApproachServer, 6),
        ] {
            let mut g = remote(&[asset]);
            let target = g.servers.sites[3].id;
            let hedge = id("hedge_fund").unwrap();
            if asset == "moon_pool" {
                g.deal.corp.hand = vec![hedge];
            } else {
                g.archive(hedge, true);
            }
            let before = g.deal.corp.deck.len();
            g.active = Side::Runner;
            g.side = Side::Runner;
            g.phase = Phase::Action;
            g.clicks[1] = 4;
            answer(&mut g, |a| a.kind == "run" && a.server == Some(target));
            for _ in 0..passes {
                pick(&mut g, "continue");
            }
            assert_eq!((g.phase, g.side), (window, Side::Corp));
            pick(&mut g, "ability");
            assert_eq!(g.servers.sites.len(), 3);
            assert_eq!(g.run.as_ref().unwrap().server, target);
            assert_eq!(g.phase, Phase::RootChoice);
            if asset == "moon_pool" {
                answer(&mut g, |a| a.hand == Some(0));
            }
            answer(&mut g, |a| a.archives == Some(0));
            assert_eq!(g.deal.corp.deck.len(), before + 1);
            assert_eq!((g.phase, g.side, g.passed), (window, Side::Corp, false));
            pick(&mut g, "continue");
            assert_eq!((g.phase, g.side, g.passed), (window, Side::Runner, true));
            pick(&mut g, "continue");
            assert_eq!(g.phase, Phase::Response);
            assert!(g.run.is_none() && !g.success);
        }
    }

    #[test]
    fn vladisibirsk_moves_exactly_two_counters_to_another_root_once_per_turn() {
        let mut g = remote(&["vladisibirsk_city_grid"]);
        g.servers.sites[3].root[0].advancement = 4;
        let mut agenda = g.servers.sites[3].root[0].clone();
        agenda.id = id("orbital_superiority").unwrap();
        agenda.instance = 28;
        agenda.rezzed = false;
        agenda.advancement = 1;
        g.servers.sites[3].root.push(agenda);
        let grid = |a: &Action| a.kind == "ability" && a.id == id("vladisibirsk_city_grid").ok();
        answer(&mut g, grid);
        assert_eq!(g.servers.prompt.unwrap().focus(&g), Value::Null);
        assert_eq!(options(&g).len(), 1);
        answer(&mut g, |a| a.purpose == Some("advance"));
        assert_eq!(g.servers.sites[3].root[0].advancement, 2);
        assert_eq!(g.servers.sites[3].root[1].advancement, 3);
        assert!(!options(&g).iter().any(grid));
        g.serial += 1;
        assert!(options(&g).iter().any(grid));
    }

    #[test]
    fn hype_moves_the_counter_after_ob_even_when_the_target_slot_changes() {
        let mut g = remote(&["hype_machine"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let mut agenda = g.servers.sites[3].root[0].clone();
        agenda.id = id("offworld_office").unwrap();
        agenda.instance = 77;
        agenda.rezzed = false;
        g.servers.sites[3].root.push(agenda);
        answer(&mut g, |a| {
            a.kind == "ability" && a.id == id("hype_machine").ok()
        });
        assert_eq!(g.servers.prompt.unwrap().focus(&g), Value::Null);
        answer(&mut g, |a| a.purpose == Some("advance"));
        assert!(g.identity.ob.is_some());
        assert_eq!(g.servers.sites[3].root[0].instance, 77);
        assert_eq!(g.servers.sites[3].root[0].advancement, 0);
        answer(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.servers.sites[3].root[0].advancement, 1);
    }

    #[test]
    fn front_company_tracks_first_run_and_first_archives_independently() {
        let mut g = remote(&["front_company"]);
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
        assert!(!options(&g).iter().any(|a| a.server == Some("remote1")));
        answer(&mut g, |a| a.server == Some("hq"));
        assert!(can_run(&g, "remote1"));
        for _ in 0..2 {
            crate::run::finish(&mut g);
            g.phase = Phase::Action;
            answer(&mut g, |a| a.server == Some("archives"));
            assert!(g.winner.is_none());
            assert_eq!(g.deal.runner.hand.len(), 1);
        }
    }

    #[test]
    fn coverage_predicts_without_leaking_the_top_card_then_offers_a_private_reveal() {
        let mut g = remote(&["balanced_coverage"]);
        let credit = g.credits[0];
        let top = id("project_ingatan").unwrap();
        g.deal.corp.deck[0] = top;
        g.phase = Phase::Start;
        turn::start(&mut g).unwrap();
        let mut miss = g.clone();
        miss.deal.corp.deck[0] = id("palisade").unwrap();
        assert_eq!(options(&g).len(), 11);
        assert_eq!(options(&g), options(&miss));
        assert_eq!(
            g.servers.prompt.unwrap().focus(&g),
            miss.servers.prompt.unwrap().focus(&miss)
        );
        answer(&mut miss, |a| a.mode == Some("agenda"));
        assert_eq!((miss.phase, miss.credits[0]), (Phase::Response, credit));
        answer(&mut g, |a| a.mode == Some("agenda"));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(
            g.servers.prompt.unwrap().focus(&g),
            json!({"id":"project_ingatan","advancement":3})
        );
        assert_eq!(g.deal.corp.deck[0], top);
        let mut decline = g.clone();
        answer(&mut decline, |a| a.answer == Some(false));
        answer(&mut g, |a| a.answer == Some(true));
        assert_eq!((g.credits[0], decline.credits[0]), (credit + 2, credit));
        assert_eq!(g.deal.corp.hand, [top]);
        assert_eq!(g.deal.corp.hand, decline.deal.corp.hand);
    }

    #[test]
    fn advancement_cashouts_trash_before_the_reward_and_flatline_preempts_the_draw() {
        for name in ["clearinghouse", "idiosyncresis"] {
            let mut g = remote(&[name]);
            let before = g.credits[0];
            g.deal.runner.hand = vec![id("sure_gamble").unwrap()];
            g.credits[1] = 3;
            g.servers.sites[3].root[0].advancement = 2;
            g.phase = Phase::Start;
            turn::start(&mut g).unwrap();
            let mut decline = g.clone();
            answer(&mut decline, |a| a.answer == Some(false));
            assert_eq!(decline.servers.sites[3].root[0].advancement, 2);
            assert!(decline.discard[0].is_empty());
            assert_eq!(decline.deal.corp.hand.len(), 1);
            answer(&mut g, |a| a.answer == Some(true));
            assert_eq!(g.discard[0], [id(name).unwrap()]);
            assert_eq!(g.servers.sites.len(), 3);
            if name == "clearinghouse" {
                assert_eq!(g.winner, Some(Side::Corp));
                assert!(g.deal.corp.hand.is_empty());
            } else {
                assert_eq!(g.credits, [before + 6, 0]);
                assert_eq!(g.deal.corp.hand.len(), 1);
            }
        }
    }

    #[test]
    fn hearts_moves_a_counter_to_another_advanceable_card_before_the_bare_bonus() {
        let mut g = remote(&["hearts_and_minds", "offworld_office", "urtica_cipher"]);
        for _ in 0..2 {
            g.phase = Phase::Action;
            answer(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        }
        g.servers.sites[4].root[0].advancement = 1;
        g.phase = Phase::Start;
        turn::start(&mut g).unwrap();
        assert_eq!(options(&g)[0].purpose, Some("removeAdvancement"));
        pick(&mut g, "select");
        assert_eq!(options(&g).len(), 1);
        assert_eq!(options(&g)[0].id, id("urtica_cipher").ok());
        pick(&mut g, "select");
        assert_eq!(options(&g).len(), 3);
        answer(&mut g, |a| a.id == id("urtica_cipher").ok());
        let donor = &g.servers.sites[4].root[0];
        assert_eq!(
            donor.projection(true, Some(Side::Runner))["counters"]["advancement"],
            0
        );
        assert_eq!(g.servers.sites[5].root[0].advancement, 2);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn magistrate_taxes_other_servers_and_loses_credits_only_on_nonwinning_scores() {
        let mut g = remote(&["magistrate_revontulet", "sacrifice_zone_expansion"]);
        let mut run = g.clone();
        run.side = Side::Runner;
        run.active = Side::Runner;
        run.deal.corp.deck = vec![id("bellona").unwrap()];
        run.credits[1] = 8;
        let mut access = crate::run::Run::default();
        access.server = "rd";
        access.central = 1;
        run.run = Some(access);
        crate::run::begin_access(&mut run).unwrap();
        assert_eq!(options(&run)[0].credit_cost, Some(8));
        let mut poor = run.clone();
        poor.credits[1] = 7;
        assert_eq!(options(&poor).len(), 1);
        assert_eq!(options(&poor)[0].access, Some("leave"));
        answer(&mut run, |a| a.access == Some("steal"));
        assert_eq!(run.credits[1], 0);

        g.phase = Phase::Action;
        answer(&mut g, |a| a.server == Some("new"));
        g.servers.sites[4].root[0].advancement = 4;
        g.credits[1] = 2;
        let mut winning = g.clone();
        winning.points[0] = i16::from(g.goals[0]) - 1;
        pick(&mut winning, "score");
        assert_eq!(winning.winner, Some(Side::Corp));
        assert_eq!(winning.credits[1], 2);
        pick(&mut g, "score");
        assert_eq!(g.credits[1], 0);
    }

    #[test]
    fn wave_can_pause_an_order_between_echo_and_working_prototype() {
        let mut g = remote(&["working_prototype"]);
        let mut ice = g.servers.sites[3].root[0].clone();
        ice.power = 0;
        ice.instance = 22;
        ice.id = id("wave").unwrap();
        g.servers.sites[0].ice.push(ice.clone());
        ice.instance = 23;
        ice.id = id("echo").unwrap();
        g.servers.sites[1].ice.push(ice);
        g.phase = Phase::ApproachIce;
        g.active = Side::Runner;
        let mut run = crate::run::Run::default();
        run.server = "hq";
        run.position = 1;
        g.run = Some(run);
        g.deal.corp.deck = vec![id("palisade").unwrap()];
        let counters = |state: &Game| {
            (
                state.servers.sites[1].ice[0].power,
                state.servers.sites[3].root[0].power,
            )
        };
        crate::servers::after_ice_rez(&mut g, ("hq", true, 0)).unwrap();
        let order = options(&g);
        assert_eq!(
            order.iter().map(|a| a.id).collect::<Vec<_>>(),
            ["wave", "echo", "working_prototype"].map(|name| Some(id(name).unwrap()))
        );
        for (first, before) in [(0, (0, 1)), (1, (1, 1)), (2, (0, 2))] {
            let mut trial = g.clone();
            trial.apply(order[first]).unwrap();
            if first != 0 {
                answer(&mut trial, |a| a.id == Some(id("wave").unwrap()));
            }
            assert_eq!(counters(&trial), before);
            answer(&mut trial, |a| a.answer == Some(true));
            assert_eq!(counters(&trial), before);
            answer(&mut trial, |a| a.mode == Some("decline"));
            if first == 0 {
                assert_eq!(options(&trial).len(), 2);
                answer(&mut trial, |a| a.id == Some(id("echo").unwrap()));
            }
            assert_eq!(counters(&trial), (1, 2));
            assert_eq!((trial.phase, trial.side), (Phase::ApproachIce, Side::Corp));
            assert!(trial.servers.rez_order.is_empty());
        }
    }

    #[test]
    fn trieste_suspends_the_echo_order_only_while_picking_a_bioroid() {
        let mut g = remote(&["trieste_model_bioroids"]);
        let source = ("remote1", false, 0);
        let mut ice = g.servers.get(source).unwrap().clone();
        ice.id = id("echo").unwrap();
        ice.power = 2;
        for (i, s) in [1, 3].into_iter().enumerate() {
            ice.instance = 10 + i as u32;
            g.servers.sites[s].ice.push(ice.clone());
        }
        g.servers.get_mut(source).unwrap().rezzed = false;
        // Even an empty pick participates in manual ordering.
        let mut empty = g.clone();
        rez(&mut empty, source, 2).unwrap();
        ice.id = id("ansel_1_0").unwrap();
        ice.instance = 12;
        g.servers.sites[0].ice.push(ice);
        rez(&mut g, source, 2).unwrap();
        let order = options(&g);
        assert_eq!(
            order.iter().map(|a| a.site).collect::<Vec<_>>(),
            [source, ("rd", true, 0), ("remote1", true, 0)].map(Some)
        );
        assert_eq!(options(&empty), order);
        empty.apply(order[0]).unwrap();
        assert_eq!(options(&empty), order[1..]);
        for first in 0..3 {
            let mut trial = g.clone();
            for a in order.iter().skip(1).take(first) {
                trial.apply(*a).unwrap();
            }
            if first != 2 {
                trial.apply(order[0]).unwrap();
            }
            assert_eq!(options(&trial).len(), 1);
            answer(&mut trial, |a| a.site == Some(("hq", true, 0)));
            assert_eq!(trial.servers.get(source).unwrap().extra.trieste, Some(12));
            if first == 0 {
                assert_eq!(options(&trial), order[1..]);
                trial.apply(order[2]).unwrap();
            }
            assert_eq!((trial.phase, trial.side), (Phase::Response, Side::Corp));
            assert!(trial.servers.rez_order.is_empty());
            for s in [1, 3] {
                assert_eq!(trial.servers.sites[s].ice[0].power, 2);
            }
        }
    }

    #[test]
    fn power_on_rez_waits_its_turn_and_preserves_unspent_counters() {
        for name in ["perfect_recall", "dr_vientiane_keeling"] {
            let mut g = remote(&[name]);
            let site = ("remote1", false, 0);
            let mut echo = g.servers.get(site).unwrap().clone();
            echo.instance += 1;
            echo.id = id("echo").unwrap();
            g.servers.sites[0].ice.push(echo);
            g.servers.get_mut(site).unwrap().rezzed = false;
            let mut fresh = g.clone();
            fresh.servers.get_mut(site).unwrap().power = 0;
            rez(&mut fresh, site, 1).unwrap();
            let root = fresh.servers.get(site).unwrap();
            assert!(root.projection(true, None).get("counters").is_none());
            let root = fresh.servers.get_mut(site).unwrap();
            root.extra.spent_power = true;
            assert_eq!(root.projection(true, None)["counters"]["power"], 0);
            rez(&mut g, site, 1).unwrap();
            let order = options(&g);
            assert_eq!(order.len(), 2);
            assert_eq!(order[0].site, Some(site));
            assert_eq!(g.servers.get(site).unwrap().power, 1);
            for first in order {
                let mut trial = g.clone();
                trial.apply(first).unwrap();
                assert_eq!(trial.servers.get(site).unwrap().power, 2);
                assert_eq!(trial.servers.sites[0].ice[0].power, 1);
                assert_eq!(trial.phase, Phase::Response);
            }
        }
    }

    #[test]
    fn echo_orders_with_a_campaign_but_only_charges_on_a_harmonic_rez() {
        let mut g = remote(&["regolith_mining_license"]);
        let mut echo = g.servers.sites[3].root[0].clone();
        echo.id = id("echo").unwrap();
        echo.instance += 1;
        echo.credit = 0;
        echo.power = 2;
        g.servers.sites[3].ice.push(echo);
        g.servers.sites[3].root[0].rezzed = false;
        g.servers.sites[3].root[0].credit = 0;
        pick(&mut g, "rez");
        let choices = options(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].site, Some(("remote1", false, 0)));
        assert_eq!(choices[1].site, Some(("remote1", true, 0)));
        assert_eq!(g.servers.sites[3].root[0].credit, 0);
        g.apply(choices[1]).unwrap();
        assert_eq!(g.servers.sites[3].root[0].credit, 15);
        assert_eq!(g.servers.sites[3].ice[0].power, 2);
    }

    #[test]
    fn rezzing_a_derezzed_campaign_adds_to_unspent_counters() {
        let mut g = remote(&["nico_campaign"]);
        let campaign = &mut g.servers.sites[3].root[0];
        assert_eq!(campaign.credit, 9);
        campaign.credit = 3;
        campaign.rezzed = false;
        pick(&mut g, "rez");
        assert_eq!(g.servers.sites[3].root[0].credit, 12);
    }

    #[test]
    fn humanoid_resources_prices_the_second_install_and_offers_one_play_after_replacement() {
        let mut g = remote(&["humanoid_resources"]);
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        g.credits[0] = 2;
        g.deal.corp.deck = ["palisade", "tithe", "hedge_fund"]
            .map(|name| id(name).unwrap())
            .to_vec();
        pick(&mut g, "ability");
        assert_eq!((g.clicks[0], g.credits[0]), (0, 6));
        answer(&mut g, |a| a.id == id("palisade").ok());
        answer(&mut g, |a| {
            a.server == Some("hq") && a.credit_cost == Some(0)
        });
        answer(&mut g, |a| a.id == id("tithe").ok() && a.hand == Some(0));
        answer(&mut g, |a| {
            a.server == Some("hq") && a.credit_cost == Some(1)
        });
        assert_eq!(g.phase, Phase::Replace);
        let mut replace = g.clone();
        pick(&mut replace, "select");
        assert_eq!(replace.credits[0], 6);
        assert_eq!(replace.servers.sites[0].ice.len(), 1);
        assert_eq!(options(&replace)[0].purpose, Some("playOperation"));
        answer(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.credits[0], 5);
        assert_eq!(g.servers.sites[0].ice.len(), 2);
        answer(&mut g, |a| a.id == id("hedge_fund").ok());
        assert_eq!(
            (g.phase, g.clicks[0], g.credits[0]),
            (Phase::Response, 0, 9)
        );
        assert!(g.deal.corp.hand.is_empty() && g.servers.prompt.is_none());
    }

    #[test]
    fn rezzed_drop_rates_offers_the_runner_a_tag_before_normal_access() {
        let mut g = remote(&["increased_drop_rates"]);
        g.phase = Phase::Action;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.bad_pub = 1;
        g.clicks[1] = 4;
        answer(&mut g, |a| a.kind == "run" && a.server == Some("remote1"));
        for _ in 0..7 {
            pick(&mut g, "continue");
        }
        assert_eq!((g.phase, g.side), (Phase::AccessChoice, Side::Runner));
        let mut tagged = g.clone();
        answer(&mut tagged, |a| a.answer == Some(true));
        assert_eq!(
            (tagged.tags, tagged.bad_pub, tagged.phase),
            (1, 1, Phase::Access)
        );
        answer(&mut g, |a| a.answer == Some(false));
        assert_eq!((g.tags, g.bad_pub, g.phase), (0, 0, Phase::Access));
    }

    #[test]
    fn ob_search_interrupts_the_exhausted_campaign_before_either_draw() {
        let mut g = remote(&["anthill_excavation_contract"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.deal.corp.deck = ["regolith_mining_license", "hedge_fund", "hedge_fund"]
            .map(|name| id(name).unwrap())
            .to_vec();
        g.servers.sites[3].root[0].credit = 4;
        let credits = g.credits[0];
        g.phase = Phase::Start;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(g.credits[0], credits + 4);
        assert!(g.deal.corp.hand.is_empty());
        assert_eq!(g.discard[0], [id("anthill_excavation_contract").unwrap()]);
        let mut decline = g.clone();
        answer(&mut decline, |a| a.answer == Some(false));
        assert_eq!(decline.phase, Phase::Response);
        assert_eq!(decline.deal.corp.hand.len(), 2);
        assert_ne!(decline.identity.corp_used, Some(decline.serial));
        answer(&mut g, |a| a.answer == Some(true));
        pick(&mut g, "select");
        answer(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.identity.corp_used, Some(g.serial));
        assert_eq!(g.credits[0], credits + 4);
        assert_eq!(g.servers.sites[3].root[0].credit, 15);
        assert_eq!(g.deal.corp.hand, [id("hedge_fund").unwrap(); 2]);
    }

    #[test]
    fn excavating_yakov_orders_the_archived_copy_with_ob_before_excavator_income() {
        let mut g = remote(&["svyatogor_excavator", YAKOV]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        answer(&mut g, |a| a.server == Some("new"));
        pick(&mut g, "rez");
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.archive(id("hedge_fund").unwrap(), false);
        g.deal.corp.deck = vec![
            id("tranquility_home_grid").unwrap(),
            id("hedge_fund").unwrap(),
        ];
        let before = g.credits[0];
        g.phase = Phase::Start;
        turn::start(&mut g).unwrap();
        pick(&mut g, "select");
        assert_eq!(g.credits[0], before);
        assert!(crate::identity::ob::ordering(&g));
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert!(
            order
                .iter()
                .all(|a| a.purpose == Some("order") && a.trigger == Some("trash"))
        );
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!((order[1].id, order[1].archives), (id(YAKOV).ok(), Some(1)));
        for (first, &choice) in order.iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert!(!crate::identity::ob::ordering(&branch));
            let interim = before + if first == 1 { 2 } else { 0 };
            assert_eq!(branch.credits[0], interim);
            let mut decline = branch.clone();
            answer(&mut decline, |a| a.answer == Some(false));
            assert_eq!(
                (decline.phase, decline.credits[0]),
                (Phase::Response, before + 5)
            );
            assert_ne!(decline.identity.corp_used, Some(g.serial));
            answer(&mut branch, |a| a.answer == Some(true));
            pick(&mut branch, "select");
            assert_eq!(branch.credits[0], interim);
            answer(&mut branch, |a| a.server == Some("new"));
            assert_eq!(
                (branch.phase, branch.credits[0]),
                (Phase::Response, before + 5)
            );
            assert_eq!(branch.identity.corp_used, Some(g.serial));
            let grid = &branch.servers.sites.last().unwrap().root[0];
            assert_eq!(card(grid.id).id, "tranquility_home_grid");
            assert!(grid.rezzed);
        }
    }

    #[test]
    fn excavator_finishes_after_ob_and_stavka_even_if_stavka_trashes_it() {
        let mut g = remote(&["svyatogor_excavator", "envelopment"]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "play");
        let ice = &mut g.servers.sites[0].ice[0];
        ice.rezzed = true;
        ice.power = 4;
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let draw = id("hedge_fund").unwrap();
        g.deal.corp.deck = vec![id("stavka").unwrap(), draw];
        g.phase = Phase::Start;
        let credits = g.credits[0];
        turn::start(&mut g).unwrap();
        answer(&mut g, |a| a.id == id("svyatogor_excavator").ok());
        pick(&mut g, "select");
        answer(&mut g, |a| a.answer == Some(true));
        pick(&mut g, "select");
        answer(&mut g, |a| a.server == Some("hq"));
        assert_eq!(g.phase, Phase::IceRez);
        assert_eq!(g.credits[0], credits);
        for trash in [false, true] {
            let mut branch = g.clone();
            answer(&mut branch, |a| a.site.is_some() == trash);
            assert_eq!(branch.servers.sites.len(), if trash { 3 } else { 4 });
            assert_eq!(branch.phase, Phase::Response);
            assert_eq!(branch.credits[0], credits + 3);
            assert_eq!(branch.deal.corp.hand, [draw]);
            assert!(branch.identity.ob_rez.is_none() && branch.identity.ob.is_none());
            assert_eq!(branch.identity.corp_used, Some(branch.serial));
        }
    }

    #[test]
    fn excavator_orders_inert_trash_with_ob_without_collecting_the_runner_reward() {
        let mut g = remote(&["svyatogor_excavator", "nanoetching_matrix"]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        answer(&mut g, |a| a.server == Some("new"));
        pick(&mut g, "rez");
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.phase = Phase::Start;
        let credits = g.credits[0];
        turn::start(&mut g).unwrap();
        pick(&mut g, "select");
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].archives, Some(0));
        assert_eq!(order[0].id, id("nanoetching_matrix").ok());
        assert_eq!(order[1].id, Some(g.identities[0]));
        for a in order {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert!(!crate::identity::ob::ordering(&branch));
            assert_eq!(branch.credits[0], credits);
            answer(&mut branch, |a| a.answer == Some(false));
            assert_eq!(branch.phase, Phase::Response);
            assert_eq!(branch.credits[0], credits + 3);
        }
    }

    #[test]
    fn excavating_bass_defers_excavator_income_and_never_grants_bass_clicks() {
        let mut g = remote(&["svyatogor_excavator", "bass_ch1r180g4"]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        answer(&mut g, |a| a.server == Some("new"));
        pick(&mut g, "rez");
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.phase = Phase::Start;
        let credits = g.credits[0];
        let clicks = g.clicks[0];
        turn::start(&mut g).unwrap();
        pick(&mut g, "select");
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(g.credits[0], credits);
        answer(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.credits[0], credits + 3);
        assert_eq!(g.clicks[0], clicks);
    }

    #[test]
    fn wall_modes_survive_return_to_hq_and_shrink_with_another_active_asset() {
        let mut g = remote(&["wall_to_wall", "regolith_mining_license"]);
        let mut single = g.clone();
        g.phase = Phase::Start;
        turn::start(&mut g).unwrap();
        let credits = g.credits[0];
        answer(&mut g, |a| a.mode == Some("return"));
        assert_eq!(g.deal.corp.hand.last().copied(), id("wall_to_wall").ok());
        assert_eq!(
            g.servers.prompt.unwrap().focus(&g),
            json!({"id":"wall_to_wall"})
        );
        answer(&mut g, |a| a.mode == Some("gain"));
        assert_eq!(
            options(&g)
                .iter()
                .map(|a| a.mode.unwrap())
                .collect::<Vec<_>>(),
            ["draw", "done"]
        );
        answer(&mut g, |a| a.mode == Some("draw"));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.corp.hand.len(), 4);
        assert_eq!(g.credits[0], credits + 1);

        pick(&mut single, "continue");
        pick(&mut single, "continue");
        answer(&mut single, |a| a.server == Some("new"));
        pick(&mut single, "rez");
        single.phase = Phase::Start;
        turn::start(&mut single).unwrap();
        assert!(options(&single).iter().all(|a| a.mode != Some("done")));
        answer(&mut single, |a| a.mode == Some("gain"));
        assert_eq!(single.phase, Phase::Response);
    }

    #[test]
    fn epiphany_orders_the_first_plaza_trash_then_resumes_the_breach_once() {
        let mut g = remote(&["public_access_plaza"]);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.points[0] = 2;
        g.side = Side::Runner;
        g.active = Side::Runner;
        let mut access = crate::run::Run::default();
        access.server = "remote1";
        access.roots.push(0);
        g.run = Some(access);
        crate::run::begin_access(&mut g).unwrap();
        let mut inert = g.clone();
        inert.points[0] = 0;
        answer(&mut inert, |a| a.access == Some("trash"));
        assert_eq!(options(&inert).len(), 2);
        answer(&mut inert, |a| a.archives == Some(0));
        assert_eq!((inert.identity.power, inert.tags), (1, 0));
        answer(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(crate::identity::run_phase(&g), "breach");
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            id("public_access_plaza").ok()
        );
        assert_eq!(crate::identity::top::focus(&g), Value::Null);
        assert_eq!((g.identity.power, g.tags), (0, 0));
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].archives, Some(0));
        assert_eq!(order[1].id, Some(g.identities[0]));
        for a in order {
            assert_eq!(a.trigger, Some("trash"));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!((branch.identity.power, branch.tags), (1, 1));
            assert!(branch.run.is_none());
            assert_eq!(branch.side, Side::Runner);
            crate::identity::runner_trash(&mut branch).unwrap();
            assert_eq!(branch.identity.power, 1);
        }
    }

    #[test]
    fn red_room_gains_only_for_first_agenda_and_stops_a_run_elsewhere() {
        let mut g = test_game(Side::Corp, &["the_red_room"], 3, 12);
        let install = options(&g)
            .into_iter()
            .find(|a| a.server == Some("hq"))
            .unwrap();
        g.apply(install).unwrap();
        pick(&mut g, "rez");
        assert!(!on_agenda(&mut g, "remote1", true).unwrap());
        assert!(!rewards::order(&mut g, id("vulnerability_audit").unwrap(), None).unwrap());
        g.servers.agenda_turn = Some(g.serial);
        assert!(!on_agenda(&mut g, "remote2", true).unwrap());
        assert!(!rewards::order(&mut g, id("vulnerability_audit").unwrap(), None).unwrap());
        assert_eq!(g.servers.sites[0].root[0].power, 1);
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run = Some(crate::run::Run::default());
        g.run.as_mut().unwrap().server = "hq";
        assert!(options(&g).iter().all(|a| a.kind != "ability"));
        g.run.as_mut().unwrap().server = "rd";
        pick(&mut g, "ability");
        assert!(g.run.is_none());
        assert_eq!(g.servers.sites[0].root[0].power, 0);
    }

    #[test]
    fn mercia_decline_resumes_end_of_action_without_forcing_an_install() {
        let mut g = remote(&["mercia_b4ll4rd", "hedge_fund", "palisade"]);
        g.phase = Phase::Action;
        g.clicks[0] = 0;
        pick(&mut g, "end-turn");
        let choices = options(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].hand, Some(1));
        assert_eq!(choices[1].mode, Some("decline"));
        let mut install = g.clone();
        install.apply(choices[0]).unwrap();
        assert!(options(&install).iter().any(|a| a.server == Some("new")));
        assert_eq!(install.deal.corp.hand, g.deal.corp.hand);
        g.apply(choices[1]).unwrap();
        assert_eq!(g.phase, Phase::End);
        assert_eq!(g.deal.corp.hand.len(), 2);
    }

    #[test]
    fn au_co_counts_each_corp_damage_event_but_not_self_damage() {
        let mut g = test_game(
            Side::Runner,
            &[
                "wake_implant_v2a_jrj",
                "sure_gamble",
                "sure_gamble",
                "sure_gamble",
            ],
            4,
            10,
        );
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let a = options(&g)
            .into_iter()
            .find(|a| a.kind == "play" && a.hand == Some(0))
            .unwrap();
        g.apply(a).unwrap();
        assert_eq!((g.discard[1].len(), g.servers.clone_power), (1, 0));
        crate::encounter::damage(&mut g, 2).unwrap();
        assert_eq!(g.servers.clone_power, 1);
    }

    #[test]
    fn keeling_flatlines_only_on_reaching_the_runners_discard_with_negative_hand_size() {
        let mut g = remote(&["dr_vientiane_keeling"]);
        assert_eq!(g.hand_size(Side::Runner), 4);
        g.servers.sites[3].root[0].power = 5;
        g.phase = Phase::Start;
        turn::start(&mut g).unwrap();
        assert_eq!(g.hand_size(Side::Runner), -1);
        assert!(g.winner.is_none());
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 0;
        g.deal.runner.hand.clear();
        let mut safe = g.clone();
        safe.servers.sites[3].root[0].rezzed = false;
        pick(&mut safe, "end-turn");
        assert_eq!((safe.phase, safe.winner), (Phase::End, None));
        pick(&mut g, "end-turn");
        assert_eq!(
            (g.phase, g.winner, g.reason),
            (Phase::Finished, Some(Side::Corp), Some("flatline"))
        );
    }

    #[test]
    fn janaina_returns_to_hq_then_reinstalls_herself_for_only_one_click() {
        let mut g = remote(&["janaina_jk_dumont_kindelan"]);
        g.phase = Phase::Start;
        turn::start(&mut g).unwrap();
        assert_eq!(g.servers.sites[3].root[0].credit, 3);
        let credits = g.credits[0];
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        pick(&mut g, "ability");
        assert_eq!(g.credits[0], credits + 3);
        assert_eq!(g.servers.sites.len(), 3);
        assert_eq!(
            g.deal.corp.hand.last(),
            Some(&id("janaina_jk_dumont_kindelan").unwrap())
        );
        answer(&mut g, |a| a.id == id("janaina_jk_dumont_kindelan").ok());
        answer(&mut g, |a| a.server == Some("new"));
        assert_eq!((g.phase, g.clicks[0]), (Phase::Response, 2));
        let placed = &g.servers.sites[3].root[0];
        assert!(!placed.rezzed);
        assert_eq!(placed.credit, 0);
        assert!(g.discard[0].is_empty());
    }

    #[test]
    fn tiered_subscription_pays_each_copy_once_then_restores_runner_priority() {
        let mut g = remote(&["tiered_subscription"]);
        let mut second = g.servers.sites[3].root[0].clone();
        second.instance = 2;
        g.servers.sites[3].root.push(second);
        let credits = g.credits[0];
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        answer(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.credits[0], credits);
        for a in order {
            assert_eq!((a.trigger, a.purpose), (Some("runStart"), Some("order")));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert_eq!(branch.credits[0], credits + 2);
            crate::run::finish(&mut branch);
            branch.phase = Phase::Action;
            answer(&mut branch, |a| a.kind == "run" && a.server == Some("rd"));
            assert_eq!(branch.phase, Phase::Initiation);
            assert_eq!(branch.credits[0], credits + 2);
        }
    }

    #[test]
    fn cold_site_requires_both_resources_and_only_taxes_its_own_server() {
        let mut g = remote(&["cold_site_server"]);
        g.phase = Phase::Action;
        pick(&mut g, "ability");
        assert_eq!(g.servers.sites[3].root[0].power, 1);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 1;
        g.credits[1] = 1;
        let quote = |g: &Game| {
            options(g)
                .into_iter()
                .find(|a| a.kind == "run" && a.server == Some("remote1"))
        };
        assert!(quote(&g).is_none());
        assert!(
            options(&g)
                .iter()
                .any(|a| a.kind == "run" && a.server == Some("hq"))
        );
        g.clicks[1] = 2;
        g.credits[1] = 0;
        assert!(quote(&g).is_none());
        g.credits[1] = 1;
        let run = quote(&g).unwrap();
        assert_eq!((run.click_cost, run.credit_cost), (Some(2), Some(1)));
        g.apply(run).unwrap();
        assert_eq!((g.clicks[1], g.credits[1]), (0, 0));
    }

    #[test]
    fn cold_site_rechecks_clicks_after_playing_a_run_event() {
        let mut g = remote(&["cold_site_server"]);
        let mut tax = g.servers.remove_root(("remote1", false, 0), true);
        tax.power = 1;
        g.servers.sites[0].root.push(tax);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 1;
        g.credits[1] = 5;
        let event = id("transfer_of_wealth").unwrap();
        g.deal.runner.hand = vec![event];
        let mut enough = g.clone();
        enough.clicks[1] = 2;
        for branch in [&mut g, &mut enough] {
            answer(branch, |a| a.kind == "play" && a.id == Some(event));
            assert_eq!(branch.phase, Phase::Effect);
        }
        assert_eq!(options(&g).len(), 1);
        pick(&mut g, "choice");
        assert!(g.run.is_none());
        assert_eq!(g.discard[1], [event]);
        assert_eq!(g.credits[1], 5);
        answer(&mut enough, |a| a.answer == Some(true));
        assert_eq!(
            (enough.phase, enough.clicks[1], enough.credits[1]),
            (Phase::Initiation, 0, 4)
        );
    }

    #[test]
    fn isaac_moves_before_offering_a_first_advancement_and_only_boosts_advanced_ice() {
        let mut g = remote(&["isaac_liberdade"]);
        let mut ice = g.servers.sites[3].root[0].clone();
        ice.instance = 2;
        ice.id = id("anvil").unwrap();
        ice.advancement = 2;
        g.servers.sites[0].ice.push(ice.clone());
        ice.instance = 3;
        ice.advancement = 0;
        g.servers.sites[0].ice.push(ice);
        g.phase = Phase::End;
        turn::end(&mut g).unwrap();
        answer(&mut g, |a| a.mode == Some("hq"));
        assert_eq!(g.servers.sites.len(), 3);
        assert_eq!(g.servers.sites[0].ice_bonus(&g, 0), 2);
        assert_eq!(g.servers.sites[0].ice_bonus(&g, 1), 0);
        let menu = options(&g);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].site, Some(("hq", true, 1)));
        assert_eq!(menu[1].mode, Some("decline"));
        g.apply(menu[0]).unwrap();
        assert_eq!(g.servers.sites[0].ice[1].advancement, 1);
        assert_eq!(g.servers.sites[0].ice_bonus(&g, 1), 2);
        assert_eq!(g.active, Side::Runner);
    }

    #[test]
    fn cayambe_charges_after_priority_per_advanced_ice_then_proceeds_to_breach() {
        let mut g = remote(&["cayambe_grid"]);
        let mut ice = g.servers.sites[3].root[0].clone();
        ice.instance = 2;
        ice.id = id("anvil").unwrap();
        ice.advancement = 3;
        g.servers.sites[3].ice.push(ice.clone());
        ice.instance = 3;
        ice.advancement = 0;
        g.servers.sites[3].ice.push(ice);
        let mut run = crate::run::Run::default();
        run.server = "remote1";
        run.position = 1;
        g.run = Some(run);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.credits[1] = 2;
        crate::approach::inward(&mut g).unwrap();
        assert_eq!(g.phase, Phase::ApproachServer);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RootChoice));
        let mut decline = g.clone();
        answer(&mut decline, |a| a.answer == Some(false));
        assert_eq!(decline.credits[1], 2);
        assert!(decline.run.is_none());
        answer(&mut g, |a| a.answer == Some(true));
        assert_eq!((g.phase, g.credits[1]), (Phase::Access, 0));
        assert_eq!(g.run.as_ref().unwrap().position, 0);
    }

    #[test]
    fn derez_or_trash_during_rez_order_cancels_only_the_original_listener() {
        for ice_name in ["hakarl_1_0", "stavka"] {
            let mut g = remote(&["cybersand_harvester"]);
            let mut ice = g.servers.sites[3].root[0].clone();
            let mut second = ice.clone();
            second.instance = 42;
            g.servers.sites[3].root.push(second);
            ice.id = id(ice_name).unwrap();
            ice.instance = 43;
            g.servers.sites[0].ice.push(ice);
            g.active = Side::Runner;
            g.phase = Phase::ApproachIce;
            let mut run = crate::run::Run::default();
            run.server = "hq";
            run.position = 1;
            g.run = Some(run);
            crate::servers::after_ice_rez(&mut g, ("hq", true, 0)).unwrap();
            assert_eq!(options(&g).len(), 3);
            answer(&mut g, |a| a.site == Some(("hq", true, 0)));
            answer(&mut g, |a| a.site == Some(("remote1", false, 0)));
            assert!(g.servers.rez_order.is_empty());
            let root = &g.servers.sites[3].root;
            if ice_name == "hakarl_1_0" {
                assert!(!root[0].rezzed);
                assert_eq!(root[0].credit, 0);
            } else {
                assert_eq!(root.len(), 1);
            }
            assert_eq!(root.last().unwrap().instance, 42);
            assert_eq!(root.last().unwrap().credit, 2);
        }
    }

    #[test]
    fn cybersand_and_ping_order_before_priority_returns() {
        let mut g = remote(&["cybersand_harvester"]);
        let mut ice = g.servers.sites[3].root[0].clone();
        ice.id = id("ping").unwrap();
        ice.instance = 2;
        g.servers.sites[0].ice.push(ice);
        g.active = Side::Runner;
        g.phase = Phase::ApproachIce;
        let mut run = crate::run::Run::default();
        run.server = "hq";
        run.position = 1;
        g.run = Some(run);
        crate::servers::after_ice_rez(&mut g, ("hq", true, 0)).unwrap();
        let actions = options(&g);
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[0].id, id("ping").ok());
        assert_eq!(actions[1].id, id("cybersand_harvester").ok());
        for a in actions {
            let mut b = g.clone();
            b.apply(a).unwrap();
            assert_eq!(b.servers.sites[3].root[0].credit, 2);
            assert_eq!(b.tags, 1);
            assert_eq!(b.phase, Phase::ApproachIce);
        }
    }

    #[test]
    fn cybersand_harvests_a_rez_then_trashes_for_the_hosted_amount() {
        let mut g = remote(&["cybersand_harvester"]);
        let mut ice = g.servers.sites[3].root[0].clone();
        ice.id = id("palisade").unwrap();
        ice.instance = 2;
        g.servers.sites[0].ice.push(ice);
        let credits = g.credits[0];
        crate::servers::after_ice_rez(&mut g, ("hq", true, 0)).unwrap();
        assert_eq!(g.servers.sites[3].root[0].credit, 2);
        pick(&mut g, "ability");
        assert_eq!(g.credits[0], credits + 2);
        assert_eq!(g.servers.sites.len(), 3);
        assert_eq!(g.discard[0], [id("cybersand_harvester").unwrap()]);
    }

    #[test]
    fn tranquility_only_pays_if_retained_through_the_entire_nested_install() {
        let mut g = remote(&["tranquility_home_grid", "spin_doctor"]);
        g.serial += 2;
        humanoid::offer(&mut g, id("humanoid_resources").unwrap(), 0);
        answer(&mut g, |a| a.hand == Some(0));
        answer(&mut g, |a| a.server == Some("remote1"));
        assert_eq!(g.phase, Phase::Replace);
        let mut trash = g.clone();
        answer(&mut trash, |a| a.kind == "select");
        assert_eq!(trash.phase, Phase::Response);
        answer(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.phase, Phase::RootChoice);
        answer(&mut g, |a| a.first_option == Some(true));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.credits[0], trash.credits[0] + 2);
        assert_eq!(g.servers.sites[3].root.len(), 2);
    }

    #[test]
    fn mercia_discount_is_recomputed_after_selecting_replacements() {
        let mut g = remote(&["mercia_b4ll4rd", "palisade"]);
        let mut ice = g.servers.sites[3].root[0].clone();
        ice.instance = 5;
        ice.id = id("anvil").unwrap();
        g.servers.sites[0].ice.push(ice.clone());
        ice.instance = 6;
        g.servers.sites[0].ice.push(ice);
        g.phase = Phase::Action;
        g.clicks[0] = 0;
        g.credits[0] = 0;
        pick(&mut g, "end-turn");
        answer(&mut g, |a| a.hand == Some(0));
        answer(&mut g, |a| {
            a.server == Some("hq") && a.credit_cost == Some(1)
        });
        assert!(!options(&g).iter().any(|a| a.mode == Some("decline")));
        answer(&mut g, |a| a.site == Some(("hq", true, 0)));
        answer(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.phase, Phase::End);
        assert_eq!(g.credits[0], 0);
        assert_eq!(g.servers.sites.len(), 3);
        assert_eq!(g.servers.sites[0].ice.len(), 2);
        assert_eq!(g.servers.sites[0].root[0].id, id("mercia_b4ll4rd").unwrap());
    }

    #[test]
    fn bangun_and_tranquility_keep_both_install_choices_in_either_order() {
        let mut g = remote(&["tranquility_home_grid", "slash_and_burn_agriculture"]);
        g.identities[0] = id(crate::identity::BANGUN).unwrap();
        g.serial += 2;
        g.phase = Phase::Action;
        answer(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        answer(&mut g, |a| a.mode == Some("decline"));
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!(order[1].site, Some(("remote1", false, 0)));
        for selected in order {
            assert_eq!(
                (selected.trigger, selected.purpose),
                (Some("install"), Some("order"))
            );
            for face_up in [true, false] {
                let mut b = g.clone();
                b.apply(selected).unwrap();
                if selected.site.is_some() {
                    answer(&mut b, |a| a.first_option == Some(true));
                }
                answer(&mut b, |a| a.answer == Some(face_up));
                if selected.site.is_none() {
                    answer(&mut b, |a| a.first_option == Some(true));
                }
                assert_eq!(b.phase, Phase::Response);
                assert_eq!(b.credits[0], g.credits[0] + 2);
                assert_eq!(b.servers.sites[3].root[1].faceup_agenda, face_up);
                assert!(b.identity.bangun.is_none() && b.identity.after_bangun.is_none());
            }
        }
    }

    #[test]
    fn tranquility_counts_the_grid_install_and_rewards_only_next_turn() {
        let mut g = remote(&["tranquility_home_grid", "spin_doctor", "nico_campaign"]);
        for turn in 1..=2 {
            g.serial = turn;
            g.phase = Phase::Action;
            let a = options(&g)
                .into_iter()
                .find(|a| a.server == Some("remote1") && a.hand == Some(0))
                .unwrap();
            g.apply(a).unwrap();
            pick(&mut g, "choice"); // Keep the Grid in the root.
            if turn == 1 {
                assert_eq!(g.phase, Phase::Response);
            }
        }
        assert_eq!(g.phase, Phase::RootChoice);
        let opts = options(&g);
        assert_eq!(opts.len(), 2);
        let mut gain = g.clone();
        gain.apply(opts[0]).unwrap();
        let top = g.deal.corp.deck[0];
        g.apply(opts[1]).unwrap();
        assert_eq!(gain.credits[0], g.credits[0] + 2);
        assert_eq!(g.deal.corp.hand, [top]);
        assert_eq!((g.phase, gain.phase), (Phase::Response, Phase::Response));
    }

    #[test]
    fn phat_orders_fujii_damage_and_does_not_repeat_on_the_next_steal() {
        let mut g = remote(&["phat_gioan_baotixita"]);
        g.servers.sites[3].root[0].power = 1;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 4];
        g.deal.corp.deck = vec![
            id("fujii_asset_retrieval").unwrap(),
            id("offworld_office").unwrap(),
        ];
        let mut run = crate::run::Run::default();
        run.server = "rd";
        run.central = 2;
        g.run = Some(run);
        crate::run::begin_access(&mut g).unwrap();
        pick(&mut g, "choice");
        assert_eq!(g.side, Side::Corp);
        let order = options(&g);
        assert_eq!(order[0].runner_score, Some(0));
        assert_eq!(order[1].site, Some(("remote1", false, 0)));
        for first in 0..2 {
            let mut branch = g.clone();
            branch.apply(order[first]).unwrap();
            assert_eq!(branch.deal.runner.hand.len(), [2, 4][first]);
            assert_eq!(branch.run.as_ref().unwrap().visible_access(&branch), None);
            let power = options(&branch)[1];
            assert_eq!(power.contribution, Some(1));
            branch.apply(power).unwrap();
            assert_eq!(branch.discard[1].len(), 4);
            assert_eq!((branch.side, branch.phase), (Side::Runner, Phase::Access));
            let p = &branch.servers.sites[3].root[0];
            assert_eq!(p.projection(true, None)["counters"]["power"], json!(0));
            pick(&mut branch, "choice");
            assert!(branch.winner.is_none() && branch.run.is_none());
        }
    }

    #[test]
    fn luana_returns_hosted_bad_publicity_when_replaced() {
        let mut g = remote(&["luana_campos", "nico_campaign"]);
        g.phase = Phase::Start;
        g.bad_pub = 1;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "choice");
        assert_eq!(g.bad_pub, 0);
        let p = &g.servers.sites[3].root[0];
        assert_eq!(
            p.projection(true, None)["counters"]["hostedBadPub"],
            json!(1)
        );
        g.phase = Phase::Action;
        let replacement = options(&g)
            .into_iter()
            .find(|a| a.server == Some("remote1") && a.hand == Some(0))
            .unwrap();
        g.apply(replacement).unwrap();
        assert_eq!(g.bad_pub, 1);
        assert_eq!(g.discard[0], [id("luana_campos").unwrap()]);
    }

    #[test]
    fn nihilo_waits_for_the_connection_offer_before_turn_end_and_bad_publicity() {
        let mut g = remote(&["nihilo_agent"]);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        let doctor = id("dr_nuka_vrolyck").unwrap();
        g.deal.runner.hand = vec![doctor];
        g.phase = Phase::End;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!(
            (g.phase, g.side, g.active),
            (Phase::RigChoice, Side::Runner, Side::Corp)
        );
        assert_eq!((g.tags, g.bad_pub), (1, 0));
        assert_eq!(g.servers.sites[3].root[0].power, 3);
        for install in [false, true] {
            let mut branch = g.clone();
            answer(&mut branch, |a| (a.id == Some(doctor)) == install);
            assert_eq!((branch.active, branch.phase), (Side::Runner, Phase::Start));
            assert_eq!(branch.rig.pieces.len(), usize::from(install));
            assert_eq!(branch.servers.sites[3].root[0].power, 2);
            assert_eq!((branch.tags, branch.bad_pub), (1, 1));
        }
    }

    #[test]
    fn nihilo_suspends_its_countdown_while_reality_plus_pays() {
        let mut g = remote(&["nihilo_agent"]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.phase = Phase::End;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!((g.phase, g.tags, g.bad_pub), (Phase::Identity, 1, 0));
        assert_eq!(g.servers.sites[3].root[0].power, 3);
        pick(&mut g, "choice");
        assert_eq!(
            (g.active, g.phase, g.bad_pub),
            (Side::Runner, Phase::Start, 1)
        );
        assert_eq!(g.servers.sites[3].root[0].power, 2);
        g.active = Side::Corp;
        g.side = Side::Corp;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!((g.tags, g.bad_pub), (0, 0));
    }

    #[test]
    fn anthill_draws_on_both_payouts_before_the_mandatory_draw() {
        let mut g = remote(&["anthill_excavation_contract"]);
        let credits = g.credits[0];
        let expected = g.deal.corp.deck[..4].to_vec();
        for n in 1..=2 {
            g.phase = Phase::Start;
            pick(&mut g, "continue");
            pick(&mut g, "continue");
            assert_eq!(g.deal.corp.hand, expected[..2 * n]);
            assert_eq!(g.credits[0], credits + 4 * n as i16);
        }
        assert_eq!(g.servers.sites.len(), 3);
        assert_eq!(g.archives_public, [true]);
    }

    #[test]
    fn envelopment_and_excavator_can_resolve_in_either_order() {
        let mut g = remote(&["svyatogor_excavator", "envelopment"]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "play");
        let ice = &mut g.servers.sites[0].ice[0];
        ice.rezzed = true;
        ice.power = 4;
        g.phase = Phase::Start;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        let order = options(&g);
        assert_eq!(
            order.iter().map(|a| a.site.unwrap().0).collect::<Vec<_>>(),
            ["hq", "remote1"]
        );
        let mut remove = g.clone();
        remove.apply(order[1]).unwrap();
        pick(&mut remove, "select");
        assert!(remove.servers.sites[0].ice.is_empty());
        assert_eq!(
            (remove.phase, remove.deal.corp.hand.len()),
            (Phase::Response, 1)
        );
        g.apply(order[0]).unwrap();
        assert_eq!(g.servers.sites[0].ice[0].power, 3);
        pick(&mut g, "choice");
        assert_eq!((g.phase, g.deal.corp.hand.len()), (Phase::Response, 1));
    }

    #[test]
    fn envelopment_orders_on_runner_turn_but_only_loses_power_on_corp_turn() {
        let mut g = test_game(Side::Corp, &["envelopment"], 3, 8);
        pick(&mut g, "play");
        let mut ice = g.servers.sites[0].ice[0].clone();
        ice.rezzed = true;
        ice.power = 3;
        g.servers.sites[0].ice[0] = ice.clone();
        g.servers.sites[1].ice.push(ice);
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Start;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::CorpTrigger));
        assert_eq!(options(&g).len(), 2);
        pick(&mut g, "choice");
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
        assert_eq!(g.servers.sites[0].ice[0].power, 3);
        assert_eq!(g.servers.sites[1].ice[0].power, 3);
    }

    #[test]
    fn federal_order_rebases_visible_positions_before_optional_draw() {
        let mut g = remote(&["federal_fundraising"]);
        let deck = ["hedge_fund", "palisade", "diviner"].map(|n| id(n).unwrap());
        g.deal.corp.deck = deck.to_vec();
        g.phase = Phase::Start;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "choice");
        for _ in 0..2 {
            let a = options(&g)
                .into_iter()
                .find(|a| a.deck_position == Some(3))
                .unwrap();
            g.apply(a).unwrap();
        }
        assert_eq!(g.deal.corp.deck, [deck[2], deck[1], deck[0]]);
        pick(&mut g, "choice");
        assert_eq!(g.deal.corp.hand, [deck[2], deck[1]]);
        assert_eq!(g.deal.corp.deck, [deck[0]]);
    }

    #[test]
    fn wage_workers_must_still_be_active_when_the_third_install_finishes() {
        for (target, expected) in [("new", 1), ("remote1", 0)] {
            let mut g = remote(&["wage_workers", "offworld_office", "the_powers_that_be"]);
            for server in ["new", target] {
                pick(&mut g, "continue");
                pick(&mut g, "continue");
                let install = options(&g)
                    .into_iter()
                    .find(|a| a.hand == Some(0) && a.server == Some(server))
                    .unwrap();
                g.apply(install).unwrap();
            }
            assert_eq!(g.clicks[0], expected);
            pick(&mut g, "continue");
            assert_eq!(g.clicks[0], expected);
        }
    }

    #[test]
    fn wage_workers_refunds_only_the_third_repeat() {
        let mut g = remote(&["wage_workers"]);
        g.clicks[0] = 3;
        for expected in [2, 1, 1, 0] {
            pick(&mut g, "continue");
            pick(&mut g, "continue");
            pick(&mut g, "credit");
            assert_eq!(g.clicks[0], expected);
        }
    }

    #[test]
    fn au_co_must_order_with_bladderwort_even_without_power() {
        let mut g = remote(&["bladderwort"]);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let before = g.credits;
        g.phase = Phase::Start;
        turn::start(&mut g).unwrap();
        assert_eq!(g.phase, Phase::CorpTrigger);
        assert_eq!(options(&g)[0].id, Some(g.identities[0]));
        assert_eq!(options(&g)[1].site, Some(("remote1", false, 0)));
        assert_eq!(g.credits, before);
    }

    #[test]
    fn spin_doctor_draws_then_recycles_original_slots_in_selection_order() {
        let mut g = remote(&["spin_doctor"]);
        assert_eq!(g.deal.corp.hand.len(), 2);
        let one = id("palisade").unwrap();
        let two = id("hedge_fund").unwrap();
        g.archive(one, false);
        g.archive(two, true);
        g.samples = Some(vec![]);
        let mut expected = vec![one, two];
        expected.extend(&g.deal.corp.deck);
        g.deal.chance.clone().shuffle(&mut expected);
        pick(&mut g, "ability");
        assert_eq!(g.servers.removed, [id("spin_doctor").unwrap()]);
        let picks = options(&g);
        g.apply(picks[1]).unwrap();
        assert_eq!(g.discard[0], [one, two]);
        assert!(g.apply(picks[1]).is_err());
        g.apply(picks[0]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.corp.deck, expected);
        assert!(g.archives_public.is_empty());
        assert_eq!(
            g.samples.unwrap(),
            (2..=expected.len()).rev().collect::<Vec<_>>()
        );
    }

    #[test]
    fn moon_pool_filters_facedown_archives_and_can_place_both_counters_on_the_same_ice() {
        let mut g = remote(&["moon_pool", "diviner", "offworld_office", "send_a_message"]);
        g.archive(id("hedge_fund").unwrap(), true);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "play");
        pick(&mut g, "ability");
        pick(&mut g, "select");
        assert_eq!(g.deal.corp.hand.len(), 2);
        pick(&mut g, "select");
        assert_eq!(
            options(&g).iter().map(|a| a.archives).collect::<Vec<_>>(),
            [Some(1), Some(2), None]
        );
        pick(&mut g, "select");
        pick(&mut g, "select");
        assert_eq!(g.discard[0], [id("hedge_fund").unwrap()]);
        for _ in 0..2 {
            assert_eq!(options(&g)[0].purpose, Some("advance"));
            pick(&mut g, "select");
        }
        assert_eq!(g.servers.sites[0].ice[0].advancement, 2);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn anoetic_void_ends_a_run_only_after_paying_and_trashing_both_copies() {
        let mut g = remote(&["anoetic_void", "hedge_fund", "hedge_fund"]);
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run = Some(crate::run::Run::default());
        g.run.as_mut().unwrap().server = "remote1";
        let before = g.credits[0];
        crate::run::breach(&mut g).unwrap();
        let yes = options(&g)[0];
        assert_eq!(yes.answer, Some(true));
        g.apply(yes).unwrap();
        assert_eq!(g.credits[0], before - 2);
        pick(&mut g, "select");
        assert!(g.run.is_some());
        assert_eq!(g.deal.corp.hand.len(), 2);
        assert_eq!(options(&g).len(), 1);
        pick(&mut g, "select");
        assert!(g.run.is_none());
        assert_eq!(g.archives_public, [false, false]);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
    }

    #[test]
    fn sole_excavator_target_is_optional_and_facedown_trash_precedes_the_mandatory_draw() {
        let mut g = remote(&["svyatogor_excavator", "diviner"]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "play");
        let before = g.credits[0];
        g.phase = Phase::Start;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        assert_eq!(g.phase, Phase::RootChoice);
        assert_eq!(options(&g).len(), 2);
        assert!(g.deal.corp.hand.is_empty());
        pick(&mut g, "select");
        assert_eq!(g.deal.corp.hand.len(), 1);
        assert_eq!(g.credits[0], before + 3);
        assert_eq!(g.archives_public, [false]);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn mirrormorph_immediate_action_filters_used_classes_with_credit_fallback() {
        let mut g = test_game(Side::Corp, &[], 5, 0);
        g.identities[0] = id("mirrormorph_endless_iteration").unwrap();
        pick(&mut g, "credit");
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        pick(&mut g, "draw");
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        let purge = options(&g).into_iter().find(|a| a.kind == "purge").unwrap();
        g.apply(purge).unwrap();
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(g.clicks[0], 0);
        assert_eq!(
            options(&g)
                .iter()
                .map(|a| a.mode.unwrap())
                .collect::<Vec<_>>(),
            ["gain", "action"]
        );
        g.deal.corp.hand = vec![id("offworld_office").unwrap()];
        let mut skipped = g.clone();
        skipped.deal.corp.hand.clear();
        let action = options(&g)[1];
        skipped.apply(action).unwrap();
        assert_eq!(
            (skipped.credits[0], skipped.clicks[0], skipped.phase),
            (2, 0, Phase::Response)
        );
        g.apply(action).unwrap();
        assert_eq!((g.phase, g.clicks[0]), (Phase::Action, 1));
        assert_eq!(options(&g).len(), 1);
        pick(&mut g, "play");
        assert_eq!(g.phase, Phase::Response);
        assert_eq!((g.credits[0], g.clicks[0]), (1, 0));
    }
}
