import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import type { Match as Game } from '../../engine.ts'
import type { Decision } from '../../engine/api.ts'
import { eSub, grantSub } from '../../engine/cards/shared/ice.ts'
import { answerQuestion, restoreQuestion } from '../../engine/effects.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { createRun } from '../../engine/state.ts'
import { archiveStep, expandArchive, readStored } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import { add, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

const table: Match = {
  id: 'abilities', title: 'Printed rules', seed: 'rules', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
}

function resume(game: Game) {
  const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const base = expandArchive(readStored(bytes), 0)
  assert.doesNotMatch(JSON.stringify(base.state.engine), /"\$rule"|"subset"/)
  const restored = restorePosition(base, table)
  assert.deepEqual(restored.menu(), game.menu())
  return restored
}

test('two copies of a variable instruction remain independently breakable alongside a granted subroutine', () => {
  const game = deal(table)
  const ice = live(game, 'envelopment', 'rd')
  const breaker = install(game, 'cleaver')
  game.active = 'runner'
  game.run = createRun('rd', { ice, phase: 'encounter-ice', position: 1 })
  game.run.subs = game.subs(ice).map(s => new EncounterRow(s))
  grantSub(game, ice, eSub)
  const first = game.breakSubs(breaker, 2).next()
  assert.ok(!first.done)
  const second = answerQuestion(first.value, 1)
  assert.ok(!second.done)
  Reflect.set(game, 'current', second.value)
  game.transcript.endStep()

  const restored = resume(game)
  const { subs, gainedSubs } = restored.run!
  assert.equal((subs[0] as EncounterRow).instruction, (subs[1] as EncounterRow).instruction)
  assert.equal(subs[0].broken, false)
  assert.equal(subs[1].by, restored.rig[0])
  assert.equal(gainedSubs![ice.uid][0], eSub)
  assert.equal((subs.at(-1) as EncounterRow).instruction, eSub)
  const decision: Decision = Reflect.get(restored, 'current')
  const granted = decision.options.findIndex(a => a.subIndex === subs.length - 1)
  assert.ok(granted >= 0)
  const result = answerQuestion(decision, granted)
  assert.ok(result.done)
  assert.deepEqual(subs.map(s => s.broken), [false, true, false, false, false, true])
})

test('a resumed turn-start order keeps the offered triggers and can enable another matched ability', () => {
  const game = deal(table)
  const charlotte = live(game, 'charlotte_cacador')
  live(game, 'la_costa_grid', charlotte.server)
  live(game, 'clearinghouse').counters.advancement = 2
  live(game, 'csr_campaign')
  step(game, 'keep')
  step(game, 'keep')
  while (!game.project('corp').reaction?.order) step(game, 'continue')
  // A timing change applies to future windows. The open picker must not
  // acquire Charlotte until La Costa has actually advanced it.
  game.manualWindows.corp = true
  const { base } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const unavailable = structuredClone(base)
  const queue = unavailable.state.engine!.resolution.facts!.reactions as { list: { $array: { trigger: string }[] } }
  queue.list.$array[0].trigger = 'retired'
  assert.throws(() => restorePosition(unavailable, table), /Missing printed ability/)
  const restored = resume(game)
  const actions = () => restored.project('corp').actions
  assert.deepEqual(actions().map(a => a.id), ['la_costa_grid', 'clearinghouse', 'csr_campaign'])
  restored.apply('corp', actions()[0].key)
  restored.apply('corp', actions().find(a => a.card === charlotte.uid)!.key)
  assert.deepEqual(actions().map(a => a.id), ['charlotte_cacador', 'clearinghouse', 'csr_campaign'])
})

test('an interrupted draw keeps its saved amount and resolves before the next HQ selection', () => {
  const game = deal(table)
  identity(game, 'the_zwicky_group_invisible_hands')
  const review = add(game, 'hansei_review')
  start(game)
  step(game, 'play', review)

  // Model a prior edition with a two-card draw already owed when Zwicky
  // interrupted. Hansei Review's selection must include the newly drawn cards.
  const pending = game.pendingEffects()
  const trash = pending.findIndex(e => 'do' in e.intent && e.intent.do === 'trash-from-hq')
  assert.ok(trash > 0)
  const draw = { card: 'predictive_planogram', do: 'draw', side: 'corp', amount: 2 } as const
  pending.splice(trash, 0, { intent: draw, data: { g: game } })
  const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const base = expandArchive(readStored(bytes), 0)
  const effects = base.state.engine!.resolution.during?.effects
  assert.deepEqual(effects?.map(e => e.do), ['draw', 'trash-from-hq'])
  const restored = restorePosition(base, table)
  const drawn = restored.corp.deck[0]
  const decline = restored.project('corp').actions.find(a => a.pickPurpose === 'draw' && a.answer === false)!
  restored.apply('corp', decline.key)
  assert.equal(restored.corp.hand.length, game.corp.hand.length + 2)
  const select = restored.project('corp').actions.find(a => a.card === drawn.uid)!
  restored.apply('corp', select.key)
  assert.ok(restored.corp.discard.includes(drawn))

  for (const incompatible of [{ side: 'runner' }, { amount: -1 }, { card: 'hansei_review' }] as const) {
    effects![0] = { ...draw, ...incompatible }
    assert.throws(() => restorePosition(base, table), /Unknown pending effect/)
  }
})

test('a pending advancement must have its operands before reopening the decision', () => {
  const g = deal(table)
  const p = add(g, 'focus_group', 'discard')
  const target = install(g, 'cleaver')
  const intent = { card: 'focus_group', do: 'place-advancement', amount: 'variable' } as const
  const reopen = (data: object) => restoreQuestion([...g.pendingEffects(), { intent, data }])
  assert.doesNotThrow(() => reopen({ g, p, target, amount: 2 }))
  for (const amount of [undefined, -1, 1.5])
    assert.throws(() => reopen({ g, p, target, amount }), /Invalid variable instruction amount/)
  assert.throws(() => reopen({ g, p, amount: 2 }), /Missing card for printed instruction/)
  assert.throws(() => reopen({ g, target, amount: 2 }), /Missing card for printed instruction/)

  // A numeric instruction from a previous printing still requires a target.
  const old = { card: 'vasilisa', do: 'place-advancement', amount: 2 } as const
  const source = live(g, 'vasilisa', 'rd')
  assert.throws(() => restoreQuestion([...g.pendingEffects(), { intent: old, data: { g, p: source } }]),
    /Missing card for printed instruction/)
})
