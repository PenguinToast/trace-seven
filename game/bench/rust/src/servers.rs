//! Ordered servers and Corp installation quotes.
use crate::catalog::{Card, Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::reactions::{self, Source, Window};
use serde_json::{Value, json};
use std::sync::LazyLock;

pub(crate) mod funding;
mod installs;
pub(crate) use installs::{AfterInstall, Inclusion, SplitRez};
pub(crate) mod roots;

pub type Site = (&'static str, bool, usize);

// Keep stable names in copyable actions. Allocate once across all matches.
static REMOTES: LazyLock<[String; 128]> =
    LazyLock::new(|| std::array::from_fn(|i| format!("remote{}", i + 1)));

// The referee retains an explicitly depleted counter in the visible face.
#[derive(Debug, Clone, Default)]
pub(crate) struct ExtraCounters {
    derez_epoch: u32,
    pub(crate) borehole: Option<u8>,
    pub(crate) click_used: Option<u32>,
    // Lycian's public subtypes, in the same bit order as Pelangi.
    pub(crate) lycian_types: u8,
    pub(crate) cloud_eater_rez: Option<u32>,
    pub(crate) hosted_bad_pub: u8,
    pub(crate) virus: Option<u8>,
    pub(crate) spent_power: bool,
    spent_credit: bool,
    pub(crate) spent_advancement: bool,
    pub(crate) last_advance: Option<u32>,
    pub(crate) sacrifice: Option<u32>,
    pub(crate) mitosis: bool,
    pub(crate) warm_install: bool,
    pub(crate) shackleton: Option<u32>,
    pub(crate) brasilia: Option<u32>,
    pub(crate) trieste: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Installed {
    // Referee-only. An index can change when a neighboring card leaves play.
    pub(crate) instance: u32,
    pub(crate) faceup_agenda: bool,
    pub id: CardId,
    pub rezzed: bool,
    pub advancement: u8,
    pub credit: u8,
    pub power: u8,
    pub(crate) extra: ExtraCounters,
    pub serial: u32,
    pub seen: bool,
}

impl Installed {
    pub(crate) fn derez(&mut self) {
        self.extra.derez_epoch += 1;
        self.rezzed = false;
    }

    pub(crate) fn derez_epoch(&self) -> u32 {
        self.extra.derez_epoch
    }

    /// Faceup installed agendas are public without being rezzed.
    pub(crate) fn faceup(&self) -> bool {
        self.faceup_agenda
    }

    /// Match.activeCorpInstall checks the printed definition. Revealing an
    /// agenda with Bangun changes its visibility only. Callers check blanking.
    pub(crate) fn active_text(&self) -> bool {
        self.rezzed || reactions::triggers(self.id).printed_faceup
    }

    /// Match.move restores hosted counters only when the source was active.
    /// This is a counter transfer, so it opens no badPub reaction window.
    pub(crate) fn returned_bad_pub(&self, g: &Game, server: &str) -> u8 {
        if self.extra.hosted_bad_pub > 0
            && self.active_text()
            && !crate::rig::fire::blank(g, server)
        {
            self.extra.hosted_bad_pub
        } else {
            0
        }
    }

    fn requirement(&self, g: &Game, server: &str) -> Option<u8> {
        let c = card(self.id);
        // Light the Fire! suppresses the intrinsic adjustment on this root.
        // A variable printed value (Blood in the Water) starts at zero.
        if c.kind == Kind::Agenda && crate::rig::fire::blank(g, server) {
            return Some(c.advancement.unwrap_or_default());
        }
        requirement(g, self.id)
    }

    fn printed_bonus(&self, remote: bool) -> i16 {
        match card(self.id).id.as_str() {
            "palisade" if remote => 2,
            "sandstone" => -i16::from(self.extra.virus.unwrap_or_default()),
            "akhet" if self.advancement >= 3 => 3,
            "pharos" if self.advancement >= 3 => 5,
            "colossus" | "logjam" | "tree_line" => i16::from(self.advancement),
            _ => 0,
        }
    }

    pub(crate) fn projection(&self, remote: bool, viewer: Option<Side>) -> Value {
        let mut face = json!({"id":null});
        if self.advancement > 0 || self.extra.spent_advancement {
            face["counters"]["advancement"] = json!(self.advancement);
        }
        if let Some(n) = self.extra.borehole {
            face["counters"]["badPub"] = json!(n);
        }
        if self.extra.hosted_bad_pub > 0 {
            face["counters"]["hostedBadPub"] = json!(self.extra.hosted_bad_pub);
        }
        if let Some(n) = self.extra.virus {
            face["counters"]["virus"] = json!(n);
        }
        if self.credit > 0
            || self.extra.spent_credit
            || self.rezzed && card(self.id).id == "mahkota_langit_grid"
        {
            face["counters"]["credit"] = json!(self.credit);
        }
        if self.power > 0 || self.extra.spent_power {
            face["counters"]["power"] = json!(self.power);
        }
        // Counters are observable even on an unrezzed root. Its printed
        // advancement requirement, like ice strength, would leak its identity.
        if !self.rezzed && !self.faceup() && viewer == Some(Side::Runner) {
            if self.seen {
                face["seenId"] = json!(card(self.id).id);
            }
            return face;
        }
        let c = card(self.id);
        face["id"] = json!(c.id);
        if !self.faceup() {
            face[if self.rezzed { "rezzed" } else { "facedown" }] = json!(true);
        }
        if let Some(n) = c.advancement {
            face["advancement"] = json!(n);
        }
        if c.kind == Kind::Ice {
            let bonus = self.printed_bonus(remote);
            face["strength"] = json!(c.strength.unwrap_or(0) + bonus);
            let n = if c.id == "envelopment" && self.rezzed {
                self.power + 1
            } else if c.id == "echo" && self.rezzed {
                self.power
            } else {
                c.printed.rows
            };
            face["subs"] = json!(vec![[0, 0]; usize::from(n)]);
        }
        face
    }
}

#[derive(Debug, Clone)]
pub struct Server {
    pub id: &'static str,
    pub ice: Vec<Installed>,
    pub root: Vec<Installed>,
}

impl Server {
    pub(crate) fn ice_strength(&self, g: &Game, k: usize, rime: i16) -> i16 {
        let p = &self.ice[k];
        let run = g.run.as_ref().map_or(0, |r| r.strength_bonus(p.instance));
        card(p.id).strength.unwrap_or(0) + self.ice_bonus(g, k) + rime + run
    }

    pub(crate) fn rime_bonus(&self, g: &Game) -> i16 {
        self.ice
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                p.rezzed
                    && card(p.id).id == "rime"
                    && !crate::rig::hosts::suppressed(g, (self.id, true, *i))
            })
            .count() as i16
    }

    /// Only modifiers printed on the host disappear under Hush. Run effects,
    /// other ice and hosted programs modify the resulting strength separately.
    pub(crate) fn ice_bonus(&self, g: &Game, k: usize) -> i16 {
        let p = &self.ice[k];
        let boosted = if p.advancement > 0 && !crate::rig::fire::blank(g, self.id) {
            2 * self
                .root
                .iter()
                .filter(|q| q.rezzed && card(q.id).id == "isaac_liberdade")
                .count() as i16
        } else {
            0
        };
        let boosted = boosted
            - g.rig
                .pieces
                .iter()
                .filter(|q| card(q.id).id == "the_tungsten_tailor")
                .count() as i16;
        let boosted = boosted
            + 2 * i16::from(
                g.delayed
                    .lockdown
                    .is_some_and(|id| card(id).id == "next_activation_command"),
            );
        if crate::rig::hosts::attached(g, (self.id, true, k), "hush") {
            return boosted;
        }
        boosted + self.host_bonus(g, k)
    }

    /// Strength from the ice's own active text. Encounter effects and
    /// other sources survive a change of suppression on this host.
    pub(crate) fn host_bonus(&self, g: &Game, k: usize) -> i16 {
        let p = &self.ice[k];
        match card(p.id).id.as_str() {
            "bathynomus" if self.id == "archives" => 3,
            "boto" if g.points[0].max(g.points[1]) >= 4 => 2,
            "capacitor" if g.tags > 0 => 2,
            "hagen" => {
                -(g.rig
                    .pieces
                    .iter()
                    .filter(|q| has_subtype(card(q.id), "icebreaker"))
                    .count() as i16)
            }
            "scatter_field" if self.ice.len() == 1 => 4,
            _ => p.printed_bonus(self.id.starts_with("remote")),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Origin {
    Hq(usize),
    Archives(usize),
    Rd(usize),
    SetAside,
}

// Keep the caller with the payment and replacement decision. A prompt
// opened by a listener cannot be used to infer what to do next.
#[derive(Debug, Clone, Copy)]
enum Caller {
    Ordinary,
    Ob,
    Synapse,
    Agenda(crate::corp::agendas::Placement),
    Encounter(CardId),
    Detached(CardId, Phase),
    Eminent,
    Operation,
    Chain(CardId, u8),
    Teia,
    Epiphany,
    Mercia(Site),
    Split(SplitRez),
    Warm(roots::turn::warm::SourceCard),
    Vaporframe { on_trash: bool },
}

#[derive(Debug, Clone)]
struct Pending {
    id: CardId,
    origin: Origin,
    caller: Caller,
    free: bool,
    split_discount: i16,
    site: usize,
    ice: bool,
    // Preserve the parent through voluntary replacement decisions.
    basic: bool,
    // Original row indices. Mandatory replacements precede voluntary picks.
    trash: Vec<usize>,
}

impl Pending {
    fn row<'a>(&self, servers: &'a Servers) -> &'a [Installed] {
        let s = &servers.sites[self.site];
        if self.ice { &s.ice } else { &s.root }
    }

    fn affordable(&self, g: &Game) -> bool {
        self.free
            || !self.ice
            || funding::affordable(
                g,
                (self.row(&g.servers).len() - self.trash.len()) as i16
                    - self.split_discount
                    - self.install_discount(g),
            )
    }

    fn install_discount(&self, g: &Game) -> i16 {
        if matches!(self.origin, Origin::SetAside)
            && g.resolving
                .is_some_and(|id| card(id).id == "secure_and_protect")
        {
            3
        } else {
            i16::from(matches!(self.caller, Caller::Mercia(_)))
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Teia {
    Offer(&'static str),
    NoScore(&'static str),
    Spent,
}

#[derive(Debug, Clone)]
pub struct Servers {
    pub sites: Vec<Server>,
    pub(crate) installed_count: u32,
    last_remote: usize,
    pending: Option<Pending>,
    payment: Option<Box<funding::Payment>>,
    teia: Option<(u32, Teia)>,
    pub(crate) prompt: Option<roots::Prompt>,
    pub(crate) rez_offer: Option<Site>,
    pub(crate) rez_resume: Option<Phase>,
    pub(crate) mic: Option<crate::game::WindowTiming>,
    pub(crate) bioroid_lock: Option<u32>,
    pub(crate) first_faction_trash: Option<u32>,
    pub(crate) drago: Option<crate::game::Phase>,
    pub(crate) hafrun_disable: bool,
    pub(crate) wave_search: bool,
    pub(crate) barrier_source: Option<(bool, usize)>,
    pub(crate) nihilo: Option<Site>,
    pub(crate) clone_power: u8,
    pub(crate) double_turn: Option<u32>,
    pub(crate) hq_install_turn: Option<u32>,
    root_installs: Vec<(&'static str, u32)>,
    pub(crate) holo_used: Option<u32>,
    pub(crate) first_run: Option<u32>,
    pub(crate) first_archives: Option<u32>,
    pub(crate) last_success: Vec<(&'static str, u32)>,
    pub(crate) installed_trash: Option<u32>,
    pub(crate) removed: Vec<CardId>,
    calvin_used: Vec<(&'static str, u32)>,
    // HQ selection for a trash-triggered install, including outside a run.
    pub(crate) vaporframe: Option<usize>,
    // Agenda copy in a score area, plus the window or breach to resume.
    pub(crate) agenda: Option<(CardId, Phase)>,
    // Use stable server names because a final payout can remove a remote.
    pub(crate) plutus: Option<CardId>,
    pub(crate) agenda_turn: Option<u32>,
    pub(crate) skip_discard_turn: Option<u32>,
    pub(crate) score_lock_turn: Option<u32>,
    pub(crate) added_archives: Option<u32>,
    pub(crate) witches: Vec<usize>,
}

impl Default for Servers {
    fn default() -> Self {
        let sites = ["hq", "rd", "archives"]
            .into_iter()
            .map(|id| Server {
                id,
                ice: vec![],
                root: vec![],
            })
            .collect();
        Self {
            sites,
            installed_count: 0,
            last_remote: 0,
            pending: None,
            payment: None,
            teia: None,
            prompt: None,
            rez_offer: None,
            rez_resume: None,
            mic: None,
            bioroid_lock: None,
            first_faction_trash: None,
            drago: None,
            hafrun_disable: false,
            wave_search: false,
            barrier_source: None,
            nihilo: None,
            clone_power: 0,
            double_turn: None,
            hq_install_turn: None,
            root_installs: Vec::new(),
            holo_used: None,
            first_run: None,
            first_archives: None,
            last_success: Vec::new(),
            installed_trash: None,
            removed: Vec::new(),
            calvin_used: Vec::new(),
            vaporframe: None,
            agenda: None,
            plutus: None,
            agenda_turn: None,
            skip_discard_turn: None,
            score_lock_turn: None,
            added_archives: None,
            witches: Vec::new(),
        }
    }
}

impl Servers {
    pub(crate) fn detached_install(&self) -> Option<Phase> {
        match self.pending.as_ref()?.caller {
            Caller::Detached(_, resume) => Some(resume),
            _ => None,
        }
    }

    pub(crate) fn teia_replacing(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| matches!(p.caller, Caller::Teia))
    }

    pub(crate) fn agenda_replacing(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| matches!(p.caller, Caller::Agenda(_)))
    }

    // Only one agenda can occupy a remote. Tracking its server keeps the
    // restriction intact when a neighboring upgrade is trashed.
    pub(crate) fn teia_no_score(&self, site: Site, serial: u32) -> bool {
        !site.1
            && matches!(self.teia, Some((turn, Teia::NoScore(server))) if turn == serial && server == site.0)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Server> {
        self.sites.iter()
    }
    pub fn ice_count(&self) -> usize {
        self.iter().map(|s| s.ice.len()).sum()
    }

    pub fn replacement_id(&self) -> Option<CardId> {
        if let Some(payment) = &self.payment {
            return self.get(payment.source()).map(|p| p.id);
        }
        self.pending.as_ref().map(|p| p.id)
    }

    pub(crate) fn replacement_source(&self) -> Option<crate::tensor::focus::Source> {
        use crate::tensor::focus::Source;
        if let Some(payment) = &self.payment {
            return Some(Source::Site(payment.source()));
        }
        let p = self.pending.as_ref()?;
        match p.origin {
            Origin::Hq(i) => Some(Source::Hq(i)),
            Origin::Archives(i) => Some(Source::Archive(i)),
            Origin::SetAside if matches!(p.caller, Caller::Ob) => Some(Source::Held),
            Origin::SetAside => Some(Source::Recovered),
            Origin::Rd(_) => Some(Source::Deck),
        }
    }

    pub fn agenda_id(&self) -> Option<CardId> {
        self.agenda.map(|(id, _)| id)
    }

    pub fn replacement_focus(&self, g: &Game) -> Value {
        if let Some(face) = funding::focus(g) {
            return face;
        }
        let mut face = Self::focus(self.replacement_id());
        if let Some(Origin::Archives(i)) = self.pending.as_ref().map(|p| p.origin)
            && !g.archives_public[i]
        {
            face["facedown"] = json!(true);
        }
        if let Some(n) = self.replacement_id().and_then(|id| requirement(g, id)) {
            face["advancement"] = json!(n);
        }
        face
    }

    pub fn agenda_focus(&self) -> Value {
        Self::focus(self.agenda_id())
    }

    fn focus(id: Option<CardId>) -> Value {
        let Some(id) = id else {
            return Value::Null;
        };
        let c = card(id);
        let mut face = json!({"id":c.id});
        if let Some(n) = c.advancement {
            face["advancement"] = json!(n);
        }
        face
    }

    pub fn get(&self, (server, ice, index): Site) -> Option<&Installed> {
        let s = self.sites.iter().find(|s| s.id == server)?;
        if ice {
            s.ice.get(index)
        } else {
            s.root.get(index)
        }
    }

    pub fn get_mut(&mut self, (server, ice, index): Site) -> Option<&mut Installed> {
        let s = self.sites.iter_mut().find(|s| s.id == server)?;
        if ice {
            s.ice.get_mut(index)
        } else {
            s.root.get_mut(index)
        }
    }

    /// Call only after validating a root address in the current menu.
    /// Keep a protected server alive even when its last root card leaves.
    pub(crate) fn remove_root(&mut self, (server, ice, index): Site, cleanup: bool) -> Installed {
        debug_assert!(!ice);
        let n = self.sites.iter().position(|s| s.id == server).unwrap();
        let s = &mut self.sites[n];
        let old = s.root.remove(index);
        if cleanup && n >= 3 && s.root.is_empty() && s.ice.is_empty() {
            self.sites.remove(n);
        }
        old
    }

    pub fn projection(&self, g: &Game, viewer: Option<Side>) -> Value {
        self.sites
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let rime = s.rime_bonus(g);
                let row = |cards: &[Installed]| -> Value {
                    cards
                        .iter()
                        .enumerate()
                        .map(|(k, p)| {
                            let mut face = p.projection(i >= 3, viewer);
                            if !p.rezzed && !p.faceup() && viewer == Some(Side::Runner) {
                                return face;
                            }
                            if let Some(n) = p.requirement(g, s.id) {
                                face["advancement"] = json!(n);
                            }
                            let c = card(p.id);
                            if p.rezzed
                                && c.kind == Kind::Ice
                                && crate::rig::hosts::attached(g, (s.id, true, k), "hush")
                            {
                                face["subs"] = json!(vec![[0, 0]; usize::from(c.printed.rows)]);
                            } else if p.rezzed && c.id == "winchester" && s.id == "hq" {
                                face["subs"] = json!(vec![[0, 0]; 3]);
                            }
                            if c.kind == Kind::Ice {
                                face["strength"] = json!(s.ice_strength(g, k, rime));
                                if let Some(run) = &g.run
                                    && (!run.thunderbolt.is_empty() || !run.starlit.is_empty())
                                    && !crate::rig::hosts::attached(g, (s.id, true, k), "hush")
                                {
                                    for _ in 0..run.extra_rows(p.instance) {
                                        face["subs"].as_array_mut().unwrap().push(json!([0, 0]));
                                    }
                                }
                            }
                            face
                        })
                        .collect()
                };
                json!({"id":s.id,"ice":row(&s.ice),"root":row(&s.root)})
            })
            .collect()
    }
}

pub(crate) fn has_subtype(c: &Card, name: &str) -> bool {
    c.subtypes.iter().any(|s| s == name)
}

pub fn requirement(g: &Game, id: CardId) -> Option<u8> {
    let c = card(id);
    match c.id.as_str() {
        "blood_in_the_water" => Some(g.hand(Side::Runner).len() as u8),
        "freedom_of_information" => Some(c.advancement?.saturating_sub(g.tags)),
        "regulatory_capture" => Some(c.advancement?.saturating_sub(g.bad_pub.min(4))),
        "ontological_dependence" => Some(c.advancement?.saturating_sub(g.core)),
        _ => c.advancement,
    }
}

// Uniqueness checks physical rezzed copies, not sources of active
// abilities. Blanking text changes neither the print nor its unique flag.
// By induction there is at most one older rezzed copy of this print.
fn previous_unique(g: &Game, site: Site, id: CardId) -> Option<Site> {
    if !card(id).unique {
        return None;
    }
    g.servers.iter().find_map(|s| {
        let row = if site.1 { &s.ice } else { &s.root };
        row.iter().enumerate().find_map(|(i, p)| {
            let old = (s.id, site.1, i);
            (old != site && p.id == id && p.rezzed).then_some(old)
        })
    })
}

pub(crate) fn retire_ice(g: &mut Game, mut site: Site) -> Result<Site, &'static str> {
    let id = g.servers.get(site).ok_or("Missing rezzed ice")?.id;
    if let Some(old) = previous_unique(g, site, id) {
        // Once the Runner has reached the breach there is no remaining
        // ice position to resume. Even if uninstall removes the entire
        // remote, finish the rez and its parent effects before the
        // access queue checks for another card or ends the run.
        if g.run.as_ref().is_some_and(|r| {
            r.encounter.is_some()
                || r.server == old.0 && r.server != site.0 && !(r.in_breach() && r.position == 0)
        }) {
            return Err("Unsupported nested removal of unique ice");
        }
        roots::archive_installed(g, old);
        if let Some(r) = &mut g.run {
            crate::encounter::detach_ice(r, old.0, &[old.2]);
        }
        if old.0 == site.0 && old.2 < site.2 {
            site.2 -= 1;
        }
    }
    Ok(site)
}

pub(crate) fn after_ice_rez(g: &mut Game, site: Site) -> Result<(), &'static str> {
    roots::rez::single(g, site, roots::rez::AfterRez::Priority)
}

pub(crate) fn trust_rez(g: &Game) -> bool {
    g.phase == Phase::Effect
        && g.resolving
            .is_some_and(|id| card(id).id == "trust_operation")
}

pub(crate) fn supported_ice(id: CardId) -> Result<(), &'static str> {
    #[cfg(feature = "catalog-probe")]
    if crate::catalog_probe::is_ice(id) {
        return Ok(());
    }
    let c = card(id);
    if !matches!(
        c.id.as_str(),
        "bran_1_0"
            | "stavka"
            | "anvil"
            | "akhet"
            | "rime"
            | "bathynomus"
            | "lionsmane"
            | "m_i_c"
            | "capacitor"
            | "sandstone"
            | "ivik"
            | "empiricist"
            | "hagen"
            | "ezam"
            | "f2p"
            | "lamplighter"
            | "loot_box"
            | "bumi_1_0"
            | "winchester"
            | "flywheel"
            | "jaguarundi"
            | "grubber"
            | "tocsin"
            | "diviner"
            | "karuna"
            | "palisade"
            | "tithe"
            | "whitespace"
            | "funhouse"
            | "ping"
            | "pharos"
            | "ballista"
            | "starlit_knight"
            | "piranhas"
            | "sleipnir"
            | "envelopment"
            | "anemone"
            | "syailendra"
            | "afshar"
            | "kessleroid"
            | "semak_samun"
            | "event_horizon"
            | "virtual_service_agent"
            | "flyswatter"
            | "maskirovka"
            | "hakarl_1_0"
            | "reverb"
            | "doomscroll"
            | "scatter_field"
            | "tree_line"
            | "tatu_bola"
            | "phoneutria"
            | "boto"
            | "n_pot"
            | "mestnichestvo"
            | "hafrun"
            | "drafter"
            | "ansel_1_0"
            | "ansel_2_0"
            | "colossus"
            | "hammer"
            | "knowledge_seeker"
            | "paywall"
            | "congratulations"
            | "vertigo"
            | "vasilisa"
            | "attini"
            | "gold_farmer"
            | "pulse"
            | "vampyronassa"
            | "sorocaban_blade"
            | "tyr"
            | "lycian_multi_munition"
            | "descent"
            | "trebuchet"
            | "seraph"
            | "biawak"
            | "vicsek"
            | "saisentan"
            | "engram_flush"
            | "konjin"
            | "cloud_eater"
            | "mycoweb"
            | "tributary"
            | "wave"
            | "bloop"
            | "echo"
            | "lethe"
            | "valentao"
            | "unsmiling_tsarevna"
            | "ablative_barrier"
            | "klevetnik"
            | "logjam"
    ) {
        return Err("Unsupported ice rez");
    }
    Ok(())
}

pub(crate) fn check_ice_rez(g: &Game, id: CardId) -> Result<(), &'static str> {
    supported_ice(id)?;
    let c = card(id);
    // Trust Operation waives all costs, including the optional
    // forfeit discount, Bloop's harmonic and both liability choices.
    if trust_rez(g) {
        return Ok(());
    }
    if c.id == "biawak"
        && !matches!(g.phase, Phase::Agenda | Phase::ApproachIce)
        && crate::corp::can_forfeit(g)
    {
        return Err("Unsupported nested Biawak forfeit choice");
    }
    if c.id == "bloop" && !matches!(g.phase, Phase::ApproachIce | Phase::Agenda) {
        return Err("Unsupported nested Bloop derez cost");
    }
    if matches!(c.id.as_str(), "valentao" | "piranhas")
        && g.tags > 0
        && !matches!(g.phase, Phase::ApproachIce | Phase::Agenda)
    {
        return Err("Unsupported nested liability rez cost");
    }
    Ok(())
}

/// The price is quoted even when resolving the chosen rez is unsupported.
pub(crate) fn ice_rez_condition(g: &Game, id: CardId) -> bool {
    card(id).id != "bloop"
        || g.servers
            .iter()
            .flat_map(|s| &s.ice)
            .any(|p| p.rezzed && has_subtype(card(p.id), "harmonic"))
}

pub(crate) fn ice_fee(g: &Game, id: CardId, extra: i16) -> Option<i16> {
    ice_price(g, id, extra, None)
}

// Already-installed copies may have a host effect before their first rez.
// A newly installed copy from HQ, Archives or R&D has no hosted programs.
pub(crate) fn installed_ice_fee(g: &Game, site: Site, extra: i16) -> Option<i16> {
    let p = g.servers.get(site)?;
    ice_price(g, p.id, extra, Some((site, p)))
}

fn ice_price(
    g: &Game,
    id: CardId,
    extra: i16,
    installed: Option<(Site, &Installed)>,
) -> Option<i16> {
    let suppressed = installed.is_some_and(|(site, _)| crate::rig::hosts::suppressed(g, site));
    if !suppressed && !ice_rez_condition(g, id) {
        return None;
    }
    let c = card(id);
    let code_gate =
        |site, p: &Installed| crate::rig::programs::installed_type(g, site, p, "code gate");
    let defenses = || g.servers.iter().flat_map(|s| s.ice.iter());
    let reduction = match c.id.as_str() {
        _ if suppressed => 0,
        "ivik" => g
            .servers
            .iter()
            .map(|s| {
                s.ice
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| p.rezzed && code_gate((s.id, true, *i), p))
                    .count()
            })
            .sum::<usize>() as i16,
        "reverb" => defenses().filter(|p| !p.rezzed).count() as i16 - 1,
        _ => 0,
    };
    let surcharge = g
        .rig
        .active(g.serial)
        .filter(|(_, p)| match card(p.id).id.as_str() {
            "fransofia_ward" => true,
            "cats_cradle" => installed.map_or_else(
                || has_subtype(c, "code gate"),
                |(site, p)| code_gate(site, p),
            ),
            _ => false,
        })
        .count() as i16;
    // A run-wide rez modifier follows the run through nested effects,
    // including installs on a server other than the attacked one.
    let run_tax = if g.run.is_some() && g.resolving.is_some_and(|id| card(id).id == "tread_lightly")
    {
        3
    } else {
        0
    };
    let fee = (c.cost? + extra + surcharge + run_tax - reduction).max(0);
    let discount = if !suppressed && c.id == "biawak" && crate::corp::can_forfeit(g) {
        10
    } else {
        0
    };
    let available = g.credits[0] + discount;
    (available >= fee
        || installed
            .map(|(site, _)| site.0)
            .or_else(|| g.run.as_ref().map(|r| r.server))
            .is_some_and(|server| roots::grid_funds(g, server) >= fee - available))
    .then_some(fee)
}

fn remote_limit(identity: &str) -> usize {
    match identity {
        crate::identity::EARTH => 1,
        "a_teia_ip_recovery" => 2,
        _ => usize::MAX,
    }
}

fn can_create(g: &Game) -> bool {
    g.servers.sites.len() - 3 < remote_limit(crate::identity::corp(g))
}

/// Direct Access has finished its shuffle decision. Both identities
/// return before the Corp chooses which servers to keep, even on decline.
pub(crate) fn unblank(g: &mut Game) -> bool {
    let id = g.identities[0];
    let limit = remote_limit(&card(id).id);
    if limit == usize::MAX {
        return false;
    }
    let overflow = g.servers.sites.len() - 3 > limit;
    if overflow {
        g.identity.remotes = Some(KeepRemotes { first: None });
        g.phase = Phase::Identity;
        g.side = Side::Corp;
    }
    reactions::immediate(g, "unblanked", id);
    overflow
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeepRemotes {
    first: Option<&'static str>,
}

impl KeepRemotes {
    pub(crate) fn choices(self, g: &Game) -> impl Iterator<Item = Action> + '_ {
        g.servers
            .iter()
            .skip(3)
            .filter(move |s| Some(s.id) != self.first)
            .map(|s| Action {
                kind: "choice",
                mode: Some(s.id),
                purpose: Some("targetServer"),
                ..Action::default()
            })
    }

    pub(crate) fn keep(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        if !self.choices(g).any(|choice| choice == a) {
            return Err("Invalid remote to keep");
        }
        if self.first.is_none() && remote_limit(crate::identity::corp(g)) == 2 {
            g.identity.remotes = Some(Self { first: a.mode });
            return Ok(());
        }

        // No card moves before the last pick. Snapshot in server order
        // with roots before ice. Each uninstall shifts the next slot to 0.
        let lost: Vec<_> = g
            .servers
            .iter()
            .skip(3)
            .filter(|s| Some(s.id) != self.first && Some(s.id) != a.mode)
            .map(|s| (s.id, s.root.len(), s.ice.len()))
            .collect();
        crate::rig::hosts::lose_programs(
            g,
            lost.iter()
                .flat_map(|&(server, _, n)| (0..n).map(move |slot| (server, slot))),
        );

        // Game trash pays no Runner costs, ignores trash prohibitions and
        // reserves no player's first trash. Intrinsic runnerTrash abilities
        // still join the same window in Archives, but resolve inertly.
        let mut window = Window::new("trash", Phase::Trigger, |g| {
            g.identity.remotes = None;
            crate::effects::finish(g);
            Ok(())
        });
        for (server, roots, ice) in lost {
            for (is_ice, count) in [(false, roots), (true, ice)] {
                for _ in 0..count {
                    let old = roots::archive_installed(g, (server, is_ice, 0));
                    if reactions::triggers(old.id).trash {
                        let source = Source::archive(g, g.discard[0].len() - 1)?;
                        window.push(source, "trash", |g, _| reactions::resume(g));
                    }
                }
            }
        }
        window.start(g)
    }
}

fn location(c: &Card, server: &str) -> bool {
    let central = matches!(server, "hq" | "rd" | "archives");
    match (c.kind, c.id.as_str()) {
        (Kind::Agenda | Kind::Asset, _)
        | (_, "tranquility_home_grid" | "la_costa_grid" | "zato_city_grid" | "tucana") => !central,
        (_, "the_red_room") => central,
        (_, "flagship") => matches!(server, "hq" | "rd"),
        _ => true,
    }
}

pub(crate) fn can_install(g: &Game, id: CardId) -> bool {
    g.servers.iter().any(|s| teia_eligible(id, s.id)) || can_install_new(g, id)
}

pub(crate) fn can_install_new(g: &Game, id: CardId) -> bool {
    can_create(g) && teia_eligible(id, "new")
}

/// Even an unaffordable ice destination remains in the menu. The Corp may
/// trash existing ice during the subsequent replacement decision.
pub fn quotes(g: &Game, play: Action, out: &mut Vec<Action>) {
    let Some(id) = play.id else { return };
    let c = card(id);
    let mut offer = |server: &'static str, depth: usize| {
        if location(c, server) {
            out.push(Action {
                server: Some(server),
                credit_cost: Some(if c.kind == Kind::Ice { depth as i16 } else { 0 }),
                ..play
            });
        }
    };
    for s in g.servers.iter() {
        offer(s.id, s.ice.len());
    }
    if can_create(g) {
        offer("new", 0);
    }
}

/// The copy stays in its original pile through all replacement decisions.
pub fn install(g: &mut Game, a: Action) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Ordinary)
}

pub(crate) fn ob_install(g: &mut Game, a: Action) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Ob)
}

pub(crate) fn synapse_install(g: &mut Game, a: Action) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Synapse)
}

pub(crate) fn agenda_install(
    g: &mut Game,
    a: Action,
    parent: crate::corp::agendas::Placement,
) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Agenda(parent))
}

pub(crate) fn encounter_install(
    g: &mut Game,
    source: CardId,
    a: Action,
) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Encounter(source))
}

pub(crate) fn begin_eminent(g: &mut Game, a: Action) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Eminent)
}

pub(crate) fn operation_install(g: &mut Game, a: Action) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Operation)
}

pub(crate) fn epiphany_install(g: &mut Game, a: Action) -> Result<(), &'static str> {
    install_from_pile(g, a, Caller::Epiphany)
}

fn install_from_pile(g: &mut Game, a: Action, caller: Caller) -> Result<(), &'static str> {
    let teia = matches!(caller, Caller::Teia);
    let mercia = matches!(caller, Caller::Mercia(_));
    let vaporframe = matches!(caller, Caller::Vaporframe { .. });
    let effect = matches!(caller, Caller::Operation | Caller::Chain(..));
    let subroutine = matches!(caller, Caller::Encounter(_) | Caller::Detached(..));
    let barrier =
        matches!(g.phase, Phase::IceRez | Phase::Agenda) && g.servers.barrier_source.is_some();
    let reanimation = g.phase == Phase::Effect
        && g.resolving
            .is_some_and(|id| card(id).id == "reanimation_protocol");
    let eminent = matches!(caller, Caller::Eminent);
    let windowed = vaporframe
        || effect
        || subroutine
        || eminent
        || matches!(
            caller,
            Caller::Ob | Caller::Synapse | Caller::Epiphany | Caller::Agenda(_) | Caller::Warm(_)
        );
    let archives_operation = g.phase == Phase::Effect
        && g.resolving.is_some_and(|id| {
            matches!(
                card(id).id.as_str(),
                "retirement_plan" | "kakurenbo" | "trust_operation"
            )
        });
    let use_click =
        !teia && !subroutine && !barrier && !matches!(g.phase, Phase::Effect | Phase::Identity);
    let basic =
        (use_click && g.phase == Phase::Action) || (teia && reactions::current(g, "install"));
    let held = g.identity.ob.and_then(|p| p.held);
    let (origin, source) = match (a.hand, a.stack_slot, a.archives) {
        (Some(i), None, None) => (Origin::Hq(i), g.deal.corp.hand.get(i).copied()),
        (None, Some(i), None)
            if crate::corp::agendas::research::free(g)
                || crate::corp::agendas::dividends::free(g)
                || ((g.phase == Phase::Identity
                    || (g.phase == Phase::Effect && g.servers.agenda.is_some()))
                    && i < 3) =>
        {
            (Origin::Rd(i), g.deal.corp.deck.get(i).copied())
        }
        (None, None, Some(i))
            if subroutine
                || barrier
                || reanimation
                || archives_operation
                || crate::corp::agendas::powers(g)
                || crate::corp::agendas::dividends::free(g)
                || (g.phase == Phase::Effect
                    && g.servers
                        .agenda_id()
                        .is_some_and(|id| card(id).id == "hybrid_release")) =>
        {
            (Origin::Archives(i), g.discard[0].get(i).copied())
        }
        (None, None, None) if held.is_some() && g.phase == Phase::Identity => {
            (Origin::SetAside, held)
        }
        (None, None, None) if g.phase == Phase::Effect && g.effect.recovered.is_some() => {
            (Origin::SetAside, g.effect.recovered)
        }
        _ => return Err("Missing Corp installation source"),
    };
    let id = source.ok_or("Invalid Corp installation source")?;
    if basic && !matches!(origin, Origin::Hq(_)) {
        return Err("Expected basic Corp installation from HQ");
    }
    let c = card(id);
    let dest =
        (if teia { a.fixed_server } else { a.server }).ok_or("Missing install destination")?;
    if g.side != Side::Corp
        || (use_click && g.clicks[0] == 0)
        || a.id != Some(id)
        || !location(c, dest)
        || g.servers.pending.is_some()
    {
        return Err("Invalid Corp installation");
    }
    if !matches!(
        c.kind,
        Kind::Agenda | Kind::Ice | Kind::Upgrade | Kind::Asset
    ) {
        return Err("Not a Corp install");
    }
    if !windowed
        && installs::identity(g) == Some(reactions::Install::Bangun)
        && c.kind == Kind::Agenda
        && (g.resolving.is_some() || subroutine)
    {
        return Err("Unsupported Bangun install during another effect");
    }
    let ice = c.kind == Kind::Ice;
    let (site, fee) = if dest == "new" {
        if !can_create(g) || g.servers.last_remote >= REMOTES.len() {
            return Err("Remote limit reached");
        }
        (g.servers.sites.len(), 0)
    } else {
        let i = g
            .servers
            .iter()
            .position(|s| s.id == dest)
            .ok_or("Unknown server")?;
        let s = &g.servers.sites[i];
        (i, if ice { s.ice.len() as i16 } else { 0 })
    };
    let free = teia
        || matches!(caller, Caller::Synapse)
        || crate::corp::agendas::powers(g)
        || crate::corp::agendas::research::free(g)
        || crate::corp::agendas::dividends::free(g)
        || vaporframe
        || held.is_some()
        || matches!(caller, Caller::Encounter(id) | Caller::Detached(id, _)
            if crate::encounter::row::install_free(&card(id).id))
        || g.resolving.is_some_and(|id| {
            matches!(
                card(id).id.as_str(),
                "key_performance_indicators" | "trust_operation"
            )
        });
    if reanimation && (!ice || !matches!(origin, Origin::Archives(_))) {
        return Err("Invalid Reanimation Protocol target");
    }
    if mercia && !ice {
        return Err("Invalid Mercia install target");
    }
    let discount = if matches!(origin, Origin::SetAside)
        && g.resolving
            .is_some_and(|id| card(id).id == "secure_and_protect")
    {
        3
    } else {
        i16::from(mercia)
    };
    let quote = (fee - discount).max(0);
    if !teia
        && !reanimation
        && !eminent
        && !crate::corp::agendas::research::ice_discount(g)
        && a.credit_cost != Some(if free { 0 } else { quote })
    {
        return Err("Invalid install quote");
    }
    if !basic
        && !windowed
        && crate::approach::barrier::install_parent(g).is_none()
        && !ice
        && roots::active(g, Some(dest), "tranquility_home_grid")
        && !g.servers.root_installs.contains(&(dest, g.serial))
        && ((matches!(origin, Origin::Rd(_)) || g.servers.agenda_id().is_some())
            && !crate::corp::agendas::research::free(g)
            || (!use_click && !subroutine && g.phase != Phase::Effect && held.is_none())
            || card(g.identities[0]).id == "a_teia_ip_recovery"
            || c.id == "stoke_the_embers"
            || installs::identity(g) == Some(reactions::Install::Bangun) && c.kind == Kind::Agenda)
    {
        return Err("Unsupported simultaneous Tranquility Home Grid installation");
    }
    if barrier
        && crate::approach::barrier::install_parent(g).is_none()
        && card(g.identities[0]).id == "a_teia_ip_recovery"
        && site >= 3
    {
        return Err("Unsupported A Teia installation during another effect");
    }
    if dest == "new" {
        let id = REMOTES[g.servers.last_remote].as_str();
        g.servers.last_remote += 1;
        g.servers.sites.push(Server {
            id,
            ice: vec![],
            root: vec![],
        });
    }
    if use_click {
        g.clicks[0] -= 1;
    }
    let mut pending = Pending {
        id,
        origin,
        caller,
        free,
        split_discount: if reanimation {
            10
        } else if eminent {
            5
        } else if crate::corp::agendas::research::ice_discount(g) {
            3
        } else {
            0
        },
        site,
        ice,
        basic,
        trash: Vec::new(),
    };
    if !ice {
        for (i, p) in g.servers.sites[site].root.iter().enumerate() {
            let old = card(p.id);
            if (c.kind != Kind::Upgrade && old.kind != Kind::Upgrade)
                || (has_subtype(c, "region") && has_subtype(old, "region"))
            {
                pending.trash.push(i);
            }
        }
    }
    if pending.trash.len() < pending.row(&g.servers).len() {
        g.servers.pending = Some(pending);
        g.phase = Phase::Replace;
    } else {
        finish(g, pending)?;
    }
    Ok(())
}

fn decline() -> Action {
    Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: Some("replace"),
        ..Action::default()
    }
}

pub fn replacements(g: &Game, out: &mut Vec<Action>) {
    if let Some(payment) = &g.servers.payment {
        return payment.options(out);
    }
    let Some(p) = &g.servers.pending else { return };
    let server = g.servers.sites[p.site].id;
    for (i, q) in p.row(&g.servers).iter().enumerate() {
        if !p.trash.contains(&i) {
            out.push(Action {
                kind: "select",
                purpose: Some("replace"),
                id: Some(q.id),
                site: Some((server, p.ice, i)),
                ..Action::default()
            });
        }
    }
    if p.affordable(g) {
        out.push(decline());
    }
}

pub fn replace(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.servers.payment.is_some() {
        if !funding::resume(g, a.contribution.ok_or("Missing install contribution")?)? {
            return Ok(());
        }
        let pending = g.servers.pending.take().ok_or("Missing funded install")?;
        g.phase = Phase::Response;
        return place(g, pending);
    }
    let p = g.servers.pending.as_ref().ok_or("Missing installation")?;
    let row = p.row(&g.servers);
    let n = row.len();
    let selected = match (a.kind, a.site) {
        ("choice", None) if a == decline() && p.affordable(g) => None,
        ("select", Some((server, ice, i)))
            if a.purpose == Some("replace")
                && server == g.servers.sites[p.site].id
                && ice == p.ice
                && i < n
                && a.id == Some(row[i].id)
                && !p.trash.contains(&i) =>
        {
            Some(i)
        }
        _ => return Err("Invalid install replacement"),
    };
    let mut pending = g.servers.pending.take().unwrap();
    if let Some(i) = selected {
        pending.trash.push(i);
        if pending.trash.len() < n {
            g.servers.pending = Some(pending);
            return Ok(());
        }
    }
    g.phase = Phase::Response;
    finish(g, pending)
}

fn finish(g: &mut Game, mut pending: Pending) -> Result<(), &'static str> {
    if pending.ice {
        let server = g.servers.sites[pending.site].id;
        // A replacement during approach can put new ice at the exact
        // address being vacated. Preserve the position for movement, but
        // never start an encounter with that new installation.
        let approaching = matches!(pending.caller, Caller::Synapse)
            || matches!(pending.caller, Caller::Ob)
                && g.identity
                    .ob
                    .is_some_and(|p| p.timing.resume == Phase::ApproachIce);
        if approaching
            && let Some(r) = &mut g.run
            && r.server == server
            && r.encounter.is_none()
            && let Some(slot) = r.position.checked_sub(1)
        {
            r.vacated |= pending.trash.contains(&slot);
        }
        if g.run.is_some() {
            crate::encounter::outer_install(g, server, &pending.trash);
        }
        if !pending.trash.is_empty() {
            crate::rig::hosts::edit_ice(g, server, &pending.trash, None);
        }
    }
    // Archive in selection order but remove back to front so every slot
    // continues to address the copy shown to the player.
    for &i in &pending.trash {
        let old = &pending.row(&g.servers)[i];
        if crate::reactions::ob_trash(g)
            .or(g.identity.ob)
            .is_some_and(|offer| offer.advances(old.instance))
        {
            g.reactions.archive_target(old.instance, g.discard[0].len());
        }
        // A resolving ability may install over its own source. Move its
        // address just as archive_installed does for an ordinary trash.
        g.reactions
            .selected_to_archives(old.instance, g.discard[0].len());
        g.bad_pub += old.returned_bad_pub(g, g.servers.sites[pending.site].id);
        g.archive_from_play(old.instance, old.id, old.rezzed || old.faceup());
    }
    pending.trash.sort_unstable();
    let discount = pending.install_discount(g);
    let s = &mut g.servers.sites[pending.site];
    let row = if pending.ice { &mut s.ice } else { &mut s.root };
    for &i in pending.trash.iter().rev() {
        if !pending.ice
            && let Some(r) = &mut g.run
        {
            r.leave_root(s.id, i);
        }
        row.remove(i);
    }
    // Split the discount only after replacements have committed. Retain
    // the physical source and destination through funding, just as for
    // Eminent Domain. A paid split resumes placement, never replacement.
    if pending.split_discount > 0 {
        if pending.split_discount == 5 {
            pending.trash.clear();
        }
        g.servers.pending = Some(pending);
        g.phase = Phase::Effect;
        return Ok(());
    }
    let fee = (row.len() as i16 - discount).max(0);
    if pending.ice && !pending.free && !funding::start(g, fee, None)? {
        g.servers.pending = Some(pending);
        g.phase = Phase::Replace;
        return Ok(());
    }
    place(g, pending)
}

// Replacement trashes have already committed before allocating credits.
// Resume only placement, without replaying trashes or charging another click.
fn place(g: &mut Game, pending: Pending) -> Result<(), &'static str> {
    use crate::run::AccessLocation;
    let s = &mut g.servers.sites[pending.site];
    let faceup = reactions::triggers(pending.id).printed_faceup;
    let row = if pending.ice { &mut s.ice } else { &mut s.root };
    let mut seen_hq = false;
    if let Some(run) = &mut g.run
        && run.moved_access.is_some()
        && let Some(from) = match pending.origin {
            Origin::Rd(i) => Some(AccessLocation::Rd(i)),
            Origin::Hq(i) => Some(AccessLocation::Hq(i)),
            Origin::Archives(i) => Some(AccessLocation::Archives(i)),
            Origin::SetAside => None,
        }
    {
        let instance = std::num::NonZeroU32::new(g.servers.installed_count + 1)
            .ok_or("Missing installation")?;
        run.move_access(from, AccessLocation::Installed(instance));
    }
    match pending.origin {
        Origin::Rd(slot) => {
            g.deal.corp.deck.remove(slot);
            if let Some(run) = &mut g.run {
                run.leave_rd(slot);
            }
            g.phase = Phase::Response;
            // Shared placement queues the printed reveal with the other
            // listeners after all replacement and funding choices are done.
            if !matches!(pending.caller, Caller::Epiphany | Caller::Agenda(_))
                && card(pending.id).id == "stoke_the_embers"
            {
                g.identity.top = Some(crate::identity::top::Stage::Reveal((
                    s.id,
                    false,
                    row.len(),
                )));
                g.phase = Phase::Identity;
            }
        }
        Origin::Hq(slot) => {
            if let Some(r) = &mut g.run {
                seen_hq = r.seen_hq(slot, pending.id);
                r.leave_hq(&[slot]);
            }
            g.reactions.hq_removed(slot);
            g.deal.corp.hand.remove(slot);
            g.servers.hq_install_turn = Some(g.serial);
        }
        Origin::Archives(slot) => {
            g.discard[0].remove(slot);
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), slot);
        }
        Origin::SetAside => g.effect.recovered = None,
    }
    if g.servers
        .agenda
        .is_some_and(|(_, resume)| resume == Phase::Access)
        && !g.effect.aside_access
        && let Some(r) = &mut g.run
        && r.access_server() == "archives"
        && r.adrian != Some(true)
        && r.flagship.is_none()
        && !pending.trash.is_empty()
    {
        // Both Poétri and a free rez of Ablative Barrier can install after
        // the initial flip. New Archives positions inherit their actual
        // visibility. Recount only after the current agenda's reactions.
        let n = pending.trash.len();
        r.remaining
            .extend(g.discard[0].len() - n..g.discard[0].len());
    }
    g.servers.installed_count += 1;
    row.push(Installed {
        instance: g.servers.installed_count,
        faceup_agenda: faceup,
        id: pending.id,
        rezzed: false,
        advancement: 0,
        credit: 0,
        power: 0,
        extra: Default::default(),
        serial: g.serial,
        seen: faceup
            || seen_hq
            || matches!(pending.caller, Caller::Synapse)
            || matches!(
                pending.caller,
                Caller::Agenda(crate::corp::agendas::Placement::Dividend { revealed: true })
            ),
    });
    let server = s.id;
    let placed = (server, pending.ice, row.len() - 1);
    let after = match pending.caller {
        Caller::Mercia(site) => Some(AfterInstall::Mercia(
            std::num::NonZeroU32::new(g.servers.get(site).ok_or("Missing Mercia")?.instance)
                .ok_or("Missing Mercia instance")?,
            std::num::NonZeroU32::new(g.servers.installed_count).ok_or("Missing Mercia ice")?,
        )),
        Caller::Split(next) => Some(AfterInstall::Split(
            next,
            std::num::NonZeroU32::new(g.servers.installed_count).ok_or("Missing split ice")?,
        )),
        Caller::Agenda(parent) => Some(AfterInstall::Agenda(
            parent,
            std::num::NonZeroU32::new(g.servers.installed_count).ok_or("Missing agenda install")?,
        )),
        Caller::Warm(source) => Some(AfterInstall::Warm(
            source,
            std::num::NonZeroU32::new(g.servers.installed_count)
                .ok_or("Missing Warm Reception installation")?,
        )),
        Caller::Vaporframe { on_trash: false } => Some(AfterInstall::Action),
        Caller::Vaporframe { on_trash: true } => {
            let hand = g.servers.vaporframe.take();
            if !matches!(pending.origin, Origin::Hq(i) if hand == Some(i)) {
                return Err("Changed Vaporframe installation");
            }
            Some(AfterInstall::Vaporframe(
                crate::reactions::trash_install_phase(g).ok_or("Missing trash install parent")?,
            ))
        }
        Caller::Synapse => {
            // No longer in HQ. Keep only the continuation while the install
            // listeners resolve, not a slot that now refers to another card.
            let offer = g.identity.synapse.take().ok_or("Missing Synapse offer")?;
            if !matches!(pending.origin, Origin::Hq(i) if offer.slot == Some(i)) {
                return Err("Changed Synapse install source");
            }
            Some(AfterInstall::Synapse(offer.resume))
        }
        Caller::Ob => {
            // The card remains set aside until replacement is complete.
            // Grid and Shelter then share a window before the free rez.
            let offer = g.identity.ob.take().ok_or("Missing Ob offer")?;
            if offer.held != Some(pending.id) {
                return Err("Missing Ob install");
            }
            Some(AfterInstall::Ob(
                offer,
                std::num::NonZeroU32::new(g.servers.installed_count)
                    .ok_or("Missing Ob instance")?,
            ))
        }
        Caller::Encounter(_) => Some(AfterInstall::Encounter),
        Caller::Detached(_, phase) => Some(AfterInstall::Detached(phase)),
        Caller::Eminent => Some(AfterInstall::Eminent(
            std::num::NonZeroU32::new(g.servers.installed_count).ok_or("Missing installation")?,
        )),
        Caller::Operation => Some(AfterInstall::Operation(
            std::num::NonZeroU32::new(g.servers.installed_count).ok_or("Missing installation")?,
        )),
        Caller::Chain(source, count) => Some(AfterInstall::Chain(source, count)),
        Caller::Epiphany => Some(AfterInstall::Action),
        Caller::Teia if pending.basic => Some(AfterInstall::Bonus),
        Caller::Ordinary if pending.basic => Some(AfterInstall::Action),
        _ => crate::approach::barrier::install_parent(g).map(AfterInstall::Rez),
    };
    if let Some(after) = after {
        if matches!(after, AfterInstall::Rez(_)) {
            // Never project the card now occupying the original slot.
            g.servers.barrier_source = None;
        }
        let from_hq = matches!(pending.origin, Origin::Hq(_));
        if !pending.ice
            && !g.effect.aside_access
            && let Some(run) = &mut g.run
            && run.in_breach()
            && run.access_server() == server
        {
            if run.include_root.is_some() {
                return Err("Overlapping breach inclusion decisions");
            }
            run.include_root = Some(Box::new(Inclusion {
                target: std::num::NonZeroU32::new(g.servers.installed_count)
                    .ok_or("Missing breached root")?,
                from_hq,
                after,
            }));
            g.side = Side::Runner;
            g.phase = Phase::AccessChoice;
            return Ok(());
        }
        return installs::placed(g, placed, pending.site, from_hq, after);
    }
    if installs::identity(g) == Some(reactions::Install::Bangun)
        && card(pending.id).kind == Kind::Agenda
    {
        g.identity.bangun = Some(placed);
        g.phase = Phase::Identity;
    }
    if !pending.ice
        && let Some(grid) = note_root(g, pending.site, pending.id)
    {
        roots::tranquility(g, grid);
    }
    if pending.site >= 3 && card(g.identities[0]).id == "a_teia_ip_recovery" {
        note_remote_install(
            g,
            server,
            pending.id,
            matches!(pending.caller, Caller::Teia),
        );
    }
    Ok(())
}

pub(crate) fn include_root(g: &mut Game, include: bool) -> Result<(), &'static str> {
    let placement = g
        .run
        .as_mut()
        .and_then(|r| r.include_root.take())
        .ok_or("Missing breach placement")?;
    let site =
        reactions::installed_site(g, placement.target).ok_or("Missing newly installed root")?;
    let run = g.run.as_mut().unwrap();
    if site.1 || !run.in_breach() || site.0 != run.access_server() {
        return Err("Changed breach root");
    }
    // Keep the current total fixed until the next access. Flagship and
    // Adrian can also prevent the Runner from accessing a new card.
    if include && run.flagship.is_none() && run.adrian != Some(true) {
        run.roots.push(site.2);
    }
    let server = g.servers.iter().position(|s| s.id == site.0).unwrap();
    g.phase = placement.after.phase();
    g.side = Side::Corp;
    installs::placed(g, site, server, placement.from_hq, placement.after)
}

fn note_remote_install(g: &mut Game, server: &'static str, id: CardId, bonus: bool) {
    if bonus {
        let restriction = if card(id).kind == Kind::Agenda {
            Teia::NoScore(server)
        } else {
            Teia::Spent
        };
        g.servers.teia = Some((g.serial, restriction));
    } else if let Some((turn, status)) = g.servers.teia
        && turn == g.serial
    {
        // Replacing a bonus agenda with another card removes the restriction.
        if matches!(card(id).kind, Kind::Agenda | Kind::Asset)
            && matches!(status, Teia::NoScore(target) if server == target)
        {
            g.servers.teia = Some((g.serial, Teia::Spent));
        }
    } else {
        offer_teia(g, server);
    }
}

fn offer_teia(g: &mut Game, server: &'static str) {
    let target = g
        .servers
        .iter()
        .skip(3)
        .find(|s| s.id != server)
        .map_or("new", |s| s.id);
    // The first remote install consumes the opportunity even with no
    // eligible follow-up and even if the Corp declines.
    let offer = g.deal.corp.hand.iter().any(|&id| teia_eligible(id, target));
    g.servers.teia = Some((
        g.serial,
        if offer {
            Teia::Offer(target)
        } else {
            Teia::Spent
        },
    ));
    if offer {
        g.phase = Phase::Teia;
    }
}

// An in-place swap also counts as an install. Record the first root even
// when its upgrade is not rezzed and let the caller resume after reactions.
pub(crate) fn note_root(g: &mut Game, index: usize, id: CardId) -> Option<Site> {
    let s = &g.servers.sites[index];
    if card(id).id == "calvin_b4l3y" {
        g.servers
            .calvin_used
            .retain(|&(name, turn)| name != s.id && turn == g.serial);
    }
    if g.servers.root_installs.contains(&(s.id, g.serial)) {
        return None;
    }
    crate::rig::resources::root_install(&mut g.rig, g.serial);
    g.servers
        .root_installs
        .retain(|&(_, turn)| turn == g.serial);
    g.servers.root_installs.push((s.id, g.serial));
    s.root
        .iter()
        .position(|p| {
            p.rezzed
                && reactions::on_install(p.id, reactions::InstallZone::Root, Side::Corp)
                    == Some(reactions::Install::Tranquility)
        })
        .map(|i| (s.id, false, i))
}

pub(crate) fn eminent_fee(g: &Game) -> Option<i16> {
    let p = g.servers.pending.as_ref()?;
    (p.split_discount == 5).then(|| {
        if p.ice {
            p.row(&g.servers).len() as i16
        } else {
            0
        }
    })
}

pub(crate) fn eminent_install(g: &mut Game) -> Result<(), &'static str> {
    eminent_fee(g).ok_or("Missing Eminent Domain install")?;
    let mut p = g.servers.pending.take().unwrap();
    p.split_discount = 0;
    p.free = true;
    finish(g, p)
}

pub(crate) fn split_install(g: &mut Game, next: SplitRez) -> Result<(), &'static str> {
    let mut p = g
        .servers
        .pending
        .take()
        .ok_or("Missing split installation")?;
    let source = match (next, p.split_discount, p.origin) {
        (SplitRez::Reanimation(_), 10, Origin::Archives(i)) => g.discard[0].get(i).copied(),
        (SplitRez::Tucana(_), 3, Origin::SetAside) => g.effect.recovered,
        _ => return Err("Invalid split installation"),
    };
    if !p.ice || source != Some(p.id) {
        return Err("Stale split installation");
    }
    p.caller = Caller::Split(next);
    place(g, p)
}

pub(crate) fn teia_eligible(id: CardId, server: &str) -> bool {
    let c = card(id);
    matches!(
        c.kind,
        Kind::Ice | Kind::Asset | Kind::Agenda | Kind::Upgrade
    ) && location(c, server)
}

// Keep the interrupted run out of the active prompt while the Corp
// chooses an optional installation and any replaced cards.
#[derive(Debug, Clone, Copy)]
pub(crate) enum AfterSwap {
    Mitra,
    Tatu,
    Yagi(roots::Prompt, crate::game::WindowTiming),
}

impl AfterSwap {
    fn phase(self) -> Phase {
        match self {
            Self::Mitra => Phase::ApproachIce,
            Self::Tatu => Phase::Movement,
            Self::Yagi(_, timing) => timing.resume,
        }
    }

    fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        g.side = Side::Runner;
        match self {
            Self::Mitra => return crate::reactions::resume(g),
            Self::Tatu => {
                // The credit gain follows the installation.
                g.credits[0] += 4;
                return crate::reactions::resume(g);
            }
            Self::Yagi(p, _) => {
                g.servers.prompt = Some(p);
                g.phase = Phase::RootChoice;
            }
        }
        Ok(())
    }
}

pub(crate) fn after_swap(
    g: &mut Game,
    site: Site,
    from_hq: bool,
    next: AfterSwap,
) -> Result<(), &'static str> {
    let index = g
        .servers
        .iter()
        .position(|s| s.id == site.0)
        .ok_or("Missing swap server")?;
    // The incoming copy is installed even though no ordinary payment or
    // replacement took place. Retain the caller through all nested installs.
    installs::placed(g, site, index, from_hq, AfterInstall::Swap(next))
}

fn resume_teia(g: &mut Game) -> Result<(), &'static str> {
    if reactions::current(g, "install") {
        return reactions::resume(g);
    }
    g.phase = Phase::Response;
    Ok(())
}

fn teia_pick(id: CardId, hand: usize, server: &'static str) -> Action {
    Action {
        kind: "select",
        purpose: Some("install"),
        hand: Some(hand),
        id: Some(id),
        fixed_server: Some(server),
        ..Action::default()
    }
}

fn teia_decline() -> Action {
    Action {
        purpose: Some("install"),
        ..decline()
    }
}

pub(crate) fn teia_options(g: &Game, out: &mut Vec<Action>) {
    let Some((_, Teia::Offer(server))) = g.servers.teia else {
        return;
    };
    for (hand, &id) in g.deal.corp.hand.iter().enumerate() {
        if teia_eligible(id, server) {
            out.push(teia_pick(id, hand, server));
        }
    }
    out.push(teia_decline());
}

pub(crate) fn teia_resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let Some((turn, Teia::Offer(server))) = g.servers.teia else {
        return Err("Missing A Teia install");
    };
    if g.phase != Phase::Teia || g.side != Side::Corp || turn != g.serial {
        return Err("Invalid A Teia window");
    }
    if a == teia_decline() {
        g.servers.teia = Some((turn, Teia::Spent));
        return resume_teia(g);
    }
    let hand = a.hand.ok_or("Missing A Teia slot")?;
    let &id = g.deal.corp.hand.get(hand).ok_or("Invalid A Teia slot")?;
    if !teia_eligible(id, server) || a != teia_pick(id, hand, server) {
        return Err("Invalid A Teia install");
    }
    install_from_pile(g, a, Caller::Teia)?;
    if g.phase == Phase::Teia {
        resume_teia(g)?;
    }
    Ok(())
}

pub(crate) fn advanceable(p: &Installed) -> bool {
    let c = card(p.id);
    c.kind == Kind::Agenda
        || matches!(
            c.id.as_str(),
            "akhet"
                | "cerebral_overwriter"
                | "charlotte_cacador"
                | "chekist_scion"
                | "clearinghouse"
                | "colossus"
                | "drago_ivanov"
                | "idiosyncresis"
                | "logjam"
                | "mestnichestvo"
                | "pharos"
                | "syailendra"
                | "tree_line"
                | "ubiquitous_vig"
                | "urtica_cipher"
                | "vladisibirsk_city_grid"
        )
}

// The basic advance action reads the active definition. Printed effects
// with their own filters use the underlying card's advanceable flag.
fn can_advance(g: &Game, site: Site, p: &Installed) -> bool {
    advanceable(p) && !(site.1 && crate::rig::hosts::attached(g, site, "hush"))
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Corp || g.clicks[0] == 0 || g.credits[0] < 1 {
        return;
    }
    for s in g.servers.iter() {
        for (ice, row) in [(true, &s.ice), (false, &s.root)] {
            for (i, p) in row.iter().enumerate() {
                if can_advance(g, (s.id, ice, i), p) {
                    out.push(Action {
                        kind: "advance",
                        id: Some(p.id),
                        site: Some((s.id, ice, i)),
                        credit_cost: Some(1),
                        ..Action::default()
                    });
                }
            }
        }
    }
}

pub fn advance(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let site = a.site.ok_or("Missing advancement target")?;
    let p = g.servers.get(site).ok_or("Missing advancement target")?;
    if g.side != Side::Corp
        || g.clicks[0] == 0
        || g.credits[0] < 1
        || a.id != Some(p.id)
        || !can_advance(g, site, p)
        || a.credit_cost != Some(1)
    {
        return Err("Invalid advancement");
    }
    // Match both occurrences before marking this copy. Built to Last
    // checks the counter total, Sacrifice Zone the first advance this turn.
    let identity = crate::identity::corp(g);
    let weyland = p.advancement == 0 && identity == "weyland_consortium_built_to_last";
    let sacrifice =
        card(p.id).id == "sacrifice_zone_expansion" && p.extra.last_advance != Some(g.serial);
    let p = g.servers.get_mut(site).unwrap();
    p.advancement = p.advancement.checked_add(1).ok_or("Too many counters")?;
    p.extra.last_advance = Some(g.serial);
    g.clicks[0] -= 1;
    g.credits[0] -= 1;
    if !weyland && !sacrifice {
        return Ok(());
    }
    let mut window = Window::new("advance", Phase::RootChoice, |g| {
        g.phase = Phase::Response;
        Ok(())
    });
    if weyland {
        window.push(Source::identity(g, Side::Corp), "advance", |g, _| {
            g.credits[0] += 2;
            reactions::resume(g)
        });
    }
    if sacrifice {
        window.push(Source::installed(g, site)?, "advance", |g, _| {
            roots::reaction_income(g, 3)
        });
    }
    window.start(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Registration, id};
    use crate::game::Phase;
    use std::collections::BTreeMap;

    fn position(hand: &[&str]) -> Game {
        let decks: BTreeMap<String, Registration> =
            serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
        let corp = decks["boosted-corp"].expand(Side::Corp).unwrap();
        let runner = decks["boosted-runner"].expand(Side::Runner).unwrap();
        let mut g = Game::new("install", &corp, &runner).unwrap();
        g.serial = 1;
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        g.deal.corp.hand = hand.iter().map(|key| id(key).unwrap()).collect();
        g
    }

    fn installs(g: &Game, hand: usize) -> Vec<Action> {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        menu.into_iter()
            .filter(|a| a.kind == "play" && a.hand == Some(hand))
            .collect()
    }

    fn chromatophores_board() -> Game {
        // Two identical ice installations. Only the one protecting HQ is hosted.
        let mut corp = position(&["bran_1_0", "bran_1_0", "whitespace"]);
        for server in ["hq", "rd", "archives"] {
            let play = installs(&corp, 0)
                .into_iter()
                .find(|a| a.server == Some(server))
                .unwrap();
            install(&mut corp, play).unwrap();
        }
        let mut g = crate::menu::test_game(Side::Runner, &["chromatophores", "cats_cradle"], 4, 12);
        g.servers = corp.servers;
        let mut menu = Vec::new();
        for kind in ["play", "select", "continue", "continue"] {
            g.actions(&mut menu);
            let a = menu
                .iter()
                .find(|a| a.kind == kind && (kind != "select" || a.site == Some(("hq", true, 0))))
                .unwrap();
            g.apply(*a).unwrap();
        }
        g
    }

    #[test]
    fn ivik_counts_rezzed_code_gates_by_installation_once() {
        let mut g = chromatophores_board();
        let ivik = id("ivik").unwrap();
        let host = ("hq", true, 0);
        g.servers.get_mut(("rd", true, 0)).unwrap().rezzed = true;
        g.servers.get_mut(("archives", true, 0)).unwrap().rezzed = true;
        g.credits[0] = 5;
        assert_eq!(ice_fee(&g, ivik, 0), None);
        g.servers.get_mut(host).unwrap().rezzed = true;
        assert_eq!(ice_fee(&g, ivik, 0), Some(5));
        // A printed code gate with the same hosted modifier still counts just once.
        g.servers.get_mut(host).unwrap().id = id("whitespace").unwrap();
        assert_eq!(ice_fee(&g, ivik, 0), Some(5));
    }

    #[test]
    fn cats_cradle_taxes_only_the_copy_hosting_chromatophores() {
        let mut g = chromatophores_board();
        let mut menu = Vec::new();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        // Decline the optional trash to finish installing the breaker.
        g.actions(&mut menu);
        let keep = menu.iter().find(|a| a.mode == Some("decline")).unwrap();
        g.apply(*keep).unwrap();
        g.credits[0] = 7;
        assert_eq!(installed_ice_fee(&g, ("hq", true, 0), 0), Some(7));
        assert_eq!(installed_ice_fee(&g, ("rd", true, 0), 0), Some(6));
        assert_eq!(ice_fee(&g, id("bran_1_0").unwrap(), 0), Some(6));
    }

    #[test]
    fn teia_filters_hq_preserves_copy_order_and_only_blocks_the_bonus_agenda() {
        let mut g = position(&[
            "diviner",
            "the_red_room",
            "offworld_office",
            "hedge_fund",
            "flagship",
            "offworld_office",
        ]);
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        let first = *installs(&g, 0).last().unwrap();
        g.apply(first).unwrap();
        assert_eq!(g.phase, Phase::Teia);
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let office = id("offworld_office").unwrap();
        assert_eq!(
            menu,
            [
                teia_pick(office, 1, "new"),
                teia_pick(office, 4, "new"),
                teia_decline()
            ]
        );
        assert!(g.apply(teia_pick(office, 1, "remote1")).is_err());
        g.apply(menu[1]).unwrap();
        assert_eq!((g.phase, g.clicks[0]), (Phase::Response, 2));
        let site = ("remote2", false, 0);
        g.servers.get_mut(site).unwrap().advancement = 4;
        g.actions(&mut menu);
        assert!(!menu.iter().any(|a| a.kind == "score"));
        let mut next_turn = g.clone();
        next_turn.serial += 2;
        next_turn.actions(&mut menu);
        assert!(menu.iter().any(|a| a.kind == "score"));
        g.phase = Phase::Action;
        let agenda = installs(&g, 1);
        assert_eq!(
            agenda.iter().map(|a| a.server.unwrap()).collect::<Vec<_>>(),
            ["remote1", "remote2"]
        );
        g.apply(agenda[1]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert!(!g.servers.teia_no_score(site, g.serial));
    }

    #[test]
    fn teia_follows_replacements_and_waives_ice_fees_in_the_other_remote() {
        let mut g = position(&["diviner", "tithe", "palisade", "whitespace"]);
        for _ in 0..2 {
            let first = *installs(&g, 0).last().unwrap();
            install(&mut g, first).unwrap();
        }
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.serial += 2;
        g.credits[0] = 1;
        let outer = installs(&g, 0)
            .into_iter()
            .find(|a| a.server == Some("remote1"))
            .unwrap();
        g.apply(outer).unwrap();
        assert_eq!(g.phase, Phase::Replace);
        g.apply(decline()).unwrap();
        assert_eq!((g.phase, g.credits[0], g.clicks[0]), (Phase::Teia, 0, 0));
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert_eq!(menu[0].fixed_server, Some("remote2"));
        g.apply(menu[0]).unwrap();
        assert_eq!(g.phase, Phase::Replace);
        g.actions(&mut menu);
        assert_eq!(menu[1], decline());
        g.apply(menu[1]).unwrap();
        assert_eq!(
            (g.phase, g.credits[0], g.clicks[0]),
            (Phase::Response, 0, 0)
        );
        assert_eq!(
            g.servers.get(("remote2", true, 1)).unwrap().id,
            id("whitespace").unwrap()
        );
    }

    #[test]
    fn teia_counts_the_first_remote_install_even_when_empty_or_declined() {
        for empty in [true, false] {
            let mut g = position(&["diviner", "palisade", "hedge_fund"]);
            g.identities[0] = id("a_teia_ip_recovery").unwrap();
            let central = installs(&g, 0)[0];
            g.apply(central).unwrap();
            assert_eq!(g.phase, Phase::Response);
            g.phase = Phase::Action;
            if !empty {
                g.deal.corp.hand.push(id("tithe").unwrap());
            }
            let remote = *installs(&g, 0).last().unwrap();
            g.apply(remote).unwrap();
            if !empty {
                assert_eq!(g.phase, Phase::Teia);
                g.apply(teia_decline()).unwrap();
            }
            assert_eq!(g.phase, Phase::Response);
            g.phase = Phase::Action;
            g.deal
                .corp
                .hand
                .extend([id("diviner").unwrap(), id("nico_campaign").unwrap()]);
            let next = *installs(&g, 1).last().unwrap();
            g.apply(next).unwrap();
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.servers.sites.len(), 5);
        }
    }

    #[test]
    fn region_replacement_is_mandatory_and_earth_station_limits_remote_creation() {
        let mut g = position(&["tranquility_home_grid", "la_costa_grid", "azef_protocol"]);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        let first = installs(&g, 0);
        assert_eq!(first.len(), 1);
        install(&mut g, first[0]).unwrap();
        let second = installs(&g, 0);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].server, Some("remote1"));
        install(&mut g, second[0]).unwrap();
        assert_eq!(g.discard[0], [id("tranquility_home_grid").unwrap()]);
        assert_eq!(g.servers.sites[3].root[0].id, id("la_costa_grid").unwrap());
        assert_eq!(installs(&g, 0).len(), 1);
        g.resolving = Some(id("direct_access").unwrap());
        assert_eq!(g.servers.sites.len() - 3, 1);
        let extra = installs(&g, 0)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        install(&mut g, extra).unwrap();
        assert_eq!(g.servers.sites.len() - 3, 2);
        assert!(unblank(&mut g));
        assert!(!can_create(&g));
    }

    #[test]
    fn sacrifice_is_public_and_earns_one_bonus_per_turn() {
        let mut g = position(&["sacrifice_zone_expansion"]);
        let first = installs(&g, 0)[0];
        install(&mut g, first).unwrap();
        let site = ("remote1", false, 0);
        let p = g.servers.get(site).unwrap();
        assert!(p.seen && !p.rezzed);
        assert_eq!(
            p.projection(true, Some(Side::Runner)),
            json!({"id":"sacrifice_zone_expansion","advancement":4})
        );
        let mut menu = vec![];
        options(&g, &mut menu);
        advance(&mut g, menu[0]).unwrap();
        assert_eq!(g.credits[0], 7);
        advance(&mut g, menu[0]).unwrap();
        assert_eq!(g.credits[0], 6);
        g.serial += 2;
        g.clicks[0] = 3;
        advance(&mut g, menu[0]).unwrap();
        assert_eq!(g.credits[0], 8);
        assert_eq!(g.servers.get(site).unwrap().advancement, 3);
    }

    #[test]
    fn built_to_last_and_sacrifice_order_after_cost_then_pay_once_each() {
        let mut g = position(&["sacrifice_zone_expansion"]);
        g.identities[0] = id("weyland_consortium_built_to_last").unwrap();
        let install = installs(&g, 0)[0];
        let play = |g: &mut Game, kind: &str| {
            let mut menu = Vec::new();
            g.actions(&mut menu);
            g.apply(menu.into_iter().find(|a| a.kind == kind).unwrap())
                .unwrap();
        };
        g.apply(install).unwrap();
        play(&mut g, "continue");
        play(&mut g, "continue");
        play(&mut g, "advance");
        assert_eq!((g.clicks[0], g.credits[0]), (1, 4));
        assert_eq!(g.servers.sites[3].root[0].advancement, 1);
        let mut order = Vec::new();
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!(order[1].id, install.id);
        assert_eq!(order[1].site, Some(("remote1", false, 0)));
        for action in order {
            assert_eq!(action.purpose, Some("order"));
            assert_eq!(action.trigger, Some("advance"));
            let mut branch = g.clone();
            branch.apply(action).unwrap();
            assert_eq!((branch.side, branch.phase), (Side::Corp, Phase::Response));
            assert_eq!(branch.credits[0], 9);
            play(&mut branch, "continue");
            play(&mut branch, "continue");
            play(&mut branch, "advance");
            assert_eq!((branch.phase, branch.credits[0]), (Phase::Response, 8));
            assert_eq!(branch.servers.sites[3].root[0].advancement, 2);
        }
    }

    #[test]
    fn built_to_last_pays_for_the_first_counter_and_changing_grip_changes_score_menu() {
        let mut g = position(&["blood_in_the_water"]);
        g.identities[0] = id("weyland_consortium_built_to_last").unwrap();
        let first = installs(&g, 0)[0];
        install(&mut g, first).unwrap();
        let mut menu = vec![];
        options(&g, &mut menu);
        advance(&mut g, menu[0]).unwrap();
        assert_eq!(g.credits[0], 6);
        advance(&mut g, menu[0]).unwrap();
        assert_eq!(g.credits[0], 5);
        g.phase = Phase::Response;
        g.actions(&mut menu);
        assert!(!menu.iter().any(|a| a.kind == "score"));
        g.deal.runner.hand.truncate(2);
        g.actions(&mut menu);
        assert_eq!(menu[0].kind, "score");
    }

    #[test]
    fn light_the_fire_blanks_only_the_attacked_agendas_requirement() {
        for name in [
            "blood_in_the_water",
            "freedom_of_information",
            "regulatory_capture",
            "ontological_dependence",
        ] {
            let mut g = position(&[name, name]);
            for _ in 0..2 {
                let play = installs(&g, 0)
                    .into_iter()
                    .find(|a| a.server == Some("new"))
                    .unwrap();
                install(&mut g, play).unwrap();
            }
            g.deal.runner.hand.truncate(1);
            g.tags = 1;
            g.bad_pub = 1;
            g.core = 1;
            g.servers.sites[3].root[0].advancement = 2;
            let agenda = id(name).unwrap();
            let live = requirement(&g, agenda).unwrap();
            let printed = card(agenda).advancement.unwrap_or_default();
            assert_ne!(live, printed);
            let r = g.run.get_or_insert_default();
            r.server = "remote1";
            r.fire = Some((id("light_the_fire").unwrap(), None));
            for viewer in [None, Some(Side::Corp)] {
                let servers = g.servers.projection(&g, viewer);
                assert_eq!(servers[3]["root"][0]["advancement"], printed);
                assert_eq!(servers[4]["root"][0]["advancement"], live);
            }
            assert_eq!(
                g.servers.projection(&g, Some(Side::Runner))[3]["root"][0],
                json!({"id":null,"counters":{"advancement":2}})
            );
            g.servers.sites[3].root[0].faceup_agenda = true;
            assert_eq!(
                g.servers.projection(&g, Some(Side::Runner))[3]["root"][0]["advancement"],
                printed
            );
            g.run.as_mut().unwrap().ended = true;
            assert_eq!(
                g.servers.projection(&g, Some(Side::Runner))[3]["root"][0]["advancement"],
                live
            );
        }
    }

    #[test]
    fn remote_projections_hide_printed_properties_but_share_advancement() {
        let mut g = position(&["offworld_office", "palisade"]);
        let choices = installs(&g, 0);
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].server, Some("new"));
        install(&mut g, choices[0]).unwrap();
        let ice = installs(&g, 0)
            .into_iter()
            .find(|a| a.server == Some("remote1"))
            .unwrap();
        install(&mut g, ice).unwrap();
        let mut menu = Vec::new();
        options(&g, &mut menu);
        assert_eq!(menu.len(), 1);
        assert_eq!(menu[0].site, Some(("remote1", false, 0)));
        advance(&mut g, menu[0]).unwrap();
        assert_eq!((g.clicks[0], g.credits[0]), (0, 4));
        assert_eq!(
            g.servers.projection(&g, Some(Side::Corp))[3],
            json!({
                "id":"remote1",
                "ice":[{"id":"palisade","facedown":true,"strength":4,"subs":[[0,0]]}],
                "root":[{"id":"offworld_office","facedown":true,"advancement":4,
                    "counters":{"advancement":1}}]
            })
        );
        assert_eq!(
            g.servers.projection(&g, Some(Side::Runner))[3],
            json!({
                "id":"remote1","ice":[{"id":null}],"root":[{"id":null,"counters":{"advancement":1}}]
            })
        );
    }

    #[test]
    fn occupied_ice_is_quoted_even_when_trashing_is_required() {
        let mut g = position(&["tithe", "karuna", "amaze_amusements"]);
        let first = installs(&g, 0)[0];
        assert_eq!(first.server, Some("hq"));
        install(&mut g, first).unwrap();
        g.credits[0] = 0;
        let ice = installs(&g, 0);
        let quotes = ice
            .iter()
            .map(|a| (a.server.unwrap(), a.credit_cost.unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(quotes, [("hq", 1), ("rd", 0), ("archives", 0), ("new", 0)]);
        g.apply(ice[0]).unwrap();
        assert_eq!(g.phase, Phase::Replace);
        assert_eq!(g.hand(Side::Corp).len(), 2);
        assert_eq!(g.clicks[0], 1);
        assert_eq!(g.servers.ice_count(), 1);
        assert_eq!(g.servers.replacement_focus(&g), json!({"id":"karuna"}));
        let mut offered = Vec::new();
        g.actions(&mut offered);
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0].site, Some(("hq", true, 0)));
        assert!(g.apply(decline()).is_err());
        g.apply(offered[0]).unwrap();
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.discard[0], [id("tithe").unwrap()]);
        assert_eq!(g.servers.sites[0].ice[0].id, id("karuna").unwrap());
        assert_eq!(g.credits[0], 0);
        g.phase = Phase::Action;
        let upgrade = installs(&g, 0)[0];
        assert_eq!(upgrade.credit_cost, Some(0));
        install(&mut g, upgrade).unwrap();
        assert_eq!(
            g.servers.sites[0].root[0].id,
            id("amaze_amusements").unwrap()
        );
    }

    #[test]
    fn cybersand_uses_remaining_depth_and_debits_all_contributions_atomically() {
        let mut g = position(&[
            "cybersand_harvester",
            "cybersand_harvester",
            "tithe",
            "karuna",
            "diviner",
            "pharos",
        ]);
        g.clicks[0] = 6;
        for dest in ["new", "new", "hq", "hq", "hq"] {
            let action = installs(&g, 0)
                .into_iter()
                .find(|a| a.server == Some(dest))
                .unwrap();
            g.apply(action).unwrap();
            if g.phase == Phase::Replace {
                g.apply(decline()).unwrap();
            }
            g.phase = Phase::Action;
        }
        for site in &mut g.servers.sites[3..] {
            site.root[0].rezzed = true;
            site.root[0].credit = 2;
        }
        g.credits[0] = 1;
        let play = installs(&g, 0)[0];
        g.apply(play).unwrap();
        let mut forced = g.clone();
        let mut menu = vec![];
        g.actions(&mut menu);
        g.apply(menu[0]).unwrap();
        g.apply(decline()).unwrap();
        assert_eq!(g.discard[0], [id("tithe").unwrap()]);
        assert_eq!(g.servers.ice_count(), 2);
        assert_eq!(g.hand(Side::Corp), [id("pharos").unwrap()]);
        g.actions(&mut menu);
        assert_eq!(
            menu.iter()
                .filter_map(|a| a.contribution)
                .collect::<Vec<_>>(),
            [2, 1, 0]
        );
        g.apply(menu[1]).unwrap();
        assert_eq!(g.servers.sites[3].root[0].credit, 2);
        assert_eq!(
            g.servers.payment.as_ref().unwrap().source(),
            ("remote2", false, 0)
        );
        g.actions(&mut menu);
        assert_eq!(
            menu.iter()
                .filter_map(|a| a.contribution)
                .collect::<Vec<_>>(),
            [1, 0]
        );
        g.apply(menu[1]).unwrap();
        assert_eq!(
            (g.phase, g.credits[0], g.clicks[0]),
            (Phase::Response, 0, 0)
        );
        assert_eq!(g.servers.sites[3].root[0].credit, 1);
        assert_eq!(g.servers.sites[4].root[0].credit, 2);
        assert_eq!(g.servers.ice_count(), 3);
        assert!(g.hand(Side::Corp).is_empty());
        assert_eq!(g.discard[0], [id("tithe").unwrap()]);

        // A derezzed bank cannot fund the remaining ice. At exact cost the
        // only legal split is automatic, including the visible zero counter.
        forced.credits[0] = 0;
        forced.servers.sites[4].root[0].derez();
        forced.actions(&mut menu);
        assert!(!menu.contains(&decline()));
        forced.apply(menu[0]).unwrap();
        forced.actions(&mut menu);
        assert!(menu.contains(&decline()));
        forced.apply(decline()).unwrap();
        assert_eq!(forced.phase, Phase::Response);
        let bank = &forced.servers.sites[3].root[0];
        assert_eq!(
            bank.projection(true, Some(Side::Runner))["counters"]["credit"],
            0
        );
        assert_eq!(forced.servers.sites[4].root[0].credit, 2);
    }

    #[test]
    fn declining_a_trash_pays_for_remaining_ice_and_preserves_original_slots() {
        let mut g = position(&["tithe", "karuna", "diviner"]);
        let mut offered = Vec::new();
        let first = installs(&g, 0)[0];
        install(&mut g, first).unwrap();
        let second = installs(&g, 0)[0];
        g.apply(second).unwrap();
        g.actions(&mut offered);
        assert_eq!(offered[1].kind, "choice");
        assert_eq!(g.credits[0], 5);
        g.apply(offered[1]).unwrap();
        assert_eq!(g.credits[0], 4);
        g.phase = Phase::Action;
        let third = installs(&g, 0)[0];
        assert_eq!(third.credit_cost, Some(2));
        g.apply(third).unwrap();
        g.actions(&mut offered);
        assert_eq!(offered.len(), 3);
        g.apply(offered[0]).unwrap();
        assert!(g.discard[0].is_empty());
        assert_eq!(g.servers.ice_count(), 2);
        assert!(g.apply(offered[0]).is_err());
        g.actions(&mut offered);
        assert_eq!(offered[0].site, Some(("hq", true, 1)));
        g.apply(offered[1]).unwrap();
        assert_eq!(g.credits[0], 3);
        assert_eq!(g.clicks[0], 0);
        assert_eq!(g.discard[0], [id("tithe").unwrap()]);
        let ice = &g.servers.sites[0].ice;
        assert_eq!(ice[0].id, id("karuna").unwrap());
        assert_eq!(ice[1].id, id("diviner").unwrap());
    }

    #[test]
    fn mandatory_root_trash_precedes_the_selected_upgrade() {
        let mut g = position(&["amaze_amusements", "offworld_office", "urtica_cipher"]);
        let first = *installs(&g, 0).last().unwrap();
        install(&mut g, first).unwrap();
        let second = installs(&g, 0)[0];
        g.apply(second).unwrap();
        assert_eq!(
            g.servers.replacement_focus(&g),
            json!({"id":"offworld_office","advancement":4})
        );
        g.apply(decline()).unwrap();
        g.phase = Phase::Action;
        let third = installs(&g, 0)[0];
        g.apply(third).unwrap();
        let mut menu = Vec::new();
        g.actions(&mut menu);
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].id, Some(id("amaze_amusements").unwrap()));
        g.apply(menu[0]).unwrap();
        assert_eq!(
            g.discard[0],
            [
                id("offworld_office").unwrap(),
                id("amaze_amusements").unwrap()
            ]
        );
        assert_eq!(g.servers.sites[3].root.len(), 1);
        assert_eq!(g.servers.sites[3].root[0].id, id("urtica_cipher").unwrap());
    }

    #[test]
    fn replacing_an_advanceable_asset_in_place_preserves_archive_visibility() {
        for public in [true, false] {
            let mut g = position(&["urtica_cipher", "send_a_message"]);
            let first = installs(&g, 0)[0];
            install(&mut g, first).unwrap();
            g.servers.sites[3].root[0].rezzed = public;
            let mut actions = Vec::new();
            options(&g, &mut actions);
            advance(&mut g, actions[0]).unwrap();
            let choices = installs(&g, 0);
            assert_eq!(choices[0].server, Some("remote1"));
            assert_eq!(choices[1].server, Some("new"));
            install(&mut g, choices[0]).unwrap();
            assert_eq!(g.servers.sites.len(), 4);
            let root = &g.servers.sites[3].root[0];
            assert_eq!(root.id, id("send_a_message").unwrap());
            assert_eq!(root.advancement, 0);
            let old = id("urtica_cipher").unwrap();
            assert_eq!(g.discard[0], [old]);
            g.side = Side::Runner;
            assert_eq!(
                g.visible_discard(Side::Corp).next(),
                Some(public.then_some(old))
            );
        }
    }
}
