import assert from 'node:assert/strict'
import test from 'node:test'
import { cardAbilities } from '../../engine/actions.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { purge } from '../../engine/purge.ts'
import { registry } from '../../registry.ts'
import { reopen } from './restore.ts'
import { add, exercise, fixture, install, live, pass, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'

function encounter(id: string, type: string, n = 3) {
  const g = fixture()
  start(g)
  g.active = 'runner'
  g.runner.credits = 10
  const p = install(g, 'reboot_' + id)
  const ice = live(g, 'wall_of_static', 'rd')
  ice.card = { ...ice.card, subtypes: [type], strength: 0 }
  const r = run(g)
  r.ice = ice
  r.subs = Array.from({ length: n }, () => new EncounterRow(g.subs(ice)[0]))
  const menu = () => cardAbilities(g, 'runner', { phase: 'encounter-ice' }).filter(o => o.card === p.uid)
  return { g, p, ice, r, menu }
}

test('Sniper gets strength only if a Run event initiated the run', () => {
  const { g, p, r } = encounter('sniper', 'sentry')
  assert.equal(g.strength(p), 2)
  r.source = add(g, 'sure_gamble')
  assert.equal(g.strength(p), 2)
  r.source = add(g, 'stimhack')
  assert.equal(g.strength(p), 5)
})

test('Walrus spends power only on AP or destroyer ice and has an independent barrier interface', () => {
  const { g, p, ice, menu, r } = encounter('walrus', 'ap', 5)
  for (const type of ['ap', 'destroyer']) {
    ice.card.subtypes = [type]
    exercise(menu().find(a => a.breakCount)!.exec!())
  }
  assert.equal(p.counters.power, 0)
  assert.ok(!menu().some(a => a.breakCount))
  assert.equal(g.runner.credits, 10)
  ice.card.subtypes = ['barrier']
  exercise(menu().find(a => a.breakCount)!.exec!())
  assert.ok(r.subs.every(row => row.broken))
  assert.equal(g.runner.credits, 7)
})

for (const [id, type, fee, endLoss] of [
  ['gemon', 'barrier', 0, 2],
  ['maron', 'code gate', 1, 3],
  ['lamis', 'sentry', 1, 2],
] as const)
  test(id + ' loses credits once on success, only after this copy broke subroutines', () => {
    const { g, r, menu } = encounter(id, type)
    install(g, 'reboot_' + id)
    exercise(menu().find(a => a.breakCount)!.exec!())
    exercise(menu().find(a => a.breakCount)!.exec!())
    const remaining = 10 - 2 * fee
    assert.equal(g.runner.credits, remaining)
    exercise(g.emit('runEnd'))
    assert.equal(g.runner.credits, remaining)
    r.successful = true
    exercise(g.emit('runEnd'))
    assert.equal(g.runner.credits, remaining - endLoss)
  })

test('Trailblazer counts a boost, permits further activations that run, and shares one remote limit', () => {
  const { g, r, p, menu } = encounter('trailblazer', 'sentry')
  const pump = () => {
    let boosted = false
    exercise(g.window('encounter-ice'), d => {
      const i = d.options.findIndex(o => o.dynamic === 'pump' && o.card === p.uid)
      if (i >= 0 && !boosted) {
        boosted = true
        return i
      }
      return pass(d)
    })
    assert.ok(boosted)
  }
  pump()
  assert.ok(menu().some(a => a.breakCount))
  r.flags = {}
  assert.equal(menu().length, 0)
  r.server = 'hq'
  assert.ok(menu().length)
  r.server = 'remote1'
  pump()
  r.flags = {}
  r.server = 'remote2'
  assert.equal(menu().length, 0)
  exercise(g.uninstall(p, 'hand'))
  exercise(g.install(p, undefined, Infinity))
  assert.ok(menu().length)
})

for (const [id, type, cost] of [
  ['dvesha', 'barrier', 3],
  ['moha', 'code gate', 2],
  ['raga', 'sentry', 4],
] as const)
  test(id + ' can mark matching ice, Spite weakens it and purging disables free breaks', () => {
    const { g, r, p, ice, menu } = encounter(id, type)
    install(g, 'reboot_spite')
    ice.card.strength = g.strength(p) + 1
    assert.ok(!menu().some(a => a.breakCount))
    const mark = registry[p.id].abilities!(g, p, 'runner', 'encounter-ice')[0]
    exercise(mark.exec!())
    assert.equal(ice.counters.virus, 1)
    assert.equal(g.strength(ice), g.strength(p))
    exercise(menu().find(a => a.breakCount)!.exec!())
    assert.ok(r.subs.some(row => row.by === p))
    assert.equal(g.runner.credits, 10 - cost)
    const before = g.corp.credits
    exercise(purge(g))
    assert.equal(g.corp.credits, before - 1)
    assert.ok(!menu().some(a => a.breakCount))
  })

test('The Corp can trash Vipaka for a click, and the Runner can reinstall it when the Corp scores', () => {
  const { g, p } = encounter('raga', 'sentry')
  g.run = undefined
  g.active = 'corp'
  const vipaka = install(g, 'reboot_vipaka')
  assert.equal(g.strength(p), 1)
  assert.equal(registry[vipaka.id].abilities!(g, vipaka, 'runner', 'action').length, 0)
  const clicks = g.corp.clicks
  exercise(registry[vipaka.id].abilities!(g, vipaka, 'corp', 'action')[0].exec!())
  assert.equal(g.corp.clicks, clicks - 1)
  assert.equal(g.strength(p), 0)
  exercise(g.emit('score'), pass)
  assert.equal(vipaka.zone, 'discard')
  exercise(g.emit('score'))
  assert.equal(vipaka.zone, 'installed')
  assert.equal(g.strength(p), 1)
})

test('P3tri can spend a counter on either board, decline when affordable, and trash itself to mark ice', () => {
  const { g, ice } = encounter('dvesha', 'barrier')
  g.run = undefined
  const card = add(g, 'reboot_p3tri')
  g.runner.credits = 0
  assert.ok(!g.canInstall(card))
  ice.counters.virus = 1
  assert.ok(g.canInstall(card))
  exercise(g.install(card), d => pick(d, ice))
  assert.equal(card.zone, 'installed')
  assert.equal(ice.counters.virus, 0)
  use(g, card, d => pick(d, ice))
  assert.equal(card.zone, 'discard')
  assert.equal(ice.counters.virus, 1)
  g.runner.credits = 2
  exercise(g.install(card), pass)
  assert.equal(g.runner.credits, 0)
  assert.equal(ice.counters.virus, 1)
})

test('The interrupted install resumes at the same counter choice without paying again', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const ice = live(g, 'wall_of_static', 'rd')
  ice.counters.virus = 1
  const card = add(g, 'reboot_p3tri')
  step(g, 'credit')
  const credits = g.runner.credits
  step(g, 'play', card)
  const key = g.project('runner').actions.find(o => o.card === ice.uid)!.key
  g = reopen(g)
  g.apply('runner', key)
  assert.equal(g.runner.credits, credits)
  assert.equal(g.installed('corp').find(t => t.uid === ice.uid)!.counters.virus, 0)
  assert.ok(g.rig.some(t => t.id === card.id))
})
