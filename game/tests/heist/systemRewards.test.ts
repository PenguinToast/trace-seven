import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { planHeist, type Heist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { slipstreamCredits, slipstreamPayout, workbenchCredits } from '../../heist/systems.ts'
import { add, exercise, install, pass, pick, start } from '../rulings/corpRulingsHelpers.ts'

const systems = (g: Match) => g.project('runner').heist!.systems!

function nextTurn(g: Match) {
  const side = g.active
  while (!g.winner && g.active === side) {
    const v = g.project(g.actingSeat)
    const action = v.actions.find(a => a.kind === 'end-turn' || a.kind === 'continue') ?? v.actions[0]
    g.apply(v.side, action.key)
  }
}

function finale(result: 'stolen' | 'lost') {
  const first = planHeist('swift', 1, 1)
  const heist: Heist = {
    ...first, job: 'hq', stage: 4, sites: [
      { ...first.sites![0], system: 'slipstream', result },
      { ...first.sites![1], system: 'workbench', result },
    ],
  }
  // Use the actual scenario pieces but keep central accesses deterministic.
  const { systemCards } = heistDeal(heist, 'rewards').setup
  const corp = { ...decks['starter-corp'], cards: { palisade: 40 } }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 } }
  const g = new Match('rewards', corp, runner, { heist, setup: { systemCards } })
  start(g)
  nextTurn(g)
  return g
}

test('Slipstream pays after starting a run event, once per turn, even when ice stops the run', () => {
  const g = finale('stolen')
  exercise(g.makeRun('archives'), pass)
  assert.deepEqual(systems(g).used, [])
  exercise(g.rez(install(g, 'palisade', 'hq'), Infinity))
  g.runner.credits = 0
  const tread = add(g, 'tread_lightly')
  assert.equal(g.canPlay(tread), false)
  g.runner.credits = 1
  exercise(g.play(tread), d => d.options.some(a => a.label === 'HQ') ? pick(d, 'HQ') : pass(d))
  assert.equal(g.flags['success:hq'], undefined)
  assert.equal(g.runner.credits, slipstreamCredits)
  assert.deepEqual(systems(g).used, ['slipstream'])
  exercise(g.play(add(g, 'tread_lightly')), pass)
  assert.equal(g.runner.credits, slipstreamCredits - 1)
  nextTurn(g)
  nextTurn(g)
  assert.deepEqual(systems(g).used, [])
  const balance = g.runner.credits
  exercise(g.play(add(g, 'jailbreak')), pass)
  assert.equal(g.runner.credits, balance + slipstreamCredits)
})

test('Workbench ignores non-programs and pays after the first program is installed', () => {
  const g = finale('stolen')
  install(g, 'daily_casts')
  assert.deepEqual(systems(g).used, [])
  const hand = g.runner.hand.length
  const makler = add(g, 'makler')
  g.runner.credits = makler.card.cost!
  exercise(g.install(makler), pass)
  assert.equal(makler.zone, 'installed')
  assert.equal(g.runner.credits, workbenchCredits)
  assert.equal(g.runner.hand.length, hand + 1)
  assert.deepEqual(systems(g).used, ['workbench'])
  install(g, 'unity')
  assert.equal(g.runner.credits, workbenchCredits)
  assert.equal(g.runner.hand.length, hand + 1)
})

test('Corp Workbench charges on any Runner install, while a successful run cancels Slipstream’s end payment', () => {
  const g = finale('lost')
  const before = g.corp.credits
  install(g, 'palisade', 'hq')
  assert.deepEqual(systems(g).used, [])
  install(g, 'daily_casts')
  install(g, 'makler')
  assert.deepEqual(systems(g).used, ['workbench'])
  assert.equal(g.corp.credits, before + workbenchCredits)
  assert.equal(systems(g).endCredits?.slipstream, slipstreamPayout)
  nextTurn(g)
  assert.equal(g.corp.credits, before + workbenchCredits + slipstreamPayout)
  nextTurn(g)
  const balance = g.corp.credits
  const bench = g.servers.flatMap(s => s.root).find(p => p.id === 'heist_upgrade_workbench')!
  exercise(g.trashMany([bench], 'runner', 'faceup'))
  install(g, 'unity')
  exercise(g.makeRun('archives'), pass)
  assert.equal(systems(g).endCredits?.slipstream, 0)
  nextTurn(g)
  assert.equal(g.corp.credits, balance)
})
