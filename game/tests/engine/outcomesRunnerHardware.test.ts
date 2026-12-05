import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, label, next, options, play, put, rez, use } from '../rulings/rigCases.ts'

test('Alarm Clock bypasses only the first encounter on its turn-start run', () => {
  const g = fixture()
  put(g, 'alarm_clock')
  rez(g, 'palisade')
  rez(g, 'palisade')
  g.manualWindows.runner = true
  const spent = () => g.project('corp').rig[0].runLimits?.[0].used
  const stages: (boolean | undefined)[] = []
  play(g.emit('turnStart'), d => {
    if (d.window === 'initiation' || d.options.some(o => o.kind === 'jack-out')) stages.push(spent())
    return next(d)
  })
  assert.deepEqual(stages, [false, true])
  assert.equal(g.flags.encounters, 2)
  assert.equal(g.runner.clicks, 2)
  assert.ok(!g.flags['success:hq'])
  play(g.makeRun('hq'), d => {
    assert.equal(spent(), undefined)
    return next(d)
  })
})

test('Borrowed Goods tags an untagged Runner and Amanuensis rewards removing a batch only once', () => {
  const g = fixture(), console = put(g, 'amanuensis')
  put(g, 'borrowed_goods')
  put(g, 'borrowed_goods')
  assert.equal(g.runner.tags, 1)
  play(g.emit('turnEnd'))
  assert.equal(console.counters.power, 1)
  play(g.tag(2))
  play(g.removeTags(1, g.corp.identity))
  assert.equal(console.counters.power, 1)
  play(g.removeTags(2))
  assert.equal(g.runner.tags, 0)
  assert.equal(console.counters.power, 0)
  assert.equal(g.runner.hand.length, 2)
})

test('Demolisher discounts both trashes but it and Solidarity Badge reward only the first', () => {
  const g = fixture()
  put(g, 'demolisher')
  const badge = put(g, 'solidarity_badge')
  for (let i = 0; i < 2; i++) add(g, 'regolith_mining_license')
  g.runner.credits = 3
  for (let i = 0; i < 2; i++) {
    play(g.makeRun('hq'), (d) => d.phase === 'access' ? label(d, /^Trash/) : next(d))
  }
  assert.equal(g.corp.hand.length, 0)
  assert.equal(g.runner.credits, 0)
  assert.equal(badge.counters.power, 1)
})

test('Détente hosts the sole agenda before access and cannot hide another on the second HQ run', () => {
  const g = fixture(), console = put(g, 'detente'), first = add(g, 'offworld_office')
  play(g.makeRun('hq'))
  assert.equal(first.host, console)
  assert.equal(first.faceup, true)
  assert.equal(g.runner.points, 0)
  add(g, 'offworld_office')
  play(g.makeRun('hq'))
  assert.equal(g.runner.points, 2)
  assert.deepEqual(g.hosted(console), [first])
})

test('Endurance rewards the first success and Zenit the first central success, even after a remote', () => {
  const g = fixture()
  add(g, 'sure_gamble')
  put(g, 'zenit_chip_jz_2mj')
  const ship = put(g, 'endurance'), remote = put(g, 'regolith_mining_license', 'new')
  assert.equal(g.runner.core, 1)
  play(g.makeRun(remote.server!))
  assert.equal(ship.counters.power, 4)
  assert.equal(g.runner.hand.length, 0)
  play(g.makeRun('hq'))
  play(g.makeRun('archives'))
  assert.equal(ship.counters.power, 4)
  assert.equal(g.runner.hand.length, 1)
})

test('Madani stores multiple inactive programs and installs one per turn at full cost', () => {
  const g = fixture(), p = put(g, 'madani'), first = add(g, 'cleaver'), second = add(g, 'rezeki')
  use(g, p)
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.hosted(p).length, 2)
  assert.equal(g.memory(), 0)
  use(g, p, 'paid', (d) => label(d, /Cleaver/))
  assert.equal(first.zone, 'installed')
  assert.equal(second.host, p)
  assert.equal(g.runner.credits, 30 - first.card.cost!)
  assert.equal(options(g, p, 'paid').length, 0)
})

test('Pan-Weave never generates money if the Corp was broke on the first HQ success', () => {
  for (const start of [0, 1]) {
    const g = fixture()
    add(g, 'sure_gamble')
    put(g, 'pan_weave')
    g.corp.credits = start
    play(g.makeRun('hq'))
    assert.equal(g.corp.credits, 0)
    g.corp.credits = 2
    play(g.makeRun('hq'))
    assert.equal(g.corp.credits, 2)
    assert.equal(g.runner.credits, 30 + start)
  }
})

test('Rotary’s extra access opens the Corp’s paid trash action only while the Runner is tagged', () => {
  const g = fixture(), p = put(g, 'rotary')
  const corpAction = () => options(g, p, 'action', 'corp')
  assert.equal(corpAction().length, 0)
  for (let i = 0; i < 2; i++) add(g, 'offworld_office')
  play(g.makeRun('hq'))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.points, 4)
  assert.equal(options(g, p).length, 0)
  g.active = 'corp'
  g.corp.clicks = 3
  play(corpAction()[0].exec!())
  assert.equal(g.corp.clicks, 2)
  assert.equal(g.corp.credits, 28)
  assert.equal(p.zone, 'discard')
})

test('The Tungsten Tailor pays once for breaking ice at reduced strength, even over two runs', () => {
  const g = fixture(), ice = rez(g, 'tithe')
  put(g, 'the_tungsten_tailor')
  const ship = put(g, 'endurance')
  assert.ok(g.strength(ice) <= 0)
  for (let i = 0; i < 2; i++) {
    play(g.makeRun('hq'), (d) => {
      const action = d.options.findIndex((o) => o.card === ship.uid)
      return action >= 0 ? action : next(d)
    })
  }
  assert.equal(ship.counters.power, 0)
  assert.equal(g.runner.credits, 31)
})

test('Touchstone stores exactly one credit for two events and can spend it only during runs', () => {
  const g = fixture(), p = put(g, 'touchstone')
  for (let i = 0; i < 2; i++) play(g.play(add(g, 'sure_gamble')))
  assert.equal(p.counters.credit, 1)
  g.runner.credits = 2
  assert.equal(g.money('runner'), 2)
  const asset = add(g, 'regolith_mining_license')
  play(g.makeRun('hq'), (d) => d.phase === 'access' ? label(d, /^Trash/) : next(d))
  assert.equal(asset.zone, 'discard')
  assert.equal(p.counters.credit, 0)
})
