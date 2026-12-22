//! Decisions whose wording belongs to a particular printed card. Match on
//! the disclosed source and the kind of offer, never a hidden pile index.
use super::*;

pub(super) fn prompt(state: &Game, view: &Value, source: &Card, purpose: &str) -> Option<Value> {
    let actions = view["actions"].as_array()?;
    let first = actions.first()?;
    let yes_no = first["answer"].is_boolean();
    let selecting = first["kind"] == "select";
    let marking = |n| json!({"key":"Shuffle up to {0} from Archives into R&D","args":{"0":n}});
    Some(match (source.id.as_str(), purpose) {
        ("zahya_sadeghi_versatile_smuggler", "") if yes_no => {
            json!({"key":"Use {1} to gain {0}? Once per turn.","args":{
                "0":money(state.run.as_ref()?.index as u64),"1":slot("@card","Zahya".into())}})
        }
        ("mercury_chrome_libertador", "") if yes_no => msg("Access 1 additional card this breach?"),
        ("esa_afontov_eco_insurrectionist", "") if yes_no => msg("Draw 1 card and sabotage 2?"),
        ("captain_padma_isbister_intrepid_explorer", "") if selecting => {
            msg("Charge an installed card")
        }
        ("arissana_rocha_nahu_street_artist", "install") if selecting => {
            msg("Install a program from your grip")
        }
        ("epiphany_analytica_nations_undivided", "install") if selecting => {
            msg("Install from top of R&D?")
        }
        ("a_teia_ip_recovery", "install") if selecting => {
            msg("Install in the other remote for free?")
        }
        ("seamless_launch", "advance") => msg("Place 2 advancement counters"),
        ("superconducting_hub", "draw") => amount("Draw {0} cards?", 2),
        ("send_a_message", "") if selecting => msg("Rez a piece of ice for free?"),
        ("bran_1_0", "install") if selecting => {
            slot("Install ice inward from {0} for free?", name(source))
        }
        ("mutual_favor", "") if selecting => msg("Reveal an icebreaker from your stack"),
        ("mutual_favor", "") if yes_no => {
            let breaker = view["runner"]["other"]
                .as_array()?
                .iter()
                .filter_map(print)
                .find(|p| p.subtypes.iter().any(|s| s == "icebreaker"))?;
            slot("Install {0} now?", name(breaker))
        }
        ("malapert_data_vault", "") if yes_no => msg("Search R&D for a non-agenda?"),
        ("hansei_review", "trash") => msg("Trash from HQ"),
        ("spin_doctor" | "longevity_serum", "recycle") => {
            let max = if source.id == "spin_doctor" { 2 } else { 3 };
            marking(view["corp"]["discard"].as_array()?.len().min(max))
        }
        ("sprint", "recycle") => amount("Shuffle {0} from HQ into R&D", 2),
        ("the_class_act", "discard") => msg("Put one card on the bottom of the stack"),
        ("pinhole_threading", "run") => msg("Choose a server"),
        ("carpe_diem", "run") if yes_no => msg("Run your mark?"),
        ("simulchip", "install") if selecting => msg("Install from your heap for 3₡ less"),
        ("simulchip", "trash") => slot("Trash a program with {0}", name(source)),
        ("federal_fundraising", "") if yes_no => msg("Look at and arrange the top 3 of R&D?"),
        ("federal_fundraising", "draw") if yes_no => msg("Draw a card before your mandatory draw?"),
        ("karuna", "jackOut") => msg("Jack out before the next subroutine?"),
        ("ballista" | "retribution", "trash") => msg("Trash an installed Runner card"),
        ("ballista", "mode") => slot("Resolve {0}", name(source)),
        ("funhouse", "mode") if first["mode"] == "end" => slot("Enter {0}?", name(source)),
        ("funhouse" | "public_trail", "mode") if first["mode"] == "take-tag" => {
            amount("Avoid {0} tag?", 1)
        }
        ("manegarm_skunkworks", "mode") if actions.len() == 1 => {
            json!({"key":"{0} requires {1} or {2}₡ to pass. You can’t pay either cost.",
                "args":{"0":name(source),"1":clicks(2),"2":5}})
        }
        ("manegarm_skunkworks", "mode") => slot("Pay to pass {0}?", name(source)),
        ("predictive_planogram", "mode") if actions.len() > 2 => {
            msg("Runner tagged. Choose one effect or both.")
        }
        ("nbn_reality_plus", "mode") => slot("@card", "Reality Plus".into()),
        ("wall_to_wall", "advance") => msg("Place an advancement on ice"),
        ("mirrormorph_endless_iteration", "mode") => msg("After 3 different actions"),
        _ => return None,
    })
}

pub(super) fn mode(source: &str, mode: &str) -> Option<Value> {
    Some(match (source, mode) {
        ("mutual_favor", "decline") => msg("Shuffle only"),
        ("read_write_share", "decline") => msg("Skip draw"),
        ("ballista", "trash") => msg("Trash 1 program"),
        ("predictive_planogram", "gain") => amount("Gain {0}₡", 3),
        ("predictive_planogram", "draw") => amount("Draw {0} cards", 3),
        ("predictive_planogram", "draw-gain") => {
            json!({"key":"Draw {0} cards, then gain {1}₡","args":{"0":3,"1":3}})
        }
        ("predictive_planogram", "gain-draw") => {
            json!({"key":"Gain {0}₡, then draw {1} cards","args":{"0":3,"1":3}})
        }
        ("nbn_reality_plus", "draw") => amount("Draw {0} cards", 2),
        ("nbn_reality_plus", "gain") => amount("Gain {0}₡", 2),
        ("wall_to_wall", "draw") => amount("Draw {0} card", 1),
        ("wall_to_wall", "gain") => amount("Gain {0}₡", 1),
        ("wall_to_wall", "advance") => msg("Place 1 advancement on ice"),
        ("wall_to_wall", "return") => {
            slot("Return {0} to HQ", slot("@card", "Wall to Wall".into()))
        }
        _ => return None,
    })
}

fn combined(first: Value, second: Value) -> Value {
    json!({"key":"{first} + {second}","args":{"first":first,"second":second}})
}

fn offer(cost: Value, effect: Value) -> Value {
    json!({"key":"{cost} · {effect}","args":{"cost":cost,"effect":effect}})
}

fn detail(effect: Value, detail: Value) -> Value {
    json!({"key":"{effect} · {detail}","args":{"effect":effect,"detail":detail}})
}

pub(super) fn ability(p: &Card, view: &Value, a: &Value) -> Option<Value> {
    let counters = |kind: &str| visible(view, &a["card"])?["counters"][kind].as_u64();
    let click = || slot("Spend {0}", amount("{0}[click]", 1));
    let power = || combined(click(), count("{n} power counter", 1));
    let empties = || msg("Trashed when empty");
    Some(match p.id.as_str() {
        "pennyshaver" => msg("Load 1 and take all credits"),
        "conduit" => msg("Run R&D · extra access per virus"),
        "telework_contract" | "regolith_mining_license" => offer(
            click(),
            detail(amount("Take {0}₡", counters("credit")?.min(3)), empties()),
        ),
        "smartware_distributor" => offer(
            click(),
            detail(
                amount("Place {0}₡", 3),
                msg("When your turn begins, take 1[credit] from this resource."),
            ),
        ),
        "red_team" => offer(
            click(),
            detail(
                msg("Run a central you haven’t run this turn"),
                parts(
                    amount("Take {0}₡ on success", counters("credit")?.min(3)),
                    empties(),
                ),
            ),
        ),
        "spin_doctor" => offer(
            msg("Remove from game"),
            amount("Shuffle up to {0} from Archives into R&D", 2),
        ),
        "dr_nuka_vrolyck" => offer(
            power(),
            detail(
                amount("Draw {0} cards", 3),
                msg("Trashed after the last power counter"),
            ),
        ),
        "epiphany_analytica_nations_undivided" => offer(
            power(),
            detail(
                msg("Look at the top 3 cards of R&D"),
                msg("You may install 1 of those cards"),
            ),
        ),
        "earth_station_sea_headquarters" => slot("Flip {0}", slot("@card", "Earth Station".into())),
        "virtual_intelligence_p_i_you_can_call_me_vic" => offer(
            combined(click(), amount("Pay {0}₡", 1)),
            msg("Draw 1 · −1 tag"),
        ),
        "oracle_thinktank" => offer(
            combined(click(), amount("Remove {0} tag", 1)),
            msg("Shuffle this agenda into R&D"),
        ),
        "simulchip" => offer(
            combined(msg("Trash this card"), msg("Trash a program")),
            amount("Install a program from your heap for {0}₡ less", 3),
        ),
        "coalescence" => msg("Spend 1 power counter to gain 2 credits"),
        "arissana_rocha_nahu_street_artist" => {
            msg("Install a program during the run · Only trojans stay")
        }
        "fermenter" => offer(
            combined(click(), msg("Trash this card")),
            amount("Gain {0}₡", counters("virus")? * 2),
        ),
        "self_modifying_code" => offer(
            combined(amount("Pay {0}₡", 2), msg("Trash this card")),
            detail(
                msg("Install a program from your stack"),
                msg("Pay the program’s install cost."),
            ),
        ),
        _ => return None,
    })
}

/// Warnings do not change playability. Use only facts visible to the
/// acting Corp, including the age of installations of either side.
pub(super) fn warning(state: &Game, p: &Card) -> Option<Value> {
    if state.side != Side::Corp {
        return None;
    }
    Some(match p.id.as_str() {
        "neurospike" if state.points_scored_this_turn() == 0 => amount("{0} damage", 0),
        "seamless_launch"
            if !state.servers.iter().any(|s| {
                s.ice
                    .iter()
                    .chain(&s.root)
                    .any(|c| c.serial != state.serial)
            }) && !state.rig.pieces.iter().any(|c| c.installed != state.serial) =>
        {
            msg("No eligible installed card")
        }
        "retribution"
            if !state
                .rig
                .pieces
                .iter()
                .any(|piece| matches!(card(piece.id).kind, Kind::Program | Kind::Hardware)) =>
        {
            msg("Nothing to trash")
        }
        _ => return None,
    })
}
