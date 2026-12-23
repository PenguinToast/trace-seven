//! Compaction can erase which of several indistinguishable deck copies was
//! searched for. Keep one *actual* legal path through the verified boards.
//! Such a path witnesses playability, never the original physical identity.
use super::{Bindings, Check, ManualMatch};
use serde_json::Value;
use trace7_rules::{
    Action, Effect, Game, Occurrence, Piece, PrintId, Side, Uid,
    cards::{CorpEffect, Orders, Origin},
    replay_audit::{extracted, verify},
    visibility::{Board, OffBoard},
};

/// A forced destination may install a searched copy in the very same
/// decision that shuffles the complete pile. Only reconstruct this missing
/// slot when that exact legal target moved into a server. Its old index
/// was never observable. Put it first, leaving the entire recorded suffix
/// unchanged. The engine still checks the multiset and must perform the
/// installation itself before the ordinary position checks can pass.
pub(super) fn orders(
    before: Option<&Game>,
    played: &Value,
    board: &Value,
    mut observed: [Vec<PrintId>; 2],
) -> [Vec<PrintId>; 2] {
    if let Some((n, id)) = before.and_then(|g| installed(g, played, board))
        && let Some(index) = observed[0].len().checked_sub(n)
    {
        observed[0].insert(index, id);
    }
    if let Some(order) = before.and_then(|g| removed_prefix(g, played, board, &observed[1])) {
        observed[1] = order;
    }
    observed
}

/// A play can shuffle the entire grip and heap, remove a known prefix
/// top-first, then draw. The event itself is removed last, outside the
/// shuffle. Accept only an intact removal history and a complete permutation.
fn removed_prefix(
    before: &Game,
    played: &Value,
    board: &Value,
    suffix: &[PrintId],
) -> Option<Vec<PrintId>> {
    use trace7_rules::{definition, id};
    if before.side != Side::Runner || played["actor"] != "runner" || played["kind"] != "play" {
        return None;
    }
    let event = id(played["card"]["id"].as_str()?).ok()?;
    let rule = definition(event)?;
    let [
        Effect::ShuffleHandAndDiscard,
        Effect::RemoveFromTop(n, _),
        Effect::Draw(draw),
    ] = rule.play
    else {
        return None;
    };
    rule.remove_after_play?;
    let prior = &before.runner;
    let after = &board["runner"];
    let rows = after["other"].as_array()?;
    let count = usize::from(*n);
    if rows.len() != prior.removed.len() + count + 1
        || rows.iter().any(|p| p["otherZone"] != "removed")
        || prior
            .removed
            .iter()
            .zip(rows)
            .any(|(p, row)| row["id"] != p.id.name())
        || rows.last()?["id"] != event.name()
        || !after["discard"].as_array()?.is_empty()
        || after["hand"].as_array()?.len() != suffix.len().min(usize::from(*draw))
    {
        return None;
    }
    let mut order = rows[prior.removed.len()..][..count]
        .iter()
        .map(|row| id(row["id"].as_str()?).ok())
        .collect::<Option<Vec<_>>>()?;
    order.extend_from_slice(suffix);
    let mut inventory: Vec<_> = prior.hand.iter().map(|p| p.id).collect();
    inventory.swap_remove(inventory.iter().position(|p| *p == event)?);
    inventory.extend(prior.deck.iter().chain(&prior.discard).map(|p| p.id));
    let mut observed = order.clone();
    inventory.sort_unstable();
    observed.sort_unstable();
    (inventory == observed).then_some(order)
}

fn installed(before: &Game, played: &Value, board: &Value) -> Option<(usize, PrintId)> {
    if before.side != Side::Corp
        || played["actor"] != "corp"
        || played["kind"] != "install"
        || played.get("server").is_some()
        || before.prompt?.effect
            != Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Deck)))
    {
        return None;
    }
    let print = selection(played)?;
    let order = board["corp"]["deckOrder"].as_array()?;
    let n = order.len();
    let mut copies = before.corp.deck.iter().filter(|p| p.id.name() == print);
    let copy = copies.next()?;
    let menu = before.actions();
    if before.corp.deck.len() != n + 1
        || !menu.contains(&Action::Select(copy.uid))
        || copies.clone().count() != order.iter().filter(|id| **id == print).count()
        || copies.any(|other| {
            copy.faceup
                || copy.runner_seen
                || !same_copy_state(copy, other)
                || !menu.contains(&Action::Select(other.uid))
        })
    {
        return None;
    }
    let prior = before
        .servers
        .iter()
        .flat_map(|s| s.ice.iter().chain(&s.root))
        .filter(|p| p.id == copy.id && p.host.is_none())
        .count();
    let mut now = 0;
    for site in board["servers"].as_array()? {
        now += site["ice"]
            .as_array()?
            .iter()
            .chain(site["root"].as_array()?)
            .filter(|p| p["id"] == print)
            .count();
    }
    (now == prior + 1).then_some((n, copy.id))
}

/// Inserting a missing selected print ahead of the observed suffix can
/// make only one of two copies reach the recorded order. That copy is
/// still a witness, even if there is no second surviving candidate.
pub(super) fn immediate_witness(
    prior: &Bindings,
    before: &Game,
    command: &Value,
    after: &Game,
) -> Check<bool> {
    if before.side != Side::Corp
        || before.prompt.map(|p| p.effect)
            != Some(Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(
                Origin::Deck,
            ))))
        || before.corp.deck.len() != after.corp.deck.len() + 1
        || command["kind"] != "install"
        || command.get("server").is_some()
    {
        return Ok(false);
    }
    let Some(print) = selection(command) else {
        return Ok(false);
    };
    let mut copies = before.corp.deck.iter().filter(|p| p.id.name() == print);
    if copies.clone().count() < 2 {
        return Ok(false);
    }
    let card = selection_from_deck(before, after, true).ok_or("ambiguous")?;
    if card.id.name() != print
        || !matches!(
            destination(after, card),
            Some(Destination::Root(..) | Destination::Ice(..))
        )
        || copies.any(|p| !same_copy_state(p, card) || !prior.anonymous_deck_copy(p))
    {
        return Err("ambiguous");
    }
    Ok(true)
}

// Legacy recordings have a structured ordinal in the message arguments,
// but no corresponding event field. Decode only the two exact archived
// schemas, never rendered text, a previous log row, or a row for a
// different server. A matching depth is still subject to all board checks.
fn depth(row: &Value) -> Check<Option<Occurrence>> {
    let message = &row["message"];
    let fact: fn(usize) -> Occurrence = match message["key"].as_str() {
        Some("Corp installs card {n} from the top of {server}") => Occurrence::RdInstallDepth,
        Some("Corp trashes card {n} from the top of {server}") => Occurrence::RdTrashDepth,
        _ => return Ok(None),
    };
    let args = &message["args"];
    let Some(index) = args["n"].as_u64().and_then(|n| usize::try_from(n).ok()) else {
        return Err("deck depth");
    };
    if index == 0
        || row["kind"] != "other"
        || row["side"] != "corp"
        || args["server"]["key"] != "R&D"
    {
        return Err("deck depth");
    }
    Ok(Some(fact(index)))
}

pub(super) fn check_depth(previous: &Bindings, board: &Value, after: &Game) -> Check<()> {
    let Some(messages) = previous.messages(board) else {
        return Ok(());
    };
    let mut actual = after.activity().events.iter().map(|e| &e.fact).filter(|f| {
        matches!(
            f,
            Occurrence::RdInstallDepth(_) | Occurrence::RdTrashDepth(_)
        )
    });
    let mut observed = false;
    for row in messages {
        if let Some(recorded) = depth(row)? {
            if actual.next() != Some(&recorded) {
                return Err("deck depth");
            }
            observed = true;
        }
    }
    if observed && actual.next().is_some() {
        return Err("deck depth");
    }
    Ok(())
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Witness {
    #[default]
    Exact,
    Search,
    Draw,
    Continuation,
    PreRemovalPrice,
}

#[derive(Default)]
pub(super) struct Alternatives {
    copies: Vec<Uid>,
    last_draw: Option<Box<ManualMatch>>,
}

impl Alternatives {
    pub(super) fn witness(&self) -> Witness {
        if self.last_draw.is_some() {
            Witness::Draw
        } else if self.copies.is_empty() {
            Witness::Exact
        } else {
            Witness::Search
        }
    }

    pub(super) fn compare(
        &mut self,
        prior: &Bindings,
        before: &ManualMatch,
        played: &Value,
        first: &ManualMatch,
        next: &ManualMatch,
    ) -> Check<()> {
        let a = first.trusted_game();
        let b = next.trusted_game();
        if played["actor"] == "runner"
            && played["kind"] == "select"
            && played["purpose"] == "discard"
            && verify(a)? == [false; 2]
            && verify(b)? == [false; 2]
        {
            let print = selection(played).ok_or("ambiguous")?;
            // Three identical cards can occur together. Prove each
            // adjacent transposition, never jump over a different copy.
            let other = self.last_draw.as_deref().unwrap_or(first);
            let [x, y] = trace7_live::manual::import::bottomed_draw(before, print, other, next)
                .ok_or("ambiguous")?;
            if !prior.anonymous_deck_copy(x)
                || !prior.anonymous_deck_copy(y)
                || !self.copies.is_empty()
            {
                return Err("ambiguous");
            }
            self.last_draw = Some(Box::new(next.clone()));
            return Ok(());
        }
        if self.last_draw.is_some() {
            return Err("ambiguous");
        }
        self.check(before.trusted_game(), played, a, b)
    }

    /// The caller has checked both candidate boards and all prior bindings.
    /// Reject any ambiguity involving the same copy, a different destination
    /// or a command naming anything more specific than one print.
    pub(super) fn check(
        &mut self,
        before: &Game,
        played: &Value,
        first: &Game,
        next: &Game,
    ) -> super::Check<()> {
        let reject = "ambiguous";
        let print = selection(played).ok_or(reject)?;
        let placement = played["kind"] == "install" && before.side == Side::Corp;
        let a = selection_from_deck(before, first, placement).ok_or(reject)?;
        let b = selection_from_deck(before, next, placement).ok_or(reject)?;
        if played["actor"] != before.side.name()
            || a.uid == b.uid
            || a.id.name() != print
            || !same_copy_state(a, b)
            || first.prompt.map(|q| q.effect) != next.prompt.map(|q| q.effect)
            || destination(first, a).ok_or(reject)? != destination(next, b).ok_or(reject)?
            || !same_copy_state(
                first.piece(a.uid).ok_or(reject)?,
                next.piece(b.uid).ok_or(reject)?,
            )
            || self.copies.contains(&b.uid)
        {
            return Err(reject);
        }
        self.copies.push(b.uid);
        Ok(())
    }
}

#[derive(PartialEq)]
enum Destination {
    Hand(usize),
    Rig(usize),
    Aside(usize),
    Installing(Option<Uid>),
    PendingServer(Uid),
    PendingMove,
    Top,
    Root(usize, usize),
    Ice(usize, usize),
}

fn destination(after: &Game, card: &Piece) -> Option<Destination> {
    let seat = card.id.card().side;
    let same = |p: &Piece| p.uid == card.uid;
    if let Some(i) = after.player(seat).hand.iter().position(same) {
        return Some(Destination::Hand(i));
    }
    if let Some(i) = after.rig.iter().position(same) {
        return Some(Destination::Rig(i));
    }
    if let Some(source) = after.install_destination(card) {
        return Some(Destination::PendingServer(source));
    }
    if seat == Side::Corp {
        if pending_move(after) == Some(card.uid) {
            return Some(Destination::PendingMove);
        }
        if extracted(after, seat) == Some(card.uid) && after.corp.deck.first().is_some_and(same) {
            return Some(Destination::Top);
        }
        for (site, server) in after.servers.iter().enumerate() {
            if let Some(i) = server.root.iter().position(same) {
                return Some(Destination::Root(site, i));
            }
            if let Some(i) = server.ice.iter().position(same) {
                return Some(Destination::Ice(site, i));
            }
        }
    }
    let board = Board { g: after, seat };
    if let Some(i) = board
        .off_board(seat)
        .position(|(p, zone)| same(p) && zone == OffBoard::Aside)
    {
        return Some(Destination::Aside(i));
    }
    board
        .placements()
        .find_map(|(p, host)| same(p).then_some(Destination::Installing(host)))
}

fn pending_move(g: &Game) -> Option<Uid> {
    let prompt = g.prompt?;
    (g.side == Side::Corp
        && prompt.owner == g.side
        && matches!(
            prompt.effect,
            Effect::Corp(
                CorpEffect::Orders(Orders::PlaceRevealed) | CorpEffect::ConfirmFreeInstall
            )
        ))
    .then_some(prompt.source)
}

pub(super) fn selection(played: &Value) -> Option<&str> {
    let target = match played["kind"].as_str()? {
        "select" => {
            let [target] = played["targets"].as_array()?.as_slice() else {
                return None;
            };
            target
        }
        "install" => &played["card"],
        _ => return None,
    };
    if target.as_object()?.len() != 1 {
        return None;
    }
    target["id"].as_str()
}

fn same_copy_state(a: &Piece, b: &Piece) -> bool {
    let mut candidate = b.clone();
    candidate.uid = a.uid;
    candidate.handle = a.handle;
    &candidate == a
}

fn selection_from_deck<'a>(before: &'a Game, after: &Game, placement: bool) -> Option<&'a Piece> {
    let side = before.side;
    let pile = &before.player(side).deck;
    let remaining = &after.player(side).deck;
    if !verify(after).ok()?[side as usize] {
        return None;
    }
    let mut selected = None;
    let mut drawn = None;
    match pile.len().checked_sub(remaining.len())? {
        0 if side == Side::Corp => {
            // A pending destination binds an exact physical copy, as
            // does the engine's shuffle-then-extract operation. No
            // arbitrary choice of an equal print from the pile.
            let uid = if placement && after.side == side {
                remaining
                    .iter()
                    .find(|p| after.install_destination(p).is_some())?
                    .uid
            } else if !placement {
                pending_move(after).or_else(|| {
                    extracted(after, side)
                        .filter(|&uid| remaining.first().is_some_and(|p| p.uid == uid))
                })?
            } else {
                return None;
            };
            selected = Some(pile.iter().find(|p| p.uid == uid)?);
        }
        1 => {}
        2 if !placement && side == Side::Corp => drawn = Some(drawn_to_hq(after)?),
        _ => return None,
    }
    // Every other physical copy must remain, with a new shuffle handle.
    for p in pile {
        if let Some(now) = remaining.iter().find(|q| q.uid == p.uid) {
            if p.handle == now.handle || !same_copy_state(p, now) {
                return None;
            }
        } else if drawn != Some(p.uid) && selected.replace(p).is_some() {
            return None;
        }
    }
    let p = selected?;
    if drawn.is_some() && after.corp.hand.iter().rev().nth(1)?.uid != p.uid {
        return None;
    }
    (!p.faceup && !p.runner_seen).then_some(p)
}

/// A search can be followed by the mandatory draw in the same decision.
/// Demand an actual single draw event naming the new hand handle, not a
/// guess from hand or deck size.
fn drawn_to_hq(after: &Game) -> Option<Uid> {
    let last = after.corp.hand.last()?;
    let mut draws = after
        .activity()
        .events
        .iter()
        .filter_map(|entry| match &entry.fact {
            Occurrence::Draw {
                side: Side::Corp,
                cards,
            } => Some(cards.as_slice()),
            _ => None,
        });
    let [draw] = draws.next()? else {
        return None;
    };
    (draws.next().is_none() && *draw == trace7_rules::Source::from(last)).then_some(draw.uid)
}

#[cfg(test)]
mod tests {
    use super::super::bindings::duplicate_deal;
    use super::*;
    use serde_json::json;
    use trace7_rules::{Side::Corp, replay_audit::scoped};

    fn search(before: &Game, i: usize) -> Game {
        let mut game = before.clone();
        let mut card = game.corp.deck.remove(i);
        game.shuffle(Corp);
        game.rotate(&mut card);
        game.corp.hand.push(card);
        game
    }

    fn select() -> Value {
        json!({"kind":"select","actor":"corp","targets":[{"id":"hedge_fund"}]})
    }

    #[test]
    fn removed_top_cards_precede_draws_and_exclude_prior_removals_and_the_play() {
        use trace7_rules::id;
        let mut game = duplicate_deal();
        game.side = Side::Runner;
        let p = &mut game.runner;
        p.hand[0].id = id("ashen_epilogue").unwrap();
        p.hand[1].id = id("fermenter").unwrap();
        let mut old = p.deck.pop().unwrap();
        old.id = id("cookbook").unwrap();
        p.removed.push(old);
        p.discard.append(&mut p.deck);
        let play = json!({"actor":"runner","kind":"play","card":{"id":"ashen_epilogue"}});
        let mut board = json!({"runner":{"discard":[],"hand":[{"id":"sure_gamble"}],
            "other":["cookbook","sure_gamble","fermenter","sure_gamble",
                     "sure_gamble","sure_gamble","ashen_epilogue"]}});
        for row in board["runner"]["other"].as_array_mut().unwrap() {
            *row = json!({"id":*row,"otherZone":"removed"});
        }
        let draw = id("sure_gamble").unwrap();
        let recover = |board: &Value| orders(Some(&game), &play, board, [vec![], vec![draw]]);
        let mut expected = vec![draw; 6];
        expected[1] = id("fermenter").unwrap();
        assert_eq!(recover(&board)[1], expected);
        board["runner"]["other"][2]["id"] = json!("sure_gamble");
        assert_eq!(recover(&board)[1], [draw]);
        board["runner"]["other"][2]["id"] = json!("fermenter");
        board["runner"]["other"][2]["otherZone"] = json!("aside");
        assert_eq!(recover(&board)[1], [draw]);
    }

    #[test]
    fn a_legacy_rd_ordinal_binds_one_real_decision_to_the_recorded_slot() {
        use trace7_rules::cards::selection::Selection;
        let mut before = duplicate_deal();
        before
            .ask(
                Corp,
                Corp,
                before.corp.identity.uid,
                Effect::Corp(CorpEffect::SelectCards(Selection::FilterRd(3))),
            )
            .unwrap();
        let mut prior = Bindings::default();
        let mut board = super::super::bindings::snapshot(&before);
        board["logCount"] = 1.into();
        prior.verify(&before, &board).unwrap();
        let slot = |n| {
            json!({"kind":"other","side":"corp","message":{
            "key":"Corp trashes card {n} from the top of {server}",
            "args":{"n":n,"server":{"key":"R&D"}}}})
        };
        board["logMessages"] = json!([slot(1), slot(2)]);
        board["logCount"] = 2.into();
        let choose = |i: usize| {
            let mut after = before.clone();
            after.begin_recording();
            after
                .apply(Action::Select(before.corp.deck[i].uid))
                .unwrap();
            after
        };
        let correct = choose(1);
        check_depth(&prior, &board, &correct).unwrap();
        assert_eq!(check_depth(&prior, &board, &choose(0)), Err("deck depth"));
        board["logMessages"][1]["message"]["args"]["server"]["key"] = "HQ".into();
        assert_eq!(check_depth(&prior, &board, &correct), Err("deck depth"));
    }

    #[test]
    fn immediate_install_requires_legal_equivalent_copies_and_every_remaining_print() {
        let mut before = duplicate_deal();
        let print = trace7_rules::id("ice_wall").unwrap();
        before.corp.deck[0].id = print;
        let command = json!({"kind":"install","actor":"corp","card":{"id":"ice_wall"}});
        let board = json!({
            "corp":{"deckOrder":["hedge_fund","hedge_fund"]},
            "servers":[{"ice":[{"id":"ice_wall"}],"root":[]}]
        });
        let observed = [vec![before.corp.deck[1].id; 2], vec![]];
        assert_eq!(
            orders(Some(&before), &command, &board, observed.clone()),
            observed
        );
        let effect = Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Deck)));
        before
            .ask(Corp, Corp, before.corp.identity.uid, effect)
            .unwrap();
        assert_eq!(installed(&before, &command, &board), Some((2, print)));
        let restored = orders(Some(&before), &command, &board, observed.clone());
        assert_eq!(restored[0][0], print);
        assert_eq!(&restored[0][1..], observed[0]);
        let mut no_install = board.clone();
        no_install["servers"][0]["ice"] = json!([]);
        assert_eq!(installed(&before, &command, &no_install), None);
        before.corp.deck[1].id = print;
        assert_eq!(installed(&before, &command, &board), None);
        let mut repeated = board;
        repeated["corp"]["deckOrder"][1] = "ice_wall".into();
        assert_eq!(installed(&before, &command, &repeated), Some((2, print)));
        before.corp.deck[1].runner_seen = true;
        assert_eq!(installed(&before, &command, &repeated), None);
    }

    #[test]
    fn a_forced_install_with_only_one_surviving_order_is_still_a_witness() {
        let mut before = duplicate_deal();
        let print = trace7_rules::id("eminent_domain").unwrap();
        let mut source = before.corp.hand.pop().unwrap();
        source.id = print;
        let grant = source.uid;
        before.corp.scored.push(source);
        before.corp.deck[0].id = print;
        before.corp.deck[1].id = print;
        let order = [vec![print, before.corp.deck[2].id, print], vec![]];
        let cmd = json!({"kind":"install","actor":"corp","card":{"id":print.name()}});
        let mut exposed = before.clone();
        exposed.corp.hand.push(exposed.corp.deck.remove(0));
        let mut known = Bindings::default();
        known
            .verify(&exposed, &super::super::bindings::snapshot(&exposed))
            .unwrap();
        let effect = Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Deck)));
        before.ask(Corp, Corp, grant, effect).unwrap();
        let () = scoped(order, Default::default(), || {
            let mut after = before.clone();
            after
                .apply(Action::Select(before.corp.deck[0].uid))
                .unwrap();
            assert_eq!(after.corp.deck.len(), 2);
            assert_eq!(
                immediate_witness(&Bindings::default(), &before, &cmd, &after),
                Ok(true)
            );
            assert_eq!(
                immediate_witness(&known, &before, &cmd, &after),
                Err("ambiguous")
            );
        });
    }

    #[test]
    fn one_more_missing_card_demands_the_exact_draw_receipt() {
        let mut before = duplicate_deal();
        before.begin_recording();
        let orders = [vec![before.corp.deck[0].id; 2], vec![]];
        let checked = scoped(orders, Default::default(), || {
            let mut first = search(&before, 0);
            let mut second = search(&before, 1);
            first.draw(Corp, 1).unwrap();
            second.draw(Corp, 1).unwrap();
            Alternatives::default()
                .check(&before, &select(), &first, &second)
                .unwrap();
            second.begin_recording();
            Alternatives::default().check(&before, &select(), &first, &second)
        });
        assert_eq!(checked, Err("ambiguous"));
    }

    #[test]
    fn a_retained_reveal_binds_the_same_destination_prompt() {
        let before = duplicate_deal();
        let orders = [vec![before.corp.deck[0].id; 3], vec![]];
        let check = scoped(orders, Default::default(), || {
            let pending = |index: usize, action| {
                let mut game = before.clone();
                let uid = game.corp.deck[index].uid;
                game.shuffle(Corp);
                game.ask(Corp, Corp, uid, Effect::Corp(action)).unwrap();
                game
            };
            let effect = CorpEffect::Orders(Orders::PlaceRevealed);
            let first = pending(0, effect);
            let second = pending(1, effect);
            let other = pending(1, CorpEffect::ConfirmFreeInstall);
            Alternatives::default()
                .check(&before, &select(), &first, &second)
                .unwrap();
            Alternatives::default().check(&before, &select(), &first, &other)
        });
        assert_eq!(check, Err("ambiguous"));
    }

    #[test]
    fn an_unchanged_shuffled_pile_requires_the_same_pending_install_instruction() {
        use trace7_rules::{
            Effect,
            cards::{CorpEffect, Orders},
            id,
        };
        let mut before = duplicate_deal();
        let print = id("ice_wall").unwrap();
        for card in &mut before.corp.deck {
            card.id = print;
        }
        let source = before.corp.identity.uid;
        let orders = [vec![print; before.corp.deck.len()], vec![]];
        let install = json!({"kind":"install","actor":"corp","card":{"id":"ice_wall"}});
        let result = scoped(orders, Default::default(), || {
            let pending = |index: usize, source: Uid| {
                let mut game = before.clone();
                let uid = game.corp.deck[index].uid;
                game.shuffle(Corp);
                let effect = Effect::Corp(CorpEffect::Orders(Orders::DestinationFor {
                    source,
                    except_root: None,
                }));
                game.ask(Corp, Corp, uid, effect).unwrap();
                game
            };
            let first = pending(0, source);
            let second = pending(1, source);
            let mut uncommitted = second.clone();
            uncommitted.prompt = None;
            let other = pending(1, before.corp.hand[0].uid);
            let select = json!({"kind":"select","actor":"corp","targets":[{"id":"ice_wall"}]});
            for (command, next) in [
                (&install, &uncommitted),
                (&install, &other),
                (&select, &second),
            ] {
                assert!(
                    Alternatives::default()
                        .check(&before, command, &first, next)
                        .is_err()
                );
            }
            Alternatives::default().check(&before, &install, &first, &second)
        });
        assert!(result.is_ok());
    }

    #[test]
    fn only_distinct_indistinguishable_copies_can_witness_a_search() {
        let before = duplicate_deal();
        let orders = [
            vec![before.corp.deck[0].id; before.corp.deck.len() - 1],
            vec![],
        ];
        let checked = scoped(orders, Default::default(), || {
            let first = search(&before, 0);
            let second = search(&before, 1);
            let third = search(&before, 2);
            let mut alternatives = Alternatives::default();
            assert!(alternatives.witness() == Witness::Exact);
            assert!(
                alternatives
                    .check(&before, &select(), &first, &first)
                    .is_err()
            );
            alternatives
                .check(&before, &select(), &first, &second)
                .unwrap();
            alternatives
                .check(&before, &select(), &first, &third)
                .unwrap();
            assert!(alternatives.witness() == Witness::Search);
            assert!(
                alternatives
                    .check(&before, &select(), &first, &second)
                    .is_err()
            );
            let mut marked = before.clone();
            marked.corp.deck[1].power += 1;
            let mut short = second.clone();
            short.corp.deck.pop();
            let mut different = second.clone();
            different.corp.hand.last_mut().unwrap().faceup = true;
            let mut misplaced = second.clone();
            let end = misplaced.corp.hand.len() - 1;
            misplaced.corp.hand.swap(0, end);
            for (start, next) in [
                (&marked, &second),
                (&before, &short),
                (&before, &different),
                (&before, &misplaced),
            ] {
                assert!(
                    Alternatives::default()
                        .check(start, &select(), &first, next)
                        .is_err()
                );
            }
            for command in [
                json!({"kind":"select","actor":"corp","targets":[{"id":"hedge_fund","uid":"bound"}]}),
                json!({"kind":"select","actor":"corp","targets":[{"id":"hedge_fund"},{"id":"hedge_fund"}]}),
                json!({"kind":"install","actor":"corp","card":{"id":"ice_wall"}}),
                json!({"kind":"install","actor":"runner","card":{"id":"hedge_fund"}}),
            ] {
                assert!(
                    Alternatives::default()
                        .check(&before, &command, &first, &second)
                        .is_err()
                );
            }
            (first, second)
        });
        // Seeded paths, or shuffles from earlier revisions, cannot use it.
        assert!(
            Alternatives::default()
                .check(&before, &select(), &checked.0, &checked.1)
                .is_err()
        );
    }
}
