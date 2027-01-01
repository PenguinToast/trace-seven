use super::*;
use std::collections::HashMap;
use trace7_catalog::Kind;

#[derive(Default)]
pub(super) struct Board<'a> {
    pub rows: Vec<BoardRow>,
    slots: HashMap<&'a str, i32>,
    servers: HashMap<&'a str, i32>,
}

impl<'a> Board<'a> {
    fn row(&self, slot: i32) -> Option<&BoardRow> {
        self.rows.get((slot - 1) as usize)
    }
    fn server(&self, name: &str) -> i32 {
        self.servers.get(name).copied().unwrap_or_default()
    }
    pub fn site(&self, name: &str) -> i32 {
        if name == "new" {
            -1
        } else {
            self.row(self.server(name)).map_or(0, |r| r[2])
        }
    }
    fn slot(&self, id: Option<&str>) -> i32 {
        id.and_then(|i| self.slots.get(i))
            .copied()
            .unwrap_or_default()
    }
    fn add(&mut self, zone: i32, id: i32, site: i32, fields: &[i32]) -> i32 {
        let mut row = [0; 32];
        row[..3].copy_from_slice(&[id, zone, site]);
        row[3..3 + fields.len()].copy_from_slice(fields);
        self.rows.push(row);
        self.rows.len() as i32
    }
    fn fact(&mut self, zone: i32, id: i32, target: i32, server: i32, fields: &[i32]) {
        let site = self.row(server).map_or(0, |row| row[2]);
        let n = self.add(zone, id, site, fields);
        self.rows[n as usize - 1][20..22].copy_from_slice(&[target, server]);
    }
    fn face(
        &mut self,
        seat: &Observation,
        context: &Context,
        f: &'a Card,
        zone: i32,
        at: Position,
    ) {
        let remembered = if zone == 16 {
            context.roots.get(&f.uid).copied()
        } else {
            None
        };
        let id = f.id.or(f.seen_id).or(remembered);
        // Retain the owner's print and the physical slot for costs. Existing
        // models read column 19 bit 1 to exclude inactive installations.
        let hosted_runner = zone == 17 && f.hosted_side == Some(Side::Runner);
        let facedown = (zone == 13 || hosted_runner)
            && f.orientation == Some(trace7_rules::observation::Orientation::Facedown);
        let t = &f.counters;
        let live = || f.subs.iter().filter(|s| !s.broken && !s.fired);
        let run = seat.run.as_ref();
        let num = self.add(
            zone,
            print(id),
            at.site,
            &[
                at.order,
                1,
                f.rezzed as i32,
                (facedown || f.facedown_in_archives || f.id.is_none()) as i32,
                t.advancement as i32,
                t.credit as i32,
                t.power as i32,
                t.virus as i32,
                t.agenda as i32,
                f.strength.unwrap_or_default() as i32,
                live().count() as i32,
                live().filter(|s| s.effect.end.is_some()).count() as i32,
                seat.focus.as_ref().is_some_and(|q| q.uid == f.uid) as i32,
                run.and_then(|x| x.ice.as_ref())
                    .is_some_and(|x| x.uid == f.uid) as i32,
                0,
                f.used.iter().any(|x| *x) as i32,
                f.installed_this_turn as i32 + 2 * (facedown || f.suppressed) as i32,
                at.host,
                at.server,
                f.advancement.unwrap_or_default() as i32,
            ],
        );
        self.slots.insert(&f.uid, num);
        let row = &mut self.rows[num as usize - 1];
        for (i, ty) in ["barrier", "code gate", "sentry"].iter().enumerate() {
            row[23 + i] = f.ice_types.as_ref().map_or_else(
                || id.is_some_and(|id| id.card().has_subtype(ty)),
                |types| types.contains(ty),
            ) as i32;
        }
        row[26] = i32::from(hosted_runner);
        row[27] = run.is_some_and(|r| r.source_handle.as_ref() == Some(&f.uid)) as i32;
        row[31] = f.active_children().count() as i32;
        if let Some(id) = id.filter(|_| zone == 16) {
            let row = &mut self.rows[at.server as usize - 1];
            let c = id.card();
            row[22] += (c.kind == Kind::Agenda) as i32;
            row[23] += i32::from(c.points.unwrap_or_default());
            row[24] += (c.kind == Kind::Asset) as i32;
            row[25] += i32::from(c.trash.unwrap_or_default());
            row[26] += c.has_subtype("ambush") as i32;
        }
        for h in f.active_children() {
            self.face(seat, context, h, 17, Position { host: num, ..at })
        }
        for (i, s) in f.subs.iter().enumerate() {
            let e = &s.effect;
            let active = self.rows[num as usize - 1][16];
            self.fact(
                24,
                print(id),
                num,
                at.server,
                &[
                    i as i32 + 1,
                    s.broken as i32,
                    s.fired as i32,
                    s.granted as i32,
                    e.end.is_some() as i32,
                    e.damage.unwrap_or_default() as i32,
                    e.core as i32,
                    e.tag as i32,
                    e.credit_loss.unwrap_or_default() as i32,
                    e.trash as i32,
                    e.no_steal as i32,
                    e.return_to_grip as i32,
                    e.self_trash as i32,
                    at.order,
                    active,
                ],
            );
        }
    }
    pub fn build(seat: &'a Observation, ctx: &Context) -> Self {
        let mut b = Self::default();
        for (side, list) in ctx.lists.iter().enumerate() {
            for (&p, &n) in list {
                b.add(1 + side as i32, print(Some(p)), 0, &[0, n as i32]);
            }
        }
        for (side, p) in [(Side::Corp, &seat.corp), (Side::Runner, &seat.runner)] {
            let i = side as i32;
            let t = &p.identity_counters;
            let identity = b.add(
                3 + i,
                print(p.identity),
                0,
                &[
                    0,
                    1,
                    0,
                    0,
                    t.advancement as i32,
                    t.credit as i32,
                    t.power as i32,
                    t.virus as i32,
                    t.agenda as i32,
                ],
            );
            b.rows[identity as usize - 1][18] = p.identity_used.iter().any(|x| *x) as i32;
            b.rows[identity as usize - 1][19] = 4 * i32::from(p.face);
            let hand = if seat.side == side {
                &seat.hand
            } else {
                &p.visible_hand
            };
            for (zone, pile) in [(5, hand), (7, &p.discard), (9, &p.scored), (11, &p.other)] {
                for f in pile {
                    b.face(seat, ctx, f, zone + i, Position::default());
                }
            }
        }
        for f in &seat.rig {
            b.face(seat, ctx, f, 13, Position::default());
        }
        for (i, s) in seat.servers.iter().enumerate() {
            let site = i as i32 + 1;
            let run = seat.run.as_ref().filter(|r| r.server == s.id);
            let server = b.add(
                14,
                0,
                site,
                &[
                    0,
                    s.root_slots().len() as i32,
                    s.ice.len() as i32,
                    s.root_slots().iter().filter(|c| c.id.is_none()).count() as i32,
                    s.root_slots()
                        .iter()
                        .map(|f| f.counters.advancement)
                        .max()
                        .unwrap_or_default() as i32,
                    s.ice.iter().filter(|c| c.rezzed).count() as i32,
                    s.marked as i32,
                    (s.id == "hq") as i32,
                    (s.id == "rd") as i32,
                    (s.id == "archives") as i32,
                    (site > 3) as i32,
                    run.is_some() as i32,
                    (seat.access_server.as_ref() == Some(&s.id)) as i32,
                ],
            );
            b.servers.insert(&s.id, server);
            if let Some(r) = run {
                b.rows[server as usize - 1][27] = r.ice_ahead as i32;
            }
            for (zone, pile) in [(15, s.ice.as_slice()), (16, s.root_slots())] {
                for (j, f) in pile.iter().enumerate() {
                    b.face(
                        seat,
                        ctx,
                        f,
                        zone,
                        Position {
                            site,
                            order: j as i32 + 1,
                            server,
                            host: 0,
                        },
                    );
                }
            }
        }
        if let Some(f) = &seat.focus
            && !b.slots.contains_key(f.uid.as_str())
        {
            b.face(seat, ctx, f, 18, Position::default());
        }
        for (i, id) in ctx.top.iter().enumerate() {
            if id.is_some() {
                b.add(19, print(*id), 0, &[i as i32 + 1, 1]);
            }
        }
        let mut hand = ctx.hand.clone();
        hand.sort_unstable();
        for id in hand {
            b.add(20, print(Some(id)), 0, &[0, 1]);
        }
        if let Some(a) = &ctx.previous {
            b.fact(
                22,
                a[0],
                0,
                0,
                &[
                    a[1], a[24], a[25], a[4], a[5], a[6], a[11], a[12], a[13], a[14], a[15], a[16],
                    a[22], a[23],
                ],
            );
        }
        for f in &seat.rig {
            let target = b.slot(f.marked_ice.as_deref());
            let server = f
                .marked_server
                .as_deref()
                .map(|s| b.server(s))
                .or_else(|| b.row(target).map(|r| r[21]))
                .unwrap_or_default();
            if target != 0 || server != 0 {
                b.fact(
                    23,
                    print(f.id),
                    target,
                    server,
                    &[b.row(target).map_or(0, |r| r[3])],
                );
            }
        }
        if let Some(r) = &seat.run {
            b.fact(
                25,
                print(r.source),
                b.slot(r.source_handle.as_deref()),
                b.server(&r.server),
                &[r.position as i32, r.credits as i32],
            );
        }
        if let Some(p) = &seat.psi {
            b.fact(
                27,
                print(Some(p.id)),
                b.slot(Some(&p.uid)),
                0,
                &[p.available[0] as i32, p.available[1] as i32],
            );
        }
        b
    }

    pub fn action(&self, seat: &Observation, a: &Offer) -> ActionRow {
        let mut row = [0; 36];
        let q = a.break_quote.as_deref();
        let ice = seat.run.as_ref().and_then(|r| r.ice.as_ref());
        let source = self.slot(
            a.card
                .as_deref()
                .or_else(|| seat.focus.as_ref().map(|f| f.uid.as_str())),
        );
        let name = a
            .server
            .as_deref()
            .or_else(|| a.mode.as_deref().filter(|name| self.server(name) > 0))
            .unwrap_or_default();
        let target = if self.server(name) != 0 {
            self.server(name)
        } else if let Some(q) = q {
            self.slot(Some(&q.ice))
        } else if a.auto_break || a.pump_strength > 0 || a.sub_index.is_some() {
            self.slot(ice.map(|f| f.uid.as_str()))
        } else if let [single] = a.run_targets.as_slice() {
            self.server(single)
        } else {
            0
        };
        row[0] = a.id.map_or_else(
            || self.row(source).map_or(0, |r| r[0]),
            |id| print(Some(id)),
        );
        row[1] = kind(a);
        row[2] = source;
        row[3] = target;
        row[4] = self.site(name);
        row[5] = a.credit_cost as i32;
        row[6] = a.click_cost as i32;
        row[8] = q.map_or(0, |q| q.per_activation() as i32);
        row[9] = q.and_then(|q| q.pump).map_or(0, |p| i32::from(p.1));
        row[11] = a.deck_position.unwrap_or_default() as i32;
        row[12] = a.sub_index.map_or(0, |i| i as i32 + 1);
        row[13] = a.ability_order.map_or(0, |n| i32::from(n) + 1);
        row[14] = a.amount.unwrap_or_default() as i32;
        row[15] = a.answer.map_or(0, |v| if v { 1 } else { -1 });
        row[16] = matches!(a.mode.as_deref(), Some("done" | "decline")) as i32;
        row[17] = a.secondary as i32;
        row[18] = a.play_warning as i32;
        row[19] = a.early_answer as i32;
        row[20] = (a.pump_strength > 0) as i32;
        if let Some(piece) = self.row(if target > 0 { target } else { source }) {
            row[24..26].copy_from_slice(&piece[2..4]);
        }
        effect(&mut row, &a.row.effect);
        row[31] = a.trash_grip.into();
        if let Some(q) = q {
            row[34] = row[9] + i32::from(q.rate.credits);
            row[35] = q.max as i32;
        }
        row
    }
}

#[derive(Clone, Copy, Default)]
struct Position {
    site: i32,
    order: i32,
    host: i32,
    server: i32,
}
