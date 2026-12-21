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
type Preview = (Effect, [i16; 3]);

#[derive(Deserialize)]
struct Printed {
    ice: HashMap<String, Vec<Effect>>,
    before: Effect,
    after: Effect,
    granted: Effect,
    replacement: Effect,
    // Core damage, return to grip and self-trash, sparse by public print.
    details: HashMap<String, Vec<[i16; 3]>>,
}

struct Previews {
    ice: Vec<Option<Vec<Preview>>>,
    before: Preview,
    after: Preview,
    granted: Preview,
    replacement: Preview,
}

// Resolve public print names and sparse details once. Dynamic rows and
// changes to a settled subroutine still come from the live encounter.
static PREVIEW: LazyLock<Previews> = LazyLock::new(|| {
    let p: Printed = serde_json::from_str(include_str!("../preview.json")).unwrap();
    let preview = |name: &str, index: usize, effect| {
        (
            effect,
            p.details.get(name).map_or([0; 3], |rows| rows[index]),
        )
    };
    let mut ice: Vec<Option<Vec<Preview>>> = vec![None; crate::catalog::count() + 1];
    for (name, effects) in p.ice {
        let id = crate::catalog::id(&name).expect("printed ice preview");
        ice[id as usize] = Some(
            effects
                .into_iter()
                .enumerate()
                .map(|(i, fx)| preview(&name, i, fx))
                .collect(),
        );
    }
    // The catalogue exporter requires object identity with these exact
    // callbacks. Reuse their frozen public features, including sparse
    // details. Dynamic replacements and suppression still apply below.
    #[cfg(feature = "catalog-probe")]
    for slot in crate::catalog::primary_count() + 1..ice.len() {
        use crate::catalog_probe::{self, Sub};
        let id = slot as crate::deal::CardId;
        if catalog_probe::is_ice(id) {
            let c = card(id);
            ice[slot] = Some(
                (0..c.printed.rows)
                    .map(|i| {
                        let (name, row) = match catalog_probe::sub(&c.id, i).expect("verified row")
                        {
                            Sub::EndRun => ("ablative_barrier", 0),
                            Sub::LoseClick => ("m_i_c", 0),
                            Sub::TrashProgram => ("bloop", 1),
                            Sub::ReturnToGrip => ("f2p", 0),
                        };
                        let source = crate::catalog::id(name).expect("registered source");
                        ice[source as usize].as_ref().expect("source preview")[row]
                    })
                    .collect(),
            );
        }
    }
    Previews {
        ice,
        before: preview("@before", 0, p.before),
        after: preview("@after", 0, p.after),
        granted: preview("@granted", 0, p.granted),
        replacement: preview("@replacement", 0, p.replacement),
    }
});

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

// Return the width of this whole subtree so the next installed sibling
// cannot be mistaken for an attachment or a held copy.
fn rig(g: &Game, root: usize, board: &mut [Face]) -> Result<usize, &'static str> {
    program(g, root, board.first_mut().ok_or("Missing compact rig row")?)?;
    let mut cursor = 1;
    for child in g.rig.nested.children(root) {
        let rows = board
            .get_mut(cursor..)
            .ok_or("Missing compact hosted card")?;
        cursor += rig(g, child, rows)?;
    }
    let p = &g.rig.pieces[root];
    Ok(cursor
        + usize::from(p.copies)
        + g.rig.faceup_hosted(p).len()
        + g.rig.nested.held(root).len()
        + usize::from(g.rig.nested.attaching == Some(root)))
}

fn ice(
    g: &Game,
    board: &mut [Face],
    menu: &[Action],
    actions: &mut [Choice],
    address: i16,
    mut facts: Option<&mut Vec<Face>>,
) -> Result<(), &'static str> {
    let (row, rest) = board.split_first_mut().unwrap();
    let server = &g.servers.sites[row[2] as usize - 1];
    let k = row[3] as usize - 1;
    let site = (server.id, true, k);
    let p = &server.ice[k];
    let current = g
        .run
        .as_ref()
        .is_some_and(|r| match r.projected_encounter() {
            Some(e) => e.site == site,
            None => r.approached_ice == Some(p.instance),
        });
    row[16] = i16::from(current);
    // A visible Runner program on an unrezzed ice retains its own strength.
    if rest.first().is_some_and(|r| r[1] == 17) {
        let mut cursor = 0;
        for (slot, p) in g.rig.pieces.iter().enumerate() {
            if p.host == Some(site) {
                let rows = rest.get_mut(cursor..).ok_or("Missing compact ice host")?;
                cursor += rig(g, slot, rows)?;
            }
        }
    }
    // A remembered seenId permits looking up printed text, never live stats.
    if !g.side.is_corp() && row[5] == 0 {
        return Ok(());
    }
    let c = card(p.id);
    let name = c.id.as_str();
    let run = g.run.as_ref();
    let encounter = encounter::displayed(g).filter(|e| e.site == site);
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
        row[12] = server.ice_strength(g, k, server.rime_bonus(g)) + hosts::modifier(g, site);
        let hush = hosts::attached(g, site, "hush");
        let count = match name {
            "echo" if p.rezzed && !hush => p.power,
            "envelopment" if p.rezzed && !hush => p.power + 1,
            "winchester" if p.rezzed && !hush && server.id == "hq" => 3,
            _ => c.printed.rows,
        };
        let (extra, after) = run.filter(|_| !hush).map_or((0, 0), |r| {
            (r.extra_rows(p.instance), r.thunderbolt_rows(p.instance))
        });
        (count + extra, 0, after, 0, false, false)
    };
    let base = PREVIEW.ice[p.id as usize]
        .as_deref()
        .ok_or("Missing public ice preview")?;
    let mask = |i: u8| {
        encounter::SubMask::from(1u8)
            .checked_shl(u32::from(i))
            .unwrap_or(0)
    };
    let settled = |i: u8| spent & mask(i) != 0;
    let effect = |i: u8| -> Result<Preview, &'static str> {
        let (no_end, replacement) = if let Some(e) = encounter.filter(|_| settled(i)) {
            (
                e.settled_no_end & mask(i) != 0,
                e.settled_bankhar & mask(i) != 0,
            )
        } else {
            (no_end, replacement)
        };
        let (mut fx, details) = if replacement {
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
        Ok((fx, details))
    };
    row[13] = 0;
    row[14] = 0;
    for i in 0..count {
        if facts.is_none() && settled(i) {
            continue;
        }
        let (fx, [core, bounce, self_trash]) = effect(i)?;
        if !settled(i) {
            row[13] += 1;
            row[14] += fx[0];
        }
        if let Some(facts) = &mut facts {
            // A replacement changes the effect but not the row's origin.
            // Envelopment's single printed arrow follows its variable rows.
            let granted = i < before
                || i >= count - after
                || if name == "envelopment" {
                    i + 1 < count - after
                } else {
                    i - before >= c.printed.rows
                };
            let mut fact = [0; 32];
            fact[..18].copy_from_slice(&[
                row[0],
                24,
                row[2],
                i16::from(i) + 1,
                i16::from(encounter.is_some_and(|e| e.broken & mask(i) != 0)),
                i16::from(encounter.is_some_and(|e| e.fired & mask(i) != 0)),
                i16::from(granted),
                fx[0],
                fx[1],
                core,
                fx[2],
                fx[3],
                fx[4],
                fx[5],
                bounce,
                self_trash,
                row[3],
                row[16],
            ]);
            fact[20] = address;
            fact[21] = row[21];
            facts.push(fact);
        }
    }
    if current {
        for (a, row) in menu.iter().zip(actions) {
            if let Some(i) = a.sub_index {
                if i >= count || settled(i) {
                    return Err("Unavailable compact subroutine");
                }
                let (fx, _) = effect(i)?;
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
    fill(game, menu, words, None, None)
}

const START: usize = 4 + 48;

/// Append visible row facts to the existing board without rebasing a
/// single face, including the previous selection or a card being accessed.
pub fn with_subroutines(
    game: &Game,
    menu: &[Action],
    words: &mut Vec<i16>,
) -> Result<(), &'static str> {
    append_subroutines(game, menu, words, &mut Vec::new(), None)
}

pub(crate) fn append_subroutines(
    game: &Game,
    menu: &[Action],
    words: &mut Vec<i16>,
    facts: &mut Vec<Face>,
    installed: Option<std::ops::Range<usize>>,
) -> Result<(), &'static str> {
    facts.clear();
    fill(game, menu, words, Some(facts), installed)?;
    if !facts.is_empty() {
        let n = words[0] as usize;
        words[0] = i16::try_from(n + facts.len()).map_err(|_| "Too many subroutine facts")?;
        let start = START + n * 32;
        let end = start + facts.len() * 32;
        let actions = menu.len() * tensor::ACTION;
        words.resize(words.len() + facts.len() * 33, -1);
        words.copy_within(start..start + actions, end);
        words[start..end].copy_from_slice(facts.as_flattened());
        words[end + actions..].fill(-1);
    }
    Ok(())
}

fn fill(
    game: &Game,
    menu: &[Action],
    words: &mut [i16],
    mut facts: Option<&mut Vec<Face>>,
    installed: Option<std::ops::Range<usize>>,
) -> Result<(), &'static str> {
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
    let installed = installed.unwrap_or(0..n);
    if installed.start > installed.end || installed.end > n {
        return Err("Invalid live span");
    }
    for i in installed {
        match board[i][1] {
            13 => {
                let (slot, _) = roots.next().ok_or("Missing compact rig piece")?;
                rig(game, slot, &mut board[i..])?;
            }
            15 => {
                ice(
                    game,
                    &mut board[i..],
                    menu,
                    actions,
                    i as i16 + 1,
                    facts.as_deref_mut(),
                )?;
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

    fn subroutines(g: &Game, previous: Option<Choice>) -> Vec<Face> {
        let (faces, moves) = frame(g, previous);
        let mut words = vec![];
        let menu = menu(g);
        Encoder::default().encode(g, &[], &menu, previous, &mut words);
        with_subroutines(g, &menu, &mut words).unwrap();
        let n = words[0] as usize;
        let split = START + n * 32;
        let augmented = words[START..split].as_chunks::<32>().0;
        assert_eq!(&augmented[..faces.len()], faces.as_slice());
        assert_eq!(&words[split..words.len() - n], moves.as_flattened());
        assert!(words[words.len() - n..].iter().all(|&x| x == -1));
        let extra = &augmented[faces.len()..];
        for fact in extra {
            let parent = faces[fact[20] as usize - 1];
            let server = faces[fact[21] as usize - 1];
            assert_eq!((fact[1], parent[1], server[1]), (24, 15, 14));
            assert_eq!((fact[0], fact[2]), (parent[0], server[2]));
            assert_eq!((fact[16], fact[17]), (parent[3], parent[16]));
            assert_eq!(fact[21], parent[21]);
        }
        extra.to_vec()
    }

    #[test]
    fn reused_encoder_never_carries_arrow_details_into_a_hidden_or_different_board() {
        let mut e = Encoder::default();
        let mut words = vec![];
        for (name, rezzed) in [("bloop", true), ("envelopment", false), ("palisade", true)] {
            let mut g = game(name, &[]);
            g.servers.sites[0].ice[0].rezzed = rezzed;
            let actions = menu(&g);
            words.clear();
            e.encode(&g, &[], &actions, None, &mut words);
            e.with_subroutines(&g, &actions, &mut words, true).unwrap();
            let facts = words[START..START + words[0] as usize * 32]
                .as_chunks::<32>()
                .0
                .iter()
                .filter(|row| row[1] == 24)
                .copied()
                .collect::<Vec<_>>();
            assert_eq!(facts.is_empty(), !rezzed);
            assert_eq!(facts, subroutines(&g, None));
        }
    }

    #[test]
    fn variable_rows_keep_the_printed_trash_and_distinct_public_effects() {
        let mut g = game("envelopment", &[]);
        g.servers.sites[0].ice[0].power = 2;
        for (i, name) in ["bloop", "f2p"].iter().enumerate() {
            let mut p = g.servers.sites[0].ice[0].clone();
            p.id = id(name).unwrap();
            p.instance = i as u32 + 2;
            p.power = 0;
            g.servers.sites[1].ice.push(p);
        }
        let facts = subroutines(&g, None);
        assert_eq!(facts.len(), 8);
        assert_eq!(&facts[0][6..8], &[1, 1]);
        assert_eq!(&facts[1][6..8], &[1, 1]);
        assert_eq!((facts[2][6], facts[2][15]), (0, 1));
        assert_eq!(facts[3][9], 1);
        assert_eq!(facts[6][14], 1);
    }

    #[test]
    fn settled_rows_retain_bankhar_or_banner_after_firing() {
        for name in ["tsakhia_bankhar_gantulga", "banner"] {
            let mut g = game("palisade", &[name]);
            play(&mut g, "play");
            play(&mut g, "continue");
            play(&mut g, "continue");
            let bankhar = name != "banner";
            if bankhar {
                g.rig.bankhar = Some((g.serial, "hq"));
                g.deal.runner.hand.push(id("sure_gamble").unwrap());
            }
            play(&mut g, "run");
            for _ in 0..4 {
                play(&mut g, "continue");
            }
            if !bankhar {
                g.run
                    .as_mut()
                    .unwrap()
                    .encounter
                    .as_mut()
                    .unwrap()
                    .reduction = 10;
                play(&mut g, "ability");
            }
            play(&mut g, "continue");
            play(&mut g, "continue");
            assert_eq!(g.phase, crate::game::Phase::Movement);
            let facts = subroutines(&g, None);
            assert_eq!(&facts[0][4..9], &[0, 1, 0, 0, i16::from(bankhar)]);
        }
    }

    #[test]
    fn an_ice_back_is_current_without_exposing_live_properties_even_after_a_disclosure() {
        let mut g = game("palisade", &[]);
        g.servers.sites[0].ice[0].rezzed = false;
        play(&mut g, "run");
        play(&mut g, "continue");
        play(&mut g, "continue");
        let hidden = frame(&g, None);
        assert!(subroutines(&g, None).is_empty());
        assert_eq!(&ice(&hidden.0)[12..=16], &[0, 0, 0, 0, 1]);
        g.servers.sites[0].ice[0].id = id("bran_1_0").unwrap();
        g.deal.corp.deck.reverse();
        assert_eq!(hidden, frame(&g, None));
        g.servers.sites[0].ice[0].seen = true;
        let revealed = frame(&g, None);
        assert!(subroutines(&g, None).is_empty());
        assert!(ice(&revealed.0)[0] > 0);
        assert_eq!(&ice(&revealed.0)[12..=16], &[0, 0, 0, 0, 1]);
        play(&mut g, "continue");
        assert_eq!(g.side, Side::Corp);
        assert_eq!(subroutines(&g, None).len(), 3);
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
        // Compact 11 must keep these end-the-run flags in both the
        // current choice and the next observation of this seat.
        let mut encoder = Encoder::default();
        let mut words = Vec::new();
        let offered = menu(&g);
        encoder.encode(&g, &[], &offered, None, &mut words);
        encoder
            .with_subroutines(&g, &offered, &mut words, true)
            .unwrap();
        let mut expected = words.clone();
        encoder.current_links(&g, &offered, &mut expected).unwrap();
        let history = encoder.choices.clone();
        encoder
            .policy_links(&g, &offered, &mut words, true)
            .unwrap();
        assert_eq!(words, expected);
        assert_eq!(encoder.choices, history);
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
        let facts = subroutines(&g, Some(choices[1]));
        // The middle row broke before Banner. It retains its original end.
        assert_eq!(&facts[1][3..8], &[2, 1, 0, 0, 1]);
        assert_eq!(&facts[2][3..8], &[3, 0, 0, 0, 0]);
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
    fn leo_trash_rebases_only_the_surviving_ice_before_the_run_end_install() {
        let mut g = game("bumi_1_0", &["hannah_wheels_pilintra", "eru_ayase_pessoa"]);
        let inner = g.servers.sites[0].ice.pop().unwrap();
        let mut middle = inner.clone();
        middle.instance = 2;
        let mut outer = inner.clone();
        outer.instance = 3;
        outer.rezzed = false;
        let mut root = inner.clone();
        root.instance = 4;
        root.id = id("wage_workers").unwrap();
        g.servers.installed_count = 4;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            root: vec![root],
            ice: vec![inner, middle, outer],
        });
        g.identities[0] = id("leo_construction_labor_solutions").unwrap();
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        play(&mut g, "play");
        play(&mut g, "continue");
        play(&mut g, "continue");
        let run = menu(&g)
            .into_iter()
            .find(|a| a.ability_mode == Some("run"))
            .unwrap();
        g.apply(run).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        // Pass the unrezzed outer copy, then enter the middle encounter.
        for _ in 0..11 {
            play(&mut g, "continue");
        }
        assert_eq!(g.phase, crate::game::Phase::EncounterIce);
        play(&mut g, "continue");
        play(&mut g, "ability");
        for (ice, slot, position, marked) in [
            (true, 1, 2, None),
            (true, 0, 1, Some(1)),
            (false, 0, 2, Some(2)),
        ] {
            let mut branch = g.clone();
            let trash = menu(&branch)
                .into_iter()
                .find(|a| a.site == Some(("remote1", ice, slot)))
                .unwrap();
            branch.apply(trash).unwrap();
            let r = branch.run.as_ref().unwrap();
            assert!(r.ended);
            assert_eq!(r.position, position);
            assert_eq!(branch.phase, crate::game::Phase::RigChoice);
            let (board, _) = frame(&branch, None);
            let markers: Vec<_> = board
                .iter()
                .filter(|row| row[1] == 15 && row[16] == 1)
                .map(|row| row[3])
                .collect();
            assert_eq!(markers.as_slice(), marked.as_slice());
        }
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
            ("echo", 0, 0, 0),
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
    fn starlit_knight_tracks_settled_rows_across_the_word_boundary() {
        for tags in [61, 62, 63, 126] {
            let mut g = game("starlit_knight", &[]);
            g.points[0] = 4;
            g.tags = tags;
            let count = tags + 2;
            let last = usize::from(count - 1);
            play(&mut g, "run");
            for _ in 0..4 {
                play(&mut g, "continue");
            }
            assert_eq!(
                &ice(&frame(&g, None).0)[13..15],
                &[i16::from(count), i16::from(tags)]
            );
            let e = g.run.as_mut().unwrap().encounter.as_mut().unwrap();
            // All but the last granted row are broken. Prevent its end so we
            // can still inspect the settled effects during movement.
            e.broken = encounter::first_rows(count - 1);
            e.no_end = true;
            assert_eq!(&ice(&frame(&g, None).0)[13..15], &[1, 0]);
            play(&mut g, "continue");
            play(&mut g, "continue");
            assert_eq!(g.phase, crate::game::Phase::Movement);
            let rows = subroutines(&g, None);
            assert_eq!(rows.len(), usize::from(count));
            assert_eq!(&rows[32][3..8], &[33, 1, 0, 1, 1]);
            assert_eq!(&rows[last][3..8], &[i16::from(count), 0, 1, 1, 0]);
            assert_eq!(&ice(&frame(&g, None).0)[13..15], &[0, 0]);
            for _ in 0..3 {
                play(&mut g, "continue");
            }
            assert!(g.run.as_ref().unwrap().encounter.is_none());
            assert_eq!(
                &ice(&frame(&g, None).0)[13..15],
                &[i16::from(count), i16::from(tags)]
            );
            assert_eq!(
                &subroutines(&g, None)[last][3..8],
                &[i16::from(count), 0, 0, 1, 1]
            );
            g.servers.sites[0].ice[0].instance += 1;
            assert_eq!(subroutines(&g, None).len(), 2);
        }
    }

    #[test]
    fn last_grant_is_individually_breakable_and_overflow_is_rejected() {
        for tags in [126, 127] {
            let mut g = game("starlit_knight", &[]);
            g.points[0] = 4;
            g.tags = tags;
            play(&mut g, "run");
            for _ in 0..3 {
                play(&mut g, "continue");
            }
            if tags == 127 {
                let pass = menu(&g).into_iter().find(|a| a.kind == "continue").unwrap();
                assert_eq!(g.apply(pass), Err("Unsupported number of ice subroutines"));
                assert!(g.run.as_ref().unwrap().starlit.is_empty());
                continue;
            }
            play(&mut g, "continue");
            crate::breakers::manual(&mut g, None, 1).unwrap();
            let choices = menu(&g);
            assert_eq!(choices.len(), 128);
            assert_eq!(choices[127].sub_index, Some(127));
            assert_eq!(frame(&g, None).1[127][12], 128);
            g.apply(choices[127]).unwrap();
            let rows = subroutines(&g, None);
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(&row[3..6], &[i as i16 + 1, i16::from(i == 127), 0]);
            }
        }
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
