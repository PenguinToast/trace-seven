import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { captionCause } from '../../engine/recordedLinks.ts'
import { registry } from '../../registry.ts'
import type { Side } from '../../types.ts'
import { activate, add, agenda, exercise, fixture, identity, install, run, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('An exhausted draw reports the needed and remaining counts without exposing R&D', () => {
  const g = fixture()
  g.corp.deck.length = 2
  exercise(g.draw('corp', 1))
  assert.equal(g.project('runner').failedDraw, undefined)
  assert.throws(() => exercise(g.draw('corp', 2)))
  const v = g.project('runner')
  assert.equal(v.reason, 'R&D exhausted')
  assert.equal(v.failedDraw, 2)
  assert.equal(v.corp.deck, 1)
  assert.equal(v.corp.deckOrder, undefined)
})

test('Lethal score reactions name the card doing damage and snapshot the grip and tags', () => {
  for (const tagged of [true, false]) {
    const g = fixture()
    const agenda = install(g, 'orbital_superiority', 'new')
    agenda.counters.advancement = g.advancement(agenda)
    g.runner.hand.length = tagged ? 2 : 0
    g.runner.tags = tagged ? 2 : 0
    if (!tagged) activate(g, install(g, 'djupstad_grid', agenda.server))
    // If both trigger, resolve Orbital first. It gives a tag, then the
    // upgrade in the same server does the lethal core damage.
    assert.throws(() => exercise(g.score(agenda)))
    const v = g.project('runner')
    assert.equal(v.reason, 'Flatline')
    assert.deepEqual(
      v.flatline,
      tagged
        ? { kind: 'damage', source: 'orbital_superiority', type: 'meat', amount: 4, grip: 2, tags: 2 }
        : { kind: 'damage', source: 'djupstad_grid', type: 'core', amount: 1, grip: 0, tags: 1 },
    )
    assert.deepEqual(g.project('corp').flatline, v.flatline)
  }
})

test('An accessed trap reports damage after prevention and stays the source across the interrupt', () => {
  const g = fixture()
  const trap = install(g, 'urtica_cipher', 'new')
  trap.counters.advancement = 2
  activate(g, install(g, 'prana_condenser', 'new'))
  g.runner.hand.length = 2
  assert.throws(() => exercise(g.access(trap)))
  const v = g.project('runner')
  assert.deepEqual(v.flatline, {
    kind: 'damage', source: 'urtica_cipher', type: 'net', amount: 3, grip: 2, tags: 0,
  })
  const hit = v.events!.findLast(e => e.kind === 'damage')!
  assert.deepEqual(hit.formula, { base: 2, bonus: 2, reason: 'advancement' })
  assert.equal(hit.amount, 3)
  assert.ok(v.log.some((line) => line.includes('3 net damage') && line.includes(trap.card.title)))
})

test('A private damage source stays private in the final view and shared log', () => {
  const g = fixture(true)
  const hidden = add(g, 'neurospike')
  assert.throws(() => exercise(g.damage(6, 'net', hidden)))
  const f = g.frame()
  assert.equal(f.corp.flatline?.kind === 'damage' && f.corp.flatline.source, hidden.id)
  assert.deepEqual(f.omni?.flatline, f.corp.flatline)
  assert.ok(f.runner.flatline && !('source' in f.runner.flatline))
  assert.ok(f.runner.log.every((line) => !line.includes(hidden.card.title)))
  for (const v of [f.corp, f.runner, f.omni!, f.spectator!]) {
    const hit = v.events!.findLast(e => e.kind === 'damage')!
    assert.deepEqual(v.logMessages!.at(-1)!.cause, { kind: 'entry', at: hit.at })
    assert.deepEqual(captionCause(v, hit.at), v === f.corp || v === f.omni
      ? { kind: 'card', id: hidden.id } : { kind: 'hidden' })
  }
})

test('After reloading a prevention decision the remaining damage belongs to the exact operation played', () => {
  const g = fixture(true)
  const office = agenda(g, 'offworld_office')
  activate(g, install(g, 'prana_condenser', 'new'))
  const op = add(g, 'neurospike')
  start(g)
  step(g, 'score', office)
  step(g, 'play', op)
  const resumed = reopen(g)
  resumed.apply('corp', resumed.project('corp').actions.find(a => a.answer)!.key)
  for (const viewer of ['corp', 'runner', 'spectator', 'omni'] as const) {
    const v = resumed.project(viewer)
    const play = v.events!.find(e => e.kind === 'play' && e.uid === op.uid)!
    const prevention = v.events!.findLast(e => e.kind === 'prevent')!
    const counter = v.boardReceipts!.findLast(e => e.kind === 'counter' && e.uid === prevention.uid)!
    assert(counter.action?.kind === 'ability' && counter.action.id === 'prana_condenser' && counter.action.uid === prevention.uid)
    assert.deepEqual(prevention.action, counter.action)
    const hit = v.events!.findLast(e => e.kind === 'damage')!
    assert.equal(hit.amount, 1)
    assert.equal(hit.sourceUid, undefined)
    assert(play.action?.kind === 'play' && play.action.id === op.id && play.action.uid === op.uid)
    assert.deepEqual(hit.action, play.action)
  }
})

test('AirbladeX spends its last counter, trashes itself and prevents Tithe’s damage in one activation', () => {
  const g = fixture(true)
  const shield = install(g, 'airbladex_jsrf_ed')
  shield.counters.power = 1
  activate(g, install(g, 'tithe', 'rd'))
  g.active = 'runner'
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(g, 'continue')
  const resumed = reopen(g)
  resumed.apply('runner', resumed.project('runner').actions.find(a => a.mode === 1)!.key)
  for (const viewer of ['corp', 'runner', 'spectator', 'omni'] as const) {
    const v = resumed.project(viewer)
    const spent = v.boardReceipts!.find(e => e.kind === 'counter' && e.uid === shield.uid && e.amount === -1)!
    const trash = v.events!.find(e => e.kind === 'trash' && e.uid === shield.uid)!
    const prevention = v.events!.find(e => e.kind === 'prevent' && e.uid === shield.uid)!
    assert(spent.at < trash.at && trash.at < prevention.at)
    assert(spent.action?.kind === 'ability' && spent.action.id === shield.id && spent.action.uid === shield.uid)
    assert.deepEqual(trash.action, spent.action)
    assert.deepEqual(prevention.action, spent.action)
    assert(!v.events!.some(e => e.kind === 'damage'))
  }
})

test('Damage from a trash cost retains the public activation but never an expended HQ handle', () => {
  for (const expend of [false, true]) {
    const g = fixture(true)
    const p = expend ? add(g, 'angelique_garza_correa') : install(g, 'prana_condenser', 'new')
    if (!expend) {
      activate(g, p)
      p.counters.power = 2
    }
    const uid = p.uid
    const other = add(g, p.id)
    const message = agenda(g, 'send_a_message')
    start(g)
    step(g, 'score', message)
    step(g, expend ? 'expend' : 'ability', p)
    assert.equal(p.zone, 'discard')
    for (const viewer of ['corp', 'runner', 'spectator', 'omni'] as const) {
      const v = g.project(viewer)
      const hit = v.events!.findLast(e => e.kind === 'damage')!
      assert.equal(hit.source, p.id)
      assert.equal(hit.sourceUid, undefined)
      if (expend) {
        assert.deepEqual(captionCause(v, hit.at), { kind: 'card', id: p.id })
        assert.equal(hit.action, undefined)
      } else {
        const trash = v.events!.find(e => e.kind === 'trash' && e.uid === uid)!
        assert(hit.action?.kind === 'ability' && hit.action.id === p.id && hit.action.uid === uid)
        assert.deepEqual(hit.action, trash.action)
      }
      if (viewer === 'runner' || viewer === 'spectator') {
        const data = JSON.stringify(v)
        assert(!data.includes(other.uid))
        if (expend) assert(!data.includes(uid))
      }
    }
  }
})

test('private R&D prompt restores exactly, hidden hand and seed excluded; stale and wrong-seat moves fail', () => {
  const g = fixture(),
    history: [Side, string][] = []
  function act(kind: string, where?: string) {
    const v = g.project(g.project('corp').decision)
    const a = v.actions.find((t) => t.kind === kind && (!where || t.server === where))!
    assert.ok(a)
    history.push([v.side, a.key])
    g.apply(v.side, a.key)
  }
  const a = g.project('corp').actions[0]
  assert.throws(() => g.apply('runner', a.key))
  act('keep')
  act('keep')
  assert.throws(() => g.apply('corp', a.key))
  act('credit')
  assert.ok(g.frame().reversible)
  act('draw')
  assert.equal(g.frame().reversible, false)
  act('credit')
  act('end-turn')
  while (g.project('corp').decision === 'corp') act('select')
  act('run', 'rd')
  const before = g.frame()
  act('continue')
  const v = g.frame()
  const added = (side: Side) => v[side].events!.filter(e => e.at > before[side].logCount!)
  // The private access adds one entry only to the Runner's history.
  assert.equal(added('runner').length, added('corp').length + 1)
  assert.equal(v.runner.logCount! - before.runner.logCount!, v.corp.logCount! - before.corp.logCount! + 1)
  assert.equal(v.runner.phase, 'access')
  assert.ok(v.runner.focus?.id)
  assert.equal(v.corp.focus, undefined)
  assert.ok(v.runner.corp.hand.every((q) => !q.id))
  assert.equal(v.runner.corp.deckOrder, undefined)
  assert.equal(v.omni?.corp.deckOrder?.[0], v.runner.focus!.id)
  assert.ok(!v.corp.log.some((s) => s.startsWith('Access ')))
  const restore = fixture()
  for (const [side, key] of history) restore.apply(side, key)
  assert.deepEqual(restore.frame(), v)
  const key = v.runner.actions[0].key
  g.apply('runner', key)
  restore.apply('runner', key)
  assert.deepEqual(restore.frame(), g.frame())
})

// NRDB numbers below index the local netrunnerdb-rulings.json data array, one-based source_row IDs.
test('NRDB 452 454 455 456 457 458 · Carnivore pays before Loup draws, trashes agendas/operations/ice, obeys Ansel', () => {
  for (const id of ['palisade', 'offworld_office', 'hedge_fund']) {
    const g = fixture()
    identity(g, 'rene_loup_arcemont_party_animal')
    install(g, 'carnivore')
    const p = add(g, id, 'deck')
    const r = run(g),
      start = g.runner.hand.length
    r.flags.noTrash = r.flags.noSteal = 1
    exercise(g.access(p), (d) => {
      assert.ok(d.options.some(o => o.label.includes('grip only')))
      return d.options.findIndex(o => o.access === 'leave')
    })
    r.flags.noTrash = r.flags.noSteal = 0
    let selections = 0
    exercise(g.access(p), (d) => {
      if (d.phase === 'access') return d.options.findIndex((t) => t.label.startsWith('Carnivore'))
      assert.equal(g.runner.hand.length, start)
      assert.equal(d.options.length, start - selections++)
      return 0
    })
    assert.equal(selections, 2)
    assert.equal(g.runner.hand.length, start - 1)
    assert.equal(g.runner.points, 0)
    assert.equal(p.zone, 'discard')
  }
})
test('NRDB 496 550 551 552 · Whitespace checks the pool and never drains run-only credits', () => {
  const g = fixture(),
    p = install(g, 'whitespace', 'rd'),
    r = run(g)
  r.credits = 5
  g.runner.credits = 9
  for (const s of g.subs(p)) exercise(s.effect(g, p))
  assert.equal(g.runner.credits, 6)
  assert.equal(r.credits, 5)
  assert.ok(r.ended)
})
test('NRDB 484 492 · Optimizers stack on the first program; Unity boosts itself by the breaker count', () => {
  const g = fixture()
  install(g, 'dzmz_optimizer')
  install(g, 'dzmz_optimizer')
  const u = add(g, 'unity'),
    b = add(g, 'cleaver')
  g.runner.credits = 20
  exercise(g.install(u))
  exercise(g.install(b))
  assert.equal(g.runner.credits, 22 - u.card.cost! - b.card.cost!)
  const ice = install(g, 'funhouse', 'rd')
  activate(g, ice)
  const r = run(g)
  let pumped = false
  exercise(g.encounterIce(ice), (d) => {
    if (d.prompt === 'Enter Funhouse?') return 1
    if (d.phase === 'encounter-ice' && d.side === 'runner') {
      if (!pumped) {
        pumped = true
        return d.options.findIndex((t) => t.id === u.id && t.label.includes('strength'))
      }
      assert.equal(g.strength(u), u.card.strength! + 2)
      assert.equal(g.strength(b), b.card.strength!)
    }
    return Math.max(
      0,
      d.options.findIndex((t) => t.kind === 'continue'),
    )
  })
  assert.ok(pumped)
  assert.ok(!r.ended)
})
test('NRDB 459 460 472 473 477 · viruses remain hosted through derez; only Tranquilizer install and turn effects derez', () => {
  const g = fixture(),
    ice = install(g, 'palisade', 'hq')
  activate(g, ice)
  const bot = install(g, 'botulus'),
    tr = install(g, 'tranquilizer')
  tr.counters.virus = 3
  assert.equal(ice.rezzed, true)
  assert.equal(bot.card.strength, null)
  g.active = 'runner'
  exercise(g.emit('turnStart'))
  assert.equal(ice.rezzed, false)
  assert.equal(bot.host, ice)
  assert.equal(tr.host, ice)
  activate(g, ice)
  assert.ok(ice.rezzed)
  exercise(g.trash(ice))
  assert.equal(bot.zone, 'discard')
  assert.equal(tr.zone, 'discard')
})
test('NRDB 490 491 · Conduit counts counters at breach, changing counters mid-access cannot shorten it', () => {
  const g = fixture(),
    p = install(g, 'conduit'),
    r = run(g)
  r.source = p
  r.successful = true
  p.counters.virus = 2
  for (let n = 0; n < 4; n++) add(g, 'hedge_fund', 'deck')
  exercise(g.breach('rd'), () => {
    p.counters.virus = 0
    return 0
  })
  assert.equal(r.accessed, 3)
  p.counters.virus = 2
  exercise(g.trash(p))
  exercise(g.breach('rd'))
  assert.equal(r.accessed, 4)
})
test('NRDB 506 507 508 541 · Seamless Launch targets either side and bypasses Built to Last', () => {
  for (const id of ['cleaver', 'nico_campaign']) {
    const g = fixture()
    identity(g, 'weyland_consortium_built_to_last')
    const t = install(g, id, id === 'nico_campaign' ? 'new' : undefined)
    g.serial++
    const op = add(g, 'seamless_launch'),
      before = g.corp.credits
    exercise(g.play(op), (d) => d.options.findIndex((o) => o.id === id))
    assert.equal(t.counters.advancement, 2)
    assert.equal(g.corp.credits, before - op.card.cost!)
  }
})
test('NRDB 504 505 · Brân can trash itself while installing ice inward, encounter stops before further subs', () => {
  const g = fixture(),
    b = install(g, 'bran_1_0', 'rd')
  activate(g, b)
  const p = add(g, 'diviner')
  g.active = 'runner'
  exercise(g.makeRun('rd'), (d) => {
    if (d.phase === 'choice')
      return d.options.findIndex((o) => o.card === (d.prompt?.startsWith('Install ice') ? p.uid : b.uid))
    if (d.phase === 'movement') {
      if (g.run?.ice === b) {
        assert.equal(g.run.position, 2)
        return 0 // still at Brân's now empty position until 6.9.4d
      }
      assert.equal(g.run?.ice, p)
      assert.equal(g.run?.position, 1)
      return 1
    }
    return d.options.findIndex((o) => o.kind === 'continue')
  })
  assert.equal(p.zone, 'installed')
  assert.equal(p.rezzed, false)
  assert.equal(b.zone, 'discard')
})
test('NRDB 501 · trashing Nico Campaign through access draws no card', () => {
  const g = fixture(),
    p = install(g, 'nico_campaign', 'new')
  activate(g, p)
  const n = g.corp.hand.length
  exercise(g.access(p), (d) => d.options.findIndex((o) => o.label.startsWith('Trash')))
  assert.equal(g.corp.hand.length, n)
  assert.equal(p.zone, 'discard')
})
test('NRDB 482 483 · Creative Commission and VRcation are legal as the last click', () => {
  for (const id of ['creative_commission', 'vrcation']) {
    const g = fixture(),
      p = add(g, id)
    g.runner.clicks = 0 // basic play action already paid
    assert.ok(g.canPlay(p))
    exercise(g.play(p))
    assert.equal(g.runner.clicks, 0)
  }
})
test('NRDB 657 · Captain Padma charges a card with two power counters', () => {
  const g = fixture()
  identity(g, 'captain_padma_isbister_intrepid_explorer')
  const p = install(g, 't400_memory_diamond')
  p.counters.power = 2
  run(g)
  g.flags['ran:rd'] = 1
  exercise(g.emit('runStart'))
  assert.equal(p.counters.power, 3)
})
test('NRDB 913 914 · Balanced Coverage allows wrong-side types, credits require public reveal', () => {
  const g = fixture(),
    p = install(g, 'balanced_coverage', 'new')
  activate(g, p)
  add(g, 'hedge_fund', 'deck')
  const before = g.corp.credits
  for (const reveal of [false, true])
    exercise(g.emit('turnStart'), (d) => {
      if (d.options.length === 2) return reveal ? 0 : 1
      assert.ok(d.options.some((o) => o.label === 'resource'))
      return d.options.findIndex((o) => o.label === 'operation')
    })
  assert.equal(g.corp.credits, before + 2)
})
test('nested encounters preserve the suspended encounter and its temporary strength', () => {
  const g = fixture(),
    p = install(g, 'tithe', 'hq'),
    outer = install(g, 'palisade', 'rd')
  activate(g, p)
  activate(g, outer)
  g.active = 'runner'
  const r = run(g)
  r.ice = outer
  r.boosts[outer.uid] = -2
  r.subs = g.subs(outer).map((t) => ({ ...t, broken: true, fired: false }))
  const before = g.runner.hand.length
  exercise(g.encounterIce(p), (d) => d.options.findIndex((o) => o.kind === 'continue'))
  assert.equal(r.ice, outer)
  assert.equal(r.boosts[outer.uid], -2)
  assert.equal(g.runner.hand.length, before - 1)
  assert.equal(r.subs[0].broken, true)
})
test('remote limit applies to paid installs and changes when Earth Station flips', () => {
  const g = fixture()
  const id = identity(g, 'earth_station_sea_headquarters')
  install(g, 'offworld_office', 'new')
  assert.equal(g.installServers(add(g, 'urtica_cipher')).length, 1)
  assert.equal(g.runFee('hq'), 1)
  id.marks.face = 1
  assert.equal(g.runFee('hq'), 0)
  assert.equal(g.runFee('remote1'), 6)
  assert.equal(g.project('runner').corp.identity.face, 1)
})
test('access costs from the grip must be affordable together', () => {
  const g = fixture(),
    p = install(g, 'daniela_jorge_inacio', 'hq')
  activate(g, p)
  install(g, 'carnivore')
  while (g.runner.hand.length > 3) g.move(g.runner.hand[0], 'discard')
  exercise(g.access(p), (d) => {
    assert.ok(!d.options.some((o) => o.label.startsWith('Carnivore')))
    return 0
  })
  const outside = install(g, 'ansel_1_0', 'hq')
  exercise(g.subs(outside)[2].effect(g, outside))
  assert.equal(g.run, undefined)
})
test('manual payments select exact amounts without spending until all choices are made', () => {
  const g = fixture(),
    p = install(g, 'penumbral_toolkit')
  g.apply('runner', 'funding')
  const r = run(g)
  r.credits = 5
  const held = p.counters.credit,
    initial = g.runner.credits
  let prompts = 0
  exercise(g.fund('runner', 5), (d) => {
    assert.equal(g.runner.credits, initial)
    assert.equal(p.counters.credit, held)
    assert.equal(r.credits, 5)
    prompts++
    return d.options.findIndex((o) => o.mode === prompts)
  })
  assert.equal(prompts, 2)
  assert.equal(p.counters.credit, held - 2)
  assert.equal(r.credits, 4)
  assert.equal(g.runner.credits, initial - 2)
  assert.throws(() => exercise(g.fund('runner', 100)), /Unpayable/)
  assert.equal(g.runner.credits, initial - 2)
})
test('NRDB 498 · repeated Smartware actions build up credits', () => {
  const g = fixture(),
    t = install(g, 'smartware_distributor')
  g.runner.clicks = 2
  for (let i = 0; i < 2; ++i) exercise(registry[t.id].abilities!(g, t, 'runner', 'action')[0].exec!())
  assert.equal(t.counters.credit, 6)
})
test('NRDB 516 517 518 544 546 · unrezzed traps and Pharos advance, Urtica resolves a single damage batch', () => {
  const g = fixture(),
    u = install(g, 'urtica_cipher', 'new'),
    h = install(g, 'clearinghouse', 'new'),
    p = install(g, 'pharos', 'rd')
  g.apply('corp', g.project('corp').actions[0].key)
  g.apply('runner', g.project('runner').actions[0].key)
  const v = g.project('corp')
  if (v.phase === 'start-window') g.apply('corp', v.actions.find((o) => o.kind === 'continue')!.key)
  const advanceable = g.project('corp').actions.filter((o) => o.kind === 'advance')
  for (const q of [u, h, p]) assert.ok(advanceable.some((o) => o.card === q.uid))
  exercise(g.access(u))
  assert.equal(g.flags.damageBatch, 1)
  assert.equal(g.runner.hand.length, 3)
  u.counters.advancement = 1
  exercise(g.access(u))
  assert.equal(g.flags.damageBatch, 2)
  assert.equal(g.runner.hand.length, 0)
})
test('NRDB 519 521 · Diviner compares the cost of the card lost, not HQ', () => {
  const g = fixture(),
    ice = install(g, 'diviner', 'hq'),
    r = run(g)
  while (g.runner.hand.length) g.move(g.runner.hand[0], 'discard')
  const free = Object.values(cards).find(
    (c) => c.side === 'runner' && c.cost === 0 && c.set === 'system_gateway',
  )!
  add(g, free.id)
  const q = g.corp.hand.length
  exercise(g.subs(ice)[0].effect(g, ice))
  assert.equal(r.ended, false)
  assert.equal(g.corp.hand.length, q)
  add(g, 'sure_gamble')
  exercise(g.subs(ice)[0].effect(g, ice))
  assert.equal(r.ended, true)
})
test('NRDB 530 531 · Spin Doctor can shuffle an empty Archives, changing every R&D handle', () => {
  const g = fixture(),
    p = install(g, 'spin_doctor', 'new')
  activate(g, p)
  const prior = new Set(g.corp.deck.map((t) => t.uid))
  exercise(registry[p.id].abilities!(g, p, 'corp', 'action')[0].exec!())
  assert.equal(p.zone, 'other')
  assert.ok(g.corp.deck.every((t) => !prior.has(t.uid)))
})
test('NRDB 538 539 · only an active AMAZE trashed during access persists', () => {
  for (const mode of ['unrezzed', 'other', 'access']) {
    const g = fixture(),
      p = install(g, 'amaze_amusements', 'rd')
    g.active = 'runner'
    if (mode !== 'unrezzed') activate(g, p)
    const r = run(g)
    r.stolen = 1
    if (mode === 'other') exercise(g.trash(p, true))
    else exercise(g.access(p), (d) => d.options.findIndex((o) => o.label.startsWith('Trash')))
    exercise(g.emit('runEnd'))
    assert.equal(g.runner.tags, mode === 'access' ? 2 : 0)
  }
})
test('NRDB 536 · Ping gives a tag if rezzed during a run even away from approach', () => {
  const g = fixture(),
    p = install(g, 'ping', 'rd')
  run(g).phase = 'movement'
  activate(g, p)
  assert.equal(g.runner.tags, 1)
})
test('NRDB 545 · Corp decides which side of Ballista fires', () => {
  const g = fixture(),
    p = install(g, 'ballista', 'rd')
  const tool = install(g, 'cleaver'),
    r = run(g)
  exercise(g.subs(p)[0].effect(g, p), (d) => {
    assert.equal(d.side, 'corp')
    return d.options.length === 2 ? 1 : 0
  })
  assert.equal(tool.zone, 'discard')
  assert.equal(r.ended, false)
})
test('NRDB 524 · resolving operations are unavailable when choosing from HQ', () => {
  const g = fixture(),
    p = add(g, 'hansei_review')
  exercise(g.play(p), (d) => {
    assert.ok(!d.options.some((a) => a.id === p.id))
    return 0
  })
  assert.equal(p.zone, 'discard')
})
test('NRDB 453 · Wildcat Strike offers draw even when the stack is empty', () => {
  const g = fixture(),
    p = add(g, 'wildcat_strike')
  g.runner.deck.length = 0
  let chosen = false
  exercise(g.play(p), (d) => {
    assert.equal(d.side, 'corp')
    chosen = true
    return 1
  })
  assert.ok(chosen)
  assert.equal(p.zone, 'discard')
})
test('NRDB 510 526 527 · root upgrade rez follows the jack-out choice, Anoetic Void cannot pay with itself', () => {
  for (const id of ['manegarm_skunkworks', 'anoetic_void']) {
    const g = fixture(),
      p = install(g, id, 'hq')
    g.active = 'runner'
    g.corp.credits = 30
    let approached = false,
      paid = 0
    exercise(g.makeRun('hq'), (d) => {
      if (d.phase === 'movement') {
        approached = true
        return 0
      }
      if (d.phase === 'approach-server') {
        assert.ok(approached)
        return d.options.findIndex((o) => o.kind === 'rez')
      }
      if (d.focus === p && d.options[0].pickPurpose === 'trash') {
        assert.ok(!d.options.some((o) => o.card === p.uid))
        paid++
      }
      return 0
    })
    assert.ok(approached && p.rezzed)
    assert.equal(paid, id === 'anoetic_void' ? 2 : 0)
  }
})
test('standing stops offer both seats private priority independent of secret affordability', () => {
  const g = fixture()
  for (const seat of ['runner', 'corp'] as Side[]) g.apply(seat, 'windows')
  const pass = (s: Side, kind: string) => {
    const v = g.project(s)
    assert.equal(v.decision, s)
    g.apply(s, v.actions.find((o) => o.kind === kind)!.key)
  }
  pass('corp', 'keep')
  pass('runner', 'keep')
  pass('corp', 'continue')
  pass('runner', 'continue')
  assert.equal(g.project('runner').phase, 'response')
  pass('corp', 'continue')
  pass('runner', 'continue')
  pass('corp', 'credit')
  assert.equal(g.project('runner').phase, 'response')
})

test('CR 9.6.10 · Warm Reception can remove Otto Campaign before its pending distribution', () => {
  for (const replace of [true, false]) {
    const g = fixture(),
      otto = install(g, 'otto_campaign', 'new'),
      warm = install(g, 'warm_reception', 'new')
    activate(g, otto)
    activate(g, warm)
    const t = add(g, 'nico_campaign')
    const pool = g.corp.credits,
      clicks = g.corp.clicks
    exercise(g.emit('turnStart'), (d) => {
      if (d.prompt?.includes('which ability')) return d.options.findIndex((o) => o.label === warm.card.title)
      if (d.prompt?.includes('Choose a card'))
        return d.options.findIndex((o) => (replace ? o.card === t.uid : o.label === 'Decline'))
      if (d.prompt?.includes('Where should')) return d.options.findIndex((o) => o.label === 'Server 1')
      return d.options.findIndex((o) => o.card === otto.uid)
    })
    assert.equal(otto.zone, replace ? 'discard' : 'installed')
    assert.equal(otto.rezzed, false)
    assert.equal(g.corp.credits, pool)
    assert.equal(g.corp.clicks, clicks)
  }
})

test('CR 8.5.6c · Full stops allow trashing a program with free memory before paying the install cost', () => {
  const g = fixture(),
    u = install(g, 'unity'),
    t = add(g, 'cleaver'),
    pool = g.runner.credits
  g.apply('runner', 'windows')
  exercise(g.install(t), (d) => {
    assert.equal(g.runner.credits, pool)
    return d.options.findIndex((o) => o.card === u.uid)
  })
  assert.equal(g.runner.credits, pool - t.card.cost!)
  assert.equal(u.zone, 'discard')
  assert.equal(t.zone, 'installed')
})

test('Storgotic Resonator counts Corp damage on the Runner turn, excluding Runner self-damage', () => {
  const g = fixture(),
    p = install(g, 'storgotic_resonator', 'new'),
    ice = install(g, 'tithe', 'rd')
  identity(g, 'rene_loup_arcemont_party_animal')
  activate(g, p)
  activate(g, ice)
  g.active = 'runner'
  for (const q of g.runner.hand.slice()) g.move(q, 'deck')
  add(g, 'cleaver')
  add(g, 'cleaver')
  install(g, 'ghosttongue')
  assert.equal(g.runner.hand.length, 1)
  assert.equal(p.counters.power ?? 0, 0)
  run(g)
  exercise(g.encounterIce(ice))
  assert.equal(g.runner.hand.length, 0)
  assert.equal(p.counters.power, 1)
})

test('NRDB 611 850 · Buffer Drive can resolve before or after both grip-loss payouts', () => {
  for (const event of ['strike_fund', 'steelskin_scarring'])
    for (const recoverFirst of [true, false]) {
      const g = fixture(),
        buffer = install(g, 'buffer_drive')
      for (const p of g.runner.hand.slice()) g.move(p, 'deck')
      const t = add(g, event),
        other = add(g, 'sure_gamble'),
        pool = g.runner.credits
      let payouts = 0,
        recoveries = 0
      exercise(g.damage(2), (d) => {
        if (d.prompt?.includes('which ability')) {
          assert.equal(g.runner.hand.length, 0)
          assert.equal(t.zone, 'discard')
          assert.equal(other.zone, 'discard')
          return d.options.findIndex((o) => o.label === (recoverFirst ? buffer : t).card.title)
        }
        if (d.focus === t) {
          payouts++
          return 0
        }
        recoveries++
        assert.ok(d.options.some((o) => o.card === other.uid))
        return d.options.findIndex((o) => o.card === t.uid)
      })
      assert.equal(recoveries, 1)
      assert.equal(payouts, recoverFirst ? 0 : 1)
      assert.equal(g.runner.deck.at(-1), t)
      assert.equal(g.runner.credits, pool + (event === 'strike_fund' ? 2 * payouts : 0))
      assert.equal(g.runner.hand.length, event === 'steelskin_scarring' ? 2 * payouts : 0)
    }
})

test('NRDB 853 854 · The Price trashes four cards before Steelskin draws the fifth and sixth', () => {
  const g = fixture(),
    price = add(g, 'the_price')
  const top = ['steelskin_scarring', 'sure_gamble', 'overclock', 'cleaver', 'unity', 'leech']
    .reverse()
    .map((id) => add(g, id, 'deck'))
    .reverse()
  exercise(g.play(price), (d) => {
    if (d.focus === top[0]) {
      assert.ok(top.slice(0, 4).every((t) => g.runner.discard.includes(t)))
      return 0
    }
    assert.ok(top.slice(4).every((t) => g.runner.hand.includes(t)))
    return d.options.findIndex((o) => o.card === top[3].uid)
  })
  assert.ok(g.rig.includes(top[3]))
  assert.ok(top.slice(4).every((t) => g.runner.hand.includes(t)))
})

test('CR 9.12.2 · Moshing costs trash simultaneously, and Aniccam triggers once before event resolution', () => {
  const g = fixture()
  install(g, 'aniccam')
  for (const p of g.runner.hand.slice()) g.move(p, 'deck')
  const moshing = add(g, 'moshing'),
    pool = g.runner.credits
  add(g, 'strike_fund')
  add(g, 'strike_fund')
  assert.equal(g.canPlay(moshing), false)
  add(g, 'sure_gamble')
  let observed = false
  exercise(g.play(moshing), (d) => {
    if (!observed && d.prompt?.includes('which ability')) {
      observed = true
      assert.equal(g.runner.hand.length, 0)
      assert.equal(g.flags['played:event'], undefined)
      assert.equal(d.options.length, 3)
    }
    return 0
  })
  assert.ok(observed)
  assert.equal(g.runner.hand.length, 4)
  assert.equal(g.runner.credits, pool + 7)
})

test('Game Over saves individual cards and excludes icebreakers before a single trash instruction', () => {
  const g = fixture(),
    event = add(g, 'game_over')
  const [safe, saved, a, b] = ['cleaver', 'nga', 'leech', 'fermenter'].map((id) => install(g, id))
  g.flags.lastSteal = 1
  exercise(g.play(event), (d) => {
    if (d.side === 'corp') return d.options.findIndex((o) => o.mode === 'program')
    assert.ok(!d.options.some((o) => o.card === safe.uid))
    assert.equal(g.rig.length, 4)
    return d.options.findIndex((o) => o.card === saved.uid)
  })
  assert.equal(g.runner.credits, 2)
  assert.deepEqual(g.rig, [safe, saved])
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.equal(a.marks.trashBatch, b.marks.trashBatch)
  assert.equal(g.corp.badPub, 1)
})

test('NRDB 813 814 · Yakov sees each simultaneous loss but no later loss or uniqueness trash', () => {
  const g = fixture(),
    first = install(g, 'yakov_erikovich_avdakov', 'rd')
  activate(g, first)
  const yakov = install(g, first.id, 'rd'),
    ice = install(g, 'palisade', 'rd'),
    later = install(g, 'tithe', 'rd')
  const pool = g.corp.credits
  activate(g, yakov)
  assert.equal(g.corp.credits, pool)
  assert.equal(first.zone, 'discard')
  exercise(g.trashMany([yakov, ice], 'runner'))
  assert.equal(g.corp.credits, pool + 4)
  exercise(g.trashMany([later], 'runner'))
  assert.equal(g.corp.credits, pool + 4)
})

test('NRDB 416 609 848 1318 · Aniccam sees played or formerly hosted events as game trashes', () => {
  for (const event of ['steelskin_scarring', 'strike_fund']) {
    const g = fixture()
    install(g, 'aniccam')
    const size = g.runner.hand.length,
      pool = g.runner.credits
    exercise(g.play(add(g, event)), () => assert.fail('no grip-loss payout after playing an event'))
    assert.equal(g.runner.hand.length, size + 1 + (event === 'steelskin_scarring' ? 3 : 0))
    assert.equal(g.runner.credits, pool - 1 + (event === 'strike_fund' ? 4 : 0))
  }
  const g = fixture()
  install(g, 'aniccam')
  const host = install(g, 'read_write_share'),
    event = add(g, 'strike_fund')
  g.host(host, event, false)
  const before = g.runner.hand.length
  exercise(g.trashMany([host], 'runner'))
  assert.ok(g.runner.discard.includes(event))
  assert.equal(g.runner.hand.length, before + 1)
})

test('CR 9.12.2 · Âu Cơ sees one HQ loss and one damage event even when each removes multiple cards', () => {
  const g = fixture(),
    id = identity(g, 'au_co_the_gold_standard_in_clones')
  exercise(g.trashMany(g.corp.hand.slice(0, 3), 'corp'))
  assert.equal(id.counters.power, 1)
  exercise(g.damage(2))
  assert.equal(id.counters.power, 2)
  install(g, 'ghosttongue')
  assert.equal(id.counters.power, 2)
})

test('NRDB 457 458 · Under Ansel, Carnivore can pay its full cost once without trashing the accessed card', () => {
  const g = fixture(), consoleCard = install(g, 'carnivore'), p = add(g, 'palisade', 'deck')
  const r = run(g), start = g.runner.hand.length
  r.flags.noTrash = 1
  exercise(g.access(p), d => d.phase === 'access' ? d.options.findIndex(o => o.accessSource === consoleCard.id) : 0)
  assert.equal(g.runner.hand.length, start - 2)
  assert.equal(p.zone, 'deck')
  exercise(g.access(p), d => {
    assert.ok(d.options.every(o => o.accessSource !== consoleCard.id))
    return 0
  })
})
