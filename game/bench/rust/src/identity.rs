//! Identity effects use the same suspend/resume convention as printed plays.
//! A declined optional ability does not consume its once-per-turn limit.
use crate::catalog::{Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
pub(crate) mod editorial;
pub(crate) mod hq_trash;
pub(crate) mod mirror;
pub(crate) mod ob;
pub(crate) mod synapse;
pub(crate) mod tao;
pub(crate) mod top;
pub(crate) const BANGUN: &str = "bangun_when_disaster_strikes";

const PRAVDIVOST: &str = "pravdivost_consulting_political_solutions";
const PRECISION: &str = "haas_bioroid_precision_design";
const RESTORING: &str = "jinteki_restoring_humanity";
const EARTH: &str = "earth_station_sea_headquarters";
const HYOUBU: &str = "hyoubu_institute_absolute_clarity";
const VIC: &str = "virtual_intelligence_p_i_you_can_call_me_vic";
const ZAHYA: &str = "zahya_sadeghi_versatile_smuggler";
pub(crate) const DEWI: &str = "dewi_subrotoputri_pedagogical_dhalang";
const RENE: &str = "rene_loup_arcemont_party_animal";
const MERCURY: &str = "mercury_chrome_libertador";
const MUSLIHAT: &str = "muslihat_multifarious_marketeer";
const LAT: &str = "lat_ethical_freelancer";
const SABLE: &str = "nyusha_sable_sintashta_symphonic_prodigy";
const NEBULA: &str = "nebula_talent_management_making_stars";
const NUVEM: &str = "nuvem_sa_law_of_the_land";
const REALITY: &str = "nbn_reality_plus";
const HOSHIKO: &str = "hoshiko_shiro_untold_protagonist";
pub(crate) const MELIES: &str = "melies_u_only_the_brightest";
pub(crate) const UNTAIAN: &str = "pt_untaian_lifes_building_blocks";
const SYNAPSE: &str = "synapse_global_faster_than_thought";

#[derive(Debug, Clone, Copy)]
enum ScoreOrder {
    Choose { resume: Phase, effect: bool },
    RecoverFirst { effect: bool },
    Recovered,
}

#[derive(Debug, Clone)]
pub(crate) enum BreachTag {
    Vera(Box<crate::servers::roots::Prompt>),
    Plaza {
        card: CardId,
        draw: bool,
        power: bool,
    },
}

#[derive(Debug, Clone, Default)]
pub struct Abilities {
    pub(crate) breach_tag: Option<BreachTag>,
    pub(crate) synapse: Option<synapse::Offer>,
    pub(crate) campus: Option<&'static str>,
    campus_recover: bool,
    editorial: Option<editorial::Pending>,
    pub(crate) agendas: crate::corp::agendas::State,
    score_order: Option<ScoreOrder>,
    // None identifies Loup, Some(i) is an installed trigger source.
    access_order: Vec<Option<usize>>,
    hq_order: Vec<Option<usize>>,
    before_access_trash: bool,
    pub(crate) ob: Option<ob::Offer>,
    // Install-and-rez can be nested inside an Excavator trigger outside a run.
    pub(crate) ob_rez: Option<ob::Offer>,
    swap: Option<tao::Swap>,
    pub(crate) bangun: Option<crate::servers::Site>,
    pub(crate) after_bangun: Option<crate::servers::Site>,
    pub(crate) top: Option<top::Stage>,
    pub(crate) power: u8,
    pub(crate) after_steal: bool,
    pub(crate) last_reveal: Option<(bool, crate::deal::CardId)>,
    daily_quest: Option<crate::servers::Site>,
    pub(crate) score_tag: Option<(Phase, Option<crate::deal::CardId>)>,
    pub(crate) witch_tags: bool,
    pub(crate) restoring_checked: bool,
    pub(crate) mirror: mirror::Tracker,
    pub(crate) accessed: bool,
    pub(crate) access_reality: bool,
    pub(crate) digital: bool,
    dewi_back: bool,
    dewi_pending: bool,
    runner_used: Option<u32>,
    pub(crate) corp_used: Option<u32>,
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

// Direct Access suspends printed text, retaining both registered identities
// and their counters in the observation.
pub(crate) fn text(g: &Game, side: Side) -> &str {
    if g.resolving.is_some_and(|id| card(id).id == "direct_access") {
        ""
    } else {
        &card(g.identities[side as usize]).id
    }
}
// A first occurrence can pass while an identity is blank (CR 9.6.5b).
// An optional, once-per-turn use such as Ob stays available instead.
pub(crate) fn first_corp(g: &mut Game, printed: &str) -> bool {
    if card(g.identities[0]).id != printed || g.identity.corp_used == Some(g.serial) {
        return false;
    }
    g.identity.corp_used = Some(g.serial);
    corp(g) == printed
}

pub(crate) fn first_tag(g: &mut Game) -> bool {
    first_corp(g, REALITY)
}

pub(crate) fn corp(g: &Game) -> &str {
    text(g, Side::Corp)
}
fn runner(g: &Game) -> &str {
    text(g, Side::Runner)
}

pub fn turn_end(g: &mut Game) {
    if g.active == Side::Runner && corp(g) == MELIES {
        g.identity.campus = None;
        g.identity.flipped = false;
    }
    g.identity.mirror = Default::default();
    g.identity.mark = None;
    if g.active == Side::Runner && runner(g) == HOSHIKO {
        if !g.identity.digital && g.identity.accessed {
            g.credits[1] += 2;
        }
        g.identity.digital = g.identity.accessed;
    }
    g.identity.accessed = false;
    if !std::mem::take(&mut g.identity.restoring_checked)
        && g.active.is_corp()
        && corp(g) == RESTORING
        && g.archives_public.contains(&false)
    {
        g.credits[0] += 1;
    }
}

pub(crate) fn lat_draw(g: &Game) -> bool {
    g.active == Side::Runner
        && runner(g) == LAT
        && g.deal.runner.hand.len() == g.deal.corp.hand.len()
}

pub(crate) fn has_turn_start(g: &Game) -> bool {
    g.identity.digital || matches!(runner(g), MUSLIHAT | SABLE)
}

pub(crate) fn identify_mark(g: &mut Game) {
    if g.identity.mark.is_none() {
        if let Some(samples) = &mut g.samples {
            samples.push(3);
        }
        let i = g.deal.chance.random(3);
        g.identity.mark = Some(g.servers.iter().nth(i).unwrap().id);
    }
}

pub fn runner_start(g: &mut Game) -> Result<(), &'static str> {
    if g.identity.digital {
        // A Class Act interruption must resume both draw and credit loss.
        g.deal.draw(false, 1)?;
        g.credits[1] = (g.credits[1] - 1).max(0);
        return Ok(());
    }
    if runner(g) == SABLE {
        identify_mark(g);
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
    if let Some(off) = g.identity.synapse
        && let Some(i) = off.slot
    {
        return g.deal.corp.hand[i];
    }
    if g.side.is_corp() && corp(g) == MELIES && !g.identity.campus_recover {
        return g.deal.corp.deck[0];
    }
    if let Some(id) = g.identity.ob.and_then(|p| p.held) {
        return id;
    }
    match card(g.identities[g.side as usize]).id.as_str() {
        MUSLIHAT => g.deal.runner.deck[0],
        NUVEM => g.deal.corp.deck[0],
        _ => g.identities[g.side as usize],
    }
}

pub(crate) fn mercury_bonus(g: &mut Game) -> Result<(), &'static str> {
    g.identity.runner_used = Some(g.serial);
    g.run.as_mut().ok_or("Missing Mercury run")?.central += 1;
    Ok(())
}

pub fn before_breach(g: &mut Game) -> bool {
    if runner(g) == MERCURY
        && g.identity.runner_used != Some(g.serial)
        && g.run
            .as_ref()
            .is_some_and(|r| !r.standalone && matches!(r.access_server(), "rd" | "hq") && !r.broke)
    {
        g.phase = Phase::Identity;
        return true;
    }
    false
}

pub(crate) fn dewi_success(g: &mut Game) {
    // The identity participates in the order menu even if there is no
    // target. Check memory only when its trigger reaches resolution.
    let memory = g.rig.memory();
    let limit = g.rig.max_memory();
    let eligible = if g.identity.dewi_back {
        memory < limit
    } else {
        memory == limit
    };
    if eligible {
        g.phase = Phase::Identity;
        g.side = Side::Runner;
        g.identity.dewi_pending = true;
    }
}

pub fn run_phase(g: &Game) -> &'static str {
    if g.effect.sync_tag {
        return "initiation";
    }
    if g.effect.rotary {
        return "breach";
    }
    if g.effect.success_tag.is_some() {
        return "success";
    }
    if g.identity.dewi_pending {
        return "success";
    }
    if let Some(pending) = g.identity.editorial {
        return pending.run_phase();
    }
    if g.run.as_ref().is_some_and(|r| r.ending_tags) {
        return "run-end";
    }
    if let Some(o) = g.identity.ob {
        return o.resume.name();
    }
    if g.side == Side::Corp && (ordering_quest(g) || matches!(corp(g), PRAVDIVOST | MELIES)) {
        return "success";
    }
    if crate::encounter::resolving_pass(g) {
        return "movement";
    }
    if g.identity.access_reality || g.run.as_ref().is_some_and(|r| r.stolen_focus.is_some()) {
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

/// The Corp trashing its own R&D card can pay Nuvem before the current
/// operation finishes. Its later optional trash shares the same turn limit.
pub(crate) fn corp_trash_rd(g: &mut Game, slot: usize) {
    let id = g.deal.corp.deck.remove(slot);
    g.archive(id, false);
    if g.active.is_corp() && corp(g) == NUVEM && g.identity.corp_used != Some(g.serial) {
        g.identity.corp_used = Some(g.serial);
        g.credits[0] += 2;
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
    if g.active == Side::Runner && corp(g) == MELIES && !g.identity.flipped {
        g.credits[0] += 1;
    }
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
    if crate::rig::tags::eligible(g) {
        return Err("Unsupported simultaneous Sebastiao connection installation");
    }
    Ok(())
}

pub fn take_tag(g: &mut Game) -> Result<bool, &'static str> {
    take_tags(g, 1)
}

/// Becoming tagged is checked before the whole packet. A reaction sees
/// every tag from the packet, and fires at most once for that packet.
pub(crate) fn take_tags(g: &mut Game, count: u8) -> Result<bool, &'static str> {
    let install = crate::rig::tags::eligible(g);
    let reality = first_tag(g);
    let was_tagged = g.tags > 0;
    g.tags = g.tags.checked_add(count).ok_or("Too many tags")?;
    crate::rig::tags::refresh_capacitor(g, was_tagged);
    if install && crate::rig::tags::interrupt(g, reality)? {
        return Ok(true);
    }
    if reality {
        ask_reality(g);
    }
    Ok(reality)
}

/// The two tags arrive together, after the last access. All earlier
/// Runner triggers have drained before this Corp run-end ability.
pub(crate) fn amaze_tags(g: &mut Game) -> bool {
    end_tags(g, 2)
}

pub(crate) fn end_tags(g: &mut Game, count: u8) -> bool {
    let reality = first_tag(g);
    let install = crate::rig::tags::eligible(g);
    g.run.as_mut().unwrap().ending_tags = true;
    let was_tagged = g.tags > 0;
    g.tags += count;
    crate::rig::tags::refresh_capacitor(g, was_tagged);
    if install {
        crate::rig::tags::end_install(g, reality);
        return true;
    }
    if reality {
        ask_reality(g);
    }
    reality
}

pub(crate) fn ask_reality(g: &mut Game) {
    g.identity.corp_used = Some(g.serial);
    g.side = Side::Corp;
    g.phase = Phase::Identity;
}

pub(crate) fn after_tag(g: &mut Game) -> Result<(), &'static str> {
    if std::mem::take(&mut g.effect.sync_tag) {
        g.phase = Phase::Initiation;
        g.side = Side::Runner;
        return Ok(());
    }
    if std::mem::take(&mut g.rig.borrowed_tag) {
        g.side = Side::Runner;
        return crate::rig::after_borrowed(g);
    }
    if std::mem::take(&mut g.identity.witch_tags) {
        g.side = Side::Corp;
        g.after_action_end();
        return Ok(());
    }
    if let Some((phase, psi)) = g.identity.score_tag.take() {
        g.side = Side::Corp;
        g.phase = phase;
        if let Some(id) = psi {
            crate::corp::psi(g, id);
            return Ok(());
        }
        return after_score(g);
    }
    if std::mem::take(&mut g.effect.rotary) {
        return crate::effects::breach::after_rotary(g);
    }
    if let Some(tag) = g.effect.success_tag.take() {
        return crate::effects::after_success_tag(g, tag);
    }
    if let Some(resume) = g.servers.drago.take() {
        g.side = Side::Corp;
        g.phase = resume;
        return Ok(());
    }
    if g.rig.eru_cost {
        return crate::rig::replacement::launch(g);
    }
    if crate::rig::companions::ending_turn(g) {
        return crate::rig::companions::resume(g);
    }
    if std::mem::take(&mut g.identity.access_reality) {
        let source = g
            .run
            .as_ref()
            .and_then(|r| r.focused(g))
            .ok_or("Missing tag source")?;
        g.phase = Phase::Access;
        g.side = Side::Runner;
        if card(source).id == "byte" {
            crate::encounter::take(g, 3, false, Side::Corp, crate::encounter::Resume::Ambush)?;
        }
        return Ok(());
    }
    if g.run.as_ref().is_some_and(|r| r.ending_tags) {
        if g.rig.ending_run {
            // Hannah can be ordered before another Runner run-end effect.
            g.side = Side::Runner;
            g.run.as_mut().unwrap().ending_tags = false;
            crate::run::finish(g);
        } else {
            crate::run::complete_end(g);
        }
        return Ok(());
    }
    g.side = Side::Corp;
    if g.servers
        .agenda_id()
        .is_some_and(|id| card(id).id == "send_a_message")
    {
        return crate::corp::finish_agenda(g);
    }
    if let Some(pending) = g.identity.breach_tag.take() {
        g.side = Side::Runner;
        g.phase = Phase::Access;
        return match pending {
            BreachTag::Vera(prompt) => prompt.after_vera_tag(g),
            BreachTag::Plaza { card, draw, power } => {
                g.identity.power += u8::from(power);
                crate::run::finish_trash_effects(g, card, draw)
            }
        };
    }
    if g.run.as_ref().is_some_and(|r| r.stolen_focus.is_some()) {
        g.side = Side::Runner;
        return crate::run::next(g);
    }
    if let Some(site) = g.servers.nihilo.take() {
        return crate::servers::roots::turn::after_tag(g, site);
    }
    if g.servers.rez_offer.take().is_some() {
        g.phase = Phase::ApproachIce;
        return Ok(());
    }
    if g.run.as_ref().is_some_and(|r| r.encounter.is_some()) {
        return crate::encounter::after_tag(g);
    }
    crate::effects::after_operation_tag(g);
    Ok(())
}

pub(crate) fn order_score(g: &mut Game, effect: bool) -> bool {
    if corp(g) != PRECISION {
        return false;
    }
    g.identity.score_order = Some(ScoreOrder::Choose {
        resume: g.phase,
        effect,
    });
    g.phase = Phase::Identity;
    true
}

pub(crate) fn ordering_score(g: &Game) -> bool {
    matches!(g.identity.score_order, Some(ScoreOrder::Choose { .. }))
}

fn score_triggers(g: &Game) -> [Action; 2] {
    let score = Action {
        kind: "choice",
        purpose: Some("order"),
        trigger: Some("score"),
        ..Default::default()
    };
    [
        Action {
            id: g.scored[0].last().copied(),
            corp_score: Some(g.scored[0].len() - 1),
            ..score
        },
        Action {
            id: Some(g.identities[0]),
            ..score
        },
    ]
}

fn after_recovery(g: &mut Game) -> Result<(), &'static str> {
    if let Some(result) = crate::corp::agendas::advance_order(g) {
        return result;
    }
    if let Some(ScoreOrder::RecoverFirst { effect }) = g.identity.score_order {
        g.identity.score_order = Some(ScoreOrder::Recovered);
        let id = *g.scored[0].last().ok_or("Missing scored agenda")?;
        return crate::corp::resolve_scored(g, id, effect);
    }
    crate::rig::companions::after_score(g)
}

pub fn after_score(g: &mut Game) -> Result<(), &'static str> {
    if let Some(result) = crate::corp::agendas::next_score_trigger(g) {
        return result;
    }
    if matches!(g.identity.score_order, Some(ScoreOrder::Recovered)) {
        g.identity.score_order = None;
        return after_recovery(g);
    }
    recover(g)
}

pub(crate) fn recover(g: &mut Game) -> Result<(), &'static str> {
    if corp(g) == PRECISION && !g.discard[0].is_empty() {
        g.identity.resume = Some(g.phase);
        g.phase = Phase::Identity;
        g.side = Side::Corp;
        Ok(())
    } else {
        after_recovery(g)
    }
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

/// Trashing ice mid-encounter is a Runner trash but never an access.
pub(crate) fn runner_trash(g: &mut Game) -> Result<(), &'static str> {
    begin_trash(g, false)
}

pub(crate) fn begin_trash(g: &mut Game, can_pause: bool) -> Result<(), &'static str> {
    let waiting = crate::rig::tags::on_trash(g);
    if !waiting.is_empty() {
        if !can_pause || corp(g) == top::ID || ordering_trash(g) {
            return Err("Unsupported nested Runner trash order");
        }
        g.identity.before_access_trash = true;
        g.identity
            .access_order
            .extend(waiting.into_iter().map(Some));
    }
    if top::power(g) {
        g.identity.power += 1;
    }
    Ok(())
}

fn resolve_trash(g: &mut Game, slot: Option<usize>) -> Result<(), &'static str> {
    if g.identity.before_access_trash {
        crate::rig::tags::resolve_trash(g, slot.unwrap());
    } else if let Some(i) = slot {
        *g.rig.pieces[i].virus.get_or_insert(0) += 1;
    } else {
        g.identity.runner_used = Some(g.serial);
        g.credits[1] += 1;
        g.deal.draw(false, 1)?;
    }
    Ok(())
}

pub(crate) fn ordering_trash(g: &Game) -> bool {
    !g.identity.access_order.is_empty()
}

fn trash_choices(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.identity.access_order.iter().map(|&rig| Action {
        kind: "choice",
        purpose: Some("order"),
        trigger: Some(if g.identity.before_access_trash {
            "trash"
        } else {
            "accessTrash"
        }),
        id: Some(rig.map_or(g.identities[1], |i| g.rig.pieces[i].id)),
        rig,
        ..Default::default()
    })
}

/// The separate accessTrash event fires once all ordinary trash reactions
/// have finished. In particular, the Corp can still be ordering those.
pub(crate) fn access_trash(g: &mut Game) -> Result<(), &'static str> {
    if runner(g) == RENE && g.identity.runner_used != Some(g.serial) {
        g.identity.access_order.push(None);
    }
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if card(p.id).id == "audrey_v2" {
            g.identity.access_order.push(Some(i));
        }
    }
    if g.identity.access_order.len() == 1 {
        let slot = g.identity.access_order.pop().unwrap();
        resolve_trash(g, slot)?;
    }
    Ok(())
}

/// All Corp reveals share Hyoubu's once-per-turn payout, including card
/// effects that reveal multiple copies without spending the identity click.
pub(crate) fn reveal(g: &mut Game) {
    if corp(g) == HYOUBU && g.identity.corp_used != Some(g.serial) {
        g.identity.corp_used = Some(g.serial);
        g.credits[0] += 1;
    }
}

pub fn abilities(g: &Game, out: &mut Vec<Action>) {
    let available = if g.side.is_corp() {
        match corp(g) {
            EARTH => !g.identity.flipped,
            SYNAPSE => g.tags > 0,
            HYOUBU => !g.deal.runner.hand.is_empty() || !g.deal.runner.deck.is_empty(),
            top::ID => g.identity.power > 0,
            _ => false,
        }
    } else {
        g.identity.runner_used != Some(g.serial)
            && match runner(g) {
                VIC => g.credits[1] >= 1,
                "topan_ormas_leader" => crate::rig::offers::can_topan(g),
                _ => false,
            }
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
            crate::rig::vic(g)?;
        }
        "topan_ormas_leader" => {
            g.identity.runner_used = Some(g.serial);
            crate::rig::offers::topan(g);
        }
        EARTH => g.identity.flipped = true,
        SYNAPSE => {
            g.tags = g.tags.checked_sub(1).ok_or("No tag for Synapse")?;
            if !synapse::removed(g, synapse::Resume::Payout)? {
                g.credits[0] += 2;
            }
        }
        HYOUBU => g.phase = Phase::Identity,
        top::ID => top::open(g)?,
        _ => return Err("Unsupported identity ability"),
    }
    g.clicks[seat] -= 1;
    Ok(())
}

pub fn run_cost(g: &Game, server: &str) -> i16 {
    let upgrades = i16::from(crate::servers::roots::run_clicks(g, server))
        + crate::servers::roots::reduced_service(g, server);
    if corp(g) != EARTH {
        return upgrades;
    }
    upgrades
        + if g.identity.flipped {
            if server.starts_with("remote") { 6 } else { 0 }
        } else {
            i16::from(server == "hq")
        }
}

pub(crate) fn flips_on_success(g: &Game, server: &str) -> bool {
    g.identity.flipped
        && ((corp(g) == EARTH && server == "hq")
            || (corp(g) == NEBULA && matches!(server, "hq" | "rd")))
}

pub fn success(g: &mut Game, server: &str) {
    if flips_on_success(g, server) {
        g.identity.flipped = false;
    }
}

pub(crate) fn first_mark_success(g: &mut Game, server: &str) -> bool {
    if runner(g) == SABLE
        && g.identity.mark == Some(server)
        && g.identity.runner_used != Some(g.serial)
    {
        g.identity.runner_used = Some(g.serial);
        return true;
    }
    false
}

pub(crate) fn argus(g: &Game) -> Option<CardId> {
    g.delayed
        .lockdown
        .filter(|&id| card(id).id == "argus_crackdown")
}

pub(crate) fn argus_order(g: &Game) -> Option<Action> {
    let id = argus(g)?;
    let slot = crate::run::other_cards(g, Side::Corp)
        .enumerate()
        .filter_map(|(i, c)| (c == id).then_some(i))
        .last();
    Some(Action {
        kind: "choice",
        purpose: Some("order"),
        trigger: Some("success"),
        id: Some(id),
        corp_other: slot,
        ..Default::default()
    })
}

pub(crate) fn defer_quest(g: &mut Game, server: &str) -> Result<bool, &'static str> {
    let pravdivost = corp(g) == PRAVDIVOST && g.identity.corp_used != Some(g.serial);
    if argus(g).is_some() && pravdivost {
        return Err("Unsupported three-way Daily Quest trigger order");
    }
    if pravdivost || argus(g).is_some() {
        let site = crate::servers::roots::sources(g)
            .find(|(s, p)| s.0 == server && card(p.id).id == "daily_quest")
            .map(|(s, _)| s);
        g.identity.daily_quest = site;
        return Ok(g.identity.daily_quest.is_some());
    }
    Ok(false)
}

pub(crate) fn ordering_quest(g: &Game) -> bool {
    g.identity.daily_quest.is_some()
        && (argus(g).is_some() || g.identity.corp_used != Some(g.serial))
}

pub(crate) fn pay_quest(g: &mut Game) {
    if g.identity.daily_quest.take().is_some() {
        g.credits[1] += 2;
    }
}

// Whether the identity reacts is public. Only when resolving it do we
// compare the attacked central with the private campus choice.
pub(crate) fn campus_trigger(g: &Game, server: &str) -> bool {
    corp(g) == MELIES && !g.identity.flipped && matches!(server, "hq" | "rd" | "archives")
}

pub(crate) fn on_success(g: &mut Game) -> bool {
    if corp(g) == MELIES
        && !g.identity.flipped
        && let Some(server @ ("hq" | "rd" | "archives")) = g.run.as_ref().map(|r| r.server)
    {
        g.identity.flipped = true;
        if server == g.identity.campus.unwrap_or("hq") && !g.deal.corp.deck.is_empty() {
            g.phase = Phase::Identity;
            g.side = Side::Corp;
            return true;
        }
    }
    if ordering_quest(g) {
        g.phase = Phase::Identity;
        g.side = Side::Corp;
        return true;
    }
    if corp(g) != PRAVDIVOST || g.identity.corp_used == Some(g.serial) {
        return false;
    }
    // First successful run consumes the opportunity even without targets.
    g.identity.corp_used = Some(g.serial);
    if !g
        .servers
        .iter()
        .any(|s| s.ice.iter().chain(&s.root).any(crate::servers::advanceable))
    {
        return false;
    }
    g.phase = Phase::Identity;
    g.side = Side::Corp;
    true
}

pub fn choices(g: &Game, out: &mut Vec<Action>) {
    if let Some(off) = g.identity.synapse {
        return off.choices(g, out);
    }
    if ordering_quest(g) {
        let site = g.identity.daily_quest.unwrap();
        let base = Action {
            kind: "choice",
            purpose: Some("order"),
            trigger: Some("success"),
            ..Default::default()
        };
        if argus(g).is_none() {
            out.push(Action {
                id: Some(g.identities[0]),
                ..base
            });
        }
        out.push(Action {
            id: Some(g.servers.get(site).unwrap().id),
            site: Some(site),
            ..base
        });
        out.extend(argus_order(g));
        return;
    }
    if ordering_trash(g) {
        out.extend(trash_choices(g));
        return;
    }
    if let Some(pending) = g.identity.editorial {
        return pending.options(g, out);
    }
    if ordering_score(g) {
        out.extend(score_triggers(g));
        return;
    }
    if let Some(offer) = g.identity.ob {
        return ob::menu(g, offer, out);
    }
    if let Some(swap) = g.identity.swap {
        return tao::menu(g, swap, out);
    }
    if let Some(stage) = g.identity.top {
        return top::choices(g, stage, out);
    }
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    if g.side == Side::Runner
        || corp(g) == NUVEM
        || g.identity.bangun.is_some()
        || (corp(g) == MELIES && !g.identity.campus_recover)
    {
        out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            ..choice
        }));
    } else if corp(g) == HYOUBU {
        if !g.deal.runner.hand.is_empty() {
            out.push(Action {
                first_option: Some(true),
                ..choice
            })
        }
        if !g.deal.runner.deck.is_empty() {
            out.push(Action {
                first_option: Some(false),
                ..choice
            })
        }
    } else if corp(g) == PRAVDIVOST {
        let pick = Action {
            purpose: Some("advance"),
            ..choice
        };
        for s in g.servers.iter() {
            for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                for (i, p) in row
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| crate::servers::advanceable(p))
                {
                    out.push(Action {
                        kind: "select",
                        site: Some((s.id, ice, i)),
                        id: Some(p.id),
                        ..pick
                    });
                }
            }
        }
        out.push(Action {
            mode: Some("decline"),
            ..pick
        });
    } else if matches!(corp(g), REALITY | mirror::ID) {
        let other = if corp(g) == REALITY { "draw" } else { "action" };
        out.extend(["gain", other].map(|mode| Action {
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
        if corp(g) == MELIES {
            return;
        }
        out.push(Action {
            mode: Some("decline"),
            ..pick
        });
    }
}

pub fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(off) = g.identity.synapse {
        return off.resolve(g, a);
    }
    if ordering_quest(g) && argus(g).is_some() {
        if a.trigger != Some("success") || (a.site != g.identity.daily_quest && a.id != argus(g)) {
            return Err("Invalid Argus Crackdown order");
        }
        if a.site.is_some() {
            pay_quest(g);
        }
        g.side = Side::Runner;
        return crate::run::after_manifold(g);
    }
    if g.identity.dewi_pending {
        if a.answer.ok_or("Missing Dewi flip choice")? {
            if g.identity.dewi_back {
                g.deal.draw(false, 1)?;
            } else {
                g.credits[1] += 1;
            }
            g.identity.dewi_back = !g.identity.dewi_back;
        }
        g.identity.dewi_pending = false;
        g.phase = Phase::Trigger;
        return crate::rig::resume_triggers(g);
    }
    if ordering_trash(g) {
        let i = trash_choices(g)
            .position(|opt| opt == a)
            .ok_or("Invalid access trash order")?;
        let slot = g.identity.access_order.remove(i);
        resolve_trash(g, slot)?;
        if g.identity.access_order.len() == 1 {
            let last = g.identity.access_order.pop().unwrap();
            resolve_trash(g, last)?;
            if std::mem::take(&mut g.identity.before_access_trash) {
                let id = g.run.as_ref().unwrap().stolen_focus.unwrap();
                g.phase = Phase::Access;
                return crate::run::after_trash(g, id);
            }
            return crate::run::next(g);
        }
        return Ok(());
    }
    if let Some(pending) = g.identity.editorial {
        return pending.resolve(g, a);
    }
    if let Some(ScoreOrder::Choose { resume, effect }) = g.identity.score_order {
        let [agenda, identity] = score_triggers(g);
        if a != agenda && a != identity {
            return Err("Invalid score trigger");
        }
        g.phase = resume;
        if a == agenda {
            g.identity.score_order = None;
            return crate::corp::resolve_scored(g, agenda.id.unwrap(), effect);
        }
        g.identity.score_order = Some(ScoreOrder::RecoverFirst { effect });
        return after_score(g);
    }
    if let Some(offer) = g.identity.ob {
        return ob::apply(g, offer, a);
    }
    if let Some(swap) = g.identity.swap {
        return tao::apply(g, swap, a);
    }
    if let Some(site) = g.identity.bangun.take() {
        if a.answer.ok_or("Missing face-up choice")? {
            g.servers
                .get_mut(site)
                .ok_or("Missing agenda")?
                .faceup_agenda = true;
        }
        g.phase = Phase::Response;
        if let Some(grid) = g.identity.after_bangun.take() {
            crate::servers::roots::tranquility(g, grid);
            return Ok(());
        }
        if crate::corp::agendas::research::free(g) {
            return crate::corp::agendas::after_install(g);
        }
        return crate::effects::after_corp_install(g);
    }
    if let Some(stage) = g.identity.top.take() {
        return top::resolve(g, stage, a);
    }
    if g.side == Side::Corp && corp(g) == HYOUBU {
        let grip = a.first_option.ok_or("Missing reveal source")?;
        let revealed = if grip {
            let n = g.deal.runner.hand.len();
            if n == 0 {
                return Err("No cards to reveal");
            }
            if let Some(samples) = &mut g.samples {
                samples.push(n);
            }
            g.deal.runner.hand[g.deal.chance.random(n)]
        } else {
            *g.deal.runner.deck.first().ok_or("Empty stack")?
        };
        g.identity.last_reveal = Some((grip, revealed));
        reveal(g);
        g.phase = Phase::Response;
        return Ok(());
    }
    if g.side == Side::Corp && corp(g) == mirror::ID {
        return mirror::choose(g, a);
    }
    if g.side == Side::Corp && corp(g) == PRAVDIVOST {
        if ordering_quest(g) {
            if a.trigger != Some("success")
                || (a.site.is_some() && a.site != g.identity.daily_quest)
            {
                return Err("Invalid Daily Quest order");
            }
            if a.site.is_some() {
                pay_quest(g);
            }
            g.identity.corp_used = Some(g.serial);
            if g.servers
                .iter()
                .any(|s| s.ice.iter().chain(&s.root).any(crate::servers::advanceable))
            {
                return Ok(());
            }
            pay_quest(g);
            g.side = Side::Runner;
            return crate::run::after_success(g);
        }
        if let Some(site) = a.site {
            let p = g
                .servers
                .get_mut(site)
                .ok_or("Missing advancement target")?;
            if !crate::servers::advanceable(p) || Some(p.id) != a.id {
                return Err("Illegal free advancement");
            }
            // Placing a counter is not taking the basic advance action.
            p.advancement = p
                .advancement
                .checked_add(1)
                .ok_or("Too many advancement counters")?;
        } else if a.mode != Some("decline") {
            return Err("Invalid free advancement choice");
        }
        pay_quest(g);
        g.side = Side::Runner;
        return crate::run::after_success(g);
    }
    if g.side == Side::Runner && runner(g) == LAT {
        if a.answer.ok_or("Missing Lat response")? {
            return crate::rig::draw(g, 1, true);
        }
        g.finish_turn();
        return Ok(());
    }
    if g.side == Side::Runner && runner(g) == MERCURY {
        if a.answer.ok_or("Missing Mercury response")? {
            mercury_bonus(g)?;
        }
        return crate::run::begin_access(g);
    } else if g.side == Side::Runner && runner(g) == MUSLIHAT {
        if a.answer.ok_or("Missing Muslihat response")? {
            let q = g.deal.runner.deck.remove(0);
            g.deal.runner.hand.push(q);
        }
        g.phase = Phase::Trigger;
        return crate::rig::resume_triggers(g);
    } else if g.side == Side::Runner {
        if a.answer.ok_or("Missing Zahya response")? {
            g.credits[1] += g.run.as_ref().ok_or("Missing run")?.index as i16;
            g.identity.runner_used = Some(g.serial);
        }
        crate::run::finish(g);
    } else if corp(g) == MELIES {
        if g.identity.campus_recover {
            let i = a.archives.ok_or("Missing campus recovery target")?;
            g.deal.corp.hand.push(g.discard[0].remove(i));
            g.reactions.remove_archive(&mut g.archives_public, i);
            g.identity.campus_recover = false;
        } else if a.answer.ok_or("Missing campus trash choice")? {
            corp_trash_rd(g, 0);
            g.identity.campus_recover = true;
            return Ok(());
        }
        g.side = Side::Runner;
        return crate::run::after_success(g);
    } else if corp(g) == NUVEM {
        if a.answer.ok_or("Missing Nuvem response")? {
            corp_trash_rd(g, 0);
        }
        g.phase = Phase::Response;
    } else if corp(g) == REALITY {
        match a.mode {
            Some("gain") => g.credits[0] += 2,
            Some("draw") => {
                let source = g.run.as_ref().and_then(|r| r.focused(g));
                let hand = g.deal.corp.hand.len();
                if g.deal.draw(true, 2).is_err() {
                    g.phase = Phase::Finished;
                    g.winner = Some(Side::Runner);
                    g.reason = Some("exhaustion");
                    return Ok(());
                }
                if let Some(r) = &mut g.run
                    && !g.effect.aside_access
                    && (g.identity.access_reality || r.stolen_focus.is_some())
                    && r.central_draw(hand..g.deal.corp.hand.len(), g.deal.corp.deck.len())
                {
                    // The trap still finishes, but it cannot be trashed from HQ.
                    g.identity.access_reality = false;
                    g.phase = Phase::Access;
                    g.side = Side::Runner;
                    if source.is_some_and(|id| card(id).id == "byte")
                        && crate::encounter::take(
                            g,
                            3,
                            false,
                            Side::Corp,
                            crate::encounter::Resume::Access,
                        )?
                    {
                        g.run.as_mut().unwrap().stolen_focus = source;
                        return Ok(());
                    }
                    if g.winner.is_none() {
                        crate::run::next(g)?;
                    }
                    return Ok(());
                }
            }
            _ => return Err("Missing Reality Plus reward"),
        }
        if crate::rig::tags::after_reality(g) {
            return Ok(());
        }
        return after_tag(g);
    } else {
        if let Some(i) = a.archives {
            g.deal.corp.hand.push(g.discard[0].remove(i));
            g.reactions.remove_archive(&mut g.archives_public, i);
        }
        g.phase = g
            .identity
            .resume
            .take()
            .ok_or("Missing recovery continuation")?;
        return after_recovery(g);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    #[test]
    fn synapse_can_install_before_a_payout_and_reveals_only_the_chosen_card() {
        let mut g = test_game(Side::Corp, &["hedge_fund", "offworld_office"], 3, 0);
        g.identities[0] = id(SYNAPSE).unwrap();
        g.tags = 2;
        let activate = actions(&g)
            .into_iter()
            .find(|a| a.kind == "ability")
            .unwrap();
        g.apply(activate).unwrap();
        assert_eq!((g.clicks[0], g.tags, g.credits[0]), (2, 1, 0));
        let candidates = actions(&g);
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].hand, Some(1));
        let mut declined = g.clone();
        declined.apply(candidates[1]).unwrap();
        assert_eq!(declined.credits[0], 2);
        assert_eq!(declined.deal.corp.hand.len(), 2);
        g.apply(candidates[0]).unwrap();
        assert_eq!(g.deal.corp.hand.len(), 2);
        assert_eq!(focus(&g), id("offworld_office").unwrap());
        let place = actions(&g)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        g.apply(place).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.corp.hand, [id("hedge_fund").unwrap()]);
        let face = g.servers.sites[3].root[0].projection(true, Some(Side::Runner));
        assert_eq!(face["seenId"], "offworld_office");
        assert!(face["id"].is_null());
        g.phase = Phase::Action;
        g.apply(activate).unwrap();
        assert_eq!((g.tags, g.credits[0], g.phase), (0, 4, Phase::Response));
    }

    #[test]
    fn the_campus_survives_until_a_central_success_and_resets_at_turn_end() {
        let mut g = test_game(Side::Corp, &[], 0, 1);
        g.identities[0] = id(MELIES).unwrap();
        g.phase = Phase::End;
        crate::servers::roots::turn::end(&mut g).unwrap();
        let menu = actions(&g);
        assert_eq!(menu.len(), 3);
        g.apply(menu[1]).unwrap();
        assert_eq!(g.identity.campus, Some("rd"));
        assert_eq!(g.active, Side::Runner);
        action_end(&mut g);
        assert_eq!(g.credits[0], 2);
        turn_end(&mut g);
        assert_eq!(g.identity.campus, None);
    }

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
    fn first_occurrences_pass_while_blanked_but_optional_ob_survives() {
        for print in [top::ID, REALITY, "editorial_division_ad_nihilum"] {
            let mut g = test_game(Side::Runner, &[], 0, 1);
            g.identities[0] = id(print).unwrap();
            g.resolving = Some(id("direct_access").unwrap());
            let occurred = |g: &mut Game| match print {
                REALITY => take_tag(g).unwrap(),
                top::ID => top::power(g),
                _ => editorial::bad_pub(g),
            };
            assert!(!occurred(&mut g));
            g.resolving = None;
            assert!(!occurred(&mut g));
            g.serial += 1;
            assert!(occurred(&mut g));
        }
        let mut g = test_game(Side::Runner, &[], 0, 1);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.resolving = Some(id("direct_access").unwrap());
        assert!(!ob::pause(&mut g, id("tithe").unwrap()));
        g.resolving = None;
        assert!(ob::pause(&mut g, id("tithe").unwrap()));
    }

    #[test]
    fn first_trash_or_steal_grants_one_install_from_rd_preserving_hq_and_pile_order() {
        let mut g = test_game(Side::Corp, &["hedge_fund"], 3, 2);
        g.identities[0] = id(top::ID).unwrap();
        let hq = g.deal.corp.hand.clone();
        g.deal.corp.deck = [
            "nico_campaign",
            "hedge_fund",
            "stoke_the_embers",
            "spin_doctor",
        ]
        .map(|k| id(k).unwrap())
        .to_vec();
        runner_trash(&mut g).unwrap();
        assert!(!top::on_steal(&mut g, id("offworld_office").unwrap()));
        assert_eq!(g.identity.power, 1);
        g.apply(
            actions(&g)
                .into_iter()
                .find(|a| a.kind == "ability")
                .unwrap(),
        )
        .unwrap();
        let menu = actions(&g);
        assert_eq!(menu.len(), 3);
        assert_eq!(g.identity.power, 0);
        let mut declined = g.clone();
        declined.apply(menu[2]).unwrap();
        assert_eq!(declined.deal.corp.deck, g.deal.corp.deck);
        assert_eq!(declined.phase, Phase::Response);
        g.apply(*menu.iter().find(|a| a.deck_position == Some(3)).unwrap())
            .unwrap();
        assert_eq!(g.deal.corp.deck.len(), 4);
        g.apply(actions(&g)[0]).unwrap();
        assert_eq!(g.deal.corp.hand, hq);
        assert_eq!(
            g.deal.corp.deck,
            ["nico_campaign", "hedge_fund", "spin_doctor"].map(|k| id(k).unwrap())
        );
        assert_eq!(g.servers.hq_install_turn, None);
        assert_eq!(g.clicks[0], 2);
        assert_eq!(g.phase, Phase::Identity);
        g.apply(actions(&g)[0]).unwrap();
        g.apply(actions(&g)[0]).unwrap();
        let installed = g.servers.get(("remote1", false, 0)).unwrap();
        assert!(installed.seen);
        assert_eq!(installed.advancement, 1);
        assert_eq!(g.credits[0], 4);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn hyoubu_reveals_without_drawing_and_pays_only_once() {
        let mut g = test_game(Side::Corp, &[], 2, 0);
        g.identities[0] = id(HYOUBU).unwrap();
        let grip = g.deal.runner.hand.clone();
        let stack = g.deal.runner.deck.clone();
        g.samples = Some(Vec::new());
        for choice in [1, 0] {
            g.phase = Phase::Action;
            g.apply(
                actions(&g)
                    .into_iter()
                    .find(|a| a.kind == "ability")
                    .unwrap(),
            )
            .unwrap();
            g.apply(actions(&g)[choice]).unwrap();
            assert_eq!(g.credits[0], 1);
            assert_eq!(g.deal.runner.hand, grip);
            assert_eq!(g.deal.runner.deck, stack);
            let (from_grip, shown) = g.identity.last_reveal.unwrap();
            assert_eq!(from_grip, choice == 0);
            if from_grip {
                assert!(grip.contains(&shown));
            } else {
                assert_eq!(stack[0], shown);
            }
        }
        assert_eq!(g.samples.unwrap(), [grip.len()]);
    }

    #[test]
    fn bangun_resumes_eminent_domain_after_both_agenda_orientations() {
        let mut g = test_game(Side::Corp, &["eminent_domain"], 3, 5);
        g.identities[0] = id(BANGUN).unwrap();
        let agenda = id("above_the_law").unwrap();
        g.deal.corp.deck = vec![agenda];
        let install = actions(&g)
            .into_iter()
            .find(|a| a.kind == "play" && a.server == Some("new"))
            .unwrap();
        g.apply(install).unwrap();
        g.apply(actions(&g)[1]).unwrap();
        g.servers.sites[3].root[0].advancement = 3;
        let score = actions(&g).into_iter().find(|a| a.kind == "score").unwrap();
        g.apply(score).unwrap();
        g.apply(actions(&g)[0]).unwrap();
        let pick = actions(&g)
            .into_iter()
            .find(|a| a.id == Some(agenda))
            .unwrap();
        g.apply(pick).unwrap();
        let dest = actions(&g)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        g.apply(dest).unwrap();
        assert_eq!(g.phase, Phase::Identity);
        let site = g.identity.bangun.unwrap();
        assert!(crate::corp::agendas::research::free(&g));
        let answers = actions(&g);
        assert_eq!(answers.len(), 2);
        for a in answers {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            let installed = branch.servers.get(site).unwrap();
            assert_eq!(installed.id, agenda);
            assert_eq!(installed.faceup_agenda, a.answer.unwrap());
            assert!(installed.seen);
            assert!(branch.identity.bangun.is_none());
            assert!(branch.servers.agenda_id().is_none());
            assert_eq!(branch.phase, Phase::Response);
        }
    }

    #[test]
    fn bangun_exposes_only_accepted_agendas_and_damage_precedes_tag_and_steal() {
        let mut g = test_game(Side::Corp, &["offworld_office"], 1, 0);
        g.identities[0] = id(BANGUN).unwrap();
        g.apply(actions(&g).into_iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        let menu = actions(&g);
        for facedown in [true, false] {
            let mut game = g.clone();
            game.apply(menu[usize::from(facedown)]).unwrap();
            let target = game.servers.get(("remote1", false, 0)).unwrap();
            assert_eq!(
                target.projection(true, Some(Side::Runner))["id"].is_null(),
                facedown
            );
            game.active = Side::Runner;
            game.side = Side::Runner;
            game.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
            let mut run = crate::run::Run::default();
            run.server = "remote1";
            game.run = Some(run);
            crate::run::breach(&mut game).unwrap();
            assert_eq!(game.tags, u8::from(!facedown));
            assert_eq!(game.deal.runner.hand.len(), if facedown { 3 } else { 1 });
            assert_eq!((game.phase, game.points[1]), (Phase::Access, 0));
        }
    }

    #[test]
    fn pravdivost_places_on_first_success_before_breach_and_does_not_charge() {
        let mut g = test_game(Side::Corp, &["offworld_office"], 1, 0);
        g.identities[0] = id(PRAVDIVOST).unwrap();
        g.apply(actions(&g).into_iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        g.active = Side::Runner;
        g.side = Side::Runner;
        let mut run = crate::run::Run::default();
        run.server = "archives";
        g.run = Some(run);
        crate::run::breach(&mut g).unwrap();
        assert_eq!(
            (g.side, g.phase, run_phase(&g)),
            (Side::Corp, Phase::Identity, "success")
        );
        let menu = actions(&g);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[1].mode, Some("decline"));
        for a in menu {
            let mut play = g.clone();
            play.apply(a).unwrap();
            assert_eq!(
                play.servers.get(("remote1", false, 0)).unwrap().advancement,
                u8::from(a.site.is_some())
            );
            assert_eq!(
                (play.clicks[0], play.credits[0], play.side, play.phase),
                (0, 0, Side::Runner, Phase::Response)
            );
            assert!(!on_success(&mut play));
        }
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
        r.accessed_hq.push((0, g.deal.corp.hand[0]));
        g.run = Some(r);
        g.phase = Phase::Access;
        assert!(g.visible_hand(Side::Corp).next().unwrap().is_some());
        // Swaps and other reactions resolve inside the breach. Run-end
        // prompts also use Identity, but must close access to prior cards.
        g.run.as_mut().unwrap().stolen_focus = Some(id("offworld_office").unwrap());
        g.phase = Phase::Identity;
        assert!(g.visible_hand(Side::Corp).next().unwrap().is_some());
        g.run.as_mut().unwrap().stolen_focus = None;
        g.phase = Phase::Access;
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
