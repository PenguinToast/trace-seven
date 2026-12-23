//! Keep the central quota separate from the root. Recompute the candidates
//! from live zones after every access. Only rolling HQ consumes randomness.
use super::*;
use trace7_cards::{Access, Modifier};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Payment {
    count: u8,
    selected: Vec<Uid>,
}

impl Payment {
    fn remaining<'a>(&'a self, grip: &'a [Piece]) -> impl Iterator<Item = Uid> + 'a {
        grip.iter()
            .map(|p| p.uid)
            .filter(|uid| !self.selected.contains(uid))
    }
}

impl Run {
    pub(crate) fn grip_progress(&self) -> Option<(u8, &[Uid])> {
        let cost = self.grip.as_ref()?;
        Some((cost.count, &cost.selected))
    }
}

pub fn access_visible(g: &Game, side: Side) -> bool {
    let Some(uid) = g.run.as_ref().and_then(|r| r.access) else {
        return false;
    };
    side == Side::Runner
        || !g.corp.deck.iter().any(|p| p.uid == uid)
        || g.piece(uid)
            .and_then(|p| definition(p.id))
            .is_some_and(|d| d.modifiers.contains(&Modifier::RevealFromRd))
}

#[derive(Default)]
pub(crate) struct Taxes {
    pub credits: i16,
    pub clicks: u8,
    pub net: u8,
}

impl Taxes {
    fn add(&mut self, id: crate::PrintId) {
        for m in definition(id).into_iter().flat_map(|d| d.modifiers) {
            match *m {
                Modifier::StealCreditsHere(n) => self.credits = self.credits.saturating_add(n),
                Modifier::StealClicksHere(n) => self.clicks = self.clicks.saturating_add(n),
                Modifier::StealNetHere(n) => self.net = self.net.saturating_add(n),
                _ => {}
            }
        }
    }
}

pub struct StealQuote {
    pub(crate) taxes: Taxes,
    pub fee: i16,
    pub available: i16,
    pub clicks: u8,
    pub net: u8,
    pub trash: Option<&'static str>,
    pub missing_target: bool,
}

impl StealQuote {
    fn payable(&self, g: &Game) -> bool {
        self.fee <= self.available
            && self.clicks <= g.runner.clicks
            && usize::from(self.net) <= g.runner.hand.len()
            && !self.missing_target
    }
}

impl Game {
    /// The accessed card's actual origin determines its protections even
    /// during a single access redirected to a different central server.
    pub(crate) fn steal_taxes(&self, p: &Piece) -> Taxes {
        let mut taxes = Taxes::default();
        let Some(run) = &self.run else { return taxes };
        let site = self.servers.iter().find(|s| {
            let cards = match s.id.as_str() {
                "hq" => &self.corp.hand,
                "rd" => &self.corp.deck,
                "archives" => &self.corp.discard,
                _ => &s.root,
            };
            cards.iter().any(|q| q.uid == p.uid)
        });
        if let Some(site) = site {
            for source in &site.root {
                if source.rezzed && !self.suppressed(source.uid) {
                    taxes.add(source.id);
                }
            }
            for (server, id) in &run.lingering {
                if server == &site.id {
                    taxes.add(*id);
                }
            }
        }
        taxes
    }

    pub(crate) fn steal_clicks(&self, p: &Piece) -> u8 {
        if self.suppressed(p.uid) {
            0
        } else {
            definition(p.id).map_or(0, |d| d.steal_clicks)
        }
    }

    pub(crate) fn steal_net(&self, p: &Piece) -> u8 {
        if self.suppressed(p.uid) {
            0
        } else {
            definition(p.id).map_or(0, |d| d.steal_net)
        }
    }

    pub(crate) fn steal_trash(&self, p: &Piece) -> Option<&'static str> {
        if self.suppressed(p.uid) {
            return None;
        }
        Some(definition(p.id)?.steal_trash?.0)
    }

    pub(crate) fn steal_quote(&self, p: &Piece) -> StealQuote {
        let taxes = self.steal_taxes(p);
        let trash = self.steal_trash(p);
        StealQuote {
            fee: self.steal_fee_with(p, taxes.credits),
            available: available(self),
            clicks: self.steal_clicks(p).saturating_add(taxes.clicks),
            net: self.steal_net(p).saturating_add(taxes.net),
            taxes,
            trash,
            missing_target: trash.is_some() && !crate::corp_extra::selection::has_target(self, p),
        }
    }

    /// The same private quote drives the Runner's access hint and disabled
    /// steal action. Only quote the actual, already disclosed agenda.
    pub fn steal_shortfall(&self, print: crate::PrintId) -> Option<StealQuote> {
        let r = self.run.as_ref()?;
        if r.locked || r.phase != Window::Access || self.side != Side::Runner {
            return None;
        }
        let p = self.piece(r.access?)?;
        if p.id != print || p.id.card().kind != Kind::Agenda {
            return None;
        }
        let quote = self.steal_quote(p);
        (!quote.payable(self)).then_some(quote)
    }
}

/// The access decision closes before its consequences. Keep the Runner's
/// inspection visible while a stolen agenda's own ability is pending.
/// This never reopens the access or exposes a hidden R&D card to the Corp.
pub(crate) fn viewed_access(g: &Game, seat: Side) -> Option<&Piece> {
    let r = g.run.as_ref()?;
    if let Some(uid) = r.access {
        return access_visible(g, seat).then(|| g.piece(uid)).flatten();
    }
    if seat != Side::Runner || r.phase != Window::Breach {
        return None;
    }
    let source = g.prompt?.source;
    if r.visited.last() != Some(&source) {
        return None;
    }
    g.runner.scored.iter().find(|p| p.uid == source && p.faceup)
}

/// Resume the same breach after an access reaction moved the card.
pub fn finish_access(g: &mut Game, uid: Uid) -> Result<()> {
    let run = current(g)?;
    if run.access != Some(uid) {
        return Err("Unexpected access target");
    }
    run.access = None;
    run.open(Window::Breach);
    Ok(())
}

pub(super) fn begin(g: &mut Game) -> Result<()> {
    if routes::replace(g)? || crate::resource::replace(g)? {
        return Ok(());
    }
    let mut quota = 1;
    if let Some((target, extra)) = active(g)?.replacement(g) {
        current(g)?.breach_target = Some(target);
        quota += usize::from(extra);
    }
    let run = active(g)?;
    if matches!(run.breach_server(), "hq" | "rd") {
        quota += usize::from(g.central_extra_access);
    }
    let first_hq = run.breach_server() == "hq" && !g.breached.iter().any(|s| s == "hq");
    for modifier in g
        .rig
        .iter()
        .filter(|p| p.faceup)
        .filter_map(|p| definition(p.id))
        .flat_map(|d| d.modifiers)
    {
        match *modifier {
            Modifier::FirstBreachHq(n) if first_hq => quota += usize::from(n),
            Modifier::ExtraBreach(target, n)
                if crate::runner::targets(g, target).any(|s| s == run.breach_server()) =>
            {
                quota += usize::from(n)
            }
            _ => {}
        }
    }
    quota += match run.spec.extra_access {
        Access::None => 0,
        Access::Extra(n) => usize::from(n),
        Access::Virus => run
            .source
            .and_then(|uid| g.piece(uid))
            .map_or(0, |p| g.viruses(p).max(0) as usize),
    };
    let site = g
        .server(run.breach_server())
        .ok_or("Attacked server disappeared")?;
    let persistent = site
        .root
        .iter()
        .filter(|p| {
            p.rezzed
                && !g.suppressed(p.uid)
                && effects(p.id, Event::RunEndedWithSteal).next().is_some()
        })
        .map(|p| p.uid)
        .collect();
    let server = run.breach_server().to_owned();
    if let Some(m) = &mut g.mission {
        m.begin_breach(g.corp.discard.len());
    }
    quota += g.begin_raid_breach(&server)?;
    g.breached.push(server);
    let observed = g
        .rig
        .iter()
        .any(|p| p.faceup && g.matches_trigger(p, Event::CleanBreach));
    let run = current(g)?;
    run.clean_breach = observed;
    run.remaining += quota;
    run.persistent = persistent;
    routes::begin(g)
}

fn unseen<'a>(cards: &'a [Piece], run: &'a Run) -> impl Iterator<Item = &'a Piece> {
    cards.iter().filter(|p| {
        !run.visited.contains(&p.uid)
            && (run.access_only.is_empty() || run.access_only.contains(&p.uid))
    })
}

fn central_pile<'a>(g: &'a Game, server: &str) -> &'a [Piece] {
    match server {
        "hq" => &g.corp.hand,
        "rd" => &g.corp.deck,
        _ => &[],
    }
}

fn complete(g: &mut Game) -> Result<()> {
    if std::mem::take(&mut current(g)?.clean_breach) {
        g.queue.push(crate::effects::Task::FinishBreach);
        return crate::runner::notify(g, Event::CleanBreach);
    }
    finish(g)
}

pub(super) fn next(g: &mut Game) -> Result<()> {
    let r = active(g)?;
    if r.single_access {
        return finish(g);
    }
    if r.breaks.no_access || r.access_limit.is_some_and(|max| r.index >= max) {
        return complete(g);
    }
    let mut choices = Vec::new();
    if let Some(site) = g.server(r.breach_server()) {
        choices.extend(unseen(&site.root, r).map(|p| Choice::Root(p.uid)));
    }
    let mut deferred = 0;
    if r.breach_server() == "archives" {
        // Smart timing resolves plain public discards together at the end
        // of the breach. Re-evaluate after each interactive access. Do not
        // inspect a new facedown discard before the Runner chooses it.
        let manual = r.access_limit.is_some() || g.manual_windows[Side::Runner as usize];
        for p in unseen(&g.corp.discard, r) {
            if manual
                || !p.faceup
                || p.id.card().kind == Kind::Agenda
                || effects(p.id, Event::Accessed).next().is_some()
            {
                choices.push(Choice::Archives(p.uid));
            } else {
                deferred += 1;
            }
        }
    }
    let hidden = unseen(central_pile(g, r.breach_server()), r)
        .take(r.remaining)
        .count();
    let total = r.index + choices.len() + hidden;
    if hidden > 0 {
        choices.push(Choice::Central);
    }
    let run = current(g)?;
    run.total = total;
    match choices.as_slice() {
        [] => {
            // These are accesses, but they never contribute to the count
            // shown while the Runner is choosing an interactive target.
            run.index += deferred;
            complete(g)
        }
        &[one] => access(g, one),
        _ => {
            run.open(Window::SelectAccess);
            run.choices = choices;
            Ok(())
        }
    }
}

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    use Action::Encounter;
    if r.phase == Window::SelectAccess {
        out.extend(r.choices.iter().copied().map(Encounter));
        return;
    }
    if let Some(cost) = &r.grip {
        out.extend(cost.remaining(&g.runner.hand).map(Action::Select));
        return;
    }
    let Some(p) = r.access.and_then(|uid| g.piece(uid)) else {
        return;
    };
    let c = p.id.card();
    let discard = g.corp.discard.iter().any(|q| q.uid == p.uid);
    let blocked = g.runner_trash_blocked(p);
    if blocked {
        out.push(Encounter(Choice::Leave));
    } else if c.kind == Kind::Agenda {
        let quote = g.steal_quote(p);
        if quote.payable(g) {
            out.push(Encounter(Choice::Steal));
        }
        if quote.fee > 0 || quote.clicks > 0 || quote.net > 0 || quote.trash.is_some() {
            out.push(Encounter(Choice::Leave));
        }
    } else {
        out.push(Encounter(Choice::Leave));
        if let Some(cost) = g.trash_cost(p)
            && cost <= crate::pay::trash(g)
            && !discard
        {
            out.push(Encounter(Choice::Trash(cost)));
        }
    }
    if !discard {
        for tool in g
            .rig
            .iter()
            .filter(|p| p.faceup && p.used != Some(g.serial))
        {
            let Some(d) = definition(tool.id) else {
                continue;
            };
            for modifier in d.modifiers {
                if let Modifier::TrashToAccessTrashDraw(count) = *modifier
                    && !blocked
                    && c.kind != Kind::Agenda
                {
                    out.push(Encounter(Choice::TrashToDraw {
                        uid: tool.uid,
                        count,
                    }));
                }
                if let Modifier::AccessTrashWithGrip(count) = *modifier
                    && g.runner.hand.len() >= usize::from(count)
                {
                    out.push(Encounter(Choice::TrashWithGrip {
                        uid: tool.uid,
                        count,
                    }));
                }
            }
        }
    }
}

pub(super) fn apply(g: &mut Game, choice: Choice) -> Result<()> {
    let run = current(g)?;
    if run.phase == Window::SelectAccess {
        return access(g, choice);
    }
    if let Choice::TrashWithGrip { uid, count } = choice {
        run.open(Window::GripCost);
        run.focus = Some(uid);
        run.grip = Some(Payment {
            count,
            selected: Vec::new(),
        });
        g.piece_mut(uid).ok_or("Missing access ability")?.used = Some(g.serial);
        return Ok(());
    }
    let uid = run.access.ok_or("Missing access")?;
    if choice == Choice::Steal {
        let p = g.piece(uid).ok_or("Missing agenda")?;
        let taxes = g.steal_taxes(p);
        let fee = g.steal_fee_with(p, taxes.credits);
        if taxes.clicks > 0 {
            g.spend(Side::Runner, taxes.clicks)?;
        }
        payment(g, fee)?;
        if taxes.net > 0 {
            // This is a separate damage event from a printed cost. Its
            // reactions resolve before paying any cost on the agenda.
            g.queue.push(crate::effects::Task::PayPrintedSteal(uid));
            return g.damage_cost(usize::from(taxes.net), trace7_cards::behavior::Damage::Net);
        }
        return pay_printed(g, uid);
    }
    finish_access(g, uid)?;
    match choice {
        Choice::TrashToDraw { uid: source, count } => {
            g.trash_as_cost(source)?;
            g.effects(Side::Runner, source, &[Effect::Draw(count)])?;
            trash(g, uid)
        }
        Choice::Leave => Ok(()),
        Choice::Trash(cost) => {
            crate::pay::trash_pay(g, cost)?;
            trash(g, uid)
        }
        _ => Err("Invalid access action"),
    }
}

pub(crate) fn pay_printed(g: &mut Game, uid: Uid) -> Result<()> {
    let p = g.piece(uid).ok_or("Missing agenda")?;
    let clicks = g.steal_clicks(p);
    let net = g.steal_net(p);
    let trash = g.steal_trash(p);
    if clicks > 0 {
        g.spend(Side::Runner, clicks)?;
    }
    if trash.is_some() {
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        return g.ask(
            Side::Runner,
            Side::Corp,
            uid,
            Effect::Corp(trace7_cards::CorpEffect::SelectCards(
                trace7_cards::Selection::PayTrash,
            )),
        );
    }
    if net > 0 {
        // The unpreventable cost can still trigger a damage reaction.
        // Keep the card under access until those choices resolve.
        g.queue.push(crate::effects::Task::CompleteSteal(uid));
        return g.damage_cost(usize::from(net), trace7_cards::behavior::Damage::Net);
    }
    complete_steal(g, uid)
}

pub(crate) fn complete_steal(g: &mut Game, uid: Uid) -> Result<()> {
    finish_access(g, uid)?;
    let run = current(g)?;
    run.stolen = true;
    run.clean_breach = false;
    g.steal(uid)
}

pub(super) fn select(g: &mut Game, uid: Uid) -> Result<()> {
    let run = g.run.as_mut().ok_or("Missing run")?;
    let cost = run.grip.as_mut().ok_or("Missing grip cost")?;
    cost.selected.push(uid);
    // The first loss always needs confirmation. After it, only a lone
    // forced final card can be selected automatically under Smart timing.
    if !g.manual_windows[Side::Runner as usize]
        && cost.selected.len() + 1 == usize::from(cost.count)
        && g.runner.hand.len() == usize::from(cost.count)
    {
        let last = cost
            .remaining(&g.runner.hand)
            .next()
            .ok_or("Missing grip card")?;
        cost.selected.push(last);
    }
    if cost.selected.len() != usize::from(cost.count) {
        return Ok(());
    }
    let paid = run.grip.take().ok_or("Missing grip cost")?;
    let uid = run.access.take().ok_or("Missing access")?;
    run.open(Window::Breach);
    for card in paid.selected {
        g.trash(card)?;
    }
    // Under a prohibition the Runner may still pay the cost.
    if g.piece(uid).is_some_and(|p| !g.runner_trash_blocked(p)) {
        trash(g, uid)?;
    }
    Ok(())
}

fn trash(g: &mut Game, uid: Uid) -> Result<()> {
    // Only the Runner trashing the revealed, active upgrade during
    // access can leave a lasting rule. Keep the original server.
    if let Some(p) = g.piece(uid)
        && p.rezzed
        && !g.suppressed(uid)
        && let Some(site) = g
            .servers
            .iter()
            .find(|s| s.root.iter().any(|q| q.uid == uid))
        && let Some(d) = definition(p.id)
        && (d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::StealClicksHere(_)
                    | Modifier::StealCreditsHere(_)
                    | Modifier::StealNetHere(_)
            )
        }) || effects(p.id, Event::RunEndedWithSteal).next().is_some())
    {
        let entry = (site.id.clone(), p.id);
        current(g)?.lingering.push(entry);
    }
    current(g)?.clean_breach = false;
    g.mission_collect(uid);
    g.trash_by(Side::Runner, uid)?;
    let p = &mut g.runner.identity;
    if p.used != Some(g.serial) && effects(p.id, Event::FirstAccessTrash).next().is_some() {
        p.used = Some(g.serial);
        let source = p.uid;
        g.trigger(source, Event::FirstAccessTrash)?;
    }
    Ok(())
}

pub(super) fn access(g: &mut Game, choice: Choice) -> Result<()> {
    let r = active(g)?;
    let uid = match choice {
        Choice::Root(uid) | Choice::Archives(uid) => uid,
        Choice::Central => {
            let index = if r.breach_server() == "hq" {
                let count = unseen(&g.corp.hand, r).count();
                if count == 0 {
                    return Err("Empty HQ");
                }
                g.random(count)
            } else {
                0
            };
            let r = active(g)?;
            let uid = unseen(central_pile(g, r.breach_server()), r)
                .nth(index)
                .ok_or("Missing central access")?
                .uid;
            let r = current(g)?;
            r.remaining = r
                .remaining
                .checked_sub(1)
                .ok_or("No remaining central access")?;
            if r.breach_server() == "hq" {
                r.seen_hq.push(uid);
            }
            uid
        }
        _ => return Err("Invalid access slot"),
    };
    let run = current(g)?;
    run.open(Window::Access);
    run.access = Some(uid);
    run.index += 1;
    run.visited.push(uid);
    g.raid_access(uid);
    g.trigger(uid, Event::Accessed)?;
    // Accessing a root of Archives still counts as an installed access.
    if !matches!(choice, Choice::Archives(_)) {
        g.trigger(uid, Event::AccessedOutsideArchives)?;
    }
    if let Choice::Root(_) = choice {
        g.piece_mut(uid).ok_or("Missing root")?.runner_seen = true;
        g.trigger(uid, Event::AccessedInstalled)?;
        if g.piece(uid)
            .is_some_and(|p| p.faceup && p.id.card().kind == Kind::Agenda)
        {
            g.trigger(g.corp.identity.uid, Event::FaceupAgendaAccessed)?;
        }
    }
    Ok(())
}
