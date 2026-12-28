//! An Archives order lasts for one request. Validate every key, source and
//! price against the same private menu *before* resolving its first card.
//! Every answer goes through the normal transaction and timing path.
use super::super::{Point, quota};
use super::{Action, INVALID, ManualMatch, Match, Result, Side, board};
use Side::Runner;
#[cfg(test)]
use serde_json::Value;
use subtle::ConstantTimeEq;
use tokio_postgres::Transaction;
use trace7_live::manual::{ArchiveOffer, ArchiveTool, Game, RunChoice, RunOwner, funding};

/// Order validation consumes the same typed offers that were authenticated.
/// Each plan is scoped to the whole private menu, including decline buttons.
struct Terms {
    signature: String,
    cards: Vec<Option<(u32, ArchiveOffer)>>,
}

fn cards(game: &ManualMatch) -> Option<Vec<Option<(u32, ArchiveOffer)>>> {
    let g = game.trusted_game();
    if !g.archives_order() {
        return None;
    }
    let cards: Vec<_> = game
        .menu(Runner)
        .iter()
        .map(|action| {
            let Action::Encounter(RunChoice::Archives(card)) = action else {
                return None;
            };
            Some((*card, g.archives_offer(*card)?))
        })
        .collect();
    cards.iter().any(Option::is_some).then_some(cards)
}

fn terms(signed: &board::SignedMenu, game: &ManualMatch) -> Option<Terms> {
    let cards = cards(game)?;
    Some(Terms {
        signature: signed.archive_quote(&cards),
        cards,
    })
}

pub(in super::super) fn quote(m: &Match, game: &ManualMatch) -> Option<String> {
    if !game.trusted_game().archives_order() {
        return None;
    }
    Some(terms(&board::SignedMenu::new(m, game, Runner), game)?.signature)
}

#[derive(Clone, PartialEq, Eq)]
struct Pick {
    card: u32,
    quoted: ArchiveOffer,
    tool: Option<ArchiveTool>,
}

#[derive(Clone, PartialEq, Eq)]
pub(in super::super) struct Order(Vec<Pick>);

impl Order {
    pub(super) fn read(
        m: &Match,
        game: &ManualMatch,
        side: Side,
        plan: trace7_command::board_move::Archives<'_>,
        signed: &board::SignedMenu,
    ) -> Result<Self> {
        let g = game.trusted_game();
        if side != Runner
            || !g.archives_order()
            || m.option("lesson").is_string() && m.option("unguided") != true
        {
            return Err(INVALID.into());
        }
        let Terms { signature, cards } = terms(signed, game).ok_or(INVALID)?;
        if !bool::from(signature.as_bytes().ct_eq(plan.quote.as_bytes())) {
            return Err(INVALID.into());
        }
        let entries = plan
            .picks
            .into_iter()
            .map(|request| Ok((signed.authorize(request.key)?, request.source)))
            .collect::<Result<Vec<_>>>()?;
        Self::checked(g, cards, entries)
    }

    /// A puzzle identifies physical cards by their locations in the acting
    /// seat. Require the complete authored offer, including unused tools.
    pub(super) fn scripted(
        game: &ManualMatch,
        index: usize,
        requests: Vec<(String, ArchiveOffer, Option<String>)>,
    ) -> Result<Self> {
        let g = game.trusted_game();
        let cards = cards(game).ok_or(INVALID)?;
        let mut entries = Vec::with_capacity(requests.len());
        for (handle, expected, source) in &requests {
            let slot = cards
                .iter()
                .position(|row| {
                    row.as_ref()
                        .is_some_and(|(id, actual)| g.uid(*id) == *handle && actual == expected)
                })
                .ok_or(INVALID)?;
            entries.push((slot, source.as_deref()));
        }
        let menu = game.menu(Runner);
        let signed = menu.get(index).ok_or(INVALID)?;
        if entries.first().and_then(|e| menu.get(e.0)) != Some(signed) {
            return Err(INVALID.into());
        }
        Self::checked(g, cards, entries)
    }

    fn checked(
        g: &Game,
        mut cards: Vec<Option<(u32, ArchiveOffer)>>,
        entries: Vec<(usize, Option<&str>)>,
    ) -> Result<Self> {
        if entries.is_empty() || entries.len() > cards.len() {
            return Err(INVALID.into());
        }
        let mut picks = Vec::with_capacity(entries.len());
        let mut used = Vec::new();
        let mut price = 0i16;
        let mut available = i16::MAX;
        for (i, source) in entries {
            // A second use of the same menu slot fails before any payment.
            let (card, quoted) = cards.get_mut(i).and_then(Option::take).ok_or(INVALID)?;
            if picks.iter().any(|p: &Pick| p.card == card) {
                return Err(INVALID.into());
            }
            let tool = if let Some(slot) = source {
                let tool = quoted
                    .tools
                    .iter()
                    .find(|t| g.uid(t.source) == slot)
                    .copied()
                    .ok_or(INVALID)?;
                if used.contains(&tool.source) {
                    return Err(INVALID.into());
                }
                used.push(tool.source);
                if tool.price > 0 {
                    available = available.min(funding::ability(g, tool.source));
                    price = price.checked_add(tool.price).ok_or(INVALID)?;
                }
                Some(tool)
            } else {
                None
            };
            picks.push(Pick { card, quoted, tool });
        }
        if price > available {
            return Err(INVALID.into());
        }
        Ok(Self(picks))
    }

    pub(super) async fn play(
        self,
        m: &mut Match,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
    ) -> Result<Point> {
        let mut sequence = Sequence::new(game, self);
        let mut checkpoint = None;
        while let Some(index) = sequence.next(game) {
            if quota::recording(m.revision, 0).is_err() && checkpoint.is_some() {
                break;
            }
            let previous = checkpoint.as_ref().unwrap_or(previous);
            checkpoint = Some(
                m.advance_one(
                    tx,
                    game,
                    previous,
                    Runner,
                    super::super::Input::Move(index.into()),
                )
                .await?,
            );
        }
        checkpoint.ok_or_else(|| INVALID.to_owned())
    }
}

fn credits(g: &Game) -> i32 {
    i32::from(g.runner.credits)
        + g.run.as_ref().map_or(0, |r| i32::from(r.credits))
        + g.rig
            .iter()
            .filter(|p| p.faceup)
            .map(|p| i32::from(p.credits))
            .sum::<i32>()
}

#[derive(PartialEq)]
struct Boundary {
    run: Option<RunOwner>,
    last_opened: Option<RunOwner>,
    random: u64,
    grip: usize,
    tags: u16,
    hq: usize,
    corp_credits: i16,
    corp_points: i16,
}
impl From<&Game> for Boundary {
    fn from(g: &Game) -> Self {
        Self {
            run: RunOwner::current(g),
            last_opened: RunOwner::last_opened(g),
            random: g.random_index,
            grip: g.runner.hand.len(),
            tags: g.runner.tags,
            hq: g.corp.hand.len(),
            corp_credits: g.corp.credits,
            corp_points: g.corp.points,
        }
    }
}

/// A non-trivial answer must have exactly the promised outcome. Anything
/// else leaves the new menu with the player. No partial order survives.
enum Check {
    Select,
    Enter(u32),
    Used(u32, ArchiveTool),
    Stolen(u32),
}

pub(super) struct Sequence {
    picks: std::vec::IntoIter<Pick>,
    pick: Option<Pick>,
    spent: Vec<u32>,
    pile: Vec<(u32, u64, bool)>,
    expected: Check,
    points: i16,
    balance: i32,
    boundary: Boundary,
    remaining: usize,
}

impl super::Choice {
    /// The editor stores individual solver decisions. Use the same cursor
    /// as live play so an interrupted plan never records unused answers.
    pub(in super::super) fn into_archive_steps(
        self,
        game: &ManualMatch,
    ) -> Result<impl FnMut(&ManualMatch) -> Option<usize> + use<>> {
        let super::Plan::Archives(order) = self.plan else {
            return Err(INVALID.into());
        };
        let mut sequence = Sequence::new(game, order);
        Ok(move |current: &ManualMatch| sequence.next(current))
    }
}

impl Sequence {
    pub(super) fn new(game: &ManualMatch, order: Order) -> Self {
        let g = game.trusted_game();
        Self {
            picks: order.0.into_iter(),
            pick: None,
            spent: Vec::new(),
            pile: g
                .corp
                .discard
                .iter()
                .map(|p| (p.uid, p.handle, p.faceup))
                .collect(),
            expected: Check::Select,
            points: g.runner.points,
            balance: credits(g),
            boundary: g.into(),
            remaining: 200,
        }
    }

    pub(super) fn next(&mut self, game: &ManualMatch) -> Option<usize> {
        self.remaining = self.remaining.checked_sub(1)?;
        let g = game.trusted_game();
        if g.is_finished()
            || g.side != Runner
            || !g.archives_quick()
            || g.funding.is_some()
            || Boundary::from(g) != self.boundary
        {
            return None;
        }
        match self.expected {
            Check::Stolen(card) => {
                if !g.runner.scored.iter().any(|p| p.uid == card) {
                    return None;
                }
                self.points = g.runner.points;
                self.pile.retain(|p| p.0 != card);
                self.pick = None;
            }
            Check::Used(card, t) => {
                let expected = if t.remove {
                    g.corp.removed.iter().any(|p| p.uid == card)
                } else {
                    g.hosted
                        .iter()
                        .any(|p| p.uid == card && p.host == Some(t.source))
                };
                if !t.safe || !expected {
                    return None;
                }
                self.balance -= i32::from(t.price);
                self.spent.push(t.source);
                self.pile.retain(|p| p.0 != card);
                self.pick = None;
            }
            _ => {}
        }
        if g.runner.points != self.points
            || credits(g) != self.balance
            || !self.pile.iter().copied().eq(g
                .corp
                .discard
                .iter()
                .map(|p| (p.uid, p.handle, p.faceup)))
        {
            return None;
        }
        let menu = game.menu(Runner);
        if self.pick.is_none() {
            let mut p = self.picks.next()?;
            p.quoted.tools.retain(|t| !self.spent.contains(&t.source));
            self.expected = Check::Select;
            self.pick = Some(p);
        }
        let p = self.pick.as_ref()?;
        let card = p.card;
        // Smart can finish a public leave before returning a menu. Its
        // replacement tools have expired. Check the completed target before
        // comparing terms for an outstanding question.
        if matches!(self.expected,Check::Enter(uid) if uid==card)
            && g.archives_order()
            && p.quoted.safe
            && !p.quoted.steal
            && p.tool.is_none()
            && !menu.contains(&Action::Encounter(RunChoice::Archives(card)))
        {
            self.pick = None;
            return self.next(game);
        }
        // Once the card has actually been accessed, replacement effects
        // no longer apply. Validate every remaining tool and price against
        // the same signed offer without expecting those expired options.
        let replacing = g.run.as_ref()?.access != Some(card);
        let current = g.archives_offer(card)?;
        if current.safe != p.quoted.safe
            || current.steal != p.quoted.steal
            || !current
                .tools
                .iter()
                .eq(p.quoted.tools.iter().filter(|t| replacing || !t.replace))
        {
            return None;
        }
        if matches!(self.expected, Check::Select)
            && let Some(i) = menu
                .iter()
                .position(|a| *a == Action::Encounter(RunChoice::Archives(card)))
        {
            self.expected = Check::Enter(card);
            return Some(i);
        }
        // An Archives replacement runs before disclosure. Once access
        // starts, answer only the quoted access tools for that target.
        if let Some((source, target)) = g.archives_tool_prompt() {
            if target != card
                || !p
                    .quoted
                    .tools
                    .iter()
                    .any(|t| t.replace == replacing && t.source == source)
            {
                return None;
            }
            let take = p.tool.filter(|t| t.source == source);
            self.expected = take.map_or(Check::Enter(card), |t| Check::Used(card, t));
            return menu
                .iter()
                .position(|a| *a == Action::Answer(take.is_some()));
        }
        // Resolve a single live trigger. A joint decline button never
        // stands for one source, even when it is displayed first.
        if menu
            .iter()
            .any(|a| g.archives_replacement_source(a, card).is_some())
        {
            let mut selected = None;
            for (i, a) in menu.iter().enumerate() {
                if matches!(
                    a,
                    Action::Runner(trace7_live::manual::RunnerChoice::SkipArchiveCopies(_))
                ) {
                    continue;
                }
                let source = g.archives_replacement_source(a, card)?;
                let rank = p
                    .quoted
                    .tools
                    .iter()
                    .position(|t| t.replace == replacing && t.source == source)?;
                let priority = (p.tool.is_none_or(|t| t.source != source), rank);
                if selected.is_none_or(|(best, _)| priority < best) {
                    selected = Some((priority, i));
                }
            }
            self.expected = Check::Enter(card);
            return selected.map(|(_, i)| i);
        }
        if replacing {
            return None;
        }
        if !p.quoted.safe {
            return None;
        }
        if p.quoted.steal && p.tool.is_none() && menu == [Action::Encounter(RunChoice::Steal)] {
            self.expected = Check::Stolen(card);
            return Some(0);
        }
        let mut index = None;
        for (i, a) in menu.iter().enumerate() {
            match *a {
                Action::Encounter(RunChoice::Leave) if p.tool.is_none() => index = Some(i),
                Action::Encounter(RunChoice::Leave) => {}
                Action::Encounter(RunChoice::HostAccess { uid, cost })
                    if p.quoted
                        .tools
                        .iter()
                        .any(|t| !t.replace && t.source == uid && t.price == cost) =>
                {
                    if p.tool.is_some_and(|t| t.source == uid) {
                        index = Some(i);
                    }
                }
                _ => return None,
            }
        }
        self.expected = p.tool.map_or(Check::Select, |t| Check::Used(card, t));
        self.pick = None;
        index
    }
}

#[cfg(test)]
mod tests {
    mod declines;
    mod quick;
    use super::super::super::Timing;
    use super::super::{Plan, Request};
    use super::*;
    use serde_json::json;
    use trace7_live::manual::Binding;

    fn fixture(tools: Vec<&str>) -> (Match, ManualMatch, Timing) {
        orders(tools, &["hedge_fund", "hedge_fund", "ice_wall"])
    }

    fn orders(tools: Vec<&str>, discard: &[&str]) -> (Match, ManualMatch, Timing) {
        position(tools, discard, &[])
    }

    fn match_record() -> Match {
        crate::native::KEY.get_or_init(|| [42; 32]);
        serde_json::from_value(json!({
            "id":"order","title":"Archives","seed":"seed","at":10,
            "revision":5,"branch":0,"head":5,"score":{},"seats":crate::native::matches::test_seats()
        }))
        .unwrap()
    }

    fn position(tools: Vec<&str>, discard: &[&str], root: &[&str]) -> (Match, ManualMatch, Timing) {
        visit(tools, discard, root, false)
    }

    fn visit(
        tools: Vec<&str>,
        discard: &[&str],
        root: &[&str],
        mut jack_out_first: bool,
    ) -> (Match, ManualMatch, Timing) {
        let m = match_record();
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"quick","side":"runner","target":{"kind":"points"},"clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "deck":["hedge_fund"],"discard":discard},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "rig":tools, "servers":[{"id":"archives","root":root},
                {"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]}]
        }))
        .unwrap();
        let timing = Timing::smart();
        timing.configure(&mut game);
        for _ in 0..40 {
            let g = game.trusted_game();
            if g.archives_order() {
                return (m, game, timing);
            }
            let side = g.side;
            let menu = game.menu(side);
            // Enter and leave a real run without breaching or changing
            // the pile. A puzzle flag is a rule fact, not a run address.
            let server = if jack_out_first { "hq" } else { "archives" };
            let action = menu.iter().position(|a| *a == Action::Run(server.into()));
            let leave = menu
                .iter()
                .position(|a| *a == Action::Encounter(RunChoice::JackOut));
            let i = action
                .or(leave.filter(|_| jack_out_first))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .expect("Run through to the order");
            if Some(i) == leave {
                jack_out_first = false;
            }
            game.apply(side, game.revision(), i).unwrap();
        }
        panic!("Missing Archives choices");
    }

    fn sequence(m: &Match, game: &ManualMatch, p: &Value) -> Result<Sequence> {
        let frame = json!({"key":format!("archives/{}",p["picks"][0]["key"].as_str().unwrap()),"archives":p});
        let choice = Request::parse(Runner, &frame)?.resolve(m, game, Runner)?;
        let Plan::Archives(order) = choice.plan else {
            panic!()
        };
        Ok(Sequence::new(game, order))
    }

    #[test]
    fn an_archives_order_cannot_cross_to_a_new_visit_with_the_same_pile() {
        let open = |jack_out_first| {
            visit(
                vec!["cupellation"],
                &["hedge_fund", "hedge_fund", "ice_wall"],
                &[],
                jack_out_first,
            )
        };
        let (m, first, _) = open(false);
        let (_, later, _) = open(true);
        let key = board::menu(&m, &first, Runner)
            .into_iter()
            .find(|a| a["id"] == "hedge_fund")
            .unwrap()["key"]
            .clone();
        let order = json!({"quote":quote(&m,&first),"picks":[{"key":key}]});
        assert_eq!(first.menu(Runner), later.menu(Runner));
        assert_eq!(first.trusted_game().serial, later.trusted_game().serial);
        assert_ne!(
            RunOwner::current(first.trusted_game()),
            RunOwner::current(later.trusted_game())
        );
        assert_eq!(first.trusted_game().ran.len(), 1);
        assert_eq!(later.trusted_game().ran.len(), 2);
        assert!(sequence(&m, &first, &order).unwrap().next(&first).is_some());
        assert!(sequence(&m, &first, &order).unwrap().next(&later).is_none());
    }

    #[test]
    fn archives_authenticates_complete_order_and_charges_for_the_chosen_copy_only() {
        let (mut m, mut game, mut timing) = fixture(vec!["cupellation"]);
        let menu = board::menu(&m, &game, Runner);
        let mut rows = menu.iter().filter(|r| r["id"] == "hedge_fund");
        let first = rows.next().unwrap();
        let second = rows.next().unwrap();
        let source = second["archives"]["tools"][0]["uid"].as_str().unwrap();
        let order = json!({"quote":quote(&m,&game),"picks":[
            {"key":first["key"]},{"key":second["key"],"source":source}
        ]});
        m.branch += 1;
        assert!(sequence(&m, &game, &order).is_err());
        m.branch -= 1;
        let mut invalid = order.clone();
        invalid["picks"][0]["source"] = source.into();
        assert!(sequence(&m, &game, &invalid).is_err());
        invalid = order.clone();
        invalid["picks"][1]["source"] = first["card"].clone();
        assert!(sequence(&m, &game, &invalid).is_err());
        invalid = order.clone();
        invalid["quote"] = "x".repeat(43).into();
        assert!(sequence(&m, &game, &invalid).is_err());

        let mut sequence = sequence(&m, &game, &order).unwrap();
        let mut steps = 0;
        while let Some(i) = sequence.next(&game) {
            game.apply(Runner, game.revision(), i).unwrap();
            timing.settle(&mut game).unwrap();
            steps += 1;
        }
        assert_eq!(steps, 4);
        let g = game.trusted_game();
        assert_eq!(g.runner.credits, 4);
        assert_eq!(g.hosted.len(), 1);
        assert_eq!(g.handle(&g.hosted[0]), second["card"]);
        assert_eq!(g.uid(g.hosted[0].host.unwrap()), source);
        assert!(g.corp.discard.iter().any(|p| g.handle(p) == first["card"]));
        let checkpoint = Binding {
            key: &[42; 32],
            id: "order",
            seed: "puzzle/quick",
            formats: ["puzzle"; 2],
            step: 1,
        };
        let (bytes, _) = checkpoint.save_step(&game, &(), None).unwrap();
        let frame = checkpoint.open_step(&bytes, None).unwrap();
        let (restored, ()): (_, ()) = checkpoint.resume_step(&frame).unwrap();
        for side in [Side::Corp, Runner] {
            let view = board::view(&restored, side);
            assert_eq!(view["rig"][0]["hosted"][0]["uid"], second["card"]);
            assert_eq!(view["rig"][0]["hosted"][0]["hostedState"], "held");
        }
    }

    #[test]
    fn a_single_pick_renews_the_signed_menu_and_preserves_the_other_copies() {
        let (mut m, mut game, mut timing) = orders(
            vec!["archives_interface", "cupellation"],
            &["hedge_fund", "hedge_fund", "offworld_office", "ice_wall"],
        );
        let original = board::menu(&m, &game, Runner);
        let g = game.trusted_game();
        let source = g.handle(&g.rig[1]);
        let selected = g.handle(&g.corp.discard[1]);
        let remaining = [3, 2, 0].map(|i| g.handle(&g.corp.discard[i]));
        let row = original.iter().find(|r| r["card"] == selected).unwrap();
        let order = json!({"quote":quote(&m,&game),
            "picks":[{"key":row["key"],"source":source}]});
        let mut plan = sequence(&m, &game, &order).unwrap();
        while let Some(i) = plan.next(&game) {
            game.apply(Runner, game.revision(), i).unwrap();
            timing.settle(&mut game).unwrap();
            // Match::record advances the authenticated head on every committed move.
            m.head += 1;
        }
        let g = game.trusted_game();
        assert_eq!(g.hosted.len(), 1);
        assert_eq!(g.handle(&g.hosted[0]), selected);
        assert_eq!(g.hosted[0].host, Some(g.rig[1].uid));
        assert!(sequence(&m, &game, &order).is_err());
        let next = board::menu(&m, &game, Runner);
        assert!(!next.iter().any(|r| r["card"] == selected));
        for handle in remaining {
            let row = next.iter().find(|r| r["card"] == handle).unwrap();
            assert!(original.iter().all(|old| old["key"] != row["key"]));
        }
    }

    #[test]
    fn replacement_hosts_instead_of_accessing_and_respects_the_selected_copy() {
        let (m, mut game, mut timing) = fixture(vec!["heliamphora"]);
        let menu = board::menu(&m, &game, Runner);
        let row = &menu[1];
        let tool = &row["archives"]["tools"][0];
        assert_eq!(tool["replace"], true);
        let mut sequence = sequence(
            &m,
            &game,
            &json!({"quote":quote(&m,&game),
            "picks":[{"key":row["key"],"source":tool["uid"]}]}),
        )
        .unwrap();
        while let Some(i) = sequence.next(&game) {
            game.apply(Runner, game.revision(), i).unwrap();
            timing.settle(&mut game).unwrap();
        }
        let g = game.trusted_game();
        assert_eq!(g.hosted.len(), 1);
        assert_eq!(g.handle(&g.hosted[0]), row["card"]);
        assert_eq!(g.runner.credits, 5);
    }

    #[test]
    fn a_quick_order_can_remove_before_access_then_host_a_different_agenda_on_access() {
        let (m, mut game, mut timing) = orders(
            vec!["archives_interface", "film_critic"],
            &["offworld_office", "offworld_office", "offworld_office"],
        );
        let menu = board::menu(&m, &game, Runner);
        let pick = |index: usize, action: &str| {
            let row = &menu[index];
            let tool = row["archives"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["action"] == action)
                .unwrap();
            assert_eq!(tool["replace"], action == "remove");
            json!({"key":row["key"],"source":tool["uid"]})
        };
        let mut sequence = sequence(
            &m,
            &game,
            &json!({
                "quote":quote(&m,&game),
                "picks":[pick(1,"remove"),pick(0,"host")]
            }),
        )
        .unwrap();
        while let Some(i) = sequence.next(&game) {
            game.apply(Runner, game.revision(), i).unwrap();
            timing.settle(&mut game).unwrap();
        }
        let g = game.trusted_game();
        assert_eq!(g.corp.removed.len(), 1);
        assert_eq!(g.handle(&g.corp.removed[0]), menu[1]["card"]);
        assert_eq!(g.hosted.len(), 1);
        assert_eq!(g.handle(&g.hosted[0]), menu[0]["card"]);
        assert_eq!(g.runner.points, 0);
        assert_eq!(g.runner.credits, 5);
    }

    #[test]
    fn a_scoped_decline_never_answers_an_access_or_other_tool() {
        let (m, mut game, _) = fixture(vec!["cupellation", "heliamphora"]);
        let menu = board::menu(&m, &game, Runner);
        let before = quote(&m, &game);
        assert!(before.is_some());
        let decline = menu
            .iter()
            .find(|a| a["accessSource"] == "cupellation")
            .unwrap();
        let key = decline["key"].as_str().unwrap();
        let frame = json!({"key":format!("pick/{key}"),"pickKeys":[key,menu[0]["key"]]});
        let choice = Request::parse(Runner, &frame)
            .unwrap()
            .resolve(&m, &game, Runner)
            .unwrap();
        choice.apply(&mut game, Runner).unwrap();
        let updated = board::menu(&m, &game, Runner);
        assert_ne!(before, quote(&m, &game));
        let tools = &updated[0]["archives"]["tools"];
        assert_eq!(tools.as_array().unwrap().len(), 1);
        assert_eq!(tools[0]["id"], "heliamphora");
        assert_eq!(updated[1]["archives"]["tools"].as_array().unwrap().len(), 2);
        assert!(game.trusted_game().hosted.is_empty());
    }
}
