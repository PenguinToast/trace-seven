//! Live, public encounter features on one manual-compact-2 frame. The layout,
//! registrations and board row addresses stay unchanged.
use crate::catalog::card;
use crate::game::{Action, Game};
use crate::{breakers, encounter, rig::hosts, tensor};
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

type Face = [i16; 32];
type Choice = [i16; tensor::ACTION];
// End (including conditional), damage, tag, credit loss, trash, no steal.
type Effect = [i16; 6];

#[derive(Deserialize)]
struct Previews {
    ice: HashMap<String, Vec<Effect>>,
    before: Effect,
    after: Effect,
    granted: Effect,
    replacement: Effect,
}

static PREVIEW: LazyLock<Previews> =
    LazyLock::new(|| serde_json::from_str(include_str!("../preview.json")).unwrap());

// Use installed pieces only. A hosted *uninstalled* card may be a visible
// program with the same print as a breaker elsewhere on the table.
fn program(g: &Game, slot: usize, row: &mut Face) -> Result<(), &'static str> {
    let p = &g.rig.pieces[slot];
    if row[0] != p.id as i16 || !matches!(row[1], 13 | 17) {
        return Err("Compact rig projection out of order");
    }
    if card(p.id).strength.is_some() {
        row[12] = breakers::strength(g, slot);
    }
    Ok(())
}

fn rig(g: &Game, root: usize, board: &mut [Face]) -> Result<(), &'static str> {
    program(g, root, &mut board[0])?;
    let mut previous = root;
    let mut cursor = 0;
    for child in g.rig.nested.children(root) {
        let p = &g.rig.pieces[previous];
        cursor += 1
            + usize::from(p.copies)
            + g.rig.faceup_hosted(p).len()
            + g.rig.nested.held(previous).len();
        let row = board.get_mut(cursor).ok_or("Missing compact hosted card")?;
        program(g, child, row)?;
        previous = child;
    }
    Ok(())
}

fn ice(
    g: &Game,
    board: &mut [Face],
    menu: &[Action],
    actions: &mut [Choice],
) -> Result<(), &'static str> {
    let (row, rest) = board.split_first_mut().unwrap();
    let server = &g.servers.sites[row[2] as usize - 1];
    let k = row[3] as usize - 1;
    let site = (server.id, true, k);
    let p = &server.ice[k];
    let current = g.run.as_ref().is_some_and(|r| match &r.encounter {
        Some(e) => e.site == site,
        None => r.approached_ice == Some(p.instance),
    });
    row[16] = i16::from(current);
    // A visible Runner program on an unrezzed ice retains its own strength.
    if rest.first().is_some_and(|r| r[1] == 17) {
        for (row, (slot, _)) in rest.iter_mut().zip(
            g.rig
                .pieces
                .iter()
                .enumerate()
                .filter(|(_, p)| p.host == Some(site)),
        ) {
            program(g, slot, row)?;
        }
    }
    // A remembered seenId permits looking up printed text, never live stats.
    if !g.side.is_corp() && row[5] == 0 {
        return Ok(());
    }
    let c = card(p.id);
    let name = c.id.as_str();
    let run = g.run.as_ref();
    let encounter = run
        .and_then(|r| r.encounter.as_ref())
        .filter(|e| p.rezzed && e.site == site);
    let (count, before, after, spent, no_end, replacement) = if let Some(e) = encounter {
        row[12] = encounter::strength(e);
        let active = tensor::run_phase(g, run.unwrap()) == "encounter-ice";
        (
            e.count,
            e.before,
            e.after,
            e.broken | e.fired,
            active && e.no_end,
            active && encounter::bankhar(g),
        )
    } else {
        row[12] = server.ice_strength(g, k, server.rime_bonus()) + hosts::modifier(g, site);
        let hush = hosts::attached(g, site, "hush");
        let count = match name {
            "echo" if p.rezzed && !hush => p.power,
            "envelopment" if p.rezzed && !hush => p.power + 1,
            "winchester" if p.rezzed && !hush && server.id == "hq" => 3,
            _ => c.printed.rows,
        };
        let after = run
            .filter(|_| !hush)
            .map_or(0, |r| r.extra_rows(p.instance));
        (count + after, 0, after, 0, false, false)
    };
    let base = PREVIEW.ice.get(name).ok_or("Missing public ice preview")?;
    let effect = |i: u8| -> Result<Effect, &'static str> {
        let mut fx = if replacement {
            PREVIEW.replacement
        } else if i < before {
            PREVIEW.before
        } else if i >= count - after {
            PREVIEW.after
        } else if name == "starlit_knight" && usize::from(i - before) >= base.len() {
            PREVIEW.granted
        } else {
            // Envelopment's last arrow always trashes itself. Counters add
            // conditional or unconditional ends before it, never after it.
            let index = match name {
                "echo" => 0,
                "envelopment" if i + 1 == count - after => base.len() - 1,
                "envelopment" => 0,
                _ => usize::from(i - before),
            };
            *base.get(index).ok_or("Unknown public ice row")?
        };
        if no_end {
            fx[0] = 0;
        }
        Ok(fx)
    };
    let settled = |i: u8| i < 32 && spent & (1 << i) != 0;
    row[13] = 0;
    row[14] = 0;
    for i in 0..count {
        if !settled(i) {
            row[13] += 1;
            row[14] += effect(i)?[0];
        }
    }
    if current {
        for (a, row) in menu.iter().zip(actions) {
            if let Some(i) = a.sub_index {
                if i >= count || settled(i) {
                    return Err("Unavailable compact subroutine");
                }
                let fx = effect(i)?;
                row[21] = fx[0];
                row[26..31].copy_from_slice(&fx[1..]);
            }
        }
    }
    Ok(())
}

/// Apply after compact encoding and before caching this seat's selected row.
/// Public deckPosition is an explicit offer. Never read a private stack slot.
pub fn enrich(game: &Game, menu: &[Action], words: &mut [i16]) -> Result<(), &'static str> {
    const START: usize = 4 + 48;
    if words.len() < START || words[0] < 0 || words[1] as usize != menu.len() {
        return Err("Invalid compact header");
    }
    let n = words[0] as usize;
    if words.len() != START + n * 33 + menu.len() * tensor::ACTION {
        return Err("Invalid compact frame length");
    }
    let (faces, tail) = words[START..].split_at_mut(n * 32);
    let board = faces.as_chunks_mut::<32>().0;
    let actions = tail[..menu.len() * tensor::ACTION]
        .as_chunks_mut::<{ tensor::ACTION }>()
        .0;
    let mut roots = game
        .rig
        .pieces
        .iter()
        .enumerate()
        .filter(|(i, p)| p.host.is_none() && game.rig.nested.parent(*i).is_none());
    let mut current = None;
    for i in 0..n {
        match board[i][1] {
            13 => {
                let (slot, _) = roots.next().ok_or("Missing compact rig piece")?;
                rig(game, slot, &mut board[i..])?;
            }
            15 => {
                ice(game, &mut board[i..], menu, actions)?;
                if board[i][16] != 0 {
                    current = Some(i);
                }
            }
            _ => {}
        }
    }
    for (a, row) in menu.iter().zip(actions) {
        row[11] = a.deck_position.unwrap_or(0) as i16;
        if let Some(i) = current
            && row[3] == 0
            && (a.sub_index.is_some()
                || a.break_count.unwrap_or(0) > 0
                || matches!(a.dynamic, Some("pump" | "auto-pump-and-break")))
        {
            row[3] = i as i16 + 1;
            row[24..26].copy_from_slice(&board[i][2..4]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{Side, id},
        menu::test_game,
        servers::Installed,
        tensor::Encoder,
    };

    fn game(name: &str, hand: &[&str]) -> Game {
        let mut g = test_game(Side::Runner, hand, 4, 30);
        g.servers.installed_count = 1;
        g.servers.sites[0].ice.push(Installed {
            id: id(name).unwrap(),
            instance: 1,
            rezzed: true,
            seen: false,
            serial: 1,
            faceup_agenda: false,
            power: 0,
            credit: 0,
            advancement: 0,
            extra: Default::default(),
        });
        g
    }

    fn menu(g: &Game) -> Vec<Action> {
        let mut options = vec![];
        g.actions(&mut options);
        options
    }

    fn play(g: &mut Game, kind: &str) {
        g.apply(menu(g).into_iter().find(|a| a.kind == kind).unwrap())
            .unwrap();
    }

    fn frame(g: &Game, previous: Option<Choice>) -> (Vec<Face>, Vec<Choice>) {
        let mut encoder = Encoder::default();
        let mut words = vec![];
        let menu = menu(g);
        encoder.encode(g, &[], &menu, previous, &mut words);
        encoder.enrich(g, &menu, &mut words).unwrap();
        let n = words[0] as usize;
        let faces = words[52..52 + n * 32].as_chunks::<32>().0.to_vec();
        (faces, encoder.choices)
    }

    fn ice(faces: &[Face]) -> &Face {
        faces.iter().find(|r| r[1] == 15).unwrap()
    }

    #[test]
    fn an_ice_back_is_current_without_exposing_live_properties_even_after_a_disclosure() {
        let mut g = game("palisade", &[]);
        g.servers.sites[0].ice[0].rezzed = false;
        play(&mut g, "run");
        play(&mut g, "continue");
        play(&mut g, "continue");
        let hidden = frame(&g, None);
        assert_eq!(&ice(&hidden.0)[12..=16], &[0, 0, 0, 0, 1]);
        g.servers.sites[0].ice[0].id = id("bran_1_0").unwrap();
        g.deal.corp.deck.reverse();
        assert_eq!(hidden, frame(&g, None));
        g.servers.sites[0].ice[0].seen = true;
        let revealed = frame(&g, None);
        assert!(ice(&revealed.0)[0] > 0);
        assert_eq!(&ice(&revealed.0)[12..=16], &[0, 0, 0, 0, 1]);
        play(&mut g, "continue");
        assert_eq!(g.side, Side::Corp);
        assert_eq!(&ice(&frame(&g, None).0)[12..=16], &[6, 3, 2, 0, 1]);
    }

    #[test]
    fn a_pump_tracks_the_current_copy_and_break_choices_preserve_original_indices() {
        let mut g = game("bran_1_0", &["cleaver"]);
        play(&mut g, "play");
        if g.phase == crate::game::Phase::Program {
            play(&mut g, "choice");
        }
        play(&mut g, "continue");
        play(&mut g, "continue");
        play(&mut g, "run");
        for _ in 0..4 {
            play(&mut g, "continue");
        }
        for expected in 3..6 {
            let (faces, choices) = frame(&g, None);
            let options = menu(&g);
            let i = options
                .iter()
                .position(|a| a.dynamic == Some("pump"))
                .unwrap();
            assert_eq!(faces[choices[i][2] as usize - 1][12], expected);
            assert_eq!(&faces[choices[i][3] as usize - 1], ice(&faces));
            assert_eq!(&choices[i][24..26], &[1, 1]);
            g.apply(options[i]).unwrap();
        }
        let manual = menu(&g)
            .into_iter()
            .find(|a| a.break_count == Some(2))
            .unwrap();
        g.apply(manual).unwrap();
        let choices = frame(&g, None).1;
        assert_eq!(choices.iter().map(|a| a[21]).collect::<Vec<_>>(), [0, 1, 1]);
        g.apply(menu(&g)[1]).unwrap();
        let (faces, remaining) = frame(&g, Some(choices[1]));
        assert_eq!(&ice(&faces)[13..15], &[2, 1]);
        assert_eq!((remaining[0][12], remaining[1][12]), (1, 3));
        let previous = faces.iter().find(|r| r[1] == 22).unwrap();
        assert_eq!(
            (previous[4], previous[5], previous[10], previous[17]),
            (1, 1, 2, 1)
        );
        g.run.as_mut().unwrap().encounter.as_mut().unwrap().no_end = true;
        let (faces, remaining) = frame(&g, None);
        assert_eq!(&ice(&faces)[13..15], &[2, 0]);
        assert_eq!(remaining[1][21], 0);
    }

    #[test]
    fn movement_never_transfers_the_current_ice_marker_to_another_copy() {
        let mut g = game("tatu_bola", &["cleaver"]);
        g.deal.corp.hand = vec![id("tatu_bola").unwrap()];
        play(&mut g, "play");
        if g.phase == crate::game::Phase::Program {
            play(&mut g, "choice");
        }
        play(&mut g, "continue");
        play(&mut g, "continue");
        play(&mut g, "run");
        for _ in 0..4 {
            play(&mut g, "continue");
        }
        play(&mut g, "dynamic-ability");
        play(&mut g, "continue");
        play(&mut g, "continue");
        assert_eq!(ice(&frame(&g, None).0)[16], 1);
        let mut keep = g.clone();
        play(&mut keep, "choice");
        assert_eq!(ice(&frame(&keep, None).0)[16], 1);
        play(&mut g, "select");
        let (board, actions) = frame(&g, None);
        assert_eq!(g.phase, crate::game::Phase::Movement);
        assert_eq!(ice(&board)[16], 0);
        let pump = actions.iter().find(|a| a[20] == 1).unwrap();
        assert_eq!((pump[3], pump[24], pump[25]), (0, 0, 0));
    }

    #[test]
    fn removing_an_inner_envelopment_does_not_mark_the_already_passed_outer_ice() {
        let mut g = game("envelopment", &[]);
        let mut outer = g.servers.sites[0].ice[0].clone();
        outer.instance = 2;
        outer.rezzed = false;
        g.servers.sites[0].ice.push(outer);
        g.servers.installed_count = 2;
        play(&mut g, "run");
        for _ in 0..4 {
            play(&mut g, "continue");
        }
        assert_eq!(g.phase, crate::game::Phase::Movement);
        let (faces, _) = frame(&g, None);
        assert_eq!(
            faces.iter().find(|r| r[1] == 15 && r[16] == 1).unwrap()[3],
            2
        );
        for _ in 0..5 {
            play(&mut g, "continue");
        }
        assert_eq!(g.phase, crate::game::Phase::ApproachIce);
        assert_eq!(ice(&frame(&g, None).0)[16], 1);
        for _ in 0..4 {
            play(&mut g, "continue");
        }
        assert_eq!(g.phase, crate::game::Phase::Movement);
        assert_eq!(g.servers.sites[0].ice.len(), 1);
        assert_eq!(ice(&frame(&g, None).0)[16], 0);
    }

    #[test]
    fn conditional_and_variable_subroutines_are_live_not_printed_counts() {
        for (name, power, live, ends) in [
            ("diviner", 0, 1, 1),
            ("winchester", 0, 3, 1),
            ("echo", 5, 5, 5),
            ("envelopment", 2, 3, 2),
            ("envelopment", 0, 1, 0),
        ] {
            let mut g = game(name, &[]);
            g.servers.sites[0].ice[0].power = power;
            assert_eq!(&ice(&frame(&g, None).0)[13..15], &[live, ends], "{name}");
        }
        let mut g = game("starlit_knight", &[]);
        g.points[0] = 4;
        g.tags = 3;
        play(&mut g, "run");
        for _ in 0..4 {
            play(&mut g, "continue");
        }
        assert_eq!(&ice(&frame(&g, None).0)[13..15], &[5, 3]);
    }

    #[test]
    fn private_stack_addresses_never_enter_the_public_position_field() {
        let g = game("palisade", &[]);
        let mut menu = [Action {
            kind: "choice",
            stack_slot: Some(17),
            ..Default::default()
        }; 2];
        menu[1].deck_position = Some(2);
        let mut encoder = Encoder::default();
        let mut words = vec![];
        encoder.encode(&g, &[], &menu, None, &mut words);
        encoder.enrich(&g, &menu, &mut words).unwrap();
        assert_eq!((encoder.choices[0][11], encoder.choices[1][11]), (0, 2));
        assert_eq!((encoder.choices[0][21], encoder.choices[1][21]), (1, 2));
    }
}
