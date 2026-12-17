//! Ordered servers and Corp installation quotes.
use crate::catalog::{Card, Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use serde_json::{Value, json};
use std::sync::LazyLock;

pub type Site = (&'static str, bool, usize);

// Keep stable names in copyable actions. Allocate once across all matches.
static REMOTES: LazyLock<[String; 128]> =
    LazyLock::new(|| std::array::from_fn(|i| format!("remote{}", i + 1)));

#[derive(Debug, Clone)]
pub struct Installed {
    pub id: CardId,
    pub rezzed: bool,
    pub advancement: u8,
    pub credit: u8,
    pub serial: u32,
    pub seen: bool,
}

impl Installed {
    pub(crate) fn projection(&self, remote: bool, viewer: Option<Side>) -> Value {
        let mut face = json!({"id":null});
        if self.advancement > 0 {
            face["counters"]["advancement"] = json!(self.advancement);
        }
        if self.credit > 0 {
            face["counters"]["credit"] = json!(self.credit);
        }
        // Counters are observable even on an unrezzed root. Its printed
        // advancement requirement, like ice strength, would leak its identity.
        if !self.rezzed && viewer == Some(Side::Runner) {
            if self.seen {
                face["seenId"] = json!(card(self.id).id);
            }
            return face;
        }
        let c = card(self.id);
        face["id"] = json!(c.id);
        face[if self.rezzed { "rezzed" } else { "facedown" }] = json!(true);
        if let Some(n) = c.advancement {
            face["advancement"] = json!(n);
        }
        if c.kind == Kind::Ice {
            let bonus = if remote && c.id == "palisade" { 2 } else { 0 };
            face["strength"] = json!(c.strength.unwrap_or(0) + bonus);
            let rows = match c.id.as_str() {
                "bran_1_0" => 3,
                "tithe" | "karuna" | "whitespace" => 2,
                _ => 1,
            };
            face["subs"] = json!(vec![[0, 0]; rows]);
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

#[derive(Debug, Clone)]
struct Pending {
    id: CardId,
    hand: usize,
    site: usize,
    ice: bool,
    // Original row indices. Mandatory replacements precede voluntary picks.
    trash: Vec<usize>,
}

impl Pending {
    fn row<'a>(&self, servers: &'a Servers) -> &'a [Installed] {
        let s = &servers.sites[self.site];
        if self.ice { &s.ice } else { &s.root }
    }

    fn affordable(&self, g: &Game) -> bool {
        !self.ice || (self.row(&g.servers).len() - self.trash.len()) as i16 <= g.credits[0]
    }
}

#[derive(Debug, Clone)]
pub struct Servers {
    pub sites: Vec<Server>,
    last_remote: usize,
    pending: Option<Pending>,
    // Agenda copy in a score area, plus the window or breach to resume.
    pub(crate) agenda: Option<(CardId, Phase)>,
    // Use stable server names because a final payout can remove a remote.
    pub(crate) campaigns: Vec<Site>,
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
            last_remote: 0,
            pending: None,
            agenda: None,
            campaigns: Vec::new(),
        }
    }
}

impl Servers {
    pub fn iter(&self) -> impl Iterator<Item = &Server> {
        self.sites.iter()
    }
    pub fn ice_count(&self) -> usize {
        self.iter().map(|s| s.ice.len()).sum()
    }

    pub fn replacement_id(&self) -> Option<CardId> {
        self.pending.as_ref().map(|p| p.id)
    }

    pub fn agenda_id(&self) -> Option<CardId> {
        self.agenda.map(|(id, _)| id)
    }

    pub fn replacement_focus(&self) -> Value {
        Self::focus(self.replacement_id())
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

    pub fn projection(&self, viewer: Option<Side>) -> Value {
        self.sites
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let row = |cards: &[Installed]| -> Value {
                    cards.iter().map(|c| c.projection(i >= 3, viewer)).collect()
                };
                json!({"id":s.id,"ice":row(&s.ice),"root":row(&s.root)})
            })
            .collect()
    }
}

fn can_create(g: &Game) -> bool {
    let limit = match card(g.identities[0]).id.as_str() {
        "earth_station_sea_headquarters" => 1,
        "a_teia_ip_recovery" => 2,
        _ => usize::MAX,
    };
    g.servers.sites.len() - 3 < limit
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

/// Pay the click when the destination is chosen. The card remains in HQ
/// until every required and optional trash decision has been made.
pub fn install(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.hand.ok_or("Missing Corp hand reference")?;
    let id = *g
        .deal
        .corp
        .hand
        .get(slot)
        .ok_or("Invalid Corp hand reference")?;
    let c = card(id);
    let dest = a.server.ok_or("Missing install destination")?;
    if g.side != Side::Corp
        || g.clicks[0] == 0
        || a.id != Some(id)
        || !location(c, dest)
        || g.servers.pending.is_some()
    {
        return Err("Invalid Corp installation");
    }
    if !matches!(
        c.id.as_str(),
        "offworld_office"
            | "send_a_message"
            | "superconducting_hub"
            | "orbital_superiority"
            | "nico_campaign"
            | "urtica_cipher"
            | "regolith_mining_license"
            | "manegarm_skunkworks"
            | "amaze_amusements"
            | "bran_1_0"
            | "diviner"
            | "karuna"
            | "palisade"
            | "tithe"
            | "whitespace"
            | "funhouse"
    ) {
        return Err("Unimplemented Corp installation");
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
    if a.credit_cost != Some(fee) {
        return Err("Invalid install quote");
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
    g.clicks[0] -= 1;
    let mut pending = Pending {
        id,
        hand: slot,
        site,
        ice,
        trash: Vec::new(),
    };
    if !ice && c.kind != Kind::Upgrade {
        // The starter and boosted lists have no Region upgrades.
        for (i, p) in g.servers.sites[site].root.iter().enumerate() {
            if card(p.id).kind != Kind::Upgrade {
                pending.trash.push(i);
            }
        }
    }
    if pending.trash.len() < pending.row(&g.servers).len() {
        g.servers.pending = Some(pending);
        g.phase = Phase::Replace;
    } else {
        finish(g, pending);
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
    finish(g, pending);
    g.phase = Phase::Response;
    Ok(())
}

fn finish(g: &mut Game, mut pending: Pending) {
    // Archive in selection order but remove back to front so every slot
    // continues to address the copy shown to the player.
    for &i in &pending.trash {
        let old = &pending.row(&g.servers)[i];
        g.archive(old.id, old.rezzed);
    }
    let s = &mut g.servers.sites[pending.site];
    let row = if pending.ice { &mut s.ice } else { &mut s.root };
    pending.trash.sort_unstable();
    for &i in pending.trash.iter().rev() {
        row.remove(i);
    }
    if pending.ice {
        g.credits[0] -= row.len() as i16;
    }
    g.deal.corp.hand.remove(pending.hand);
    row.push(Installed {
        id: pending.id,
        rezzed: false,
        advancement: 0,
        credit: 0,
        serial: g.serial,
        seen: false,
    });
}

fn advanceable(p: &Installed) -> bool {
    let c = card(p.id);
    c.kind == Kind::Agenda || c.id == "urtica_cipher"
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side != Side::Corp || g.clicks[0] == 0 || g.credits[0] < 1 {
        return;
    }
    for s in g.servers.iter() {
        for (i, p) in s.root.iter().enumerate() {
            if advanceable(p) {
                out.push(Action {
                    kind: "advance",
                    id: Some(p.id),
                    site: Some((s.id, false, i)),
                    credit_cost: Some(1),
                    ..Action::default()
                });
            }
        }
    }
}

pub fn advance(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let p = a
        .site
        .and_then(|site| g.servers.get_mut(site))
        .ok_or("Missing advancement target")?;
    if g.side != Side::Corp
        || g.clicks[0] == 0
        || g.credits[0] < 1
        || a.id != Some(p.id)
        || !advanceable(p)
        || a.credit_cost != Some(1)
    {
        return Err("Invalid advancement");
    }
    p.advancement = p.advancement.checked_add(1).ok_or("Too many counters")?;
    g.clicks[0] -= 1;
    g.credits[0] -= 1;
    Ok(())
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
            g.servers.projection(Some(Side::Corp))[3],
            json!({
                "id":"remote1",
                "ice":[{"id":"palisade","facedown":true,"strength":4,"subs":[[0,0]]}],
                "root":[{"id":"offworld_office","facedown":true,"advancement":4,
                    "counters":{"advancement":1}}]
            })
        );
        assert_eq!(
            g.servers.projection(Some(Side::Runner))[3],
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
        assert_eq!(g.servers.replacement_focus(), json!({"id":"karuna"}));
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
            g.servers.replacement_focus(),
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
