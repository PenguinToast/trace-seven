//! Identity effects use the same suspend/resume convention as printed plays.
//! A declined optional ability does not consume its once-per-turn limit.
use crate::catalog::{Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
pub(crate) mod editorial;
pub(crate) mod mirror;
pub(crate) mod ob;
pub(crate) mod synapse;
pub(crate) mod tao;
pub(crate) mod top;
pub(crate) const BANGUN: &str = "bangun_when_disaster_strikes";

pub(crate) const GAMENET: &str = "gamenet_where_dreams_are_real";
const PRAVDIVOST: &str = "pravdivost_consulting_political_solutions";
const PRECISION: &str = "haas_bioroid_precision_design";
pub(crate) const RESTORING: &str = "jinteki_restoring_humanity";
pub(crate) const EARTH: &str = "earth_station_sea_headquarters";
pub(crate) const ISSUAQ: &str = "issuaq_adaptics_sustaining_diversity";
pub(crate) const HYOUBU: &str = "hyoubu_institute_absolute_clarity";
const VIC: &str = "virtual_intelligence_p_i_you_can_call_me_vic";
pub(crate) const ZAHYA: &str = "zahya_sadeghi_versatile_smuggler";
pub(crate) const DEWI: &str = "dewi_subrotoputri_pedagogical_dhalang";
const MERCURY: &str = "mercury_chrome_libertador";
const MUSLIHAT: &str = "muslihat_multifarious_marketeer";
pub(crate) const LAT: &str = "lat_ethical_freelancer";
const SABLE: &str = "nyusha_sable_sintashta_symphonic_prodigy";
pub(crate) const NEBULA: &str = "nebula_talent_management_making_stars";
const NUVEM: &str = "nuvem_sa_law_of_the_land";
const REALITY: &str = "nbn_reality_plus";
pub(crate) const HOSHIKO: &str = "hoshiko_shiro_untold_protagonist";
pub(crate) const MELIES: &str = "melies_u_only_the_brightest";
pub(crate) const UNTAIAN: &str = "pt_untaian_lifes_building_blocks";
const SYNAPSE: &str = "synapse_global_faster_than_thought";

#[derive(Debug, Clone)]
struct MovedTag(Option<CardId>);

#[derive(Debug, Clone, Default)]
pub struct Abilities {
    moved_tag: Option<MovedTag>,
    pub(crate) remotes: Option<crate::servers::KeepRemotes>,
    pub(crate) synapse: Option<synapse::Offer>,
    pub(crate) campus: Option<&'static str>,
    campus_recover: bool,
    editorial: Option<editorial::Pending>,
    pub(crate) agendas: crate::corp::agendas::State,
    pub(crate) ob: Option<ob::Offer>,
    // Install-and-rez can be nested inside an Excavator trigger outside a run.
    pub(crate) ob_rez: Option<ob::Offer>,
    swap: Option<tao::Swap>,
    pub(crate) bangun: Option<crate::servers::Site>,
    pub(crate) top: Option<top::Stage>,
    pub(crate) power: u8,
    pub(crate) last_reveal: Option<(bool, crate::deal::CardId)>,
    pub(crate) score_tag: Option<(Phase, Option<crate::deal::CardId>)>,
    pub(crate) witch_tags: bool,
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

// Empty definitions have no live effects, even when deck construction
// depends on the identity. Other identities need their listeners, costs,
// modifiers and turn limits checked together before enabling blanking.
pub(crate) fn can_blank(id: CardId) -> bool {
    use crate::reactions::triggers;
    let print = card(id);
    if triggers(id).empty_identity {
        return true;
    }
    #[cfg(feature = "catalog-probe")]
    if crate::catalog_probe::capacity_identity(id) {
        return true;
    }
    match print.side {
        Side::Corp => matches!(
            print.id.as_str(),
            "weyland_consortium_built_to_last"
                | "leo_construction_labor_solutions"
                | BANGUN
                | EARTH
                | HYOUBU
                | mirror::ID
                | "a_teia_ip_recovery"
                | ISSUAQ
                | "the_zwicky_group_invisible_hands"
                | "editorial_division_ad_nihilum"
                | "ob_superheavy_logistics_extract_export_excel"
                | RESTORING
                | "epiphany_analytica_nations_undivided"
                | NUVEM
                | NEBULA
                | PRECISION
                | "au_co_the_gold_standard_in_clones"
                | REALITY
                | "thule_subsea_safety_below"
                | GAMENET
                | MELIES
                | PRAVDIVOST
                | UNTAIAN
                | SYNAPSE
                | "poetri_luxury_brands_all_the_rage"
                | "thunderbolt_armaments_peace_through_power"
        ),
        Side::Runner => matches!(
            print.id.as_str(),
            ZAHYA
                | "tao_salonga_telepresence_magician"
                | MERCURY
                | HOSHIKO
                | "rene_loup_arcemont_party_animal"
        ),
    }
}

// Direct Access suspends printed text, retaining both registered identities
// and their counters in the observation.
pub(crate) fn text(g: &Game, side: Side) -> &str {
    // Declining the shuffle keeps Direct Access in play until all
    // unblanked reactions finish, but the identities are already live.
    if g.identity.remotes.is_none() && g.resolving.is_some_and(|id| card(id).id == "direct_access")
    {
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
    g.identity.mirror = Default::default();
    g.identity.mark = None;
    g.identity.accessed = false;
}

pub(crate) fn hoshiko(g: &mut Game) {
    if !g.identity.digital && g.identity.accessed {
        g.credits[1] += 2;
    }
    g.identity.digital = g.identity.accessed;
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
    use crate::reactions::{StartSource, TurnStart::*, turn_start_at};
    match turn_start_at(g.identities[1], StartSource::Identity(Side::Runner))? {
        // Lose the credit only after The Class Act resolves the draw.
        Some(Hoshiko) => return crate::rig::draw::hoshiko(g),
        Some(Sable) => identify_mark(g),
        Some(Muslihat) => {
            if let Some(&id) = g.deal.runner.deck.first() {
                let c = card(id);
                if c.subtypes.iter().any(|s| {
                    s == "icebreaker" || (s == "run" && c.kind == crate::catalog::Kind::Event)
                }) {
                    g.phase = Phase::Identity;
                }
            }
        }
        _ => return Err("Unknown Runner turn-start identity"),
    }
    Ok(())
}

/// Prompt provenance for the acting projection. A look at the top card
/// identifies no address in a hand or discard, even for a matching print.
pub(crate) fn focus_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source;
    use top::Stage;
    if let Some(site) = g.identity.bangun {
        return Some(Source::Site(site));
    }
    if let Some(stage) = g.identity.top {
        return match stage {
            Stage::Look => Some(Source::Identity(Side::Corp)),
            Stage::Destination(_) => Some(Source::Deck),
            Stage::Reveal(site) | Stage::Advance(site) => Some(Source::Site(site)),
        };
    }
    if let Some(i) = g.identity.synapse.and_then(|p| p.slot) {
        return Some(Source::Hq(i));
    }
    if g.side.is_corp() && corp(g) == MELIES && !g.identity.campus_recover {
        return Some(Source::Deck);
    }
    if g.identity.ob.and_then(|p| p.held).is_some() {
        return Some(Source::Held);
    }
    match card(g.identities[g.side as usize]).id.as_str() {
        MUSLIHAT | NUVEM => Some(Source::Deck),
        _ => None,
    }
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

/// Project the visible side of the identity before resolving a flip prompt.
pub(crate) fn focus_face(g: &Game, id: crate::deal::CardId) -> Option<u8> {
    match card(id).id.as_str() {
        MELIES => Some(match g.identity.campus {
            Some("rd") => 2,
            Some("archives") => 3,
            _ => 1,
        }),
        EARTH if g.identity.flipped => Some(1),
        DEWI if g.identity.dewi_back => Some(1),
        _ => None,
    }
}

pub(crate) fn match_breach(g: &Game, w: &mut crate::reactions::Window) {
    use crate::reactions::{Breach, Source, triggers};
    if triggers(g.identities[1]).on_breach == Some(Breach::Mercury)
        && !runner(g).is_empty()
        && g.identity.runner_used != Some(g.serial)
        && g.run.as_ref().is_some_and(|r| !r.standalone && !r.broke)
    {
        w.push(Source::identity(g, Side::Runner), "breach", |g, _| {
            g.phase = Phase::Identity;
            Ok(())
        });
    }
}

pub(crate) fn dewi_success(g: &mut Game) {
    // The identity participates in the order menu even if there is no
    // target. Check memory only when its trigger reaches resolution.
    let memory = g.rig.memory();
    let limit = g.max_memory();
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
    if crate::reactions::current(g, "tag")
        && let Some(phase) = crate::rig::install_phase(g)
    {
        return phase;
    }
    if g.effect.sync_tag {
        return "initiation";
    }
    if crate::reactions::resolving(g, "breach") {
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
    // The trash order precedes the optional search prompt. Both belong
    // to the same suspended run, even when another listener goes first.
    if let Some(o) = g.identity.ob.or_else(|| crate::reactions::ob_trash(g)) {
        return o.run_phase();
    }
    if g.side == Side::Corp && matches!(corp(g), PRAVDIVOST | MELIES) {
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
    } else {
        "run-end"
    }
}

/// The Corp trashing its own R&D card can pay Nuvem before the current
/// operation finishes. Its later optional trash shares the same turn limit.
pub(crate) fn corp_trash_rd(
    g: &mut Game,
    slot: usize,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    use crate::reactions::{Window, hq};
    let id = g.deal.corp.deck.remove(slot);
    let receipt = g.discard[0].len();
    g.archive(id, false);
    let window = Window::nested(g, "trash", g.phase, finish);
    hq::resolve(g, receipt, 0, window)
}

/// The played window happens on announcement, before any card text. It
/// counts every operation even while Nebula is still on its opening face.
pub(crate) fn played_operation(g: &mut Game) -> Result<(), &'static str> {
    use crate::reactions::{self, Played, Source, Window, triggers};
    if g.identity.played_operation.replace(g.serial) == Some(g.serial) || !g.identity.flipped {
        return Ok(());
    }
    if triggers(g.identities[0]).on_played == Some(Played::Nebula)
        && let Some(source) = Source::active_identity(g, Side::Corp)
    {
        let mut w = Window::nested(g, "played", Phase::Trigger, |_| Ok(()));
        w.push(source, "played", |g, _| {
            g.clicks[0] += 1;
            reactions::resume(g)
        });
        return w.start(g);
    }
    Ok(())
}

/// The play window belongs to the *completed* operation (including one
/// played without a click). Start it before completing the parent action.
pub(crate) fn on_play(
    g: &mut Game,
    then: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    use crate::reactions::{Play, Source, Window, triggers};
    if triggers(g.identities[0]).on_play != Some(Play::Nuvem) || corp(g).is_empty() {
        return then(g);
    }
    if g.phase != Phase::Response {
        return Err("Unsupported nested play continuation");
    }
    let mut w = Window::nested(g, "play", Phase::Trigger, then);
    w.push(Source::identity(g, Side::Corp), "play", nuvem);
    w.start(g)
}

fn nuvem(g: &mut Game, _: Action) -> Result<(), &'static str> {
    if g.deal.corp.deck.is_empty() {
        return crate::reactions::resume(g);
    }
    g.phase = Phase::Identity;
    Ok(())
}

pub(crate) fn action_end(g: &Game, w: &mut crate::reactions::Window) -> Result<(), &'static str> {
    use crate::reactions::{ActionEnd, Source, triggers};
    if g.identity.flipped || corp(g).is_empty() {
        return Ok(());
    }
    let eligible = match triggers(g.identities[0]).on_action_end {
        None => return Ok(()),
        Some(ActionEnd::Melies) => g.active == Side::Runner,
        Some(ActionEnd::Nebula) => {
            g.active == Side::Corp && g.identity.played_operation == Some(g.serial)
        }
        _ => return Err("Unexpected Corp action-end identity"),
    };
    if eligible {
        w.push(Source::identity(g, Side::Corp), "actionEnd", |g, _| {
            g.credits[0] += 1;
            if triggers(g.identities[0]).on_action_end == Some(ActionEnd::Nebula) {
                g.identity.flipped = true;
            }
            crate::reactions::resume(g)
        });
    }
    Ok(())
}

pub fn take_tag(g: &mut Game) -> Result<bool, &'static str> {
    take_tags(g, 1)
}

/// Becoming tagged is checked before the whole packet. A reaction sees
/// every tag from the packet, and fires at most once for that packet.
pub(crate) fn take_tags(g: &mut Game, count: u8) -> Result<bool, &'static str> {
    crate::rig::tags::take(g, count, false)
}

pub(crate) fn end_tags(g: &mut Game, count: u8) -> Result<bool, &'static str> {
    g.run.as_mut().unwrap().ending_tags = true;
    take_tags(g, count)
}

pub(crate) fn ask_reality(g: &mut Game) {
    g.identity.corp_used = Some(g.serial);
    g.side = Side::Corp;
    g.phase = Phase::Identity;
}

pub(crate) fn after_tag(g: &mut Game) -> Result<(), &'static str> {
    if let Some(phase) = g.run.as_mut().and_then(|r| r.detached_tag.take()) {
        return crate::servers::roots::detached::finish(g, phase);
    }
    if std::mem::take(&mut g.effect.sync_tag) {
        g.phase = Phase::Initiation;
        g.side = Side::Runner;
        return Ok(());
    }
    if std::mem::take(&mut g.identity.witch_tags) {
        g.side = Side::Corp;
        return crate::reactions::resume(g);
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
    if crate::reactions::current(g, "breach") {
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
    if g.rig.paying_run_tag() {
        return crate::rig::run_after_tag(g);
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
        g.side = Side::Runner;
        g.run.as_mut().unwrap().ending_tags = false;
        crate::run::finish(g);
        return Ok(());
    }
    g.side = Side::Corp;
    if g.servers
        .agenda_id()
        .is_some_and(|id| card(id).id == "send_a_message")
    {
        if crate::reactions::current(g, "rez") {
            return crate::reactions::restore_interrupt(g, "rez");
        }
        return crate::corp::finish_agenda(g);
    }
    if let Some(MovedTag(source)) = g.identity.moved_tag.take() {
        g.side = Side::Runner;
        g.phase = Phase::Access;
        // The trap still finishes, but it cannot be trashed from HQ.
        if source.is_some_and(|id| card(id).id == "byte")
            && crate::encounter::take(g, 3, false, Side::Corp, crate::encounter::Resume::Access)?
        {
            g.run.as_mut().unwrap().stolen_focus = source;
            return Ok(());
        }
        if g.winner.is_none() {
            crate::run::next(g)?;
        }
        return Ok(());
    }
    if crate::reactions::resolving(g, "steal") {
        return crate::reactions::resume(g);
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

/// Agenda prompts also serve standalone paid abilities. Only an actual
/// score window can resume a pending listener.
pub fn after_score(g: &mut Game) -> Result<(), &'static str> {
    if crate::reactions::current(g, "score") {
        return crate::reactions::resume(g);
    }
    Ok(())
}

pub(crate) fn recover(g: &mut Game) -> Result<(), &'static str> {
    if corp(g) == PRECISION && !g.discard[0].is_empty() {
        g.identity.resume = Some(g.phase);
        g.phase = Phase::Identity;
        g.side = Side::Corp;
        Ok(())
    } else {
        after_score(g)
    }
}

pub fn zahya(g: &Game) -> bool {
    crate::reactions::triggers(g.identities[1]).on_run_end == Some(crate::reactions::RunEnd::Zahya)
        && !runner(g).is_empty()
        && g.identity.runner_used != Some(g.serial)
        && g.run
            .as_ref()
            .is_some_and(|r| r.index > 0 && matches!(r.server, "hq" | "rd"))
}

pub fn ask_zahya(g: &mut Game) {
    g.phase = Phase::Identity;
    g.side = Side::Runner;
}

/// Match just the Runner-caused receipt in tests without a parent action.
#[cfg(test)]
pub(crate) fn runner_trash(g: &mut Game) -> Result<(), &'static str> {
    let mut w = crate::reactions::Window::nested(g, "trash", g.phase, |_| Ok(()));
    crate::run::trash::runner_listeners(g, &mut w)?;
    w.start(g)
}

/// This is a distinct receipt, after ordinary trash and any tool reward.
/// Keep the accessed face through a nested first-draw selection.
pub(crate) fn access_trash(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    use crate::reactions::{self, AccessTrash, Source, Window, triggers};
    let mut w = Window::new("accessTrash", Phase::AccessChoice, crate::run::next);
    if triggers(g.identities[1]).on_access_trash == Some(AccessTrash::Loup)
        && g.identity.runner_used != Some(g.serial)
    {
        // Access trash is a turn flag, even if Direct Access hid the identity.
        g.identity.runner_used = Some(g.serial);
        if let Some(source) = Source::active_identity(g, Side::Runner) {
            w.push(source, "accessTrash", |g, _| {
                g.credits[1] += 1;
                crate::rig::draw::then(g, 1, Phase::AccessChoice, reactions::resume)
            });
        }
    }
    for (i, p) in g.rig.active(g.serial) {
        if triggers(p.id).on_access_trash == Some(AccessTrash::Audrey) {
            w.push(Source::rig(g, i)?, "accessTrash", |g, _| {
                let i = reactions::running_rig(g).ok_or("Missing Audrey source")?;
                *g.rig.pieces[i].virus.get_or_insert(0) += 1;
                reactions::resume(g)
            });
        }
    }
    if w.is_empty() {
        return crate::run::next(g);
    }
    let r = g.run.as_mut().ok_or("Missing access for trash rewards")?;
    r.slot = None;
    r.stolen_focus = Some(id);
    w.start(g)
}

/// Call once for a nonempty Corp reveal, before any ensuing choice.
/// Direct Access blanks the payout, but still consumes the first reveal.
pub(crate) fn reveal(g: &mut Game) {
    if first_corp(g, HYOUBU) {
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

// Whether the identity reacts is public. Only when resolving it do we
// compare the attacked central with the private campus choice.
pub(crate) fn campus_trigger(g: &Game, server: &str) -> bool {
    corp(g) == MELIES && !g.identity.flipped && matches!(server, "hq" | "rd" | "archives")
}

pub(crate) fn success_listener(
    g: &mut Game,
    server: &str,
    window: &mut crate::reactions::Window,
) -> Result<(), &'static str> {
    use crate::reactions::{Success::*, SuccessSource, success_at};
    let Some(rule) = success_at(g.identities[0], SuccessSource::Identity(Side::Corp))? else {
        return Ok(());
    };
    let matched = match rule {
        Earth => g.identity.flipped && server == "hq",
        Nebula => g.identity.flipped && matches!(server, "hq" | "rd"),
        Melies => campus_trigger(g, server),
        // A blanked first success or one without targets still consumes it.
        Pravdivost => !g.success && first_corp(g, PRAVDIVOST),
        _ => return Err("Unknown Corp identity success condition"),
    };
    if matched && !text(g, Side::Corp).is_empty() {
        window.push(
            crate::reactions::Source::identity(g, Side::Corp),
            "success",
            resolve_success,
        );
    }
    Ok(())
}

fn resolve_success(g: &mut Game, _: Action) -> Result<(), &'static str> {
    use crate::reactions::{Success::*, SuccessSource, success_at};
    let server = g.run.as_ref().ok_or("Missing successful run")?.server;
    let rule = success_at(g.identities[0], SuccessSource::Identity(Side::Corp))?
        .ok_or("Missing Corp identity listener")?;
    let ask = match rule {
        Earth | Nebula => {
            g.identity.flipped = false;
            false
        }
        Melies => {
            g.identity.flipped = true;
            server == g.identity.campus.unwrap_or("hq") && !g.deal.corp.deck.is_empty()
        }
        Pravdivost => g
            .servers
            .iter()
            .any(|s| s.ice.iter().chain(&s.root).any(crate::servers::advanceable)),
        _ => return Err("Unknown Corp identity success effect"),
    };
    if ask {
        g.phase = Phase::Identity;
        return Ok(());
    }
    crate::reactions::resume(g)
}

pub fn choices(g: &Game, out: &mut Vec<Action>) {
    if let Some(remotes) = g.identity.remotes {
        out.extend(remotes.choices(g));
        return;
    }
    if let Some(off) = g.identity.synapse {
        return off.choices(g, out);
    }
    if let Some(pending) = g.identity.editorial {
        return pending.options(g, out);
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
        let modes = if corp(g) == REALITY {
            &["gain", "draw"][..]
        } else {
            mirror::modes(g)
        };
        out.extend(modes.iter().map(|&mode| Action {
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
    if let Some(remotes) = g.identity.remotes {
        return remotes.keep(g, a);
    }
    if let Some(off) = g.identity.synapse {
        return off.resolve(g, a);
    }
    if g.identity.dewi_pending {
        let flip = a.answer.ok_or("Missing Dewi flip choice")?;
        g.identity.dewi_pending = false;
        g.phase = Phase::Trigger;
        if flip {
            // Flip before drawing. A Class Act selection can suspend the
            // success window, but must never repeat the identity prompt.
            g.identity.dewi_back = !g.identity.dewi_back;
            if !g.identity.dewi_back {
                return crate::rig::draw_success(g, 1);
            }
            g.credits[1] += 1;
        }
        return crate::reactions::resume(g);
    }
    if let Some(pending) = g.identity.editorial {
        return pending.resolve(g, a);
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
        if crate::reactions::current(g, "install") {
            return crate::reactions::resume(g);
        }
        g.phase = Phase::Response;
        return Ok(());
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
        return crate::reactions::resume(g);
    }
    if g.side == Side::Runner && runner(g) == LAT {
        if a.answer.ok_or("Missing Lat response")? {
            return crate::rig::draw(g, 1, true);
        }
        return crate::reactions::resume(g);
    }
    if g.side == Side::Runner && runner(g) == MERCURY {
        if a.answer.ok_or("Missing Mercury response")? {
            g.identity.runner_used = Some(g.serial);
            g.run.as_mut().ok_or("Missing Mercury run")?.central += 1;
        }
        return crate::reactions::resume(g);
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
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
            g.identity.campus_recover = false;
        } else if a.answer.ok_or("Missing campus trash choice")? {
            return corp_trash_rd(g, 0, |g| {
                g.identity.campus_recover = true;
                Ok(())
            });
        }
        return crate::reactions::resume(g);
    } else if corp(g) == NUVEM {
        if a.answer.ok_or("Missing Nuvem response")? {
            return corp_trash_rd(g, 0, crate::reactions::resume);
        }
        return crate::reactions::resume(g);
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
                    && r.central_draw(hand..g.deal.corp.hand.len())
                {
                    g.identity.access_reality = false;
                    g.identity.moved_tag = Some(MovedTag(source));
                }
            }
            _ => return Err("Missing Reality Plus reward"),
        }
        return crate::reactions::resume(g);
    } else {
        if let Some(i) = a.archives {
            g.deal.corp.hand.push(g.discard[0].remove(i));
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
        }
        g.phase = g
            .identity
            .resume
            .take()
            .ok_or("Missing recovery continuation")?;
        return after_score(g);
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
        g.turn_end_reactions().unwrap();
        let menu = actions(&g);
        assert_eq!(menu.len(), 3);
        g.apply(menu[1]).unwrap();
        assert_eq!(g.identity.campus, Some("rd"));
        assert_eq!(g.active, Side::Runner);
        g.phase = Phase::Action;
        g.clicks[1] = 0;
        let end = actions(&g)
            .into_iter()
            .find(|a| a.kind == "end-turn")
            .unwrap();
        g.apply(end).unwrap();
        assert_eq!(g.credits[0], 2);
        g.phase = Phase::End;
        g.turn_end_reactions().unwrap();
        assert_eq!(g.identity.campus, None);
    }

    #[test]
    fn dewi_flips_before_class_act_then_resumes_the_success_window_once() {
        let mut g = test_game(Side::Runner, &["the_class_act"], 4, 10);
        g.identities[1] = id(DEWI).unwrap();
        g.identity.dewi_back = true;
        let install = actions(&g).into_iter().find(|a| a.kind == "play").unwrap();
        g.apply(install).unwrap();
        let stack = [id("sure_gamble").unwrap(), id("cleaver").unwrap()];
        g.deal.runner.deck = stack.to_vec();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.phase = Phase::ApproachServer;
        g.run.insert(Default::default()).server = "hq";
        crate::run::breach(&mut g).unwrap();
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(focus_face(&g, focus(&g)), Some(1));
        let flip = actions(&g)
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        g.apply(flip).unwrap();
        assert!(!g.identity.dewi_pending && !g.identity.dewi_back);
        assert_eq!(focus_face(&g, g.identities[1]), None);
        assert_eq!(g.phase, Phase::RigChoice);
        assert!(g.deal.runner.hand.is_empty());
        assert!(crate::reactions::resolving(&g, "success"));
        assert!(crate::reactions::current(&g, "beforeDraw"));
        let bottom = actions(&g)
            .into_iter()
            .find(|a| a.deck_position == Some(1))
            .unwrap();
        g.apply(bottom).unwrap();
        assert_eq!(g.deal.runner.hand, [stack[1]]);
        assert_eq!(g.deal.runner.deck, [stack[0]]);
        assert_eq!(g.phase, Phase::Access);
        assert!(!crate::reactions::current(&g, "success"));
    }

    #[test]
    fn hoshiko_flips_on_access_but_gains_only_when_becoming_digital() {
        let mut g = test_game(Side::Runner, &[], 4, 0);
        g.identities[1] = id(HOSHIKO).unwrap();
        g.success = true;
        hoshiko(&mut g);
        assert!(!g.identity.digital);
        g.identity.accessed = true;
        hoshiko(&mut g);
        assert_eq!(g.credits[1], 2);
        runner_start(&mut g).unwrap();
        assert_eq!((g.credits[1], g.deal.runner.hand.len()), (1, 1));
        hoshiko(&mut g);
        assert_eq!(g.credits[1], 1);
        turn_end(&mut g);
        hoshiko(&mut g);
        assert!(!g.identity.digital);
    }

    fn actions(g: &Game) -> Vec<Action> {
        let mut out = Vec::new();
        g.actions(&mut out);
        out
    }

    #[test]
    fn nuvem_orders_deck_trash_before_reward_and_keeps_the_turn_limit() {
        let mut g = test_game(Side::Corp, &[], 3, 8);
        g.identities[0] = id(NUVEM).unwrap();
        let asset = id("nanoetching_matrix").unwrap();
        g.deal.corp.deck = vec![asset, asset];
        // A printed trash condition retains a manual order opportunity
        // even when Corp trash makes its reward inert.
        corp_trash_rd(&mut g, 0, |g| {
            g.credits[0] += 1;
            Ok(())
        })
        .unwrap();
        let order = actions(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].archives, Some(0));
        assert_eq!(order[1].id, id(NUVEM).ok());
        assert_eq!(g.credits[0], 8);
        for action in order {
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!(branch.credits[0], 11);
            assert_eq!(branch.phase, Phase::Action);
            corp_trash_rd(&mut branch, 0, |_| Ok(())).unwrap();
            assert_eq!(branch.discard[0], [asset, asset]);
            assert_eq!(branch.credits[0], 11);
            assert!(!crate::reactions::current(&branch, "trash"));
        }
    }

    #[test]
    fn first_occurrences_pass_while_blanked_but_optional_ob_survives() {
        for print in [top::ID, REALITY, HYOUBU, "editorial_division_ad_nihilum"] {
            let mut g = test_game(Side::Runner, &[], 0, 1);
            g.identities[0] = id(print).unwrap();
            g.resolving = Some(id("direct_access").unwrap());
            let occurred = |g: &mut Game| match print {
                REALITY => take_tag(g).unwrap(),
                top::ID => top::power(g),
                HYOUBU => {
                    let before = g.credits[0];
                    reveal(g);
                    g.credits[0] > before
                }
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
        assert!(!top::power(&mut g));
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
    fn epiphany_matches_shelter_before_ordering_stoke_and_the_retained_grid() {
        let pick = |g: &mut Game, f: fn(&Action) -> bool| {
            g.apply(actions(g).into_iter().find(f).unwrap()).unwrap();
        };
        let mut runner = test_game(Side::Runner, &["lago_paranoa_shelter"], 4, 5);
        pick(&mut runner, |a| a.kind == "play");
        let mut g = test_game(Side::Corp, &["tranquility_home_grid"], 3, 5);
        pick(&mut g, |a| a.server == Some("new"));
        g.servers.get_mut(("remote1", false, 0)).unwrap().rezzed = true;
        g.rig = runner.rig;
        g.deal.runner.hand.clear();
        let draw = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![draw; 2];
        g.identities[0] = id(top::ID).unwrap();
        g.identity.power = 1;
        g.serial += 2;
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        g.deal.corp.deck = vec![id("stoke_the_embers").unwrap()];
        pick(&mut g, |a| a.kind == "ability");
        pick(&mut g, |a| a.deck_position == Some(1));
        pick(&mut g, |a| a.server == Some("remote1"));
        assert_eq!(g.phase, Phase::Replace);
        assert_eq!(g.deal.corp.deck.len(), 1);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.deal.corp.deck.is_empty());
        let order = actions(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, id("stoke_the_embers").ok());
        assert_eq!(order[1].id, id("tranquility_home_grid").ok());
        for (i, first) in order.into_iter().enumerate() {
            let mut b = g.clone();
            b.apply(first).unwrap();
            if i == 1 {
                pick(&mut b, |a| a.first_option == Some(true));
            }
            assert!(crate::reactions::current(&b, "install"));
            pick(&mut b, |a| a.answer == Some(true));
            pick(&mut b, |a| a.rig == Some(0));
            if i == 0 {
                pick(&mut b, |a| a.first_option == Some(true));
            }
            assert_eq!((b.side, b.phase), (Side::Runner, Phase::RigChoice));
            assert_eq!(b.credits[0], g.credits[0] + 4);
            assert!(crate::reactions::current(&b, "install"));
            pick(&mut b, |a| a.answer == Some(true));
            assert_eq!(b.deal.runner.hand, [draw]);
            assert_eq!(b.discard[1], [draw]);
            assert_eq!(b.clicks[0], 2);
            assert_eq!((b.side, b.phase), (Side::Corp, Phase::Response));
            assert!(!crate::reactions::current(&b, "install"));
        }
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
            let mut window = crate::reactions::Window::new("success", Phase::Trigger, |_| Ok(()));
            success_listener(&mut play, "archives", &mut window).unwrap();
            assert!(window.is_empty());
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
        recover(&mut g).unwrap();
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
        let mut window = crate::reactions::Window::new("success", Phase::Trigger, |_| Ok(()));
        g.active = Side::Runner;
        g.run = Some(crate::run::Run::default());
        g.run.as_mut().unwrap().server = "rd";
        success_listener(&mut g, "rd", &mut window).unwrap();
        assert!(window.is_empty());
        assert_eq!(run_cost(&g, "remote1"), 6);
        g.run.as_mut().unwrap().server = "hq";
        success_listener(&mut g, "hq", &mut window).unwrap();
        assert!(!window.is_empty());
        window.start(&mut g).unwrap();
        assert_eq!(run_cost(&g, "remote1"), 0);
        assert_eq!(run_cost(&g, "hq"), 1);
    }
}
