import assert from 'node:assert/strict'
import test from 'node:test'
import { observeDecision, type Memory } from '../../ai/memory.ts'
import { cards, decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { start } from '../../tests/rulings/corpRulingsHelpers.ts'
import type { View } from '../../types.ts'
import { encode } from './encode2.ts'
import { describe } from './hypotheses.ts'
import { plannedPick } from './planning.ts'
import { play, setup } from './sim.ts'
import { observeStack, stackMatches } from './stackMemory.ts'
import { seatEvidence, trainingBranch, worlds } from './worlds.ts'

const corp = decks['starter-corp'], runner = decks['starter-runner']
const prints = Object.keys(cards).sort()
const names = (board: number[][], zone: number) =>
  board.filter(row => row[1] === zone).map(row => prints[row[0] - 1])

function opening() {
  const game = new Match('training-history', corp, runner, undefined, undefined, false, undefined, undefined, 'headless')
  start(game)
  assert.equal(game.actingSeat, 'corp')
  return game
}

function training(v: View) {
  const x = observeDecision(v, 'hard', {}, runner.cards)
  const stack = observeStack(v)
  const samples = worlds(x, runner.cards, 2, 0, stack).map(world => world.puzzle)
  return { stack, samples, observation: encode(v, runner.cards, x.m),
    description: describe(x, runner.cards, new Map(), stack) }
}

test('Private looks condition the same training features and worlds with changed, trimmed or absent captions', () => {
  const game = opening()
  const other = game.project('runner')
  const top = game.runner.deck.slice(0, 2)
  game.lookAtTop('runner', top, { side: 'corp' })
  game.lookAtTop('corp', game.corp.deck.slice(0, 2))
  const seat = game.project('corp')
  const expected = training(seat)
  assert.deepEqual(expected.stack.top, top.map(p => p.id))
  assert.deepEqual(names(expected.description.board, 28), expected.stack.top)
  assert.deepEqual(names(expected.observation.board, 19), game.corp.deck.slice(0, 2).map(p => p.id))
  assert.ok(!expected.description.slots.some(row => row[0] === 4 || row[0] === 5))
  assert.equal(expected.samples.length, 2)
  for (const sample of expected.samples)
    assert.deepEqual(sample.runner.deck!.slice(0, 2), expected.stack.top)
  for (const view of [
    { ...seat, log: seat.log.map(() => 'Runner shuffles the stack'),
      logMessages: seat.logMessages?.map(m => ({ ...m, raw: 'Corp shuffles R&D' })) },
    { ...seat, log: seat.log.slice(-1), logMessages: seat.logMessages?.slice(-1) },
    { ...seat, log: [], logMessages: undefined, logCount: undefined,
      events: seat.events?.map(e => ({ ...e, at: 0, offset: undefined })) },
  ]) assert.deepEqual(training(view), expected)

  const waiting = game.project('runner')
  assert.equal(waiting.eventCount, other.eventCount)
  assert.deepEqual(waiting.events, other.events)
  // The same ordinal in the other seat's stream can describe entirely
  // different private information. It cannot authorize the Corp's stack.
  game.lookAtTop('corp', game.corp.deck.slice(0, 1), { side: 'runner' })
  game.lookAtTop('corp', game.corp.deck.slice(0, 2), { side: 'runner' })
  const aligned = game.project('runner')
  assert.equal(aligned.eventCount, seat.eventCount)
  assert.deepEqual(observeStack(aligned).top, [])
  assert.equal(stackMatches(aligned, expected.stack), false)
  assert.deepEqual(observeStack(aligned, expected.stack).top, [])
  assert.deepEqual(training(game.project('corp')), expected)
})

test('Full training and sampled worlds follow their own seat transcripts when display history is missing or misleading', () => {
  const game = opening()
  game.lookAtTop('runner', game.runner.deck.slice(0, 2), { side: 'corp' })
  game.lookAtTop('corp', game.corp.deck.slice(0, 2))
  const corpView = game.project('corp'), runnerView = game.project('runner')
  const missing = { ...corpView, events: undefined, eventCount: undefined, log: [], logMessages: undefined }
  const v = seatEvidence(game, missing)
  assert.deepEqual(training(v), training(corpView))
  assert.equal(missing.events, undefined)
  const misleading = { ...runnerView, events: corpView.events, eventCount: corpView.eventCount }
  assert.deepEqual(observeStack(seatEvidence(game, misleading)), observeStack(runnerView))
  assert.deepEqual(observeStack(seatEvidence(game, misleading)).top, [])
  assert.throws(() => seatEvidence(game, game.project('omni')), /playing seat/)
  const x = observeDecision(v, 'hard', {}, runner.cards)
  const [world] = worlds(x, runner.cards, 2, 0, observeStack(v))
  assert.ok(world)
  const start = trainingBranch(x, world)
  assert.ok(start)
  const own = start.g.transcript.eventWindow('corp')
  assert.deepEqual(start.synthetic.events, own.events)
  assert.equal(start.mem.revealed?.cursor.eventCount, own.eventCount)
  assert.deepEqual(start.mem.revealed?.top, x.m.revealed?.top)
  assert.notEqual(start.mem.revealed?.cursor, x.m.revealed?.cursor)
})

test('The full encoder and belief sampler skip projected history, prompts and disabled explanations', () => {
  const game = opening()
  game.lookAtTop('runner', game.runner.deck.slice(0, 2), { side: 'corp' })
  const seat = game.project('corp'), expected = training(seat)
  function guard<T extends object>(obj: T, keys: readonly (keyof T & string)[]) {
    for (const field of keys) Object.defineProperty(obj, field, { enumerable: true, configurable: true,
      get() { throw Error('Read display field ' + field) } })
  }
  const display = ['log', 'logMessages', 'logCount', 'prompt', 'promptMessage',
    'pickHint', 'pickHintMessage', 'unavailable', 'nextUnavailable', 'prohibitedRuns'] as const
  guard(seat, [...display, 'eventCount', 'events'])
  const evidence = seatEvidence(game, seat)
  assert.deepEqual(evidence.log, [])
  guard(evidence, display)
  evidence.actions = evidence.actions.map(a => {
    const action = { ...a }
    guard(action, ['label', 'message', 'labelMessage', 'costExplanation', 'triggerText', 'triggerMessage',
      'terms', 'pickVerb', 'pickVerbMessage'])
    return action
  })
  assert.deepEqual(training(evidence), expected)
})

test('Hybrid search distinguishes optional cycles by source and visible progress across wording changes', () => {
  const game = opening(), m: Memory = {}
  function visit(i: number, uid?: string, power = 0) {
    const v = game.project('corp')
    v.phase = 'choice'
    v.prompt = 'Question ' + i
    v.actions = [true, false].map(answer => ({ kind: 'choice', answer, pickPurpose: 'optional',
      label: String(i) + answer, key: 'offer' + i + answer }))
    v.focus = uid ? { uid, counters: { power }, title: 'Title ' + i } : undefined
    v.servers[0].label = 'Server ' + i
    v.effectChoices = { step: 1, rows: [{ mode: 'confirm', taken: 0, label: 'Choice ' + i }] }
    const x = observeDecision(v, 'hard', m, runner.cards)
    const result = plannedPick(x, { action: v.actions[0], score: 1, reason: 'test' }, m)
    assert.ok(v.actions.includes(result.action))
    assert.equal(v.prompt, 'Question ' + i)
    return result.action.answer
  }
  assert.deepEqual([visit(0), visit(1), visit(2)], [true, true, true])
  assert.deepEqual([visit(3, 'a'), visit(4, 'b'), visit(5, 'a'), visit(6, 'a', 1), visit(7, 'a')],
    [true, true, true, true, false])
})

test('Packed full-policy inputs retain private evidence without projected events', () => {
  const make = setup({ seed: 'history', pool: 'starter', games: 1, parallel: 1, workers: 1, shard: 0,
    maxSteps: 36, version: 2, headless: true, manual: false })
  const job = { corp: 'net', runner: 'net', index: 0 } as const
  function row(look: boolean, strip: boolean) {
    const state = make(job.index), { game } = state
    start(game)
    if (look) game.lookAtTop('corp', game.corp.deck.slice(0, 2))
    if (strip) {
      const project = game.project.bind(game)
      game.project = (...args) => ({ ...project(...args), events: undefined, eventCount: undefined,
        log: [], logMessages: undefined, logCount: undefined })
    }
    const first = play(() => state, job, 1).next()
    assert.ok(!first.done && 'row' in first.value && first.value.side === 'corp')
    return first.value.row
  }
  const ordinary = row(true, false)
  assert.notDeepEqual(ordinary, row(false, false))
  assert.deepEqual(row(true, true), ordinary)
})

test('Silent movement invalidates stale belief inputs before the next observation, even at unchanged sizes', () => {
  const game = opening()
  game.lookAtTop('runner', game.runner.deck.slice(0, 2), { side: 'corp' })
  game.lookAtTop('corp', game.corp.deck.slice(0, 2))
  const before = game.project('corp')
  const memory: Memory = {}
  observeDecision(before, 'hard', memory, runner.cards)
  const prior = observeStack(before)
  assert.equal(prior.top.length, 2)
  assert.equal(names(encode(before, runner.cards, memory).board, 19).length, 2)

  game.shuffle('runner')
  const after = game.project('corp')
  assert.equal(after.logCount, before.logCount)
  assert.equal(after.eventCount, before.eventCount! + 1)
  assert.equal(after.runner.deck, before.runner.deck)
  // Stale R&D evidence must wait until this seat consumes the movement.
  assert.deepEqual(names(encode(after, runner.cards, memory).board, 19), [])
  const x = observeDecision(after, 'hard', memory, runner.cards)
  assert.throws(() => describe(x, runner.cards, new Map(), prior), /Stale stack/)
  assert.deepEqual(worlds(x, runner.cards, 2, 0, prior), [])
  const fresh = observeStack(after, prior)
  assert.deepEqual(observeStack(after, fresh), fresh)
  const d = describe(x, runner.cards, new Map(), fresh)
  assert.deepEqual(names(d.board, 28), [])
  assert.equal(names(d.board, 19).length, 2)
  assert.deepEqual(d.slots.filter(row => row[0] >= 4).map(row => row[0]), [5])

  game.shuffle('corp')
  const now = game.project('corp')
  // Retain only the unrelated R&D shuffle, losing the stack movement.
  const gap = { ...now, events: now.events!.slice(-1) }
  assert.equal(gap.logCount, before.logCount)
  assert.equal(gap.eventCount, before.eventCount! + 2)
  const expired = observeStack(gap, prior)
  assert.deepEqual(expired.top, [])
  const next = describe(observeDecision(gap, 'hard', memory, runner.cards), runner.cards, new Map(), expired)
  assert.deepEqual(next.slots.filter(row => row[0] >= 4).map(row => row[0]), [4, 5])
  assert.deepEqual(observeStack(before, expired).top, [])
})

test('Silent transfers expose only a linked public reveal to the opposing hand encoder', () => {
  const game = opening()
  const [shown, hidden] = game.runner.deck
  game.revealCards('runner', [shown])
  const revealed = game.project('corp')
  game.move(shown, 'hand')
  game.move(hidden, 'hand')
  const v = game.project('corp')
  assert.equal(v.logCount, revealed.logCount)
  assert.equal(v.eventCount, revealed.eventCount! + 2)
  const [first, second] = v.events!.slice(-2)
  assert.ok(first.kind === 'transfer' && first.revealEvent === revealed.eventCount)
  assert.ok(second.kind === 'transfer' && !second.revealEvent)
  assert.ok(!first.handUid && !second.handUid && v.runner.hand.every(f => !f.id))
  const linked = training({ ...v, log: [], logMessages: undefined, logCount: undefined })
  assert.deepEqual(training(seatEvidence(game, { ...v, events: [second], eventCount: 1 })), linked)
  assert.deepEqual(names(linked.observation.board, 20), [shown.id])
  assert.equal(linked.description.slots.filter(row => row[0] === 3).length, v.runner.hand.length - 1)
  // Replay an expanded seat window. Another public reveal now sits
  // immediately before the transfer, with the same display position.
  // Only the ordinal of the original reveal identifies the card in grip.
  const original = revealed.events!.at(-1)
  assert.ok(original?.kind === 'reveal')
  const other = game.runner.deck.find(p => p.id !== shown.id)!
  const intervening = { ...original, ids: [other.id] }
  const events = [original, intervening, first, second].map(e => ({ ...e, at: 0, offset: undefined }))
  const expanded = { ...v, log: [], logMessages: undefined, logCount: undefined,
    eventCount: v.eventCount! + 1, events }
  const after = training(expanded)
  assert.deepEqual(after.observation, linked.observation)
  assert.deepEqual(after.samples, linked.samples)
  assert.equal(after.samples.length, 2)
  for (const sample of after.samples) assert.ok(sample.runner.hand!.includes(shown.id))
  assert.deepEqual(names(after.description.board, 20), [shown.id])
  // Expire the cause but keep the nearer reveal. Falling back to the
  // adjacent event would now put a different card in a hidden hand.
  const clipped = training({ ...expanded, events: events.slice(1) })
  assert.deepEqual(names(clipped.observation.board, 20), [])
  assert.equal(clipped.description.slots.filter(row => row[0] === 3).length, v.runner.hand.length)
})

test('The run audit can read a seat event window without projecting any log lines', () => {
  const game = opening()
  const top = game.runner.deck.slice(0, 2)
  game.lookAtTop('runner', top, { side: 'corp' })
  const corpView = game.project('corp'), runnerView = game.project('runner')
  game.transcript.project = () => { throw Error('No display history needed') }
  const corpEvents = game.transcript.eventWindow('corp')
  const runnerEvents = game.transcript.eventWindow('runner')
  assert.deepEqual(corpEvents, { eventCount: corpView.eventCount, events: corpView.events ?? [] })
  assert.deepEqual(runnerEvents, { eventCount: runnerView.eventCount, events: runnerView.events ?? [] })
  assert.ok(corpEvents.events.some(e => e.kind === 'look' && e.deck === 'runner'))
  assert.ok(!runnerEvents.events.some(e => e.kind === 'look' && e.deck === 'runner'))
  corpEvents.events.length = 0
  assert.deepEqual(game.transcript.eventWindow('corp').events, corpView.events)
  assert.throws(() => game.transcript.eventWindow('omni' as never), /playing seat/)
})
