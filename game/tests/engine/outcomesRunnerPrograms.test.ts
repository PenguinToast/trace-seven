import assert from 'node:assert/strict'
import test from 'node:test'
import { add, dynamic, fixture, label, next, options, play, put, rez, run, use } from '../rulings/rigCases.ts'

test('Abaasy filters the grip only on its first full break each turn', () => {
  const g = fixture(), ice = rez(g, 'whitespace'), old = add(g, 'overclock')
  put(g, 'abaasy')
  const top = g.runner.deck[0]
  for (let i = 0; i < 2; i++) play(g.makeRun(ice.server!), dynamic)
  assert.equal(old.zone, 'discard')
  assert.deepEqual(g.runner.hand, [top])
})

test('Afterimage, Hantu and Propeller pump with different finite resources, never pool credits', () => {
  for (const [id, cost, ice] of [
    ['afterimage', 'credit', 'karuna'],
    ['hantu', 'virus', 'karuna'],
    ['propeller', 'power', 'palisade'],
  ]) {
    const g = fixture(), p = put(g, id), target = rez(g, ice)
    const source = id === 'afterimage' ? put(g, 'mantle') : p
    const r = run(g, target)
    r.phase = 'encounter-ice'
    const count = source.counters[cost]
    const before = g.strength(p)
    for (let i = 0; i < count; i++) use(g, p, r.phase)
    assert.ok(count > 0)
    assert.equal(g.strength(p), before + 2 * count)
    assert.equal(source.counters[cost], 0)
    assert.equal(g.runner.credits, 30)
    assert.equal(options(g, p, r.phase).length, 0)
  }
})

test('Lampades pays the printed rez cost with stealth credits, then Audrey records the access trash', () => {
  const g = fixture(), lamp = put(g, 'lampades'), audrey = put(g, 'audrey_v2')
  const toolkit = put(g, 'penumbral_toolkit')
  const asset = add(g, 'regolith_mining_license')
  play(g.makeRun('hq'), (d) => d.phase === 'access' ? label(d, /Lampades/) : next(d))
  assert.equal(asset.zone, 'discard')
  assert.equal(toolkit.counters.credit, 2)
  assert.equal(g.runner.credits, 30)
  assert.equal(lamp.counters.power, 2)
  assert.equal(audrey.counters.virus, 1)
  play(g.trashMany([add(g, 'regolith_mining_license')], 'runner'))
  assert.equal(audrey.counters.virus, 1)
})

test('Botulus breaks its own host regardless of strength, spending one virus per subroutine', () => {
  const g = fixture(), first = rez(g, 'envelopment'), bot = put(g, 'botulus')
  const other = rez(g, 'tithe', 'rd')
  run(g, other).phase = 'encounter-ice'
  assert.equal(options(g, bot, 'encounter-ice').length, 0)
  const r = run(g, first)
  r.phase = 'encounter-ice'
  use(g, bot, r.phase)
  assert.equal(r.subs.filter((s) => s.by === bot).length, 1)
  assert.equal(bot.counters.virus, 0)
  assert.equal(options(g, bot, r.phase).length, 0)
})

test('Euler’s free break and Penrose’s barrier break expire at the end of their install turn', () => {
  for (const [program, target] of [['euler', 'whitespace'], ['penrose', 'palisade']]) {
    const g = fixture(), p = put(g, program), ice = rez(g, target)
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    use(g, p, r.phase)
    assert.equal(r.subs[0].by, p)
    assert.equal(g.runner.credits, program === 'penrose' ? 29 : 30)
    g.serial++
    run(g, ice).phase = r.phase
    assert.equal(options(g, p, r.phase).length, 0)
  }
})

test('Fermenter and Rezeki grow on Runner turns only, and cashing in Fermenter counts every virus', () => {
  const g = fixture(), p = put(g, 'fermenter')
  put(g, 'rezeki')
  g.active = 'corp'
  play(g.emit('turnStart'))
  assert.equal(g.runner.credits, 30)
  assert.equal(p.counters.virus, 1)
  g.active = 'runner'
  play(g.emit('turnStart'))
  use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 35)
})

test('Moving Hush restores the old host’s gained subroutines and suppresses the new host', () => {
  const g = fixture(), first = rez(g, 'echo'), hush = put(g, 'hush')
  const second = rez(g, 'envelopment', 'rd')
  assert.equal(g.subs(first).length, 0)
  use(g, hush)
  assert.equal(g.runner.clicks, 3)
  assert.equal(hush.host, second)
  assert.equal(g.subs(first).length, 1)
  assert.deepEqual(g.subs(second).map((s) => s.label), ['Trash this ice.'])
})

test('Laser Pointer bypasses all of Karunā’s damage by trashing itself', () => {
  const g = fixture(), laser = put(g, 'laser_pointer')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  rez(g, 'karuna')
  play(g.makeRun('hq'))
  assert.equal(g.runner.hand.length, 4)
  assert.equal(laser.zone, 'discard')
  assert.equal(g.flags['success:hq'], 1)
})

test('Matryoshka spends a hosted copy on a break and refreshes it only at Runner turn start', () => {
  const g = fixture(), host = put(g, 'matryoshka'), copy = add(g, 'matryoshka')
  use(g, host)
  const r = run(g, rez(g, 'palisade'))
  r.phase = 'encounter-ice'
  use(g, host, r.phase)
  assert.equal(r.subs[0].by, host)
  assert.equal(copy.faceup, false)
  g.run = undefined
  g.active = 'corp'
  play(g.emit('turnStart'))
  assert.equal(copy.faceup, false)
  g.active = 'runner'
  play(g.emit('turnStart'))
  assert.equal(copy.faceup, true)
})

test('Scoring or stealing removes Nanuq from the game and frees its memory', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = fixture(), p = put(g, 'nanuq')
    assert.ok(g.memory() > 0)
    if (side === 'runner') {
      add(g, 'offworld_office')
      play(g.makeRun('hq'))
    } else {
      const agenda = put(g, 'offworld_office', 'new')
      g.active = side
      agenda.counters.advancement = 4
      play(g.score(agenda))
    }
    assert.equal(g[side].points, 2)
    assert.equal(p.zone, 'other')
    assert.equal(g.memory(), 0)
  }
})

test('Nga spends just one counter per turn and its last sabotage resolves after it empties', () => {
  const g = fixture(), nga = put(g, 'nga')
  for (let turn = 0; turn < 3; turn++) {
    g.serial++
    g.flags = {}
    play(g.makeRun('hq'))
    play(g.makeRun('hq'))
    assert.equal(g.corp.discard.length, turn + 1)
  }
  assert.equal(nga.zone, 'discard')
})

test('A purge trashes Physarum Entangler without trashing or derezzing its ice', () => {
  const g = fixture(), ice = rez(g, 'karuna'), p = put(g, 'physarum_entangler')
  play(g.emit('purge'))
  assert.equal(p.zone, 'discard')
  assert.ok(ice.rezzed)
  assert.equal(ice.zone, 'installed')
})

test('Slap Vandal stays spent if Hush removes the subroutine it broke', () => {
  const g = fixture(), ice = rez(g, 'envelopment'), vandal = put(g, 'slap_vandal')
  const smc = put(g, 'self_modifying_code')
  add(g, 'hush', 'deck')
  const r = run(g, ice)
  let broke = false
  play(g.encounterIce(ice), (d) => {
    if (d.side === 'runner' && d.phase === 'encounter-ice') {
      if (!broke) {
        broke = true
        return d.options.findIndex((o) => o.card === vandal.uid)
      }
      if (smc.zone === 'installed') return d.options.findIndex((o) => o.card === smc.uid)
      assert.ok(d.options.every((o) => o.card !== vandal.uid))
    }
    return next(d)
  })
  assert.ok(broke)
  assert.equal(r.flags.broken, 1)
  assert.equal(ice.zone, 'discard')
})

test('Utae buys two breaks in one activation but cannot repurchase on the next ice of that run', () => {
  const g = fixture(), p = put(g, 'utae')
  rez(g, 'whitespace')
  rez(g, 'whitespace')
  let uses = 0
  play(g.makeRun('hq'), (d) => {
    const i = label(d, /Break 2.*once per run/)
    if (i < 0) return next(d)
    uses++
    assert.equal(d.options[i].card, p.uid)
    return i
  })
  assert.equal(uses, 1)
  assert.equal(g.runner.credits, 30 - 2 - 3)
  assert.equal(g.flags['success:hq'], 1)
})
