//! Root rez, paid windows and interruptible Corp card choices. A new card
//! can have a safe install, rez or prompt while a later trigger still stops.
use super::{Installed, Site};
use crate::approach::RezCost;
use crate::catalog::{Kind, Side, card};
use crate::corp::score_ice;
use crate::corp::yagi;
use crate::deal::CardId;
use crate::game::{Action, Game, Phase, WindowTiming};
use crate::reactions::Source;
use serde_json::{Value, json};

pub(crate) mod agendas;
mod contests;
pub(crate) mod detached;
pub(crate) mod humanoid;
mod nanisivik;
pub(crate) mod rewards;
pub(crate) mod rez;
pub(crate) mod utility;
pub(crate) use contests::after_letheia;
use rez::AfterRez;
pub(crate) use utility::{corp_trash, reduced_service, vovo_discount};

// Keep the paid copy even when another scored agenda has the same print
// and counter count. Follow-up prompts may switch to an installed target.
#[derive(Clone, Copy, Debug)]
struct SpentAgenda {
    slot: usize,
    left: u8,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Zwicky,
    AgendaRun(agendas::Choice),
    Mahkota(Site, i16, RezCost),
    Contest(contests::State),
    Paying(AfterPayment),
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
    Tranquility(AfterGrid),
    Stegodon(usize),
    Tributary,
    Sacrifice,
    Phat,
    Vera(bool),
    Divest(usize),
    Recall,
    Basalt(SpentAgenda),
    Sermon(SpentAgenda),
    Edition(SpentAgenda),
    Lotus(SpentAgenda),
    LotusDestination,
    LotusAdvance,
    Yagi(SpentAgenda, yagi::Choice),
    ReturnResource,
    Trash,
    Recycle,
    Advance(u8),
    Excavate,
    OfferEnd,
    PayEnd,
}

/// A root or a detached subroutine can suspend for both owners' payment
/// reactions. Keep the original timing and source, never the live bid menu.
#[derive(Clone, Copy, Debug)]
enum AfterPayment {
    Psi(bool),
    Trace(crate::encounter::trace::Committed),
    Toll,
    Cayambe,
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
    /// Physical owner of the projected prompt, if the continuation retained it.
    pub(crate) fn focus_source(self, g: &Game) -> Option<crate::tensor::focus::Source> {
        use crate::encounter::trace::Bid;
        use crate::tensor::focus::Source;
        match self.step {
            Step::Cayambe(_)
            | Step::Detached(detached::Choice::Funding(_))
            | Step::Contest(contests::State::Bid(_))
                if g.rig.funding.is_some() =>
            {
                crate::rig::credits::focus_source(g, None)
            }
            Step::Detached(detached::Choice::Trace(bid @ (Bid::Switch(_) | Bid::Funding(..)))) => {
                bid.focus_source(g)
            }
            Step::Paying(_) => g.rig.shackleton.map(Source::Site),
            Step::Detached(detached::Choice::Destination { hand, archives, .. }) => hand
                .map(Source::Hq)
                .or_else(|| archives.map(Source::Archive)),
            Step::Nanisivik | Step::Detached(_)
                if self.site.is_none() && self.resume == Phase::ApproachServer =>
            {
                // Both the row choice and its own prompts focus the same
                // revealed Archives copy. The grid remains the listener.
                crate::reactions::target_archive(g, self.id).map(Source::Archive)
            }
            Step::Detached(_) if self.resume == Phase::EncounterIce => {
                // Zato paid by trashing the encountered ice. Use the exact
                // public copy tracked through any intervening Ob search.
                let slot = g.run.as_ref()?.public_departed_ice(g)?;
                (g.discard[0].get(slot) == Some(&self.id)).then_some(Source::Archive(slot))
            }
            Step::Divest(i) | Step::Stegodon(i) => Some(Source::Score(i)),
            Step::Basalt(a)
            | Step::Sermon(a)
            | Step::Edition(a)
            | Step::Lotus(a)
            | Step::Yagi(a, _) => Some(Source::Score(a.slot)),
            Step::AgendaRun(_) => crate::reactions::running_source(g),
            Step::Turn(turn::Question::Reveal) => Some(Source::Deck),
            Step::Turn(
                turn::Question::Wall(_)
                | turn::Question::WallAdvance(_)
                | turn::Question::WarmDerez
                | turn::Question::Operation,
            ) if self.site.is_none() => crate::reactions::running_source(g),
            Step::Utility(utility::Choice::Destination(i))
            | Step::MerciaSite(i)
            | Step::Turn(turn::Question::WarmDest(i))
            | Step::Humanoid(humanoid::Choice::Server { hand: i, .. }) => Some(Source::Hq(i)),
            // Spin Doctor / Moon Pool append themselves to removed on payment.
            Step::Recycle | Step::Trash | Step::Advance(_) if self.site.is_none() => {
                Some(Source::Removed)
            }
            Step::Humanoid(_) => g.reactions.paid_source(),
            Step::Detached(_) | Step::Contest(contests::State::Bid(_) | contests::State::Jack) => {
                None
            }
            _ => self.site.map(Source::Site),
        }
    }

    pub(crate) fn swap_phase(self) -> Option<&'static str> {
        match self.step {
            Step::Yagi(_, yagi::Choice::Jack(timing)) => Some(timing.run_phase()),
            _ => None,
        }
    }

    pub(crate) fn resolving_ice(self) -> bool {
        matches!(
            self.step,
            Step::Detached(_) | Step::Paying(AfterPayment::Trace(_) | AfterPayment::Toll)
        ) && self.resume == Phase::EncounterIce
    }

    pub(crate) fn successful(self) -> bool {
        matches!(self.step, Step::Sacrifice) || self.success_psi()
    }

    pub fn focus(self, g: &Game) -> Value {
        if let Step::Paying(_) = self.step {
            return crate::breakers::focus(g);
        }
        if matches!(self.step, Step::Cayambe(_)) && g.rig.funding.is_some() {
            return crate::rig::credits::focus(g, || Value::Null);
        }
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
            return json!({"id":card(self.id).id,"advancement":card(self.id).advancement,"counters":{"agenda":n.left}});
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
        if let Step::Humanoid(q) = self.step {
            return humanoid::focus(g, self, q);
        }
        if matches!(self.step, Step::Hype) {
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
            if site.1 {
                // Installed ice includes its hosted programs and live modifiers.
                return crate::encounter::standalone_focus(g, site);
            }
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

    fn settle(
        mut self,
        g: &mut Game,
        receipts: crate::rig::credits::Receipts,
        after: AfterPayment,
    ) -> Result<(), &'static str> {
        self.step = Step::Paying(after);
        g.servers.prompt = Some(self);
        receipts.then(g, Phase::RootChoice, after_payment)
    }
}

fn after_payment(g: &mut Game) -> Result<(), &'static str> {
    let p = g.servers.prompt.ok_or("Missing paid root")?;
    let Step::Paying(after) = p.step else {
        return Err("Missing root payment result");
    };
    p.restore(g);
    g.side = Side::Runner;
    match after {
        AfterPayment::Psi(different) => contests::paid(g, p, different),
        AfterPayment::Trace(trace) => detached::paid_trace(g, p, trace),
        AfterPayment::Toll => detached::finish(g, p.resume),
        AfterPayment::Cayambe => crate::reactions::resume(g),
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
                r.persistent.iter().any(|grid| {
                    card(grid.copy.id).id == name && server.is_none_or(|id| id == grid.server)
                })
            }))
}

const YAKOV: &str = "yakov_erikovich_avdakov";

// Snapshot before the target leaves play: YÃ¡kov can pay for his own trash.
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

#[cfg(test)]
pub(crate) fn echo_listeners(g: &Game) -> impl Iterator<Item = Site> + '_ {
    g.servers.iter().flat_map(move |s| {
        s.ice.iter().enumerate().filter_map(move |(k, p)| {
            let site = (s.id, true, k);
            (p.rezzed && card(p.id).id == "echo" && !crate::rig::hosts::attached(g, site, "hush"))
                .then_some(site)
        })
    })
}

fn load_nihilo(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let source = g.servers.get_mut(site).ok_or("Missing Nihilo Agent")?;
    source.power = source
        .power
        .checked_add(3)
        .ok_or("Too many Nihilo power counters")?;
    Ok(())
}

fn campaign_credits(id: CardId) -> u8 {
    #[cfg(feature = "catalog-probe")]
    if let Some(income) = crate::catalog_probe::income(id) {
        return income.load;
    }
    match card(id).id.as_str() {
        "nico_campaign" => 9,
        "anthill_excavation_contract" => 8,
        "otto_campaign" => 6,
        "regolith_mining_license" => 15,
        _ => 0,
    }
}

fn resolve_printed_rez(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if site.1 {
        return crate::approach::on_rez(g, site);
    }
    let p = g.servers.get_mut(site).ok_or("Missing rez source")?;
    match card(p.id).id.as_str() {
        "perfect_recall" | "dr_vientiane_keeling" => {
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
        "nihilo_agent" => load_nihilo(g, site)?,
        "reduced_service" => utility::ask(g, site, utility::Choice::Buy, g.phase),
        "superdeep_borehole" => utility::borehole(g, site)?,
        "spin_doctor" => draw(g, 2),
        _ if campaign_credits(p.id) > 0 => {
            p.credit = p
                .credit
                .checked_add(campaign_credits(p.id))
                .ok_or("Too many stored credits")?;
        }
        _ => return Err("Invalid rez trigger"),
    }
    Ok(())
}

/// A gain inside a reaction suspends that same frame until the optional
/// draw resolves. Preserve the original window, e.g. approaching Biawak.
pub(crate) fn reaction_income(g: &mut Game, n: i16) -> Result<(), &'static str> {
    if !crate::corp::credited(g, n) {
        return crate::reactions::resume(g);
    }
    Prompt {
        id: g.identities[0],
        site: None,
        resume: g.phase,
        step: Step::Zwicky,
        first: None,
    }
    .open(g);
    Ok(())
}

fn draw(g: &mut Game, n: usize) {
    let phase = g.phase;
    if !crate::effects::draw_corp(g, n)
        && let Some(run) = &mut g.run
        && phase.window().is_some()
    {
        run.lost_in_window = Some(phase.name());
    }
}

pub(crate) fn rez(g: &mut Game, site: Site, fee: i16) -> Result<(), &'static str> {
    rez_with(g, site, fee, AfterRez::Priority)
}

pub(crate) fn rez_with(
    g: &mut Game,
    site: Site,
    fee: i16,
    after: AfterRez,
) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let c = card(id);
    if crate::rig::fire::blank(g, site.0) {
        return reveal_paid(g, site, fee, after);
    }
    if matches!(after, AfterRez::Install | AfterRez::Ob(_)) {
        // A free install-and-rez waives additional costs too.
        return reveal_paid(g, site, 0, after);
    }
    if matches!(after, AfterRez::Effect(_)) {
        if c.kind == Kind::Asset && fee > 0 && grid_funds(g, site.0) > 0 {
            return Err("Unsupported effect rez with grid funding");
        }
        return reveal_paid(g, site, fee, after);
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
        return mahkota(
            g,
            site,
            fee,
            RezCost::Automatic(crate::approach::payment::Caller::Approach),
        );
    }
    reveal_paid(g, site, fee, AfterRez::Priority)
}

fn split(g: &Game, source: Site, fee: i16) -> std::ops::RangeInclusive<i16> {
    let limit = i16::from(g.servers.get(source).unwrap().credit).min(fee);
    (fee - g.credits[0]).max(0)..=limit
}

pub(crate) fn mahkota(
    g: &mut Game,
    target: Site,
    fee: i16,
    extra: RezCost,
) -> Result<(), &'static str> {
    let mut grids = sources(g).filter(|(site, p)| {
        site.0 == target.0 && card(p.id).id == "mahkota_langit_grid" && p.credit > 0
    });
    let (source, p) = grids.next().ok_or("Missing grid credits")?;
    let id = p.id;
    if grids.next().is_some() || (g.phase.window().is_none() && !extra.split()) {
        return Err("Unsupported simultaneous Mahkota funding");
    }
    drop(grids);
    let range = split(g, source, fee);
    if range.is_empty() {
        return Err("Cannot afford Mahkota rez");
    }
    if range.start() == range.end() {
        return pay_grid(g, source, target, fee, *range.start(), extra);
    }
    Prompt {
        id,
        site: Some(source),
        first: None,
        resume: g.phase,
        step: Step::Mahkota(target, fee, extra),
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
    extra: RezCost,
) -> Result<(), &'static str> {
    g.servers.get_mut(source).unwrap().credit -= n as u8;
    if target.1 {
        g.credits[0] -= fee - n;
        crate::approach::finish_rez(g, target, extra)
    } else {
        reveal_paid(g, target, fee - n, AfterRez::Priority)
    }
}

fn reveal_paid(
    g: &mut Game,
    mut site: Site,
    fee: i16,
    after: AfterRez,
) -> Result<(), &'static str> {
    let id = g.servers.get(site).unwrap().id;
    let c = card(id);
    if let Some(old) = super::previous_unique(g, site, id) {
        if g.phase.window().is_none()
            && g.run.as_ref().is_some_and(|r| r.server == old.0)
            && old.0.starts_with("remote")
            && g.servers
                .iter()
                .any(|s| s.id == old.0 && s.ice.is_empty() && s.root.len() == 1)
        {
            return Err("Unsupported unique replacement removing attacked remote");
        }
        // The game trashes the older rezzed copy. This is not a Corp trash.
        let retired = uninstall(g, old);
        g.archive(retired.id, true);
        if old.0 == site.0 && old.2 < site.2 {
            site.2 -= 1;
        }
    }
    if crate::rig::fire::blank(g, site.0) {
        // Uniqueness still resolved. Skip printed counters and text on
        // this copy, but keep other cards' reactions to the rez.
        g.credits[0] -= fee;
        g.servers.get_mut(site).unwrap().rezzed = true;
        return rez::root(g, None, after);
    }
    let stored = match c.id.as_str() {
        "mahkota_langit_grid" => 2,
        _ if campaign_credits(id) > 0 => 0,
        #[cfg(feature = "catalog-probe")]
        _ if crate::catalog_probe::income(id).is_some() => 0,
        #[cfg(feature = "catalog-probe")]
        _ if crate::catalog_probe::capacity::modifiers(id).is_some() => 0,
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
    // The printed ability participates even with no available target.
    // Resolve it on the same frame as Prototype and Echo so that a child
    // choice cannot complete the interrupted agenda before its siblings.
    let printed = crate::reactions::triggers(id).rez;
    rez::root(g, printed.then_some(site), after)
}

pub(crate) fn click(g: &Game, site: Site, p: &Installed) -> bool {
    if site.1 && crate::rig::hosts::attached(g, site, "hush") {
        return false;
    }
    match card(p.id).id.as_str() {
        "ezam" => g.servers.ice_count() > 1,
        // Light the Fire! can suppress the rez payout. The click ability
        // still withdraws up to three credits and trashes an empty mine.
        "regolith_mining_license" => true,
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

pub(crate) fn action_end(g: &Game, w: &mut crate::reactions::Window) -> Result<(), &'static str> {
    use crate::reactions::{Source, triggers};
    for (site, p) in sources(g) {
        match triggers(p.id).on_action_end {
            None => continue,
            Some(crate::reactions::ActionEnd::Mercia) => {
                w.push(Source::installed(g, site)?, "actionEnd", mercia)
            }
            _ => return Err("Unexpected installed Corp action-end listener"),
        }
    }
    Ok(())
}

fn mercia(g: &mut Game, a: Action) -> Result<(), &'static str> {
    // Match even with an empty HQ. Another reaction can change the set
    // of available targets before this installation is selected.
    if !g
        .deal
        .corp
        .hand
        .iter()
        .any(|&id| card(id).kind == Kind::Ice)
    {
        return crate::reactions::resume(g);
    }
    Prompt {
        id: a.id.ok_or("Missing Mercia")?,
        site: a.site,
        resume: g.phase,
        first: None,
        step: Step::Mercia,
    }
    .open(g);
    Ok(())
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
            step: Step::Yagi(SpentAgenda { slot, left }, yagi::Choice::Return),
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
                Step::Lotus(SpentAgenda { slot, left })
            } else {
                Step::Edition(SpentAgenda { slot, left })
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
                step: Step::Sermon(SpentAgenda { slot, left }),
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
    g.passed = false;
    g.servers.prompt = Some(Prompt {
        id: a.id.unwrap(),
        site: None,
        resume: g.phase,
        step: Step::Basalt(SpentAgenda { slot, left }),
        first: None,
    });
    crate::identity::corp_trash_rd(g, 0, |g| {
        let p = g
            .servers
            .prompt
            .take()
            .ok_or("Missing Basalt Spire payout")?;
        p.open(g);
        Ok(())
    })
}

pub(crate) fn activate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = a.site.ok_or("Missing paid source")?;
    let p = g.servers.get(site).ok_or("Invalid paid source")?;
    if site.1 && (g.phase != Phase::Action || !click(g, site, p)) {
        return Err("Inactive ice ability");
    }
    if !p.rezzed || g.side != Side::Corp {
        return Err("Inactive paid source");
    }
    if site.1 && card(p.id).id == "ezam" {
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
            g.reactions.paid_to_hq(g.deal.corp.hand.len());
            g.deal.corp.hand.push(id);
            humanoid::offer(g, id, 0);
            return Ok(());
        }
        if name == "humanoid_resources" {
            g.clicks[0] -= 3;
            use crate::identity::ob;
            // The trash appends this copy before opening Ob or Yakov.
            g.reactions.paid_to_archives(g.discard[0].len());
            if ob::trash(g, site, ob::After::Ability)?.is_some() {
                humanoid::after_trash(g, id);
            }
            return Ok(());
        }
        if name == "bass_ch1r180g4" {
            use crate::identity::ob;
            g.clicks[0] -= 1;
            if ob::trash(g, site, ob::After::Ability)?.is_some() {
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
        let timing = WindowTiming::capture(g);
        if name == "b_1001" {
            use crate::identity::synapse;
            g.tags -= 1;
            if synapse::removed(g, synapse::Resume::B1001(timing))? {
                return Ok(());
            }
        } else {
            let p = g.servers.get_mut(site).unwrap();
            p.power -= 1;
            p.extra.spent_power = true;
        }
        return crate::rig::Stop::paid(g, timing);
    }
    if matches!(
        name,
        "cybersand_harvester" | "charlotte_cacador" | "mavirus"
    ) {
        use crate::identity::ob;
        let stored = p.credit;
        if name == "cybersand_harvester"
            && stored > 0
            && crate::identity::corp(g) == "the_zwicky_group_invisible_hands"
        {
            return Err("Unsupported Cybersand income reaction");
        }
        g.passed = false;
        if name == "cybersand_harvester" {
            if ob::trash(g, site, ob::After::Harvester(stored))?.is_some() {
                g.credits[0] += i16::from(stored);
            }
        } else if ob::trash(g, site, ob::After::Ability)?.is_some() {
            if name == "mavirus" {
                return crate::rig::purge(g);
            }
            g.credits[0] += 3;
        }
        return Ok(());
    }
    let step = match name {
        "spin_doctor" => Step::Recycle,
        "moon_pool" => Step::Trash,
        _ => return Err("Unsupported Corp paid ability"),
    };
    g.servers.remove_root(site, true);
    g.passed = false;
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
    Reaction,
    Basic,
}

pub(crate) fn tranquility(g: &mut Game, site: Site) {
    let after = if crate::reactions::current(g, "install") {
        AfterGrid::Reaction
    } else {
        AfterGrid::Basic
    };
    Prompt {
        id: g.servers.get(site).unwrap().id,
        resume: match after {
            AfterGrid::Reaction => {
                crate::reactions::install_parent(g).map_or(Phase::Response, |p| p.phase())
            }
            _ => Phase::Response,
        },
        site: Some(site),
        step: Step::Tranquility(after),
        first: None,
    }
    .open(g);
}

pub(crate) fn divest(g: &mut Game, a: Action) -> Result<(), &'static str> {
    // Another copy may already have returned the physical stolen card to
    // HQ, even when there is an identical print left in Runner score.
    if crate::reactions::recovered_agenda(g) {
        return crate::reactions::resume(g);
    }
    let slot = a.corp_score.ok_or("Missing Divested Trust copy")?;
    Prompt {
        id: g.scored[0][slot],
        site: None,
        resume: Phase::Access,
        step: Step::Divest(slot),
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
    let stolen = g
        .run
        .as_ref()
        .and_then(|r| r.stolen_focus)
        .ok_or("Missing Divested Trust recovery")?;
    if g.scored[0].get(slot) != Some(&p.id) || g.scored[1].last() != Some(&stolen) {
        return Err("Missing Divested Trust score area card");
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
    let returned = g.deal.corp.hand.len();
    g.reactions.recover_agenda(score, returned);
    g.deal.corp.hand.push(g.scored[1].remove(score));
    // Moving from score to a hidden zone assigns a fresh identity in TS.
    // Include that slot in later random accesses without marking it seen.
    g.run
        .as_mut()
        .unwrap()
        .add_hidden_hq(returned..returned + 1);
    g.points[1] -= points;
    crate::corp::agendas::removed(g, Side::Runner, score);
    crate::corp::income(g, 5);
    Ok(())
}

pub(crate) fn vera_score(g: &mut Game, site: Site) {
    vera(g, site, g.phase);
}

pub(crate) fn vera(g: &mut Game, site: Site, resume: Phase) {
    Prompt {
        id: g.servers.get(site).unwrap().id,
        site: Some(site),
        resume,
        step: Step::Vera(false),
        first: None,
    }
    .open(g);
}

// Only the selected copy may spend its power. Damage may itself open a
// nested prevention, reaction or discard choice before the next listener.
pub(crate) fn phat(g: &mut Game, site: Site, resume: Phase) -> Result<(), &'static str> {
    let source = g.servers.get(site).ok_or("Missing Phat")?;
    let p = Prompt {
        id: source.id,
        resume,
        site: Some(site),
        step: Step::Phat,
        first: None,
    };
    if source.power > 0 {
        p.open(g);
        Ok(())
    } else {
        phat_damage(g, p, 0)
    }
}

fn phat_damage(g: &mut Game, p: Prompt, spend: u8) -> Result<(), &'static str> {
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
        crate::encounter::Resume::Phat(p.resume),
    )? {
        return Ok(());
    }
    after_phat(g, p.resume)
}

pub(crate) fn after_phat(g: &mut Game, resume: Phase) -> Result<(), &'static str> {
    if resume == Phase::Access {
        crate::reactions::resume(g)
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

/// One runStart batch. The Corp's sources match before any Runner prompt
/// resolves, even if a run-start installation later changes the board.
pub(crate) fn run_start(
    g: &mut Game,
    w: &mut crate::reactions::Window,
) -> Result<(), &'static str> {
    use crate::reactions::{RunStart::*, triggers};
    let first = g.servers.first_run.replace(g.serial) != Some(g.serial);
    let archives = g.run.as_ref().is_some_and(|r| r.server == "archives")
        && g.servers.first_archives.replace(g.serial) != Some(g.serial);
    if first || archives {
        for (site, id) in installed(g) {
            match triggers(id).run_start {
                Some(Front) if archives => (),
                Some(Tributary | Tiered) if first => (),
                _ => continue,
            }
            let source = Source::installed(g, site)?;
            if source.resolve(g).is_some() {
                w.push(source, "runStart", start_source);
            }
        }
    }
    score_ice::collect(g, w, start_source)
}

fn start_source(g: &mut Game, a: Action) -> Result<(), &'static str> {
    use crate::reactions::{RunStart::*, triggers};
    let id = a.id.ok_or("Missing run-start source")?;
    match triggers(id).run_start {
        Some(Tributary) => {
            Prompt {
                id,
                site: a.site,
                resume: Phase::Initiation,
                first: None,
                step: Step::Tributary,
            }
            .open(g);
        }
        Some(Front) => {
            let site = a.site.ok_or("Missing Front Company")?;
            if g.servers.iter().any(|s| s.id == site.0 && s.ice.is_empty()) {
                crate::encounter::take(
                    g,
                    2,
                    false,
                    Side::Corp,
                    crate::encounter::Resume::RunStart,
                )?;
            }
        }
        Some(Tiered) => g.credits[0] += 1,
        Some(Stegodon) => stegodon(g, a.corp_score.ok_or("Missing Stegodon")?),
        Some(Laboratory) => {
            return agendas::start(g, a.corp_score.ok_or("Missing Laboratory")?);
        }
        Some(Sync) => return crate::run::sync_start(g),
        _ => return Err("Unknown run-start listener"),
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

/// Every attacked, active source orders before optional costs or private
/// Archives targets are tested. Only Letheia depends on the approach count.
pub(crate) fn approach_server(
    g: &Game,
    server: &str,
    first: bool,
    window: &mut crate::reactions::Window,
) -> Result<(), &'static str> {
    use crate::reactions::{ApproachServer::*, Handler, triggers};
    for (site, p) in sources(g).filter(|(s, _)| s.0 == server) {
        let Some(rule) = triggers(p.id).on_approach_server else {
            continue;
        };
        let handler: Handler = match rule {
            Letheia if !first => continue,
            Letheia => |g, a| {
                contests::open(g, a.site.unwrap(), a.id.unwrap());
                Ok(())
            },
            Manegarm => |g, _| {
                g.side = Side::Runner;
                g.phase = Phase::Toll;
                Ok(())
            },
            Anoetic => |g, a| anoetic(g, a.site.unwrap()),
            Nanisivik => |g, a| nanisivik::offer(g, a.site.unwrap()),
            Cayambe => |g, a| cayambe(g, a.site.unwrap(), a.id.unwrap()),
        };
        window.push(Source::installed(g, site)?, "approachServer", handler);
    }
    Ok(())
}

fn cayambe(g: &mut Game, site: Site, id: CardId) -> Result<(), &'static str> {
    use crate::rig::credits::{Purpose, money};
    let s = g.servers.iter().find(|s| s.id == site.0).unwrap();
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

/// Match both seats before any decisions. A first-use marker or counter
/// gained while resolving this success cannot add another occurrence.
pub(crate) fn success(
    g: &mut Game,
    server: &str,
    window: &mut crate::reactions::Window,
) -> Result<(), &'static str> {
    use crate::reactions::{Success::*, SuccessSource, success_at};
    crate::identity::success_listener(g, server, window)?;
    for (site, p) in rewards::listeners(g) {
        let Some(rule) = success_at(p.id, SuccessSource::Root)? else {
            continue;
        };
        if site.1 {
            return Err("Unexpected success listener on ice");
        }
        let matched = match rule {
            Quest | Adrian => site.0 == server,
            Reduced => matches!(server, "hq" | "rd" | "archives") && p.power > 0,
            Sacrifice => {
                site.0 != server && p.extra.sacrifice != Some(g.serial) && p.advancement > 0
            }
            _ => return Err("Unknown installed success condition"),
        };
        if matched {
            window.push(Source::installed(g, site)?, "success", installed_success);
        }
    }
    if let Some(id) = g.delayed.lockdown
        && let Some(rule) = success_at(id, SuccessSource::Lockdown)?
    {
        let source = Source::lockdown(id);
        match rule {
            // Even an undefended server matches. Check for ice at resolution.
            Argus => window.push(source, "success", crate::run::argus),
            Manifold => {
                if g.delayed.manifold == Some(server) {
                    window.push(source, "success", |g, _| {
                        crate::effects::manifold(g, crate::encounter::psi::Bid::Corp)
                    });
                }
            }
            _ => return Err("Unknown lockdown success condition"),
        }
    }
    let server = g.run.as_ref().ok_or("Missing successful run")?.server;
    g.servers
        .last_success
        .retain(|&(s, serial)| s != server && serial == g.serial);
    g.servers.last_success.push((server, g.serial));
    Ok(())
}

fn installed_success(g: &mut Game, a: Action) -> Result<(), &'static str> {
    use crate::reactions::{Success::*, SuccessSource, success_at};
    let site = a.site.ok_or("Missing installed success source")?;
    let id = a.id.ok_or("Missing installed success card")?;
    match success_at(id, SuccessSource::Root)?.ok_or("Missing root success listener")? {
        Quest => g.credits[1] += 2,
        Reduced => {
            let p = g.servers.get_mut(site).unwrap();
            p.power = p
                .power
                .checked_sub(1)
                .ok_or("Missing Reduced Service power")?;
            p.extra.spent_power = true;
        }
        Adrian => {
            contests::open(g, site, id);
            return Ok(());
        }
        Sacrifice => {
            Prompt {
                id,
                site: Some(site),
                first: None,
                step: Step::Sacrifice,
                resume: Phase::ApproachServer,
            }
            .open(g);
            return Ok(());
        }
        _ => return Err("Unknown installed success effect"),
    }
    crate::reactions::resume(g)
}

fn anoetic(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let id = g.servers.get(site).ok_or("Missing Anoetic Void")?.id;
    if g.deal.corp.hand.len() < 2 || g.credits[0] < 2 {
        return crate::reactions::resume(g);
    }
    Prompt {
        id,
        resume: Phase::ApproachServer,
        site: Some(site),
        step: Step::OfferEnd,
        first: None,
    }
    .open(g);
    Ok(())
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
        Step::Contest(s) => return s.choices(g, out),
        Step::Paying(_) => {
            if g.rig.shackleton.is_some() {
                crate::run::yes_no(out);
            }
            return;
        }
        Step::Nanisivik => return nanisivik::choices(g, p, out),
        Step::Detached(q) => return q.options(g, p.id, out),
        Step::Mahkota(_, fee, _) => {
            out.extend(split(g, p.site.unwrap(), fee).rev().map(|n| Action {
                kind: "choice",
                contribution: Some(n),
                ..Default::default()
            }));
            return;
        }
        Step::Tributary | Step::Sacrifice | Step::Zwicky => {
            out.extend([true, false].map(|b| Action {
                purpose: matches!(p.step, Step::Zwicky).then_some("draw"),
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
        Step::Divest(_) => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                purpose: Some("forfeit"),
                ..Action::default()
            }));
            return;
        }
        Step::Vera(choose) => {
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
        Step::AgendaRun(q) => return q.choices(g, out),
        Step::Stegodon(_) => {
            out.extend(score_ice::targets(g));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..Default::default()
            });
            return;
        }
        Step::Phat => {
            let power = g.servers.get(p.site.unwrap()).unwrap().power;
            out.extend((0..=power.min(2)).map(|n| Action {
                kind: "choice",
                contribution: Some(i16::from(n)),
                ..Action::default()
            }));
            return;
        }
        Step::Cayambe(_) if g.rig.funding.is_some() => {
            out.extend(crate::rig::credits::choices(g).map(|n| Action {
                kind: "choice",
                contribution: Some(n),
                ..Default::default()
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
        if let Some(r) = &mut g.run {
            use crate::run::AccessLocation;
            r.move_access(AccessLocation::Archives(i), AccessLocation::Rd(0));
        }
        let id = g.discard[0].remove(i);
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
        if card(id).kind == Kind::Agenda {
            agendas += 1
        }
        g.deal.corp.deck.insert(0, id);
    }
    crate::run::shuffle_rd(g);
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
        // A trash cost or unique replacement can remove a pending access in
        // the middle of a steal. Rebase before any reaction can reuse the slot.
        if let Some(run) = &mut g.run {
            run.leave_root(site.0, site.2);
        }
        g.servers.remove_root(site, true)
    };
    g.bad_pub += old.returned_bad_pub(g, site.0);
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

pub(crate) fn archive_installed(g: &mut Game, site: Site) -> Installed {
    let old = uninstall(g, site);
    let slot = g.discard[0].len();
    g.reactions.selected_to_archives(old.instance, slot);
    g.archive_from_play(old.instance, old.id, old.rezzed || old.faceup());
    // A breach refreshes its candidates after each access. Queue only this
    // arrival, after any hosted cards, without reopening earlier visits.
    if let Some(run) = &mut g.run {
        run.add_archives(slot..slot + 1);
    }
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
    } else {
        return g.reactions.advance_archived(instance);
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
        Step::Zwicky => {
            p.restore(g);
            if a.answer == Some(true) {
                draw(g, 1);
            }
            return crate::reactions::resume(g);
        }
        Step::Contest(s) => return s.answer(g, p, a),
        Step::Paying(_) => return crate::rig::credits::resolve_outside(g, a),
        Step::Yagi(left, choice) => {
            p.restore(g);
            // A swap can end the encounter itself. Capture timing before
            // moving either copy, including any earlier loss of this ice.
            let timing = WindowTiming::capture(g);
            match choice.resolve(g, a, timing)? {
                yagi::Next::Choose(next) => {
                    let prompt = Prompt {
                        step: Step::Yagi(left, next),
                        ..p
                    };
                    if let yagi::Choice::Replace(site) = choice {
                        let after = super::AfterSwap::Yagi(prompt, timing);
                        return super::after_swap(g, site, true, after);
                    }
                    prompt.open(g);
                }
                yagi::Next::Done => {}
            }
            return Ok(());
        }
        Step::Nanisivik => return nanisivik::answer(g, p, a),
        Step::Detached(q) => return q.answer(g, p, a),
        Step::Mahkota(target, fee, extra) => {
            p.restore(g);
            return pay_grid(
                g,
                p.site.unwrap(),
                target,
                fee,
                a.contribution.unwrap(),
                extra,
            );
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
            return crate::reactions::resume(g);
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
            return crate::reactions::returned(g);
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
                return crate::reactions::resume(g);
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
                super::Caller::Mercia(p.site.ok_or("Missing Mercia source")?),
            );
        }
        Step::Leo => {
            p.restore(g);
            let timing = WindowTiming::capture(g);
            let site = a.site.ok_or("Missing LEO target")?;
            // The stop can be prevented or pause on a run-end prompt.
            // Settle position and the physical encounter before slots shift.
            if site.1 {
                crate::encounter::outer_install(g, site.0, &[site.2]);
            }
            let old = trash_installed(g, site);
            if site.1
                && let Some(r) = &mut g.run
                && r.approached_ice == Some(old.instance)
            {
                r.vacated = true;
            }
            g.identity.corp_used = Some(g.serial);
            return crate::rig::Stop::paid(g, timing);
        }
        Step::Divest(slot) => {
            p.restore(g);
            if a.answer.ok_or("Missing Divested Trust answer")? {
                recover_stolen(g, p, slot)?;
            }
            return crate::reactions::resume(g);
        }
        Step::Vera(choose) => {
            if !choose && a.answer == Some(true) {
                Prompt {
                    step: Step::Vera(true),
                    ..p
                }
                .open(g);
                return Ok(());
            }
            p.restore(g);
            let resume = if p.resume == Phase::Access {
                g.side = Side::Runner;
                let id = g
                    .run
                    .as_ref()
                    .and_then(|r| r.stolen_focus)
                    .ok_or("Missing Vera steal")?;
                crate::encounter::Resume::Stolen(id)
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
                    return Ok(());
                }
            }
            if p.resume == Phase::Access {
                return crate::reactions::resume(g);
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
            use crate::identity::ob;
            if ob::trash(g, p.site.unwrap(), ob::After::Hype(target))?.is_some() {
                hype_advance(g, target)?;
            }
        }
        Step::AgendaRun(q) => return q.answer(g, p, a),
        Step::Stegodon(slot) => {
            p.restore(g);
            g.side = Side::Runner;
            return score_ice::resolve(g, slot, a);
        }
        Step::Phat => return phat_damage(g, p, a.contribution.unwrap() as u8),
        Step::Cayambe(toll) => {
            if a.answer == Some(false) {
                p.restore(g);
                return crate::rig::Stop::Toll.attempt(g);
            }
            let Some(receipts) = crate::rig::credits::allocate_toll(g, toll, a.contribution)?
            else {
                return Ok(());
            };
            return p.settle(g, receipts, AfterPayment::Cayambe);
        }
        Step::Tranquility(after) => {
            p.restore(g);
            if a.first_option == Some(true) {
                g.credits[0] += 2;
            } else {
                draw(g, 1);
            }
            if g.winner.is_none() {
                match after {
                    AfterGrid::Reaction => return crate::reactions::resume(g),
                    AfterGrid::Basic => {}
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
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), slot);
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
                crate::reactions::resume(g)?;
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
            // The picks still refer to the original hand. Both Moon Pool
            // and Anoetic Void finish their instruction after the whole
            // trash receipt, including printed Archives and identity order.
            let slots: Vec<_> = p.first.into_iter().chain(index).collect();
            return crate::reactions::hq::trash(g, &slots, false, |g| {
                let p = g
                    .servers
                    .prompt
                    .take()
                    .ok_or("Missing HQ trash continuation")?;
                match p.step {
                    Step::PayEnd => {
                        p.restore(g);
                        g.side = Side::Runner;
                        crate::rig::Stop::Toll.attempt(g)
                    }
                    Step::Trash => recycle(g, p),
                    _ => Err("Invalid HQ trash continuation"),
                }
            });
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

    #[test]
    fn zato_prompt_tracks_only_the_revealed_ice_after_archives_moves() {
        use crate::tensor::focus::Source;
        let mut g = test_game(Side::Runner, &[], 4, 10);
        let ice = id("event_horizon").unwrap();
        g.archive(ice, true);
        g.run.get_or_insert_default().approached_ice = Some(9);
        g.archive_from_play(9, ice, true);
        g.archive(ice, true);
        detached::start(&mut g, ice, 0, Phase::EncounterIce).unwrap();
        let prompt = g.servers.prompt.unwrap();
        assert_eq!(prompt.focus_source(&g), Some(Source::Archive(1)));
        g.archives_public[1] = false;
        assert_eq!(prompt.focus_source(&g), None);
        g.archives_public[1] = true;
        for expected in [Some(Source::Archive(0)), None] {
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), 0);
            g.discard[0].remove(0);
            assert_eq!(prompt.focus_source(&g), expected);
        }
    }

    #[test]
    fn paid_agenda_prompt_retains_the_selected_scored_copy_after_drawing() {
        let mut g = test_game(Side::Corp, &[], 3, 12);
        g.phase = Phase::Response;
        for n in [4, 5] {
            g.scored[0].push(id("flower_sermon").unwrap());
            crate::corp::agendas::load_counters(&mut g, n);
        }
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 2];
        let paid = options(&g)
            .into_iter()
            .find(|a| a.corp_score == Some(1))
            .unwrap();
        g.apply(paid).unwrap();
        let prompt = g.servers.prompt.unwrap();
        assert_eq!(prompt.focus(&g)["counters"]["agenda"], 4);
        assert_eq!(
            prompt.focus_source(&g),
            Some(crate::tensor::focus::Source::Score(1))
        );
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
    fn uniqueness_sees_rezzed_roots_even_when_light_the_fire_blanks_their_text() {
        let name = "manegarm_skunkworks";
        let fire = id("light_the_fire").unwrap();
        for servers in [
            ["new", "remote1", "rd"],
            ["rd", "new", "remote1"],
            ["new", "remote1", "remote1"],
        ] {
            let mut g = test_game(Side::Corp, &[name, "whitespace", name], 3, 5);
            g.deal.runner.hand = vec![fire, id("sure_gamble").unwrap()];
            for (i, server) in servers.into_iter().enumerate() {
                answer(&mut g, |a| a.hand == Some(0) && a.server == Some(server));
                if g.phase == Phase::Replace {
                    answer(&mut g, |a| a.mode == Some("decline"));
                }
                if i == 0 {
                    pick(&mut g, "rez");
                }
                pick(&mut g, "continue");
                pick(&mut g, "continue");
            }
            pick(&mut g, "end-turn");
            for _ in 0..6 {
                pick(&mut g, "continue");
            }
            answer(&mut g, |a| a.kind == "play" && a.id == Some(fire));
            pick(&mut g, "continue");
            pick(&mut g, "continue");
            answer(&mut g, |a| a.kind == "ability" && a.id == Some(fire));
            answer(&mut g, |a| a.mode == Some("remote1"));
            pick(&mut g, "continue");
            assert!(crate::rig::fire::blank(&g, "remote1"));
            let target = servers[2];
            let same = servers[0] == "new" && target == "remote1";
            let new = (target, false, usize::from(same));
            let incoming = g.servers.get(new).unwrap().instance;
            let before = g.credits[0];
            answer(&mut g, |a| a.kind == "rez" && a.site == Some(new));
            assert_eq!(g.credits[0], before - 2);
            let p = g.servers.get((target, false, 0)).unwrap();
            assert!(p.rezzed && p.instance == incoming);
            assert_eq!(g.servers.iter().map(|s| s.root.len()).sum::<usize>(), 1);
            assert_eq!(g.discard[0], [id(name).unwrap()]);
            assert_eq!(g.archives_public, [true]);
            assert_eq!(active(&g, None, name), target == "rd");
            assert_eq!(g.phase, Phase::Initiation);
        }
    }

    fn outside_psi_payment(source: &str, corp: i16) -> Game {
        let mut g = test_game(Side::Corp, &[source, "shackleton_grid"], 3, 10);
        for i in 0..2 {
            g.phase = Phase::Action;
            answer(&mut g, |a| a.hand == Some(0) && a.server == Some("rd"));
            if i > 0 {
                answer(&mut g, |a| a.mode == Some("decline"));
            }
            g.servers.get_mut(("rd", false, i)).unwrap().rezzed = true;
        }
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.credits[1] = 5;
        crate::rig::place(&mut g, id("penumbral_toolkit").unwrap(), 2, None).unwrap();
        g.run.insert(Default::default()).server = "rd";
        g.phase = Phase::ApproachServer;
        crate::run::breach(&mut g).unwrap();
        answer(&mut g, |a| a.contribution == Some(corp));
        answer(&mut g, |a| a.contribution == Some(1));
        g
    }

    #[test]
    fn psi_payment_settles_shackleton_before_letheia_without_rebidding() {
        let grid = ("rd", false, 1);
        let mut g = outside_psi_payment("letheia_nisei", 0);
        let mut pool = g.clone();
        answer(&mut pool, |a| a.contribution == Some(0));
        assert_eq!(pool.credits[1], 4);
        assert_eq!(pool.rig.shackleton, None);
        assert_eq!(
            pool.servers.prompt.unwrap().id,
            id("letheia_nisei").unwrap()
        );

        answer(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.rig.shackleton, Some(grid));
        assert_eq!(
            g.servers.prompt.unwrap().focus_source(&g),
            Some(crate::tensor::focus::Source::Site(grid))
        );
        assert_eq!(
            crate::run::run_phase(&g, g.run.as_ref().unwrap()),
            "approach-server"
        );
        for accept in [true, false] {
            let mut branch = g.clone();
            branch.deal.runner.hand = vec![id("sure_gamble").unwrap(); 5];
            answer(&mut branch, |a| a.answer == Some(accept));
            assert_eq!(branch.deal.runner.hand.len(), if accept { 1 } else { 5 });
            assert_eq!(branch.credits[1], 5);
            assert_eq!(branch.rig.pieces[0].credit, 1);
            assert_eq!(branch.rig.shackleton, None);
            let p = branch.servers.prompt.unwrap();
            assert!(matches!(p.step, Step::Contest(contests::State::Trash)));
            assert_eq!(p.site, Some(("rd", false, 0)));
            answer(&mut branch, |a| a.answer == Some(false));
            assert_eq!(branch.phase, Phase::SelectAccess);
            assert_eq!(branch.run.unwrap().roots, [0, 1]);
        }
    }

    #[test]
    fn adrian_restricts_the_breach_only_after_payment() {
        for corp in [0, 1] {
            let mut g = outside_psi_payment("adrian_seis", corp);
            g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
            answer(&mut g, |a| a.contribution == Some(1));
            let run = g.run.as_ref().unwrap();
            assert_eq!(crate::run::run_phase(&g, run), "success");
            assert_eq!(run.adrian, None);
            assert_eq!(run.roots, [0, 1]);
            assert_eq!(g.rig.shackleton, Some(("rd", false, 1)));
            answer(&mut g, |a| a.answer == Some(false));
            let run = g.run.as_ref().unwrap();
            assert_eq!(run.adrian, Some(corp != 1));
            if corp == 1 {
                assert_eq!(g.phase, Phase::SelectAccess);
                assert_eq!(run.roots, [1]);
            } else {
                assert_eq!(g.phase, Phase::Access);
                assert_eq!(run.focused(&g), id("adrian_seis").ok());
            }
        }
    }

    #[test]
    fn archives_reoffers_only_the_new_copy_retired_during_a_steal() {
        let mut g = test_game(Side::Corp, &["seraph", "seraph"], 3, 12);
        for server in ["hq", "rd"] {
            g.phase = Phase::Action;
            answer(&mut g, |a| a.hand == Some(0) && a.server == Some(server));
        }
        g.servers.get_mut(("rd", true, 0)).unwrap().rezzed = true;
        for print in ["seraph", "send_a_message", "hedge_fund"] {
            g.archive(id(print).unwrap(), true);
        }
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.run.insert(Default::default()).server = "archives";
        crate::run::begin_access(&mut g).unwrap();
        answer(&mut g, |a| a.archives == Some(0));
        answer(&mut g, |a| a.access == Some("leave"));
        answer(&mut g, |a| a.archives == Some(1));
        answer(&mut g, |a| a.access == Some("steal"));
        answer(&mut g, |a| a.site == Some(("hq", true, 0)));

        // Removing the agenda shifts Hedge Fund down one. The earlier
        // Seraph stays visited, while the newly retired copy comes last.
        let run = g.run.as_ref().unwrap();
        assert_eq!((run.index, run.total), (2, 4));
        let menu = options(&g);
        assert_eq!(menu.len(), 2);
        assert_eq!(
            (menu[0].archives, menu[0].id),
            (Some(1), id("hedge_fund").ok())
        );
        assert_eq!((menu[1].archives, menu[1].id), (Some(2), id("seraph").ok()));
        g.apply(menu[1]).unwrap();
        answer(&mut g, |a| a.access == Some("leave"));
        assert_eq!(g.run.as_ref().unwrap().focused(&g), id("hedge_fund").ok());
        answer(&mut g, |a| a.access == Some("leave"));
        assert!(g.run.is_none());
    }

    #[test]
    fn divested_trust_and_trashed_tucana_keep_distinct_sources_in_either_order() {
        let mut g = remote(&["tucana", "offworld_office"]);
        g.phase = Phase::Action;
        answer(&mut g, |a| a.kind == "play" && a.server == Some("remote1"));
        answer(&mut g, |a| a.mode == Some("decline"));
        g.scored[0].push(id("divested_trust").unwrap());
        g.points[0] = 1;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Access;
        let r = g.run.insert(Default::default());
        r.server = "remote1";
        r.successful = true;
        r.roots.push(1);
        r.root = true;
        r.slot = Some(0);
        r.index = 1;
        r.total = 2;
        answer(&mut g, |a| a.access == Some("trash"));
        answer(&mut g, |a| a.access == Some("steal"));
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].corp_score, Some(0));
        assert_eq!(order[1].archives, Some(0));
        for first in order {
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            for forfeit in [first.corp_score.is_some(), first.corp_score.is_none()] {
                if forfeit {
                    answer(&mut branch, |a| {
                        a.purpose == Some("forfeit") && a.answer == Some(true)
                    });
                } else {
                    assert_eq!(crate::corp::agendas::focus(&branch)["id"], "tucana");
                    answer(&mut branch, |a| a.answer == Some(false));
                }
            }
            assert_eq!(branch.points, [0, 0]);
            assert_eq!(
                branch.deal.corp.hand.last(),
                id("offworld_office").ok().as_ref()
            );
            assert!(branch.run.is_none());
        }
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
        g.run.insert(Default::default()).server = "remote1";
        let credits = g.credits[1];
        crate::run::breach(&mut g).unwrap();
        assert_eq!((g.phase, g.credits[1]), (Phase::RigChoice, credits));
        answer(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.credits[1], credits + 2);
        assert_eq!(g.phase, Phase::Access);
    }

    #[test]
    fn success_matches_faceup_agendas_before_pravdivost_and_resumes_through_argus() {
        for advanced in [false, true] {
            let mut g = remote(&["daily_quest", "sacrifice_zone_expansion"]);
            let quest = ("remote1", false, 0);
            let zone = ("remote2", false, 0);
            g.phase = Phase::Action;
            answer(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
            g.servers.get_mut(zone).unwrap().advancement = u8::from(advanced);
            g.active = Side::Runner;
            g.side = Side::Runner;
            g.phase = Phase::ApproachServer;
            g.identities[0] = id("pravdivost_consulting_political_solutions").unwrap();
            g.delayed.lockdown = id("argus_crackdown").ok();
            g.deal.runner.hand = vec![id("sure_gamble").unwrap()];
            g.run.insert(Default::default()).server = quest.0;
            let credits = g.credits[1];
            crate::run::breach(&mut g).unwrap();
            let order = options(&g);
            assert_eq!(order.len(), 3 + usize::from(advanced));
            assert!(order.iter().all(|a| a.trigger == Some("success")));
            assert_eq!(order[0].id, Some(g.identities[0]));
            assert_eq!(order[1].site, Some(quest));
            assert_eq!(order.last().unwrap().corp_other, Some(0));
            // No ice: Argus still appears and resolves without damage.
            g.apply(*order.last().unwrap()).unwrap();
            assert_eq!(g.credits[1], credits);
            g.apply(order[0]).unwrap();
            assert_eq!(g.phase, Phase::Identity);
            answer(&mut g, |a| a.site == Some(zone));
            if advanced {
                answer(&mut g, |a| a.site == Some(zone));
                assert_eq!(g.phase, Phase::RootChoice);
                answer(&mut g, |a| a.answer == Some(true));
            }
            assert_eq!(g.deal.runner.hand.len(), usize::from(!advanced));
            assert_eq!(g.servers.get(zone).unwrap().advancement, 1);
            assert_eq!(
                (g.side, g.phase, g.credits[1]),
                (Side::Runner, Phase::Access, credits + 2)
            );
        }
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
    fn greenmail_forfeit_stops_before_plutus_rez_until_zwicky_resolves() {
        let mut g = test_game(Side::Corp, &["plutus"], 3, 7);
        g.identities[0] = id("the_zwicky_group_invisible_hands").unwrap();
        g.scored[0] = vec![id("greenmail").unwrap()];
        g.points[0] = 1;
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        answer(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        pick(&mut g, "rez");
        answer(&mut g, |a| a.corp_score == Some(0));
        let site = ("remote1", false, 0);
        assert!(!g.servers.get(site).unwrap().rezzed);
        assert_eq!((g.credits[0], g.points[0]), (11, 0));
        for take in [false, true] {
            let mut branch = g.clone();
            answer(&mut branch, |a| {
                a.purpose == Some("draw") && a.answer == Some(take)
            });
            assert_eq!(branch.phase, Phase::Response);
            assert_eq!(branch.credits[0], 11);
            assert_eq!(branch.deal.corp.hand.len(), usize::from(take));
            assert!(branch.servers.get(site).unwrap().rezzed);
        }
        g.deal.corp.deck.clear();
        answer(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.winner, Some(Side::Runner));
        assert!(!g.servers.get(site).unwrap().rezzed);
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
    fn vera_charges_storgotic_before_strike_fund_on_the_corps_turn_then_resumes_score() {
        let mut g = remote(&["storgotic_resonator", "vera_ivanovna_shuyskaya"]);
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        answer(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        pick(&mut g, "rez");
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        g.deal.runner.hand = vec![id("strike_fund").unwrap()];
        let before = g.credits[1];
        let mut w = crate::reactions::Window::nested(&g, "score", Phase::Trigger, |_| Ok(()));
        let vera = crate::reactions::Source::installed(&g, ("remote2", false, 0)).unwrap();
        w.push(vera, "score", |g, a| {
            vera_score(g, a.site.unwrap());
            Ok(())
        });
        w.start(&mut g).unwrap();
        answer(&mut g, |a| a.answer == Some(true));
        answer(&mut g, |a| a.stack_slot == Some(0));
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::Damage));
        assert_eq!(g.servers.sites[3].root[0].power, 1);
        assert!(crate::reactions::current(&g, "trash"));
        assert!(crate::reactions::resolving(&g, "score"));
        answer(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.credits[1], before + 2);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
        assert!(!crate::reactions::resolving(&g, "score"));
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
        g.turn_end_reactions().unwrap();
        answer(&mut g, |a| a.mode == Some("hq"));
        assert_eq!(vovo_discount(&g, "remote1", true), 0);
        assert_eq!(vovo_discount(&g, "hq", true), 2);
        g.points[1] = 4;
        assert_eq!(vovo_discount(&g, "hq", false), 2);
    }

    #[test]
    fn direct_access_resumes_without_a_run_after_declining_or_missing_a_toll() {
        for (credits, toll) in [(5, Some(false)), (2, None)] {
            let mut table = remote(&["reduced_service"]);
            answer(&mut table, |a| a.contribution == Some(2));
            let mut g = test_game(Side::Runner, &["direct_access"], 4, credits);
            g.identities = [
                id(crate::identity::EARTH).unwrap(),
                id("tao_salonga_telepresence_magician").unwrap(),
            ];
            g.servers = table.servers;
            pick(&mut g, "play");
            answer(&mut g, |a| a.mode == Some("remote1"));
            answer(&mut g, |a| a.answer == toll);
            assert!(g.run.is_none() && g.effect.direct);
            assert_eq!(g.credits[1], credits - 1);
            assert_eq!(crate::identity::corp(&g), "");
            for shuffle in [false, true] {
                let mut branch = g.clone();
                answer(&mut branch, |a| a.answer == Some(shuffle));
                assert_eq!(crate::identity::corp(&branch), crate::identity::EARTH);
                let event = id("direct_access").unwrap();
                assert_eq!(branch.deal.runner.deck.contains(&event), shuffle);
                assert_eq!(branch.discard[1].contains(&event), !shuffle);
            }
        }
    }

    #[test]
    fn reduced_service_charges_the_selected_server_and_loses_power_only_on_central_success() {
        let mut g = remote(&["reduced_service"]);
        assert_eq!(options(&g).len(), 5);
        answer(&mut g, |a| a.contribution == Some(3));
        assert_eq!(g.credits[0], 9);
        assert_eq!(crate::identity::run_cost(&g, "remote1"), 6);
        assert_eq!(crate::identity::run_cost(&g, "hq"), 0);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        let mut remote = g.clone();
        remote.run.insert(Default::default()).server = "remote1";
        crate::run::breach(&mut remote).unwrap();
        assert_eq!(crate::identity::run_cost(&remote, "remote1"), 6);
        g.run.insert(Default::default()).server = "archives";
        crate::run::breach(&mut g).unwrap();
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
            assert_eq!((g.phase, g.side), (Phase::Trigger, Side::Corp));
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
                assert!(!crate::reactions::resolving(&branch, "success"));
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
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run.insert(Default::default()).server = "hq";
        crate::run::breach(&mut g).unwrap();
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
            g.turn_start_reactions().unwrap();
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
    fn tributary_can_enable_previously_inert_front_company_in_the_same_window() {
        let mut g = remote(&["front_company"]);
        let mut ice = g.servers.sites[3].root[0].clone();
        ice.id = id("tributary").unwrap();
        ice.instance = 2;
        g.servers.sites[3].ice.push(ice);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
        answer(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, id("tributary").ok());
        assert_eq!(order[1].id, id("front_company").ok());
        for (index, first) in order.into_iter().enumerate() {
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            answer(&mut branch, |a| a.answer == Some(true));
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert_eq!(branch.servers.sites[2].ice.len(), 1);
            assert_eq!(
                branch.deal.runner.hand.len(),
                if index == 0 { 1 } else { 3 }
            );
            assert!(!crate::reactions::resolving(&branch, "runStart"));
        }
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
        g.turn_start_reactions().unwrap();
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
            g.turn_start_reactions().unwrap();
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
        g.turn_start_reactions().unwrap();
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
    fn hearts_can_move_the_last_advancement_from_a_runner_installation() {
        let mut g = remote(&["hearts_and_minds", "offworld_office", "urtica_cipher"]);
        for _ in 0..2 {
            g.phase = Phase::Action;
            answer(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        }
        for name in ["simulchip", "carnivore"] {
            crate::rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        g.servers.sites[4].root[0].advancement = 1;
        g.rig.pieces[1].advancement = 1;
        g.phase = Phase::Start;
        g.turn_start_reactions().unwrap();
        let donors = options(&g);
        assert_eq!(donors.len(), 3);
        assert_eq!(donors[0].id, id("offworld_office").ok());
        assert_eq!(donors[1].rig, Some(1));
        assert_eq!(donors[2].mode, Some("decline"));
        g.apply(donors[1]).unwrap();
        assert_eq!(g.rig.pieces[1].advancement, 1);
        let targets = options(&g);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].id, id("offworld_office").ok());
        assert_eq!(targets[1].id, id("urtica_cipher").ok());
        g.apply(targets[0]).unwrap();
        assert_eq!(g.servers.sites[4].root[0].advancement, 2);
        let rig = g.rig.projection();
        assert!(rig[0].get("counters").is_none());
        assert_eq!(rig[1]["counters"]["advancement"], 0);
        // The bonus placement is optional and independent of the transfer.
        answer(&mut g, |a| a.mode == Some("decline"));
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
        winning.points[0] = i16::from(g.goal(Side::Corp)) - 1;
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
            assert!(!crate::reactions::resolving(&trial, "rez"));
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
            assert!(!crate::reactions::resolving(&trial, "rez"));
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
        // The installed ice has also gone to Archives during replacement.
        assert!(matches!(
            replace.servers.prompt.unwrap().focus_source(&replace),
            Some(crate::tensor::focus::Source::Archive(0))
        ));
        answer(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.credits[0], 5);
        assert_eq!(g.servers.sites[0].ice.len(), 2);
        answer(&mut g, |a| a.id == id("hedge_fund").ok());
        assert_eq!(
            (g.phase, g.clicks[0], g.credits[0]),
            (Phase::Response, 0, 9)
        );
        assert!(g.deal.corp.hand.is_empty() && g.servers.prompt.is_none());
        assert!(g.reactions.paid_source().is_none());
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
        g.turn_start_reactions().unwrap();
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
        g.turn_start_reactions().unwrap();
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
        g.turn_start_reactions().unwrap();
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
        g.turn_start_reactions().unwrap();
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
        g.turn_start_reactions().unwrap();
        let credits = g.credits[0];
        answer(&mut g, |a| a.mode == Some("return"));
        assert_eq!(g.deal.corp.hand.last().copied(), id("wall_to_wall").ok());
        assert_eq!(
            g.servers.prompt.unwrap().focus(&g),
            json!({"id":"wall_to_wall"})
        );
        // The same effect can draw a second copy after moving itself.
        // Neither a duplicate nor a later hand removal can steal its address.
        let mut moved = g.clone();
        let wall = id("wall_to_wall").unwrap();
        moved.deal.corp.deck[0] = wall;
        answer(&mut moved, |a| a.mode == Some("draw"));
        let owner = |g: &Game| match g.servers.prompt.unwrap().focus_source(g) {
            Some(crate::tensor::focus::Source::Hq(i)) => Some(i),
            _ => None,
        };
        assert_eq!(moved.deal.corp.hand[1..], [wall, wall]);
        assert_eq!(owner(&moved), Some(1));
        moved.deal.corp.hand.remove(0);
        moved.reactions.hq_removed(0);
        assert_eq!(owner(&moved), Some(0));
        moved.deal.corp.hand.remove(0);
        moved.reactions.hq_removed(0);
        assert_eq!(owner(&moved), None);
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
        single.turn_start_reactions().unwrap();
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
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "breach"
        );
        assert_eq!(
            g.run.as_ref().unwrap().visible_access(&g),
            id("public_access_plaza").ok()
        );
        assert!(crate::reactions::ordering(&g));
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
        let mut g = test_game(
            Side::Corp,
            &["the_red_room", "superconducting_hub", "superconducting_hub"],
            3,
            12,
        );
        let install = options(&g)
            .into_iter()
            .find(|a| a.server == Some("hq"))
            .unwrap();
        g.apply(install).unwrap();
        pick(&mut g, "rez");
        for i in 0..2 {
            g.phase = Phase::Action;
            answer(&mut g, |a| a.server == Some("new"));
            g.servers.sites[3].root[0].advancement = 3;
            pick(&mut g, "score");
            if i == 0 {
                answer(&mut g, |a| a.site == Some(("hq", false, 0)));
            }
            answer(&mut g, |a| a.answer == Some(false));
            assert_eq!(g.servers.sites[0].root[0].power, 1);
            assert_eq!(g.scored[0].len(), i + 1);
        }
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
        g.turn_start_reactions().unwrap();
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
        g.turn_start_reactions().unwrap();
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
        assert!(matches!(
            g.servers.prompt.unwrap().focus_source(&g),
            Some(crate::tensor::focus::Source::Hq(i)) if i + 1 == g.deal.corp.hand.len()
        ));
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
        g.turn_end_reactions().unwrap();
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
        assert_eq!(
            g.servers.prompt.unwrap().focus_source(&g),
            Some(crate::tensor::focus::Source::Site(("remote1", false, 0)))
        );
        let mut decline = g.clone();
        answer(&mut decline, |a| a.answer == Some(false));
        assert_eq!(decline.credits[1], 2);
        assert!(decline.run.is_none());
        let mut hosted = g.clone();
        hosted.credits[1] = 0;
        crate::rig::place(&mut hosted, id("penumbral_toolkit").unwrap(), 2, None).unwrap();
        crate::rig::place(&mut hosted, id("the_twinning").unwrap(), 0, None).unwrap();
        answer(&mut hosted, |a| a.answer == Some(true));
        assert_eq!(
            crate::run::run_phase(&hosted, hosted.run.as_ref().unwrap()),
            "approach-server"
        );
        answer(&mut hosted, |a| {
            a.rig == Some(0) && a.purpose == Some("order")
        });
        assert_eq!(hosted.phase, Phase::Access);
        assert_eq!(hosted.rig.pieces[0].power, Some(1));
        assert_eq!(hosted.discard[1], [id("penumbral_toolkit").unwrap()]);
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
            assert!(!crate::reactions::resolving(&g, "rez"));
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
    fn mercia_moves_after_teia_only_if_the_same_upgrade_survives() {
        let mut g = remote(&["mercia_b4ll4rd", "palisade", "regolith_mining_license"]);
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.phase = Phase::Action;
        g.clicks[0] = 0;
        pick(&mut g, "end-turn");
        answer(&mut g, |a| a.hand == Some(0));
        answer(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.phase, Phase::Teia);
        answer(&mut g, |a| a.hand == Some(0));
        for trash in [true, false] {
            let mut b = g.clone();
            answer(&mut b, |a| {
                if trash {
                    a.site.is_some()
                } else {
                    a.mode == Some("decline")
                }
            });
            assert_eq!(
                b.servers.sites[3].root[0].id,
                id("regolith_mining_license").unwrap()
            );
            assert_eq!(b.servers.sites[4].root.is_empty(), trash);
            if !trash {
                assert_eq!(b.servers.sites[4].root[0].id, id("mercia_b4ll4rd").unwrap());
            }
        }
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
    fn tranquility_orders_with_an_inert_hq_install_and_stays_cancelled_if_replaced() {
        let mut g = remote(&["tranquility_home_grid", "stoke_the_embers"]);
        g.serial += 2;
        g.phase = Phase::Action;
        answer(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        let mut removed = g.clone();
        answer(&mut removed, |a| a.site == Some(("remote1", false, 0)));
        assert_eq!(removed.phase, Phase::Response);
        assert_eq!(removed.credits, g.credits);
        answer(&mut g, |a| a.mode == Some("decline"));
        let menu = options(&g);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].id, id("stoke_the_embers").ok());
        assert_eq!(menu[0].site, Some(("remote1", false, 1)));
        assert_eq!(menu[1].id, id("tranquility_home_grid").ok());
        for first in menu {
            let mut b = g.clone();
            b.apply(first).unwrap();
            answer(&mut b, |a| a.first_option == Some(true));
            assert_eq!(b.phase, Phase::Response);
            assert_eq!(b.credits[0], g.credits[0] + 2);
            let agenda = &b.servers.sites[3].root[1];
            assert!(!agenda.faceup() && !agenda.seen);
            assert_eq!(agenda.advancement, 0);
        }
    }

    #[test]
    fn teia_matches_with_empty_hq_and_can_install_the_grids_draw_only_if_it_fired_first() {
        let mut g = remote(&["tranquility_home_grid", "spin_doctor"]);
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.serial += 2;
        g.phase = Phase::Action;
        let office = id("offworld_office").unwrap();
        g.deal.corp.deck[0] = office;
        answer(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        answer(&mut g, |a| a.mode == Some("decline"));
        assert!(g.deal.corp.hand.is_empty());
        let order = options(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!(order[1].id, id("tranquility_home_grid").ok());

        let mut teia_first = g.clone();
        teia_first.apply(order[0]).unwrap();
        answer(&mut teia_first, |a| a.first_option == Some(false));
        assert_eq!(teia_first.deal.corp.hand, [office]);
        assert_eq!(teia_first.phase, Phase::Response);
        assert!(!crate::reactions::current(&teia_first, "install"));

        g.apply(order[1]).unwrap();
        answer(&mut g, |a| a.first_option == Some(false));
        assert_eq!(g.phase, Phase::Teia);
        answer(&mut g, |a| {
            a.id == Some(office) && a.fixed_server == Some("new")
        });
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.servers.sites[4].root[0].id, office);
        assert!(g.servers.teia_no_score(("remote2", false, 0), g.serial));
        assert!(!crate::reactions::current(&g, "install"));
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
                assert!(b.identity.bangun.is_none() && !crate::reactions::current(&b, "install"));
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
    fn turn_start_ice_focus_shows_only_its_own_hosts_and_live_strength() {
        let mut g = test_game(Side::Corp, &["descent", "rime"], 3, 12);
        for i in 0..2 {
            g.phase = Phase::Action;
            answer(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
            if i == 1 {
                answer(&mut g, |a| a.mode == Some("decline"));
            }
            g.servers.sites[0].ice[i].rezzed = true;
        }
        let entangler = id("physarum_entangler").unwrap();
        crate::rig::place(&mut g, entangler, 0, Some(("hq", true, 0))).unwrap();
        crate::rig::place(&mut g, id("botulus").unwrap(), 0, Some(("hq", true, 1))).unwrap();
        g.phase = Phase::Start;
        pick(&mut g, "continue");
        pick(&mut g, "continue");
        let focus = g.servers.prompt.unwrap().focus(&g);
        assert_eq!(focus["id"], "descent");
        assert_eq!(focus["strength"], 2); // Rime on the same server.
        assert_eq!(focus["hosted"], json!([{"id":"physarum_entangler"}]));

        answer(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.discard[1], [entangler]);
        assert_eq!(g.rig.pieces[0].host, Some(("hq", true, 0)));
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
    fn melies_campus_reset_orders_with_lycian_at_the_end_of_the_runner_turn() {
        let mut g = test_game(Side::Corp, &["lycian_multi_munition"], 3, 8);
        pick(&mut g, "play");
        let mut ice = g.servers.sites[0].ice[0].clone();
        ice.rezzed = true;
        g.servers.sites[0].ice[0] = ice.clone();
        ice.instance += 1;
        g.servers.sites[1].ice.push(ice);
        g.identities[0] = id(crate::identity::MELIES).unwrap();
        g.identity.campus = Some("hq");
        g.identity.flipped = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::End;
        g.turn_end_reactions().unwrap();
        let order = options(&g);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(order.len(), 3);
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert!(order.iter().all(|a| a.trigger == Some("turnEnd")));
        g.apply(order[1]).unwrap();
        assert_eq!(g.identity.campus, Some("hq"));
        assert!(!g.servers.sites[0].ice[0].rezzed);
        assert!(g.servers.sites[1].ice[0].rezzed);
        g.apply(order[0]).unwrap();
        assert!(g.identity.campus.is_none() && !g.identity.flipped);
        assert!(!g.servers.sites[1].ice[0].rezzed);
        assert_eq!((g.active, g.phase), (Side::Corp, Phase::Start));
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
    fn terminal_refund_lasts_through_both_end_window_passes() {
        let mut g = remote(&["wage_workers", "hedge_fund", "hedge_fund", "big_deal"]);
        g.clicks[0] = 3;
        g.credits[0] = 20;
        for _ in 0..3 {
            pick(&mut g, "continue");
            pick(&mut g, "continue");
            answer(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        }
        answer(&mut g, |a| a.purpose == Some("advance"));
        for side in [Side::Corp, Side::Runner] {
            assert_eq!((g.phase, g.side, g.clicks[0]), (Phase::End, side, 1));
            pick(&mut g, "continue");
        }
        assert_eq!(
            (g.phase, g.side, g.clicks[0]),
            (Phase::Start, Side::Runner, 0)
        );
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
        g.turn_start_reactions().unwrap();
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
    fn anoetic_preserves_hq_receipt_order_before_it_ends_the_run() {
        let mut g = remote(&["anoetic_void", "byte", "vaporframe_fabricator"]);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.run = Some(crate::run::Run::default());
        g.run.as_mut().unwrap().server = "remote1";
        crate::run::breach(&mut g).unwrap();
        answer(&mut g, |a| a.answer == Some(true));
        answer(&mut g, |a| a.hand == Some(1));
        answer(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.archives_public, [false, false]);
        assert_eq!(
            g.discard[0],
            [id("vaporframe_fabricator").unwrap(), id("byte").unwrap()]
        );
        let menu = options(&g);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].archives, Some(0));
        assert_eq!(menu[1].id, Some(g.identities[0]));
        assert!(g.run.is_some());
        assert_eq!(g.servers.clone_power, 0);
        for a in menu {
            assert_eq!(a.trigger, Some("trash"));
            let mut copy = g.clone();
            copy.apply(a).unwrap();
            assert_eq!(copy.servers.clone_power, 1);
            assert!(copy.run.is_none());
            assert_eq!((copy.side, copy.phase), (Side::Runner, Phase::Response));
        }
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

    fn mirror_credit_and_draw(g: &mut Game) {
        g.identities[0] = id("mirrormorph_endless_iteration").unwrap();
        for kind in ["credit", "draw"] {
            pick(g, kind);
            pick(g, "continue");
            pick(g, "continue");
        }
    }

    #[test]
    fn mirrormorph_immediate_action_filters_used_classes_with_credit_fallback() {
        let mut g = test_game(Side::Corp, &[], 5, 0);
        mirror_credit_and_draw(&mut g);
        pick(&mut g, "purge");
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

    #[test]
    fn mirrormorph_current_decline_is_distinct_from_unavailable_action() {
        let mut g = test_game(Side::Corp, &["hedge_fund"], 3, 5);
        g.menu_pool = Some(crate::menu_pool::Pool::Open);
        // The only remaining card is another operation. The Corp can
        // still request a different action and collect the fallback.
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 2];
        mirror_credit_and_draw(&mut g);
        pick(&mut g, "play");
        let menu = options(&g);
        assert_eq!(
            menu.iter().map(|a| a.mode.unwrap()).collect::<Vec<_>>(),
            ["gain", "action", "decline"]
        );
        assert!(
            menu.iter()
                .all(|a| a.kind == "choice" && a.purpose == Some("mode"))
        );
        let mut available = g.clone();
        let agenda = id("offworld_office").unwrap();
        available.deal.corp.hand.push(agenda);
        available.apply(menu[1]).unwrap();
        assert_eq!((available.phase, available.clicks[0]), (Phase::Action, 1));
        let fourth = options(&available);
        assert_eq!(fourth.len(), 1);
        assert_eq!((fourth[0].kind, fourth[0].hand), ("play", Some(1)));
        for (answer, credits) in menu.into_iter().zip([11, 11, 10]) {
            let mut branch = g.clone();
            branch.apply(answer).unwrap();
            assert_eq!((branch.credits[0], branch.clicks[0]), (credits, 0));
            assert_eq!(branch.phase, Phase::Response);
            pick(&mut branch, "continue");
            pick(&mut branch, "continue");
            assert_eq!(options(&branch)[0].kind, "end-turn");
        }
    }

    #[test]
    fn mirrormorph_current_terminal_offers_income_or_decline_then_ends_actions() {
        let mut g = test_game(Side::Corp, &["oppo_research"], 4, 2);
        g.menu_pool = Some(crate::menu_pool::Pool::Open);
        g.rig.stole = true;
        mirror_credit_and_draw(&mut g);
        pick(&mut g, "play");
        assert_eq!((g.phase, g.tags, g.clicks[0]), (Phase::Identity, 2, 0));
        let menu = options(&g);
        assert_eq!(
            menu.iter().map(|a| a.mode.unwrap()).collect::<Vec<_>>(),
            ["gain", "decline"]
        );
        let mut invalid = menu[0];
        invalid.mode = Some("action");
        assert!(g.clone().apply(invalid).is_err());
        for (answer, credits) in menu.into_iter().zip([2, 1]) {
            let mut branch = g.clone();
            branch.apply(answer).unwrap();
            assert_eq!((branch.credits[0], branch.clicks[0]), (credits, 0));
            assert_eq!(branch.phase, Phase::End);
            assert!(!branch.delayed.terminal);
        }
    }
}
