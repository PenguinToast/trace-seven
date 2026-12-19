import assert from 'node:assert/strict'
import test from 'node:test'
import { eventCursor } from '../../engine/eventWindow.ts'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { branch } from '../../ai/simulation/position.ts'
import { worlds } from '../../bench/neural/worlds.ts'
import { waitForRun } from '../../bench/neural/planning.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { idOf, type Puzzle } from '../../puzzles/types.ts'
import type { Action, Side } from '../../types.ts'
import { exercise, pass } from '../rulings/corpRulingsHelpers.ts'

const corp = decks['starter-corp'], runner = decks['starter-runner']

function position(side: Side, setup: Pick<Puzzle, 'servers' | 'rig'> & { hand?: string[]; grip?: string[] }) {
  const puzzle: Puzzle = {
    id: 'world', title: 'World', side, clicks: 3, difficulty: 1, art: '', insight: '', hints: ['', ''],
    target: { kind: 'points' }, servers: setup.servers, rig: setup.rig,
    corp: { identity: corp.identity, credits: 9, deck: ['hedge_fund', 'hedge_fund'], hand: setup.hand },
    runner: { identity: runner.identity, credits: 6, hand: setup.grip ?? ['sure_gamble'], deck: ['overclock'] },
  }
  const pair = puzzleDecks(puzzle)
  const g = new Match('world-fixture', { ...pair.corp, format: 'open' }, { ...pair.runner, format: 'open' },
    undefined, { position: puzzle, restore() {} })
  function sample() {
    const view = g.project(g.actingSeat)
    const list = (view.side === 'corp' ? pair.runner : pair.corp).cards
    const x = observeDecision(view, 2, {}, list)
    const draws = worlds(x, list, 4)
    assert.equal(draws.length, 4)
    const copy = branch(x, draws[0])
    assert.ok(copy)
    return { view, x, draws, copy }
  }
  return { g, sample }
}

function play(g: Match, kind: Action['kind'], id?: string, server?: string) {
  const v = g.project(g.actingSeat)
  const a = v.actions.find(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
  assert.ok(a, JSON.stringify(v.actions))
  g.apply(v.side, a.key)
}

test('Open-list search restores The Artist’s independent uses even when both display labels coincide', () => {
  const { g, sample } = position('runner', { rig: ['the_artist'], grip: ['cleaver', 'unity'] })
  function check(expected: boolean[]) {
    const { x, draws } = sample()
    const limits = x.v.rig[0].turnLimits!
    assert.deepEqual(limits.map(t => t.used), expected)
    for (const t of limits) t.label = 'Translated ability'
    const copy = branch(x, draws[0])
    assert.ok(copy)
    assert.deepEqual(copy.synthetic.rig[0].turnLimits?.map(t => t.used), expected)
    // Even a partial vector of unused limits can leave the menu unchanged.
    limits.shift()
    assert.equal(branch(x, draws[0]), undefined)
  }
  check([false, false])
  const install = g.project('runner').actions.find(a => a.abilityMode === 'install')
  assert.ok(install)
  g.apply('runner', install.key)
  play(g, 'select', 'cleaver')
  check([false, true])
  play(g, 'ability', 'the_artist')
  check([true, true])
})

test('Mitosis locks both installs this turn and leaves legal hidden assets behind next turn', () => {
  const { g, sample } = position('corp', { hand: ['mitosis', 'nico_campaign', 'spin_doctor'] })
  play(g, 'play', 'mitosis')
  play(g, 'select', 'nico_campaign')
  play(g, 'select', 'spin_doctor')
  const locked = sample()
  const { synthetic } = locked.copy
  const roots = synthetic.servers.flatMap(s => s.root)
  assert.equal(roots.length, 2)
  assert.deepEqual(synthetic.choices?.map(t => t.card), roots.map(f => f.uid))
  assert.ok(!synthetic.actions.some(a => a.kind === 'rez'))
  const choices = locked.x.v.choices!
  for (const choice of choices) {
    choice.effect = 'Localized reminder'
    delete choice.effectMessage
  }
  choices.reverse()
  for (const world of locked.draws) {
    const restored = branch(locked.x, world)
    assert.ok(restored)
    assert.ok(!restored.synthetic.actions.some(a => a.kind === 'rez'))
  }
  choices[0].source = 'missing'
  assert.equal(branch(locked.x, locked.draws[0]), undefined)
  play(g, 'credit')
  play(g, 'end-turn')
  const { view, draws } = sample()
  assert.equal(view.side, 'runner')
  assert.ok(view.servers.flatMap(s => s.root).every(f => !f.id && f.counters?.advancement === 2))
  for (const w of draws) {
    const names = w.puzzle.servers!.flatMap(s => s.root ?? []).map(idOf)
    assert.deepEqual(names.sort(), ['nico_campaign', 'spin_doctor'])
  }
})

test('Hush suppresses remote Palisade strength but preserves its printed subroutine in either seat’s search', () => {
  for (const side of ['corp', 'runner'] as const) {
    const { sample } = position(side, {
      servers: [{ id: 'remote1', ice: [{ id: 'palisade', hosted: ['hush'] }], root: ['offworld_office'] }],
    })
    const { view, copy } = sample()
    const ice = view.servers.at(-1)!.ice[0], simulated = copy.synthetic.servers.at(-1)!.ice[0]
    assert.equal(ice.strength, 2)
    assert.equal(simulated.strength, ice.strength)
    assert.equal(simulated.hosted?.[0].suppressesHost, true)
    assert.equal(ice.subs?.length, 1)
    assert.deepEqual(simulated.subs, ice.subs)
  }
})

test('Klevetnik persists through Corp turn without a second payout and expires before Daily Casts pays', () => {
  const { g, sample } = position('runner', {
    rig: [{ id: 'daily_casts', counters: { credit: 8 } }],
    servers: [{ id: 'hq', ice: [{ id: 'klevetnik', rezzed: false }] }],
  })
  play(g, 'run', undefined, 'hq')
  play(g, 'rez', 'klevetnik')
  play(g, 'select', 'daily_casts')
  play(g, 'continue')
  const { x, draws, copy } = sample()
  assert.equal(copy.synthetic.runner.credits, 8)
  assert.deepEqual(copy.synthetic.rig[0].suppressed, { source: 'klevetnik', until: 'nextCorpTurn' })
  assert.equal(copy.synthetic.choices?.[0].card, copy.synthetic.rig[0].uid)
  const choice = x.v.choices![0]
  choice.effect = ''
  delete choice.effectMessage
  for (const world of draws)
    assert.deepEqual(branch(x, world)?.synthetic.rig[0].suppressed, copy.synthetic.rig[0].suppressed)
  assert.equal(branch({ ...x, v: { ...x.v, choices: undefined } }, draws[0]), undefined)
  play(g, 'credit')
  play(g, 'credit')
  play(g, 'end-turn')
  const next = sample().copy
  assert.deepEqual(next.synthetic.rig[0].suppressed, { source: 'klevetnik', until: 'corpTurn' })
  for (let i = 0; i < 3; i++) play(next.g, 'credit')
  play(next.g, 'end-turn')
  const v = next.g.project('runner')
  assert.ok(!v.rig[0].suppressed)
  assert.equal(v.runner.credits, next.synthetic.runner.credits + 2)
  assert.equal(v.rig[0].counters?.credit, 6)
})

function opening(side: Side) {
  const g = new Match('open-list-search', corp, runner)
  const m = { corp: {}, runner: {} }
  for (let i = 0; i < 50; i++) {
    const seat = g.actingSeat, v = g.project(seat)
    if (seat === side && v.phase === 'action') return g
    g.apply(seat, choose(v, 2, m[seat]))
  }
  throw Error('No opening action window')
}

test('Route planning saves its turn budget through setup and spends it on a run or last click', () => {
  const v = opening('runner').project('runner')
  const click = v.actions.find(a => a.kind === 'credit')!
  const run = v.actions.find(a => a.kind === 'run')!
  assert.ok(click && run)
  assert.equal(waitForRun(v, click), true)
  assert.equal(waitForRun(v, run), false)
  assert.equal(waitForRun(v, { ...click, kind: 'ability', runTargets: ['rd'] }), false)
  assert.equal(waitForRun({ ...v, runner: { ...v.runner, clicks: 1 } }, click), false)
  const c = opening('corp').project('corp')
  assert.equal(waitForRun(c, c.actions.find(a => a.kind === 'credit')!), false)
})

test('Both seats sample only the registered copies and respect partial R&D and hand disclosures', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = opening(side), rival = side === 'corp' ? 'runner' : 'corp'
    const list = side === 'corp' ? runner.cards : corp.cards
    const view = g.project(side)
    const title = g[rival].hand[0].id
    const top = [g.corp.deck[0].id, '', g.corp.deck[2].id]
    const memory: Memory = { revealed: { side, top, size: view.corp.deck, cursor: eventCursor(view),
      hand: [title], handSize: view[rival].hand.length } }
    const x = observeDecision(view, 2, memory, list)
    const draws = worlds(x, list, 5)
    assert.equal(draws.length, 5)
    const stack = { side, cursor: eventCursor(view), size: view.runner.deck,
      top: g.runner.deck.slice(0, 2).map(p => p.id) }
    const reserved = worlds(x, list, 5, 0, stack)
    assert.equal(reserved.length, 5)
    for (const w of reserved) {
      assert.deepEqual(w.puzzle.runner.deck!.slice(0, 2), stack.top)
      assert.deepEqual(w.runner.cards, runner.cards)
    }
    assert.equal(worlds(x, list, 5, 0, { ...stack, side: rival }).length, 0)
    assert.deepEqual(draws.slice(2).map(w => w.puzzle), worlds(x, list, 3, 2).map(w => w.puzzle))
    for (const w of draws) {
      assert.deepEqual(w.corp.cards, corp.cards)
      assert.deepEqual(w.runner.cards, runner.cards)
      assert.deepEqual(Object.keys(w.corp.cards), Object.keys(draws[0].corp.cards))
      assert.deepEqual(Object.keys(w.runner.cards), Object.keys(draws[0].runner.cards))
      assert.ok(w.puzzle[rival].hand?.includes(title))
      assert.equal(w.puzzle.corp.deck![0], top[0])
      assert.equal(w.puzzle.corp.deck![2], top[2])
      const simulated = branch(x, w)
      assert.ok(simulated)
      assert.ok(view.actions.every(a => simulated.resolve(a)))
      assert.equal(simulated.g.corp.deck[2].id, top[2])
      assert.deepEqual(simulated.mem.revealed?.top, top)
      assert.deepEqual(simulated.g.project(rival).decklist, list)
    }
    // Preserve all disclosed positions while changing the private order.
    const tail = g.corp.deck.splice(3).reverse()
    g.corp.deck.push(...tail)
    g.runner.deck.reverse()
    g[rival].hand.reverse()
    const next = observeDecision(g.project(side), 2, structuredClone(memory), list)
    assert.deepEqual(worlds(next, list, 5).map(w => w.puzzle), draws.map(w => w.puzzle))
    memory.revealed!.top = ['sure_gamble']
    assert.deepEqual(worlds(x, list, 1), [])
  }
})

test('A disclosed ice stays in place through sampling, and incompatible action windows are rejected', () => {
  const g = opening('runner')
  const ice = g.corp.deck.find(p => p.card.type === 'ice')!
  exercise(g.install(ice, 'hq', Infinity), pass)
  ice.marks.runnerSeen = 1
  const v = g.project('runner')
  const f = v.servers[0].ice.at(-1)!
  assert.equal(f.seenId, ice.id)
  assert.ok(!f.id)
  const x = observeDecision(v, 2, {}, corp.cards)
  const deals = worlds(x, corp.cards, 6)
  assert.ok(deals.length)
  for (const w of deals) assert.equal(idOf(w.puzzle.servers![0].ice!.at(-1)!), ice.id)
  const bad = { ...x, v: { ...v, actions: [] } }
  assert.equal(branch(bad, deals[0]), undefined)
  assert.deepEqual(worlds(observeDecision(g.project('omni'), 2, {}, corp.cards), corp.cards, 1), [])
})
