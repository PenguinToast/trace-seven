//! Optional v2 caption features. Mirror ../captions.ts with public menu
//! fields only. In particular, never look up a card by its hidden source.
pub(crate) mod corp;
use crate::catalog::{Kind, Side, card};
use crate::game::{Action, Game, Phase};
use crate::tensor::ACTION;
use std::fmt::{self, Display, Write};

// Hash in place, without allocating a rendered string for every option.
// JS charCodeAt iterates UTF-16 code units, including both surrogate halves.
struct Caption(u32);

impl Write for Caption {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for c in text.encode_utf16() {
            self.0 = self.0.wrapping_mul(31).wrapping_add(u32::from(c));
        }
        Ok(())
    }
}

fn hash(text: impl Display) -> u32 {
    let mut caption = Caption(0);
    write!(caption, "{text}").unwrap();
    caption.0
}

// The print and its compact title never change during a run. Cache
// only public text prefixes. The destination and quoted price come from
// the acting seat's current menu, including changed costs and new remotes.
struct Printed {
    play: u32,
    rez: u32,
    advance: u32,
    title: u32,
}

static PRINTED: std::sync::LazyLock<Vec<Printed>> = std::sync::LazyLock::new(|| {
    (1..=crate::catalog::count())
        .map(|i| {
            let p = card(i as u16);
            let title = &p.compact_title;
            let verb = if matches!(p.kind, Kind::Operation | Kind::Event) {
                "Play"
            } else {
                "Install"
            };
            Printed {
                play: hash(format_args!("{verb} {title}")),
                rez: hash(format_args!("Rez {title}")),
                advance: hash(format_args!("Advance {title}")),
                title: hash(title),
            }
        })
        .collect()
});

struct Price(i16);

impl Price {
    fn append(&self, prefix: u32) -> u32 {
        // h(prefix + suffix) = h(prefix) * 31^len(suffix) + h(suffix).
        static SMALL: std::sync::LazyLock<[(u32, u32); 16]> = std::sync::LazyLock::new(|| {
            std::array::from_fn(|i| {
                let s = Price(i as i16).to_string();
                (31u32.wrapping_pow(s.encode_utf16().count() as u32), hash(s))
            })
        });
        if let Some(&(scale, code)) = SMALL.get(self.0 as usize) {
            return prefix.wrapping_mul(scale).wrapping_add(code);
        }
        let mut caption = Caption(prefix);
        write!(caption, "{self}").unwrap();
        caption.0
    }
}

impl Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 < 0 {
            f.write_str(" · X₡")
        } else {
            write!(f, " · {}₡", self.0)
        }
    }
}

struct Server(&'static str);

impl Display for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            "hq" => f.write_str("HQ"),
            "rd" => f.write_str("R&D"),
            "archives" => f.write_str("Archives"),
            "new" => f.write_str("New remote"),
            id => write!(f, "Server {}", id.trim_start_matches("remote")),
        }
    }
}

// The absent prompt is a real v2 value. Unknown templates stay neutral.
fn prompt(g: &Game, menu: &[Action]) -> Option<&'static str> {
    match g.phase {
        Phase::Mulligan => return Some("Keep these five cards or redraw once?"),
        Phase::Access => return Some("Access · {0}"),
        Phase::Discard => return Some("Discard down to {0} cards"),
        phase if phase.name() != "choice" => return Some(""),
        _ => {}
    }
    // Untyped shortcuts do not define the menu. Mixed purposes stay neutral.
    let mut purposes = menu.iter().filter_map(|a| a.purpose);
    let purpose = purposes.next()?;
    if purposes.any(|other| other != purpose) {
        return None;
    }
    Some(match purpose {
        "access" => "@join",
        "order" => "Resolve which ability first?",
        "discard" => "Discard down to {0} cards",
        "replace" => match (g.side, menu.iter().any(|a| a.mode == Some("decline"))) {
            (Side::Corp, true) => "Trash an existing card before installing?",
            (Side::Corp, false) => "Trash ice to afford this install",
            (Side::Runner, true) => "Trash a program before installing?",
            (Side::Runner, false) => "Free memory · Trash a program",
        },
        _ => return None,
    })
}

fn pass(g: &Game, board: &[[i16; 32]]) -> u32 {
    if g.phase == Phase::Jack
        && let Some(run) = &g.run
    {
        return if run.position > 1 {
            hash("Approach next ice")
        } else {
            hash(format_args!("Approach {}", Server(run.server)))
        };
    }
    if matches!(g.phase, Phase::ApproachIce | Phase::EncounterIce)
        && let Some(ice) = board.iter().find(|b| b[1] == 15 && b[16] != 0)
    {
        if g.phase == Phase::ApproachIce && g.side == Side::Corp && ice[5] == 0 {
            return hash("Leave unrezzed");
        }
        if g.phase == Phase::EncounterIce && g.side == Side::Runner {
            return hash(if ice[13] > 0 {
                "Resolve remaining subroutines"
            } else {
                "Continue past ice"
            });
        }
    }
    hash("Pass priority")
}

fn label(g: &Game, board: &[[i16; 32]], a: &Action, row: &[i16; ACTION]) -> Option<u32> {
    let printed = || a.id.map(|id| &PRINTED[id as usize - 1]);
    let fee = Price(row[5]);
    Some(match a.kind {
        "keep" => hash("Keep hand"),
        "mulligan" => hash("Redraw hand"),
        "credit" => hash("Gain 1 credit"),
        "draw" => hash("Draw 1 card"),
        "end-turn" => hash("End turn"),
        "jack-out" => hash("Jack out"),
        "continue" => pass(g, board),
        "purge" => hash("Purge virus counters · 3 clicks"),
        "remove-tag" => hash(format_args!("Remove a tag{fee}")),
        "trash-resource" => hash(format_args!("Trash {}{fee}", card(a.id?).compact_title)),
        "advance" => fee.append(printed()?.advance),
        "score" => hash(format_args!("Score {}", card(a.id?).compact_title)),
        "rez" => fee.append(printed()?.rez),
        "play" => {
            let mut caption = Caption(printed()?.play);
            if let Some(s) = a.server {
                write!(caption, " → {}", Server(s)).unwrap();
            }
            fee.append(caption.0)
        }
        "run" => {
            let mut caption = Caption(0);
            write!(caption, "Run {}", Server(a.server?)).unwrap();
            if fee.0 != 0 {
                write!(caption, "{fee}").unwrap();
            }
            if let Some(clicks) = a.click_cost.filter(|n| *n > 0) {
                write!(caption, " · {clicks} clicks").unwrap();
            }
            caption.0
        }
        "select" => printed()?.title,
        "choice" => match a.access {
            Some("leave") => hash("Leave card"),
            Some("steal") => {
                // Only the projected access face, never the live pile.
                let face = board.get((row[2] as usize).checked_sub(1)?)?;
                if face[1] != 18 || face[0] <= 0 || face[0] as usize > crate::catalog::count() {
                    return None;
                }
                let title = &card(face[0] as u16).compact_title;
                if fee.0 == 0 {
                    hash(format_args!("Steal {title}"))
                } else {
                    hash(format_args!("Steal {title}{fee}"))
                }
            }
            Some("trash")
                if a.access_rig.is_none() && !a.access_event && a.credit_cost.is_some() =>
            {
                hash(format_args!("Trash{fee}"))
            }
            Some(_) => return None,
            None if a.mode == Some("decline") && a.purpose == Some("replace") => hash("Decline"),
            None if matches!(a.purpose, Some("run" | "moveUpgrade")) && a.mode.is_some() => {
                hash(Server(a.mode?))
            }
            None if let Some(yes) = a.answer => hash(if yes { "Yes" } else { "No" }),
            None if let Some(s) = a.server => hash(Server(s)),
            None if a.purpose == Some("psiBid") => hash(format_args!("{}₡", a.contribution?)),
            None => printed()?.title,
        },
        _ => return None,
    })
}

/// Apply after live enrichment and before saving the selected action.
/// Only the two caption pairs change. Board addresses and ordinals survive.
pub fn captions(g: &Game, menu: &[Action], words: &mut [i16]) -> Result<(), &'static str> {
    const START: usize = 4 + 48;
    if words.len() < START || words[0] < 0 || words[1] as usize != menu.len() {
        return Err("Invalid caption header");
    }
    let n = words[0] as usize;
    if words.len() != START + n * 33 + menu.len() * ACTION {
        return Err("Invalid caption frame length");
    }
    let pair = prompt(g, menu).map_or([0, 0], |s| {
        let code = hash(s);
        [(code & 31) as i16 - 16, ((code >> 5) & 31) as i16 - 16]
    });
    words[4 + 44..4 + 46].copy_from_slice(&pair);
    let (faces, tail) = words[START..].split_at_mut(n * 32);
    let board = faces.as_chunks::<32>().0;
    let rows = tail[..menu.len() * ACTION].as_chunks_mut::<ACTION>().0;
    for (a, row) in menu.iter().zip(rows) {
        // Destination and decline have separate structured fields. All
        // other explicit modes keep their original compact discriminator.
        let server =
            matches!(a.purpose, Some("run" | "moveUpgrade")) && a.mode.is_some() && row[4] != 0;
        let decline = a.purpose == Some("replace") && a.mode == Some("decline");
        if !server
            && !decline
            && a.mode
                .or(a.ability_mode)
                .or(a.trigger)
                .is_some_and(|s| !s.is_empty())
        {
            continue;
        }
        let pair = label(g, board, a, row).map_or([0, 0], |code| {
            [(code & 63) as i16 - 32, ((code >> 6) & 63) as i16 - 32]
        });
        row[22..24].copy_from_slice(&pair);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::{live, menu::test_game, tensor::Encoder};

    fn encode(g: &Game, menu: &[Action]) -> Vec<i16> {
        let mut words = Vec::new();
        Encoder::default().encode(g, &[], menu, None, &mut words);
        live::with_subroutines(g, menu, &mut words).unwrap();
        captions(g, menu, &mut words).unwrap();
        words
    }

    #[test]
    fn captions_match_v2_for_printed_titles_and_install_destinations() {
        let g = test_game(Side::Corp, &["ping", "hedge_fund"], 3, 5);
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let words = encode(&g, &menu);
        let offset = 52 + 32 * words[0] as usize;
        let pair = |kind, server| {
            let index = menu
                .iter()
                .position(|a| a.kind == kind && a.server == server)
                .unwrap();
            let start = offset + ACTION * index + 22;
            &words[start..start + 2]
        };
        // Precomputed with encode.ts, including U+2192 and U+20A1.
        assert_eq!(&words[48..50], &[-16, -16]);
        assert_eq!(pair("play", Some("hq")), &[-6, 27]);
        assert_eq!(pair("play", Some("new")), &[-3, -24]);
        assert_eq!(pair("play", None), &[-23, 25]);
        assert_eq!(pair("credit", None), &[9, 20]);
        assert_eq!(hash("a🃏ℵé"), 1_793_278_344);
    }

    #[test]
    fn cached_prefixes_keep_every_print_and_the_current_quote() {
        let g = test_game(Side::Corp, &[], 3, 5);
        for id in 1..=crate::catalog::count() as u16 {
            let print = card(id);
            let title = &print.compact_title;
            let verb = if matches!(print.kind, Kind::Operation | Kind::Event) {
                "Play"
            } else {
                "Install"
            };
            let mut a = Action {
                id: Some(id),
                ..Action::default()
            };
            for cost in [-1, 0, 9, 10, 15, 16, i16::MAX] {
                let mut row = [0; ACTION];
                row[5] = cost;
                let fee = Price(cost);
                for (kind, expected) in [
                    ("advance", hash(format_args!("Advance {title}{fee}"))),
                    ("rez", hash(format_args!("Rez {title}{fee}"))),
                    ("select", hash(title)),
                    ("play", hash(format_args!("{verb} {title}{fee}"))),
                ] {
                    a.kind = kind;
                    a.server = None;
                    assert_eq!(label(&g, &[], &a, &row), Some(expected));
                }
                a.server = Some("remote13");
                let expected = hash(format_args!("{verb} {title} → Server 13{fee}"));
                assert_eq!(label(&g, &[], &a, &row), Some(expected));
            }
        }
    }

    #[test]
    fn shortcut_placement_does_not_choose_the_prompt() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        g.phase = Phase::Identity;
        for (purpose, mode, expected) in [
            ("access", "skip-faceup", [-6, -5]),
            ("order", "skip-encounter", [12, -5]),
        ] {
            let pick = Action {
                kind: "choice",
                purpose: Some(purpose),
                ..Default::default()
            };
            let skip = Action {
                kind: "choice",
                mode: Some(mode),
                ..Default::default()
            };
            for menu in [[pick, skip], [skip, pick]] {
                assert_eq!(encode(&g, &menu)[48..50], expected);
            }
        }
    }

    #[test]
    fn hidden_targets_keep_their_ordinal_and_no_print_hash_or_private_address() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        g.phase = Phase::Identity;
        let mut action = Action {
            kind: "choice",
            stack_slot: Some(0),
            ..Default::default()
        };
        let mut menu = [action, action];
        menu[1].stack_slot = Some(1);
        let original = encode(&g, &menu);
        let start = 52 + 32 * original[0] as usize;
        assert_eq!(&original[start + 21..start + 24], &[1, 0, 0]);
        assert_eq!(
            &original[start + ACTION + 21..start + ACTION + 24],
            &[2, 0, 0]
        );
        g.deal.corp.deck.reverse();
        g.deal.corp.hand.reverse();
        menu.reverse();
        assert_eq!(encode(&g, &menu), original);

        action.id = Some(id("ping").unwrap());
        menu = [
            Action {
                mode: Some("gain"),
                ..action
            },
            Action {
                mode: Some("draw"),
                ..action
            },
        ];
        let mut words = encode(&g, &menu);
        assert_ne!(
            &words[start + 22..start + 24],
            &words[start + ACTION + 22..start + ACTION + 24]
        );
        words.pop();
        assert!(captions(&g, &menu, &mut words).is_err());
    }
}
