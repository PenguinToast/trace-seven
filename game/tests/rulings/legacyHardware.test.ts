import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, copyLimit } from '../../catalog.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { registry } from '../../registry.ts'
import {
  add,
  activate,
  live,
  install,
  scored,
  exercise,
  use,
  run,
  pass,
  pick,
  idx,
  board,
  yes,
} from './legacyBoardHelpers.ts'
test('NRDB 124 126 128 · Six-copy hardware limits are printed on the card', () => {
  const g = board()
  for (const id of ['spy_camera', 'netchip', 'ramujan_reliant_550_bmi'])
    assert.equal(copyLimit(g.runner.identity.card, cards[id]), 6)
})
test('NRDB 126 · Losing a NetChip invalidates a large program. Blanking the host restores memory usage instead', () => {
  const g = board(),
    hosts = Array.from({ length: 4 }, () => install(g, 'netchip'))
  const p = add(g, 'endless_hunger')
  exercise(g.install(p, undefined, Infinity), d => pick(d, hosts[0]))
  assert.equal(p.host, hosts[0])
  assert.equal(g.memory(), 0)
  hosts[0].marks.muted = g.serial
  assert.equal(g.memory(), 4)
  assert.equal(p.host, hosts[0])
  delete hosts[0].marks.muted
  exercise(g.trash(hosts[3]))
  assert.equal(p.zone, 'discard')
})
test('NRDB 128 · Prevented Viktor core damage cannot trigger Sentinel Defense Program', () => {
  const g = board(),
    t = live(g, 'viktor_1_0', 'rd'),
    p = install(g, 'ramujan_reliant_550_bmi')
  scored(g, 'sentinel_defense_program')
  const card = add(g, 'sure_gamble')
  run(g).ice = t
  exercise(g.fireSub(t, g.subs(t)[0]), d => pick(d, p, 'Prevent 1', 'Yes'))
  assert.equal(g.runner.core, 0)
  assert.equal(card.zone, 'hand')
  assert.equal(p.zone, 'discard')
})
test('NRDB 144 · Maya cannot follow a stolen or trashed R&D card', () => {
  const g = board()
  install(g, 'maya')
  const a = add(g, 'hostile_takeover', 'deck'),
    b = add(g, 'pad_campaign', 'deck')
  exercise(g.access(b), d => pick(d, /^Trash/))
  exercise(g.access(a))
  assert.equal(b.zone, 'discard')
  assert.ok(g.runner.scored.includes(a))
  assert.equal(g.runner.tags, 0)
})
test('NRDB 150 · EMP allows one further rez. Failed Howler rez leaves both ice installed', () => {
  const g = board(),
    earlier = install(g, 'ice_wall', 'hq'),
    t = install(g, 'howler', 'rd')
  const first = install(g, 'emp_device'),
    second = install(g, 'emp_device')
  install(g, 'tech_trader')
  const r = run(g)
  activate(g, earlier)
  use(g, first)
  activate(g, t)
  assert.ok(t.rezzed)
  const b = add(g, 'viktor_1_0')
  r.ice = t
  exercise(g.fireSub(t, g.subs(t)[0]), d => pick(d, b, 'Decline'))
  assert.equal(b.zone, 'installed')
  assert.ok(!b.rezzed)
  const n = g.runner.credits
  use(g, second)
  assert.equal(g.runner.credits, n + 1)
  exercise(g.rez(b, Infinity))
  assert.ok(!b.rezzed)
  exercise(g.emit('runEnd'), pass)
  assert.equal(t.zone, 'installed')
})
test('NRDB 175 · Sports Hopper can still pay its trash cost with an empty stack', () => {
  const g = board()
  const p = install(g, 'sports_hopper')
  install(g, 'tech_trader')
  g.runner.deck = []
  use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 31)
})
test('NRDB 225 1279 · Dinosaurus hosts at full memory and loses an icebreaker that becomes AI', () => {
  const g = board(),
    host = install(g, 'dinosaurus')
  install(g, 'magnum_opus')
  install(g, 'magnum_opus')
  assert.equal(g.memory(), 4)
  const p = add(g, 'corroder')
  exercise(g.install(p), d => pick(d, host))
  assert.equal(p.host, host)
  assert.equal(g.memory(), 4)
  const m = install(g, 'adjusted_matrix')
  assert.equal(p.zone, 'discard')
  assert.equal(m.zone, 'discard')
  const b = add(g, 'mimic')
  exercise(g.install(b), d => pick(d, host))
  exercise(g.trash(b))
  assert.deepEqual(g.hosted(host), [])
})
test('NRDB 225 226 · Dedicated Processor survives later AI and passes its pump to Baba Yaga', () => {
  const g = board(),
    b = install(g, 'corroder')
  const p = install(g, 'dedicated_processor')
  assert.equal(p.host, b)
  const baba = install(g, 'baba_yaga')
  g.rehost(baba, b)
  const r = run(g)
  r.ice = live(g, 'ice_wall', 'rd')
  const n = g.strength(baba)
  const pump = registry.baba_yaga.abilities!(g, baba, 'runner', 'encounter-ice').find(a => a.label.includes('+4'))
  assert.ok(pump)
  exercise(pump.exec!())
  assert.equal(g.strength(baba), n + 4)
  assert.equal(g.runner.credits, 28)
  g.run = undefined
  const other = board(),
    breaker = install(other, 'corroder')
  const upgrade = install(other, 'dedicated_processor')
  install(other, 'adjusted_matrix')
  assert.ok(other.subtype(breaker, 'ai'))
  assert.equal(upgrade.host, breaker)
})
test('NRDB 236 · Adding and trashing HQ ice changes Māui capacity without changing its balance', () => {
  const g = board(),
    t = install(g, 'ice_wall', 'hq'),
    m = install(g, 'maui')
  assert.equal(m.counters.credit, 1)
  run(g).server = 'hq'
  const q = install(g, 'ice_wall', 'hq')
  assert.equal(m.counters.credit, 1)
  exercise(g.trashMany([q, t]))
  assert.equal(m.counters.credit, 1)
  assert.equal(registry.maui.recurringAmount!(g, m), 0)
})
test('NRDB 263 · All three copies of Respirocytes see an empty grip', () => {
  const g = board()
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const copies = Array.from({ length: 3 }, () => install(g, 'respirocytes'))
  exercise(g.trashMany([...g.runner.hand]), pass)
  assert.equal(g.runner.hand.length, 3)
  assert.ok(copies.every(p => p.counters.power === 1))
})
test('NRDB 278 · Protecting Acacia retains the purge payout', () => {
  const g = board(),
    a = install(g, 'acacia')
  install(g, 'llds_energy_regulator')
  g.flags.purgedCounters = 5
  exercise(g.emit('purge'), d => (idx(d, a) >= 0 ? pick(d, a) : idx(d, /Pay/) >= 0 ? pick(d, /Pay/) : yes(d)))
  assert.equal(a.zone, 'installed')
  assert.equal(g.runner.credits, 32)
})
test('NRDB 285 · Maw includes Film Critic and the root of Archives. Visible HQ trash is faceup', () => {
  for (const mode of ['host', 'root', 'hq']) {
    const g = board()
    install(g, 'maw')
    const q = add(g, 'hedge_fund')
    if (mode === 'host') {
      const f = install(g, 'film_critic'),
        a = add(g, 'hostile_takeover', 'deck')
      exercise(g.access(a), yes)
      assert.equal(a.host, f)
    } else if (mode === 'root') exercise(g.access(install(g, 'crisium_grid', 'archives')), pass)
    else exercise(g.access(q), pass)
    assert.equal(q.zone, 'discard', mode)
    assert.equal(!!q.faceup, mode === 'hq')
  }
})
test('NRDB 322 · Optional prevention cannot reduce Zer0’s cost', () => {
  const g = board(),
    p = install(g, 'zer0'),
    b = install(g, 'ramujan_reliant_550_bmi')
  const t = add(g, 'sure_gamble')
  use(g, p, yes)
  assert.equal(t.zone, 'discard')
  assert.equal(b.zone, 'installed')
  assert.equal(g.runner.hand.length, 2)
})
test('NRDB 323 956 · Hippo trashes the outer ice before its redirect or swap', () => {
  for (const id of ['miraju', 'tatu_bola']) {
    const g = board(),
      ice = live(g, id, 'rd'),
      q = add(g, 'ice_wall')
    install(g, 'hippo')
    const b = install(g, 'crypsis')
    const r = run(g)
    r.ice = ice
    r.subs = g.subs(ice).map(s => new EncounterRow(s))
    exercise(g.breakSubs(b, r.subs.length, true), yes)
    assert.equal(ice.zone, 'discard')
    exercise(g.emit('encounterEnd', ice), pass)
    exercise(g.emit('passIce', ice), pass)
    assert.equal(r.server, 'rd')
    assert.equal(q.zone, 'hand')
  }
})
test('NRDB 1094 1095 · Hippo requires outermost ice on the attacked server and shares its first trigger across runs', () => {
  const g = board()
  const hippo = install(g, 'hippo'),
    inner = live(g, 'ice_wall', 'rd'),
    outer = live(g, 'ice_wall', 'rd'),
    hq = live(g, 'ice_wall', 'hq')
  const r = run(g)
  for (const t of [inner, hq, outer]) {
    r.ice = t
    let offered = false
    exercise(g.emit('fullBreak', t), d => {
      if (d.focus === hippo) offered = true
      return pass(d)
    })
    assert.equal(offered, t === outer)
  }
  const next = run(g)
  next.server = 'hq'
  next.ice = hq
  exercise(g.emit('fullBreak', hq), yes)
  assert.equal(hippo.zone, 'installed')
})
test('NRDB 325 · Flame-out pays to use Self-modifying Code but cannot fund the new installation', () => {
  const g = board(),
    host = install(g, 'flame_out'),
    smc = install(g, 'self_modifying_code')
  g.rehost(host, smc)
  g.runner.credits = 0
  const b = add(g, 'corroder', 'deck')
  assert.ok(g.money('runner', 'ability', smc) >= 2)
  assert.equal(g.money('runner', 'install', b), 0)
  exercise(g.trash(smc))
  assert.equal(g.money('runner', 'install', b), 0)
})
test('NRDB 580 · Femme bypass is a use of an icebreaker funded by Cyberfeeder', () => {
  const g = board(),
    ice = live(g, 'ice_wall', 'rd'),
    c = install(g, 'cyberfeeder')
  install(g, 'femme_fatale')
  g.runner.credits = 0
  const r = run(g)
  r.phase = 'approach-ice'
  r.ice = ice
  exercise(g.encounterIce(ice), yes)
  assert.ok(r.flags.bypass)
  assert.equal(c.counters.credit, 0)
})
test('NRDB 856 · Strike Fund can fund a play or installation discounted by Patchwork', () => {
  for (const id of ['sure_gamble', 'gordian_blade']) {
    const g = board()
    install(g, 'patchwork')
    const t = add(g, id),
      s = add(g, 'strike_fund')
    g.runner.credits = 1
    const event = id === 'sure_gamble'
    assert.ok(event ? g.canPlay(t) : g.canInstall(t))
    exercise(event ? g.play(t) : g.install(t), d => (idx(d, s) >= 0 ? pick(d, s) : yes(d)))
    assert.equal(s.zone, 'discard')
    assert.equal(g.runner.credits, event ? 9 : 1)
  }
})
test('NRDB 973 · Na’Not’K continuous strength is never locked in by Gebrselassie', () => {
  const g = board(),
    b = install(g, 'nanotk')
  use(g, install(g, 'gebrselassie'), d => pick(d, b))
  const t = install(g, 'ice_wall', 'rd')
  run(g)
  const n = g.strength(b)
  exercise(g.trash(t))
  assert.equal(g.strength(b), n - 1)
})
test('NRDB 1105 · Steelskin draws happen after Patchwork locks the played event', () => {
  const g = board()
  install(g, 'patchwork')
  const s = add(g, 'steelskin_scarring'),
    q = add(g, 'diesel', 'deck'),
    event = add(g, 'sure_gamble')
  exercise(g.play(event), d => {
    assert.ok(idx(d, q) < 0)
    return idx(d, s) >= 0 ? pick(d, s) : yes(d)
  })
  assert.equal(q.zone, 'hand')
  assert.equal(event.zone, 'discard')
  assert.equal(g.runner.credits, 36)
})
test('NRDB 1262 · News Team never makes Brain Chip subtract hand size or memory', () => {
  const g = board()
  install(g, 'brain_chip')
  exercise(g.access(add(g, 'news_team', 'discard')), d => pick(d, /-1/))
  assert.equal(g.runner.points, -1)
  assert.equal(g.maxMemory(), 4)
  assert.equal(g.handSize('runner'), 5)
})
test('NRDB 1282 · e3 triggers off its own breaks after one bioroid click', () => {
  const g = board(),
    t = live(g, 'ansel_1_0', 'rd')
  install(g, 'e3_feedback_implants')
  const r = run(g)
  r.ice = t
  r.subs = g.subs(t).map(s => new EncounterRow(s))
  const o = cardAbilities(g, 'runner', { phase: 'encounter-ice' }).find(o => o.breakCount === 1)
  assert.ok(o)
  exercise(o.exec!(), yes)
  assert.ok(r.subs.every(s => s.broken))
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.credits, 28)
})
