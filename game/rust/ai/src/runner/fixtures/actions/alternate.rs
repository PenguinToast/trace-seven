use super::allocation::inspect;
use super::*;
use trace7_rules::Side::Corp;

fn installed(tool: &str, ice: &str) -> Pilot {
    access_position(json!({
        "rig": [tool],
        "servers": [{"id": "rd", "ice": [{"id": ice, "rezzed": true}]}]
    }))
}

/// Compare the activation cost and batch for two rows at zero strength.
/// This isolates the printed interface from any need to fund a pump.
fn pair(seat: &Seat<'_>, tool: &Seen) -> Option<(i64, usize)> {
    let ice = &seat.server("rd").ice[0];
    let cost = seat.break_cost(tool, ice, 0, 2, EarlierBreaks::default())?;
    Some((cost.credits, cost.batch?.get()))
}

#[test]
fn both_seats_price_the_matching_interface_and_keep_a_fixed_pair_on_dual_ice() {
    for (tool, ice, expected) in [
        ("savant", "tithe", Some((4, 1))),
        ("savant", "rainbow", Some((2, 2))),
        ("savant", "ice_wall", None),
        ("sage", "ice_wall", Some((4, 1))),
        ("adept", "ice_wall", Some((4, 1))),
    ] {
        let mut p = installed(tool, ice);
        for side in [Runner, Corp] {
            inspect(&mut p, side, |seat| {
                let card = seat.rig().find(|p| p.id == id(tool).ok()).unwrap();
                assert_eq!(pair(seat, card), expected, "{side:?} {tool} vs {ice}");
            });
        }
    }
}

#[test]
fn the_third_faceup_virtual_resource_unlocks_repeatable_singles() {
    for (tool, ice, price) in [("odore", "tithe", 0), ("utae", "enigma", 2)] {
        let mut p = access_position(json!({
            "rig": [tool, "amelia_earhart", "trickster_taka", "fencer_fueno"],
            "servers": [{"id": "rd", "ice": [{"id": ice, "rezzed": true}]}]
        }));
        for faceup in [true, false] {
            p.game
                .rig
                .iter_mut()
                .find(|p| p.id.name() == "fencer_fueno")
                .unwrap()
                .faceup = faceup;
            for side in [Runner, Corp] {
                inspect(&mut p, side, |seat| {
                    let card = seat.rig().find(|p| p.id == id(tool).ok()).unwrap();
                    let quote = pair(seat, card);
                    if faceup {
                        assert_eq!(quote, Some((price, 1)), "{side:?} {tool}");
                    } else if tool == "odore" {
                        assert_eq!(quote, Some((2, 2)), "{side:?} paid batch");
                    } else {
                        // Its separate once-per-run ability is not a repeatable single.
                        assert_ne!(quote, Some((price, 1)), "{side:?} {tool}");
                    }
                });
            }
        }
    }
}

#[test]
fn planned_install_and_fresh_copy_share_a_price_until_the_turn_changes() {
    for (tool, ice, fresh, old) in [
        ("euler", "enigma", (0, 1), Some((2, 2))),
        ("penrose", "ice_wall", (2, 1), None),
        ("penrose", "enigma", (2, 1), Some((2, 1))),
    ] {
        let mut p = installed(tool, ice);
        p.game.rig[0].installed = p.game.serial;
        inspect(&mut p, Runner, |seat| {
            let existing = seat.rig().next().unwrap();
            let new = seat
                .new_install(existing.id.unwrap())
                .retiring(Some(existing))
                .program(seat.server("rd"));
            assert_eq!(pair(seat, &new), Some(fresh), "projected {tool} vs {ice}");
            assert_eq!(pair(seat, existing), Some(fresh), "fresh {tool} vs {ice}");
        });
        p.game.serial += 1;
        inspect(&mut p, Runner, |seat| {
            assert_eq!(
                pair(seat, seat.rig().next().unwrap()),
                old,
                "later {tool} vs {ice}"
            );
        });
    }
}
