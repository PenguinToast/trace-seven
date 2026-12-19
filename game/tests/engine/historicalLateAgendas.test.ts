import assert from 'node:assert/strict'
import test from 'node:test'
import { registry } from '../../registry.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import {
  add,
  agenda,
  step,
  exercise,
  fixture,
  install,
  live,
  pick,
  run,
  scored,
  use,
} from '../rulings/corpRulingsHelpers.ts'

test('NRDB 219 · Armored Servers stacks per subroutine and bars an unaffordable jack out', () => {
  const g = fixture(),
    ice = live(g, 'wall_of_thorns', 'rd'),
    breaker = install(g, 'corroder')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  for (let i = 0; i < 2; i++) use(g, scored(g, 'armored_servers', 1))
  while (g.runner.hand.length < 5) add(g, 'sure_gamble')
  const n = g.runner.hand.length
  exercise(g.breakSubs(breaker, 2, true))
  assert.equal(r.subs.filter(s => s.broken).length, 2)
  assert.equal(g.runner.hand.length, n - 4)
  exercise(g.jackOut())
  assert.ok(!r.ended)
  add(g, 'sure_gamble')
  exercise(g.jackOut())
  assert.equal(g.runner.hand.length, 0)
  assert.ok(r.ended)
})

test('Obokata needs four cards to steal and damage as a cost cannot be prevented', () => {
  const g = fixture(),
    p = add(g, 'obokata_protocol', 'deck')
  for (const t of [...g.runner.hand]) g.move(t, 'discard')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  exercise(g.access(p))
  assert.equal(p.zone, 'deck')
  add(g, 'sure_gamble')
  exercise(g.access(p))
  assert.ok(g.runner.scored.includes(p))
  assert.equal(g.runner.hand.length, 0)
})

test('Brain Rewiring randomizes the bottom before drawing. Reeducation leaves a smaller grip alone', () => {
  const g = fixture(),
    p = scored(g, 'brain_rewiring')
  const before = g.runner.hand.length,
    credits = g.corp.credits,
    top = g.runner.deck[0]
  exercise(registry[p.id].score!(g, p), () => 2)
  assert.equal(g.corp.credits, credits - 2)
  assert.equal(g.runner.hand.length, before - 1)
  assert.ok(g.runner.hand.includes(top))
  const q = scored(g, 'reeducation'),
    n = g.corp.hand.length
  exercise(registry[q.id].score!(g, q))
  assert.equal(g.corp.hand.length, n)
  assert.equal(g.runner.hand.length, before - 1)
})

test('NRDB 255 · Field Test repeats free installs. Mandatory Seed Replacement swaps occupied slots without new installs', () => {
  const g = fixture(),
    test = scored(g, 'successful_field_test')
  const a = add(g, 'ice_wall'),
    b = add(g, 'enigma')
  const credits = g.corp.credits
  exercise(registry[test.id].score!(g, test), d => {
    if (a.zone === 'hand' && d.options.some(o => o.card === a.uid)) return pick(d, a)
    if (b.zone === 'hand' && d.options.some(o => o.card === b.uid)) return pick(d, b)
    return Math.max(
      0,
      d.options.findIndex(o => o.mode === 'decline'),
    )
  })
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'installed')
  assert.equal(g.corp.credits, credits)
  const slots = g.servers.map(s => [s.id,s.ice.length])
  const seed = scored(g, 'mandatory_seed_replacement')
  let i = 0
  exercise(registry[seed.id].score!(g, seed), d => (++i === 1 ? pick(d, a) : i === 2 ? pick(d, b) : pick(d, 'Done')))
  assert.ok(g.servers.some(s => s.ice[0] === b))
  assert.deepEqual(g.servers.map(s => [s.id,s.ice.length]), slots)
})

test('Illicit Sales calculates from final publicity. Graft retrieves up to three cards', () => {
  const g = fixture(),
    p = scored(g, 'illicit_sales')
  g.corp.badPub = 2
  const start = g.corp.credits
  exercise(registry[p.id].score!(g, p))
  assert.equal(g.corp.credits, start + 9)
  const graft = scored(g, 'graft'),
    n = g.corp.hand.length
  exercise(registry[graft.id].score!(g, graft))
  assert.equal(g.corp.hand.length, n + 3)
})

test('Standoff repeats after both pay and awards credits only when the Runner stops', () => {
  const g = fixture(),
    p = scored(g, 'standoff'),
    t = install(g, 'daily_casts'),
    q = install(g, 'pad_campaign')
  const credits = g.corp.credits
  exercise(registry[p.id].score!(g, p))
  assert.equal(t.zone, 'discard')
  assert.equal(q.zone, 'discard')
  assert.equal(g.corp.credits, credits + 5)
})

test('NEXT Wave needs active NEXT ice. Meteor Mining requires two tags to offer damage', () => {
  const g = fixture(),
    wave = scored(g, 'next_wave_2'),
    next = install(g, 'next_bronze', 'rd')
  exercise(registry[wave.id].score!(g, wave), () => assert.fail('unrezzed'))
  exercise(g.rez(next, Infinity))
  const n = g.runner.hand.length
  exercise(registry[wave.id].score!(g, wave))
  assert.equal(g.runner.hand.length, n - 1)
  const m = scored(g, 'meteor_mining')
  for (const tags of [1, 2]) {
    g.runner.tags = tags
    exercise(registry[m.id].score!(g, m), d => {
      assert.equal(d.options.length, tags + 1)
      return 1
    })
  }
})

test('Paper Trail trashes jobs and connections with a successful trace and preserves unrelated resources', () => {
  const g = fixture(),
    p = scored(g, 'paper_trail'),
    t = install(g, 'kati_jones'),
    q = install(g, 'daily_casts')
  exercise(registry[p.id].score!(g, p))
  assert.equal(t.zone, 'discard')
  assert.equal(q.zone, 'installed')
})

test('Bacterial Programming splits a private seven on theft, then orders only the cards left behind', () => {
  const g = fixture(),
    p = add(g, 'bacterial_programming'),
    top = g.corp.deck.slice(0, 7)
  let i = 0
  exercise(registry[p.id].steal!(g, p), d => {
    i++
    if (i === 2 || i === 4) return pick(d, top[i === 2 ? 0 : 1])
    if (i === 3 || i === 5) return d.options.length - 1
    return i >= 6 ? d.options.length - 1 : 0
  })
  assert.ok(g.corp.hand.includes(top[0]))
  assert.ok(g.corp.discard.includes(top[1]))
  assert.deepEqual(g.corp.deck.slice(0, 5), top.slice(2).reverse())
})

test('Ikawah charges a click and two credits. Degree Mill needs two installed cards', () => {
  const g = fixture(),
    a = add(g, 'ikawah_project', 'deck'),
    b = add(g, 'degree_mill', 'deck')
  g.runner.clicks = 1
  g.runner.credits = 2
  exercise(g.access(a))
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.credits, 0)
  assert.ok(g.runner.scored.includes(a))
  g.move(a, 'discard', 'corp')
  const casts = install(g, 'daily_casts')
  exercise(g.access(b))
  assert.equal(b.zone, 'deck')
  const access = install(g, 'access_to_globalsec'), breaker = install(g, 'corroder')
  exercise(g.access(b), d => pick(d, casts, access))
  assert.ok(g.runner.scored.includes(b))
  assert.deepEqual(g.rig, [breaker])
  assert.ok(g.runner.deck.includes(casts) && g.runner.deck.includes(access))
})

test('SSL pays the Corp after theft. Armed Intimidation lets the Runner choose tags', () => {
  const g = fixture(),
    a = add(g, 'ssl_endorsement', 'deck')
  exercise(g.access(a))
  assert.equal(a.counters.credit, 9)
  const before = g.corp.credits
  g.active = 'corp'
  exercise(g.emit('turnStart'))
  assert.equal(a.counters.credit, 6)
  assert.equal(g.corp.credits, before + 3)
  const armed = scored(g, 'armed_intimidation')
  exercise(registry[armed.id].score!(g, armed), d => (d.side === 'runner' ? 1 : 0))
  assert.equal(g.runner.tags, 2)
})

test('NRDB 312 · Remote Enforcement can leave Archer unrezzed. Timely Public Release inserts inside existing ice', () => {
  const g = fixture(),
    p = scored(g, 'remote_enforcement'),
    archer = add(g, 'archer', 'deck')
  install(g, 'pad_campaign')
  exercise(registry[p.id].score!(g, p), d => {
    if (d.options.some(o => o.label === 'No')) return pick(d, 'No')
    if (archer.zone === 'deck' && d.options.some(o => o.card === archer.uid)) return pick(d, archer)
    return d.options.some(o => o.mode === 'decline') ? d.options.findIndex(o => o.mode === 'decline') : 0
  })
  assert.ok(archer.server?.startsWith('remote'))
  assert.ok(!archer.rezzed)
  const release = scored(g, 'timely_public_release', 1),
    ice = add(g, 'ice_wall', 'discard')
  add(g, 'palisade')
  const corp = g.corp.credits
  use(g, release, d => {
    if (d.options.some(o => o.card === ice.uid)) return pick(d, ice)
    const index = d.options.findIndex(o => o.label.includes('Remote 1 · position 1'))
    return index >= 0
      ? index
      : Math.max(
          0,
          d.options.findIndex(o => o.mode === 'decline'),
        )
  })
  assert.equal(g.corp.credits, corp)
  assert.equal(g.servers.find(s => s.id === ice.server)!.ice[0], ice)
})

test('Better Citizen tags once across two installs. Jumon advances remote roots regardless of advanceability', () => {
  const g = fixture()
  scored(g, 'better_citizen_program')
  for (const id of ['corroder', 'mimic']) exercise(g.install(add(g, id), undefined, Infinity))
  assert.equal(g.runner.tags, 1)
  const jumon = scored(g, 'jumon'),
    p = install(g, 'pad_campaign')
  install(g, 'pad_campaign', 'new')
  exercise(registry[jumon.id].on!.turnEnd(g, jumon), d => pick(d, p))
  assert.equal(p.counters.advancement, 2)
  const broad = scored(g, 'broad_daylight')
  g.corp.badPub = 1
  exercise(registry[broad.id].score!(g, broad))
  assert.equal(broad.counters.agenda, 2)
})

test('Successful Field Test resumes the free install sequence after choosing a destination', () => {
  const g = fixture()
  const project = agenda(g, 'successful_field_test')
  const ice = add(g, 'enigma')
  step(g, 'keep')
  step(g, 'keep')
  for (let i = 0; i < 8 && !g.project('corp').actions.some(a => a.kind === 'score'); i++) step(g, 'continue')
  step(g, 'score', project)
  for (let i = 0; i < 10 && ice.zone !== 'installed'; i++) {
    const view = g.project(g.actingSeat)
    const take = view.actions.find(o => o.card === ice.uid) ?? view.actions[0]
    g.apply(view.side, take.key)
  }
  assert.equal(ice.zone, 'installed')
  assert.ok(!ice.rezzed)
})

test('NRDB 314 · Viral Weaponization trashes I’ve Had Worse while it is still the Corp turn', () => {
  const g = fixture()
  g.active = 'corp'
  live(g, 'genetics_pavilion')
  for (const t of [...g.runner.hand]) g.move(t, 'discard')
  const worse = add(g, 'ive_had_worse')
  exercise(g.score(agenda(g, 'viral_weaponization')))
  add(g, 'sure_gamble')
  assert.equal(g.runner.hand.length, 2)
  exercise(g.emit('turnEnd'))
  assert.equal(worse.zone, 'discard')
  assert.equal(g.runner.hand.length, 3)
})

test('NRDB 341 · Bifrost Array repeats Hyperloop Extension without scoring it again', () => {
  const g = fixture()
  const loop = scored(g, 'hyperloop_extension')
  const balance = g.corp.credits
  exercise(g.score(agenda(g, 'bifrost_array')), d => pick(d, loop))
  assert.equal(g.corp.credits, balance + 3)
  assert.equal(g.corp.scored.length, 2)
})
