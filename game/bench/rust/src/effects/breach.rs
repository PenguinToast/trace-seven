//! Match at the actual breach, after replacements. A source can qualify
//! with no power, target or funds. Check those when its instruction runs.
use super::*;
use crate::reactions::{self, Breach, Source, Window, triggers};
use crate::rig::credits;
use serde_json::Value;

pub(crate) fn begin(g: &mut Game) -> Result<(), &'static str> {
    let run = g.run.as_ref().ok_or("Missing breach")?;
    let server = run.access_server();
    if !matches!(server, "hq" | "rd") {
        return crate::run::begin_access(g);
    }
    // Docklands Pass is an access modifier, not an orderable reaction.
    if server == "hq" && g.rig.first_hq_breach.replace(g.serial) != Some(g.serial) {
        let extra = g
            .rig
            .pieces
            .iter()
            .enumerate()
            .filter(|(i, p)| card(p.id).id == "docklands_pass" && !crate::rig::muted(g, *i))
            .count();
        g.run.as_mut().unwrap().central += extra;
    }
    let mut w = Window::new("breach", Phase::Effect, crate::run::begin_access);
    crate::identity::match_breach(g, &mut w);
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let Some(listener) = triggers(p.id).on_breach else {
            continue;
        };
        if crate::rig::muted(g, i) {
            continue;
        }
        let eligible = match listener {
            Breach::Manuel => g.tags > 0,
            Breach::Eru => {
                server == "rd"
                    && g.run.as_ref().unwrap().server == "archives"
                    && g.points.iter().any(|&n| n >= 3)
            }
            Breach::Cupellation => server == "hq",
            Breach::Rotary | Breach::Twinning => true,
            Breach::Devadatta | Breach::Wake => server == "rd" && p.power.unwrap_or(0) > 0,
            Breach::Mercury => return Err("Unexpected breach identity in rig"),
        };
        if eligible {
            w.push(Source::rig(g, i)?, "breach", fire);
        }
    }
    w.start(g)
}

fn fire(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let i = a.rig.ok_or("Missing breach installation")?;
    let p = &g.rig.pieces[i];
    match triggers(p.id).on_breach.ok_or("Missing breach listener")? {
        Breach::Manuel | Breach::Eru => {
            g.run.as_mut().unwrap().central += 1;
        }
        Breach::Cupellation => {
            if p.cupellation.is_some()
                && g.credits[1]
                    + g.run.as_ref().unwrap().credits
                    + credits::installed(g, credits::Purpose::Ability)
                    > 0
            {
                return Ok(());
            }
        }
        Breach::Rotary => return Ok(()),
        Breach::Devadatta | Breach::Wake | Breach::Twinning => {
            if power_limit(g, i).is_some_and(|n| n > 0) {
                return Ok(());
            }
        }
        Breach::Mercury => return Err("Unexpected breach identity in rig"),
    }
    reactions::resume(g)
}

fn power_limit(g: &Game, i: usize) -> Option<u16> {
    let p = &g.rig.pieces[i];
    let max = match triggers(p.id).on_breach? {
        Breach::Devadatta => 1,
        Breach::Wake => 3,
        Breach::Twinning => 2,
        _ => return None,
    };
    Some(p.power.unwrap_or(0).min(max))
}

pub(super) fn focus(g: &Game) -> Value {
    reactions::running_rig(g).map_or(Value::Null, |i| g.rig.projection()[i].clone())
}

pub(super) fn options(g: &Game, out: &mut Vec<Action>) {
    let Some(i) = reactions::running_rig(g) else {
        return;
    };
    if let Some(n) = power_limit(g, i) {
        out.extend((0..=n).map(|amount| Action {
            kind: "choice",
            contribution: Some(amount as i16),
            ..Default::default()
        }));
        return;
    }
    let purpose = (triggers(g.rig.pieces[i].id).on_breach == Some(Breach::Rotary)).then(|| {
        let r = g.run.as_ref().unwrap();
        let count = if r.access_server() == "hq" {
            g.deal.corp.hand.len()
        } else {
            g.deal.corp.deck.len()
        };
        // Rotary reports the run's steal/trash lock. Restricting the
        // eligible cards to Adrian Seis is a separate access filter.
        if count <= r.central_count(g) + g.rig.next_main || r.flagship.is_some() || r.access_lock {
            "accessLimit"
        } else {
            "optional"
        }
    });
    out.extend([true, false].map(|answer| Action {
        kind: "choice",
        answer: Some(answer),
        purpose,
        ..Default::default()
    }));
}

pub(super) fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let i = reactions::running_rig(g).ok_or("Missing breach source")?;
    if let Some(limit) = power_limit(g, i) {
        let n = a
            .contribution
            .and_then(|x| u16::try_from(x).ok())
            .filter(|&x| x <= limit)
            .ok_or("Invalid breach power amount")?;
        *g.rig.pieces[i]
            .power
            .as_mut()
            .ok_or("Missing breach power")? -= n;
        g.run.as_mut().unwrap().central += usize::from(n);
        if n > 0 && card(g.rig.pieces[i].id).kind == Kind::Hardware {
            credits::hardware_used(g)?;
        }
        return reactions::resume(g);
    }
    if g.rig.funding.is_none() && !a.answer.ok_or("Missing breach decision")? {
        return reactions::resume(g);
    }
    match triggers(g.rig.pieces[i].id).on_breach {
        Some(Breach::Rotary) => {
            if crate::identity::take_tag(g)? {
                return Ok(());
            }
            after_rotary(g)
        }
        Some(Breach::Cupellation) => {
            credits::pay_then(g, credits::Purpose::Ability, 1, a.contribution, paid)
        }
        _ => Err("Unexpected breach response"),
    }
}

// Emptying a credit source can remove an earlier rig slot. Locate the
// original installation again only after all payment reactions return.
fn paid(g: &mut Game) -> Result<(), &'static str> {
    let i = reactions::running_rig(g).ok_or("Missing paid Cupellation")?;
    crate::rig::trash_source(g, i);
    g.run.as_mut().unwrap().central += 2;
    reactions::resume(g)
}

/// The tag is paid before the additional access is granted. Reality Plus
/// may alter both central piles while that payment is resolving.
pub(crate) fn after_rotary(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    g.run.as_mut().ok_or("Missing Rotary breach")?.central += 1;
    reactions::resume(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game, rig::credits};

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions
    }

    fn take(g: &mut Game, f: impl Fn(&Action) -> bool) {
        let a = menu(g).into_iter().find(f).unwrap();
        g.apply(a).unwrap();
    }

    fn installed(names: &[&str]) -> Game {
        let mut g = test_game(Side::Runner, names, 4, 20);
        for _ in names {
            take(&mut g, |a| a.kind == "play" && a.hand == Some(0));
            if g.phase == Phase::Program {
                take(&mut g, |a| a.mode == Some("decline"));
            }
            for _ in 0..2 {
                take(&mut g, |a| a.kind == "continue");
            }
        }
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 6];
        g
    }

    fn rd(g: &mut Game) {
        take(g, |a| a.kind == "run" && a.server == Some("rd"));
        for _ in 0..7 {
            take(g, |a| a.kind == "continue");
        }
    }

    #[test]
    fn world_tree_may_remove_conduit_before_its_access_bonus_is_counted() {
        let mut g = installed(&["world_tree", "conduit"]);
        g.rig.pieces[1].virus = Some(4);
        g.deal.runner.deck = vec![id("rising_tide").unwrap()];
        take(&mut g, |a| a.kind == "ability" && a.rig == Some(1));
        for _ in 0..7 {
            take(&mut g, |a| a.kind == "continue");
        }
        let mut keep = g.clone();
        take(&mut keep, |a| a.mode == Some("decline"));
        assert_eq!(keep.run.as_ref().unwrap().total, 5);

        take(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(1));
        take(&mut g, |a| a.id == id("rising_tide").ok());
        take(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.rig.pieces[1].id, id("rising_tide").unwrap());
        assert!(g.rig.run_source.is_none());
        assert_eq!(g.run.as_ref().unwrap().total, 1);
        take(&mut g, |a| a.access == Some("leave"));
        assert!(g.run.is_none());
    }

    #[test]
    fn rotary_signals_a_run_lock_without_removing_either_choice_or_access() {
        let mut g = installed(&["rotary"]);
        rd(&mut g);
        let mut filtered = g.clone();
        filtered.run.as_mut().unwrap().adrian = Some(true);
        assert_eq!(menu(&filtered), menu(&g));

        g.run.as_mut().unwrap().access_lock = true;
        for accept in [false, true] {
            let mut branch = g.clone();
            take(&mut branch, |a| {
                a.purpose == Some("accessLimit") && a.answer == Some(accept)
            });
            assert_eq!(branch.tags, u8::from(accept));
            let run = branch.run.as_ref().unwrap();
            assert!(run.access_lock);
            assert_eq!(run.total, 1 + usize::from(accept));
        }
    }

    #[test]
    fn conduit_previews_inform_rotary_and_mary_without_granting_extra_copies() {
        let mut g = installed(&["rotary", "pretty_mary_da_silva", "conduit"]);
        g.rig.pieces[2].virus = Some(1);
        take(&mut g, |a| a.kind == "ability" && a.rig == Some(2));
        for (size, purpose, total) in [(2, "accessLimit", 2), (6, "optional", 3)] {
            let mut branch = g.clone();
            branch.deal.corp.deck.truncate(size);
            for _ in 0..7 {
                take(&mut branch, |a| a.kind == "continue");
            }
            take(&mut branch, |a| {
                a.purpose == Some(purpose) && a.answer == Some(false)
            });
            assert_eq!(branch.phase, Phase::RigChoice);
            take(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.run.as_ref().unwrap().total, total);
        }
    }

    #[test]
    fn rd_power_is_ordered_and_spent_per_copy() {
        let mut g = installed(&["devadatta_drone", "devadatta_drone"]);
        rd(&mut g);
        assert_eq!(menu(&g).len(), 2);
        take(&mut g, |a| a.trigger == Some("breach") && a.rig == Some(1));
        assert_eq!(
            menu(&g).iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(0), Some(1)]
        );
        take(&mut g, |a| a.contribution == Some(1));
        take(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.rig.pieces[0].power, Some(2));
        assert_eq!(g.rig.pieces[1].power, Some(1));
        assert_eq!(g.run.as_ref().unwrap().total, 2);
    }

    #[test]
    fn only_positive_wake_spending_counts_as_using_hardware() {
        let mut g = installed(&["the_back"]);
        g.deal.runner.hand = vec![
            id("wake_implant_v2a_jrj").unwrap(),
            id("sure_gamble").unwrap(),
        ];
        take(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        for _ in 0..2 {
            take(&mut g, |a| a.kind == "continue");
        }
        g.rig.pieces[1].power = Some(2);
        rd(&mut g);
        for n in 0..=2 {
            let mut branch = g.clone();
            take(&mut branch, |a| a.contribution == Some(n));
            assert_eq!(branch.rig.pieces[0].power, (n > 0).then_some(1));
            assert_eq!(branch.run.unwrap().total, 1 + n as usize);
        }
    }

    #[test]
    fn twinning_counts_first_positive_installed_payment_each_turn_and_caps_spending() {
        let mut g = installed(&["azimat", "the_twinning"]);
        credits::spend(&mut g, 0, 0);
        assert_eq!(g.rig.pieces[1].power, None);
        for turn in 0..3 {
            g.serial += 2;
            credits::refill(&mut g);
            credits::spend(&mut g, 0, 1);
            credits::spend(&mut g, 0, 1);
            assert_eq!(g.rig.pieces[1].power, Some(turn + 1));
        }
        rd(&mut g);
        assert_eq!(menu(&g).len(), 3);
        take(&mut g, |a| a.contribution == Some(2));
        assert_eq!(g.rig.pieces[1].power, Some(1));
        assert_eq!(g.run.as_ref().unwrap().total, 3);
    }
}
