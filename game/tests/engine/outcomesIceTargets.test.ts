import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, label, next, play, put, rez, run, use } from '../rulings/rigCases.ts'

test('Mycoweb can rez Anvil at a discount and resolve its first subroutine without encountering it', () => {
  const g = fixture()
  const ice = rez(g, 'mycoweb')
  const target = put(g, 'anvil', 'rd')
  play(g.makeRun('hq'), d => {
    if (d.prompt === 'Resolve a subroutine on a code gate')
      assert.deepEqual(d.options.map(o => o.card), [target.uid])
    return next(d)
  })
  assert.equal(g.flags.encounters, 1)
  assert.ok(target.rezzed && ice.rezzed)
  assert.equal(g.corp.credits, 30 - target.card.cost! + 2 + 1)
  assert.equal(g.runner.credits, 29)
})

test('ezaM swaps servers without uninstalling either piece of ice and can bottom the top R&D card privately', () => {
  const g = fixture()
  g.active = 'corp'
  const ice = rez(g, 'ezam')
  const target = put(g, 'akhet', 'rd')
  target.counters.advancement = 2
  use(g, ice)
  assert.equal(g.corp.clicks, 3)
  assert.equal(g.servers.find(s => s.id === 'hq')!.ice[0], target)
  assert.equal(ice.server, 'rd')
  assert.ok(ice.rezzed && !target.rezzed)
  assert.equal(target.counters.advancement, 2)
  g.active = 'runner'
  const top = add(g, 'offworld_office', 'deck')
  play(g.makeRun('rd'))
  assert.equal(g.corp.deck.at(-1), top)
  assert.equal(g.runner.points, 0)
  assert.ok(!g.project('runner').log.some(line => line.includes(top.card.title)))
})

test('Akhet can advance a Runner card or reach its own strength threshold', () => {
  const g = fixture()
  const ice = rez(g, 'akhet')
  const target = put(g, 'cleaver')
  ice.counters.advancement = 2
  for (const q of [target, ice])
    play(g.fireSub(ice, g.subs(ice)[0]), d => d.options.findIndex(o => o.card === q.uid))
  assert.equal(g.corp.credits, 32)
  assert.equal(target.counters.advancement, 1)
  assert.equal(g.strength(ice), ice.card.strength! + 3)
})

test('Vasilisa pays to enable Syailendra’s encounter counter before its subroutine adds another', () => {
  const g = fixture()
  const ice = rez(g, 'syailendra')
  rez(g, 'vasilisa')
  ice.counters.advancement = 2
  add(g, 'sure_gamble')
  play(g.makeRun('hq'))
  assert.equal(g.corp.credits, 29)
  assert.equal(ice.counters.advancement, 5)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 28)
  assert.equal(g.runner.hand.length, 0)
})

test('Vicsek tags and trashes itself, leaving Capacitor stronger and the Corp richer', () => {
  const g = fixture()
  const cap = rez(g, 'capacitor')
  const ice = rez(g, 'vicsek')
  g.runner.tags = 1
  add(g, 'sure_gamble')
  play(g.makeRun('hq'))
  assert.equal(ice.zone, 'discard')
  assert.equal(g.runner.tags, 3)
  assert.equal(g.strength(cap), cap.card.strength! + 2)
  assert.equal(g.corp.credits, 33)
  assert.ok(!g.flags.success)
})

test('F2P returning a console to the grip immediately makes the Runner free excess memory', () => {
  const g = fixture()
  const ice = rez(g, 'f2p')
  const console = put(g, 'keiko')
  const programs = Array.from({ length: 3 }, () => put(g, 'mayfly'))
  assert.equal(g.memory(), 6)
  run(g, ice)
  play(g.fireSub(ice, g.subs(ice)[0]), d =>
    d.options.findIndex(o => o.card === (d.side === 'corp' ? console : programs[1]).uid))
  assert.equal(console.zone, 'hand')
  assert.equal(g.memory(), 4)
  assert.equal(programs[1].marks.byGame, 1)
})

test('Bloop and Stavka trash two programs in separate instructions; Bumi trashes only one', () => {
  for (const id of ['bloop', 'stavka', 'bumi_1_0']) {
    const g = fixture()
    rez(g, id)
    const programs = [put(g, 'cleaver'), put(g, 'unity')]
    const hardware = put(g, 'buffer_drive')
    add(g, 'sure_gamble')
    play(g.makeRun('hq'))
    assert.equal(programs[0].zone, 'discard')
    assert.equal(programs[1].zone, id === 'bumi_1_0' ? 'installed' : 'discard')
    assert.notEqual(programs[0].marks.trashBatch, programs[1].marks.trashBatch)
    assert.equal(g.runner.core, id === 'stavka' ? 0 : 1)
    assert.equal(hardware.zone, 'installed')
  }
})

test('Hagen and Hammer spare a specialist but can trash an AI. Hammer also trashes hardware', () => {
  for (const id of ['hagen', 'hammer']) {
    const g = fixture()
    const ice = rez(g, id)
    const specialist = put(g, 'cleaver')
    const ai = put(g, 'mayfly')
    const hardware = put(g, 'keiko')
    if (id === 'hagen') assert.equal(g.strength(ice), ice.card.strength! - 2)
    play(g.makeRun('hq'))
    assert.equal(specialist.zone, 'installed')
    assert.equal(ai.zone, 'discard')
    assert.equal(hardware.zone, id === 'hammer' ? 'discard' : 'installed')
    if (id === 'hagen') assert.equal(g.strength(ice), ice.card.strength! - 1)
  }
})

test('Biawak can trash a resource or leave it installed and end the run', () => {
  for (const end of [true, false]) {
    const g = fixture()
    const ice = rez(g, 'biawak')
    const card = put(g, 'daily_casts')
    const r = run(g, ice)
    play(g.fireSub(ice, g.subs(ice)[1]), d => end ? label(d, /^End the run$/) : next(d))
    assert.equal(card.zone, end ? 'installed' : 'discard')
    assert.equal(r.ended, end)
  }
})

test('Cloud Eater and Tyr can each target any installed Runner card, with Tyr paying 3 afterward', () => {
  for (const id of ['cloud_eater', 'tyr']) {
    const g = fixture()
    const ice = rez(g, id)
    const rig = [put(g, 'cleaver'), put(g, 'keiko'), put(g, 'daily_casts')]
    run(g, ice)
    play(g.fireSub(ice, g.subs(ice)[id === 'tyr' ? 1 : 0]), d => {
      assert.equal(d.side, 'corp')
      assert.deepEqual(d.options.map(o => o.card), rig.map(q => q.uid))
      return 2
    })
    assert.equal(rig[2].zone, 'discard')
    assert.equal(rig[2].marks.byCorp, 1)
    assert.equal(g.corp.credits, id === 'tyr' ? 33 : 30)
  }
})

test('Empiricist can put an existing HQ card on top after drawing, then deals damage and gives a tag', () => {
  const g = fixture()
  rez(g, 'empiricist')
  const q = add(g, 'palisade')
  const drawn = g.corp.deck[0]
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  play(g.makeRun('hq'), d =>
    d.prompt === 'Return an HQ card to the top of R&D' ? label(d, /Palisade/) : next(d))
  assert.equal(g.corp.deck[0], q)
  assert.equal(drawn.zone, 'hand')
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 0)
})

test('Flywheel pays twice even if one draw is declined. Unsmiling Tsarevna draws two at once', () => {
  const g = fixture()
  const ice = rez(g, 'flywheel')
  run(g, ice)
  play(g.fireSub(ice, g.subs(ice)[0]))
  play(g.fireSub(ice, g.subs(ice)[1]), d => label(d, /^No$/))
  assert.equal(g.corp.credits, 32)
  assert.equal(g.corp.hand.length, 1)
  const other = rez(g, 'unsmiling_tsarevna', 'rd')
  play(g.fireSub(other, g.subs(other)[2]))
  assert.equal(g.corp.hand.length, 3)
})

test('Sleipnir lets the Corp draw and shuffle a card from either HQ or Archives', () => {
  for (const source of ['discard', 'hand'] as const) {
    const g = fixture()
    rez(g, 'sleipnir')
    const card = add(g, 'offworld_office', source)
    const drawn = g.corp.deck[0]
    play(g.makeRun('hq'), d => d.prompt === 'Shuffle a card into R&D' ? label(d, /Offworld/) : next(d))
    assert.ok(!g.flags.success)
    assert.equal(drawn.zone, 'hand')
    assert.equal(card.zone, 'deck')
    assert.equal(g.corp.deck.length, 8)
  }
})

test('Lycian Multi-Munition loses its chosen type on derez at the end of either player’s turn', () => {
  const g = fixture()
  const ice = rez(g, 'lycian_multi_munition', 'hq', d => label(d, /^sentry$/))
  assert.ok(g.subtype(ice, 'sentry'))
  play(g.emit('turnEnd'))
  assert.ok(!ice.rezzed && !g.subtype(ice, 'sentry'))
  g.active = 'corp'
  play(g.rez(ice, Infinity), d => label(d, /^barrier$/))
  assert.ok(g.subtype(ice, 'barrier') && !g.subtype(ice, 'sentry'))
  play(g.emit('turnEnd'))
  assert.ok(!ice.rezzed && !g.subtype(ice, 'barrier'))
})

test('Winchester’s tied trace spares a program. The last trace only exists on HQ', () => {
  const g = fixture()
  const ice = rez(g, 'winchester')
  const other = rez(g, 'winchester', 'rd')
  const program = put(g, 'cleaver')
  const hardware = put(g, 'buffer_drive')
  assert.equal(g.subs(ice).length, 3)
  assert.equal(g.subs(other).length, 2)
  play(g.makeRun('hq'), d => d.side === 'runner' && d.traceBid?.base === 4 ? 4 : next(d))
  const results = g.project('runner').events!.filter(e => e.kind === 'trace')
  assert.deepEqual(results.map(e => [e.uid, e.base, e.runner, e.success]), [
    [ice.uid, 4, 4, false],
    [ice.uid, 3, 0, true],
    [ice.uid, 3, 0, true],
  ])
  assert.equal(g.runner.credits, 26)
  assert.equal(program.zone, 'installed')
  assert.equal(hardware.zone, 'discard')
  assert.ok(!g.flags.success)
  play(g.makeRun('rd'))
  assert.equal(program.zone, 'discard')
  assert.equal(g.flags['success:rd'], 1)
})

test('Flip Switch reduces Trebuchet before bidding. Link and run credits can then protect access', () => {
  const g = fixture()
  const ice = rez(g, 'trebuchet')
  const flip = put(g, 'flip_switch')
  put(g, 'cybertrooper_talut')
  const r = run(g, ice)
  r.credits = 1
  g.manualFunding.runner = true
  g.runner.credits = 1
  const stages: string[] = []
  play(g.subs(ice)[1].effect(g, ice), d => {
    if (d.traceBid) {
      stages.push(d.side)
      assert.equal(d.traceBid.base, 0)
      assert.equal(d.traceBid.link, 1)
      assert.equal(d.traceBid.corp, d.side === 'corp' ? undefined : 2)
      if (d.side === 'runner') assert.deepEqual(d.options.map(o => o.mode), [0, 1, 2])
      return d.options.findIndex(o => o.mode === (d.side === 'corp' ? 2 : 1))
    }
    if (d.focus === flip) {
      stages.push('interrupt')
      return d.options.findIndex(o => o.answer)
    }
    stages.push('funding')
    return d.options.findIndex(o => o.mode === 1)
  })
  assert.deepEqual(stages, ['interrupt', 'corp', 'runner', 'funding'])
  assert.equal(flip.zone, 'discard')
  assert.equal(r.credits, 0)
  assert.equal(g.runner.credits, 1)
  assert.ok(!r.flags.noSteal && !r.flags.noTrash)
  const event = g.project('runner').events!.find(e => e.kind === 'trace')!
  assert.deepEqual([event.id, event.base, event.link, event.corp, event.runner, event.success],
    ['trebuchet', 0, 1, 2, 1, false])
  play(g.subs(ice)[1].effect(g, ice))
  assert.ok(r.flags.noSteal && r.flags.noTrash)
})

test('Returning rezzed Descent to HQ makes the game trash its hosted Botulus', () => {
  const g = fixture()
  const ice = rez(g, 'descent')
  const trojan = put(g, 'botulus')
  assert.equal(trojan.host, ice)
  g.active = 'corp'
  play(g.emit('turnStart'))
  assert.equal(ice.zone, 'hand')
  assert.equal(trojan.zone, 'discard')
  assert.equal(trojan.marks.byGame, 1)
})

test('Multiple Flip Switches offer one paid interrupt and trash only the chosen copy', () => {
  for (const decline of [false, true]) {
    const g = fixture()
    const first = put(g, 'flip_switch')
    const second = put(g, 'flip_switch')
    g.flags.trace = 6
    let choices = 0
    play(g.emit('beforeTrace'), d => {
      choices++
      return d.options.findIndex(a => decline ? a.mode === 'decline' : a.card === second.uid)
    })
    assert.equal(choices, 1)
    assert.equal(first.zone, 'installed')
    assert.equal(second.zone, decline ? 'installed' : 'discard')
    assert.equal(g.flags.trace, decline ? 6 : 0)
  }
})
