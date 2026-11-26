import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { add, agenda, exercise, fixture, identity, install, live, pass, pick, run, use } from '../rulings/corpRulingsHelpers.ts'

test('Adrian, Isaac and Vovó can relocate at turn end without being reinstalled', () => {
  const g = fixture(), target = install(g, 'palisade', 'rd')
  const movers = ['adrian_seis', 'isaac_liberdade', 'vovo_ozetti'].map((id) => live(g, id, 'hq'))
  const before = g.strength(target)
  exercise(g.emit('turnEnd'), (d) => pick(d, 'R&D', target))
  assert.ok(movers.every((p) => p.server === 'rd' && p.rezzed))
  assert.ok(!g.flags['rootInstall:rd'])
  assert.equal(target.counters.advancement, 1)
  exercise(g.rez(target))
  assert.equal(g.strength(target), before + 2)
  assert.equal(g.corp.credits, 4)
})

test('Cold Site collects both added costs before the run and clears only on the next Corp turn', () => {
  const g = fixture(), cold = live(g, 'cold_site_server', 'archives')
  g.corp.clicks = 2
  use(g, cold)
  use(g, cold)
  assert.equal(g.corp.clicks, 0)
  g.active = 'runner'
  exercise(g.emit('turnStart'))
  assert.equal(g.runFee('archives'), 2)
  assert.equal(g.runFee('hq'), 0)
  g.runner.clicks = 1
  exercise(g.makeRun('archives'), pass)
  assert.ok(!g.flags.runs)
  g.runner.clicks = 2
  exercise(g.makeRun('archives'), pass)
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.credits, 3)
  g.active = 'corp'
  exercise(g.emit('turnStart'))
  assert.equal(cold.counters.power, 0)
  assert.equal(g.runFee('archives'), 0)
})

test('Mavirus from R&D can purge; rezzed Mavirus damages even if the Corp declines to purge', () => {
  const g = fixture(), virus = install(g, 'pelangi')
  g.active = 'runner'
  exercise(g.access(add(g, 'mavirus', 'deck')))
  assert.equal(virus.counters.virus ?? 0, 0)
  assert.equal(g.runner.hand.length, 5)
  assert.ok(g.project('corp').log.includes('Access Mavirus'))
  virus.counters.virus = 2
  exercise(g.access(live(g, 'mavirus', 'rd')), pass)
  assert.equal(virus.counters.virus, 2)
  assert.equal(g.runner.hand.length, 4)
})

test('Vladisibirsk transfers two counters once without advancing Sacrifice Zone or granting its rebate', () => {
  const g = fixture(), grid = live(g, 'vladisibirsk_city_grid')
  const target = install(g, 'sacrifice_zone_expansion', grid.server)
  grid.counters.advancement = 4
  use(g, grid, (d) => pick(d, target))
  assert.equal(target.counters.advancement, 2)
  assert.equal(grid.counters.advancement, 2)
  assert.equal(g.corp.credits, 5)
  assert.deepEqual(registry[grid.id].abilities!(g, grid, 'corp', 'action'), [])
})

test('Red Room charges once per turn anywhere; Recall charges on each steal from its own central', () => {
  const g = fixture(), room = live(g, 'the_red_room', 'rd')
  const recall = live(g, 'perfect_recall', 'hq')
  exercise(g.score(agenda(g, 'greenmail')))
  assert.equal(room.counters.power, 1)
  assert.equal(recall.counters.power, 1)
  g.serial++
  g.flags = {}
  g.active = 'runner'
  for (let i = 0; i < 2; i++) exercise(g.access(add(g, 'greenmail')))
  assert.equal(room.counters.power, 2)
  assert.equal(recall.counters.power, 3)
  const r = run(g)
  assert.deepEqual(registry[room.id].abilities!(g, room, 'corp', 'approach-server'), [])
  r.server = 'hq'
  use(g, room)
  assert.equal(room.counters.power, 1)
  assert.ok(r.ended)
})

test('expending Angelique reveals the HQ copy to Hyoubu before trashing it for meat damage', () => {
  const g = fixture()
  identity(g, 'hyoubu_institute_absolute_clarity')
  exercise(g.score(agenda(g, 'bellona')))
  const card = add(g, 'angelique_garza_correa'), before = g.corp.credits
  g.corp.clicks = 1
  const [option] = registry[card.id].handAbilities!(g, card, 'corp', 'action')
  exercise(option.exec!())
  assert.equal(g.corp.credits, before)
  assert.equal(g.corp.clicks, 0)
  assert.ok(g.project('runner').log.includes('corp reveals ' + card.card.title))
  assert.equal(card.zone, 'discard')
  assert.equal(card.faceup, true)
  assert.equal(g.runner.hand.length, 4)
})
