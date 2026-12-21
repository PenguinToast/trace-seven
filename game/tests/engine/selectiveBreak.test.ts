import { reopen, save } from './restore.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { context } from '../../ai/context.ts'
import { breakCost as estimatedBreakCost } from '../../ai/encounters.ts'
import { breakerChoice } from '../../ai/runner/encounter.ts'
import { InvalidBreak } from '../../engine/breakers.ts'
import { moveMessage, playedMove, validPlaybackMove } from '../../engine/playbackMove.ts'
import { cardMention, cardName, english } from '../../engine/messages.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { captionCause } from '../../engine/recordedLinks.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'
import type { Action, Side } from '../../types.ts'

function position(ice: string, rig: Slot[], { shackleton = false, credits = 10, duringRun = '', interrupt = false, archived = false } = {}) {
  const start = findPuzzle('pressure-test')!
  const p: Puzzle = {
    ...start,
    clicks: 3,
    rig,
    servers: [{ id: 'hq', ice: interrupt ? [ice, 'interrupt_0'] : [ice],
      root: shackleton ? [{ id: 'shackleton_grid', rezzed: true }]
        : interrupt ? [{ id: 'midway_station_grid', rezzed: true }] : [] }],
    runner: { ...start.runner, credits, ...(duringRun && {
      identity: 'arissana_rocha_nahu_street_artist', hand: [duringRun],
    }) },
  }
  const { corp, runner } = puzzleDecks(p)
  const g = new Match('selective-break', corp, runner, undefined,
    archived ? { ...p, replay: true, solutionPool: 8, solutionVersion: 10 } : p)
  if (shackleton) {
    g.apply('corp', 'stop/encounter-ice/able')
    g.apply('runner', key(g, (a) => a.kind === 'play' && a.id === 'overclock'))
    g.apply('runner', key(g, (a) => a.label === 'HQ'))
  } else g.apply('runner', key(g, (a) => a.kind === 'run' && a.server === 'hq'))
  if (duringRun) {
    g.apply('runner', key(g, a => a.kind === 'continue'))
    g.apply('runner', key(g, a => a.id === p.runner.identity))
    g.apply('runner', key(g, a => a.id === duringRun))
  }
  if (interrupt) {
    g.apply('runner', key(g, a => a.kind === 'continue'))
    g.apply('runner', key(g, a => a.kind === 'continue'))
    assert.equal(g.run!.ice!.id, ice)
    assert.equal(g.run!.flags.breakTax, 2)
  }
  assert.equal(g.project('runner').phase, 'encounter-ice')
  return g
}

function key(g: Match, match: (a: Action) => boolean, side: Side = 'runner') {
  const a = g.project(side).actions.find(match)
  assert.ok(a)
  return a.key
}

function select(g: Match, subs: number[], id?: string) {
  const a = g.project('runner').actions.find((a) => a.breakQuote && (!id || a.id === id))!
  return g.apply('runner', a.key, { breakPlan: { ice: a.breakQuote!.ice, subs } })
}

function spendOverclock(g: Match, amount: number) {
  assert.equal(g.project('runner').funding?.warning, 'shackleton_grid')
  g.apply('runner', key(g, a => a.mode === amount))
}

const breaks = (g: Match, side: Side) =>
  g.project(side).events?.flatMap(e => e.kind === 'run' && e.break ? [e.break] : []) ?? []

const boosts = (g: Match, side: Side) =>
  g.project(side).events?.flatMap(e => e.kind === 'run' && e.boost ? [e.boost] : []) ?? []

test('An icebreaker that gains enough strength mid-activation can resume its optional break and full-break reaction', () => {
  for (const [id, ice] of [['mkultra', 'neural_katana'], ['black_orchestra', 'lotus_field'], ['paperclip', 'wall_of_static']]) {
    let g = position(ice, [id, 'hippo'])
    const before = g.runner.credits
    g.apply('runner', key(g, a => a.id === id && a.dynamic === 'pump'))
    if (id === 'paperclip') {
      const amount = key(g, a => a.mode === 2)
      g = reopen(g)
      g.apply('runner', amount)
    }
    const paid = before - (id === 'paperclip' ? 2 : 3)
    const done = key(g, a => a.mode === 'done')
    let resume!: ReturnType<typeof save>
    assert.doesNotThrow(() => { resume = save(g) }, /Invalid priority progress at interruption/,
      id + ' must be able to save the row choice after gaining strength')
    const skip = resume()
    skip.apply('runner', done)
    assert.equal(skip.runner.credits, paid)
    assert.equal(breaks(skip, 'runner').length, 0)

    const row = key(g, a => a.subIndex === 0)
    const restored = resume()
    for (const game of [g, restored]) {
      game.apply('runner', row)
      assert.equal(game.runner.credits, paid)
      assert.equal(game.run!.subs[0].by?.id, id)
      assert.deepEqual(breaks(game, 'corp').at(-1)?.indices, [0])
    }
    const trash = key(g, a => a.answer === true)
    const reaction = reopen(restored)
    const target = reaction.run!.ice!
    reaction.apply('runner', trash)
    assert.equal(target.zone, 'discard')
    g.apply('runner', trash)
    assert.deepEqual(reaction.frame(), g.frame())
  }
})

test('A combined breaker already at strength can spend its last credits once and resume the break', () => {
  for (const [id, ice] of [['mkultra', 'rototurret'], ['black_orchestra', 'yagura'], ['paperclip', 'vanilla']]) {
    const price = id === 'paperclip' ? 4 : 6
    let g = position(ice, [id], { interrupt: true, credits: price })
    g.apply('runner', key(g, a => a.id === id && !!a.breakCount && a.creditCost === price))
    if (id === 'paperclip') {
      g = reopen(g)
      g.apply('runner', key(g, a => a.mode === 1))
    }
    assert.equal(g.runner.credits, 0)
    g = reopen(g)
    g.apply('runner', key(g, a => a.subIndex === 0))
    const done = g.project('runner').actions.find(a => a.mode === 'done')
    if (done) g.apply('runner', done.key)
    assert.deepEqual(breaks(g, 'corp').at(-1)?.indices, [0])
    assert.equal(g.runner.credits, 0)
  }
})

test('MKUltra pays Interrupt 0 at either strength in one funding decision before breaking', () => {
  let g = position('kamali_1_0', ['mkultra'], { interrupt: true, shackleton: true })
  const x = context(g.project('runner'), 'hard', {}, {})
  assert.equal(estimatedBreakCost(x, x.breakers[0], x.face(x.v.run!.ice!)!, x.server('hq')), 10)
  const start = g.runner.credits
  g.apply('runner', key(g, a => a.id === 'mkultra' && a.dynamic === 'pump' && a.creditCost === 5))
  assert.equal(g.project('runner').funding?.cost, 5)
  g = reopen(g)
  spendOverclock(g, 2)
  g = reopen(g)
  g.apply('corp', key(g, a => a.answer === false, 'corp'))
  assert.equal(g.runner.credits, start - 3)
  const row = key(g, a => a.subIndex === 1)
  g.apply('runner', row)
  g = reopen(g)
  assert.throws(() => g.apply('runner', row))
  g.apply('runner', key(g, a => a.mode === 'done'))
  assert.deepEqual(breaks(g, 'corp').at(-1)?.indices, [1])
  const next = g.project('runner').actions.find(a => a.id === 'mkultra' && a.breakCount === 2)!
  assert.equal(next.creditCost, 5)
})

test('Paperclip quotes X separately from stacked break costs and restores the amount at the saved price', () => {
  for (const archived of [false, true]) {
    const tax = archived ? 0 : 3
    let g = position('eli_1_0', ['paperclip'], { interrupt: true, archived })
    g.apply('runner', key(g, a => a.id === 'paperclip' && a.creditCost === 1 + tax))
    const v = g.project('runner'), x = context(v, 'hard', {}, {})
    const amount = v.actions.find(a => a.mode === 3)!
    assert.equal(v.actions.length, 10 - tax)
    assert.equal(amount.amountOffer?.pay, archived ? undefined : 6)
    assert.equal(amount.amountOffer?.preferred, true)
    assert.equal(estimatedBreakCost(x, x.breakers[0], x.face(v.run!.ice!)!, x.server('hq')), 3 + tax)
    assert.equal(v.actions.reduce((best, a) =>
      breakerChoice(x, a)!.score > breakerChoice(x, best)!.score ? a : best).mode, 3)
    g = reopen(g)
    g.apply('runner', amount.key)
    assert.equal(g.runner.credits, 7 - tax)
    assert.equal(g.strength(g.rig.find(p => p.id === 'paperclip')!), 4)
    g.apply('runner', key(g, a => a.subIndex === 1))
    g.apply('runner', key(g, a => a.subIndex === 0))
    assert.deepEqual(breaks(g, 'runner').at(-1)?.indices, [1, 0])
  }
})

test('Black Orchestra owes both taxes even if the boost falls short or the Runner declines every row', () => {
  const g = position('viktor_2_0', ['black_orchestra'], { interrupt: true, credits: 17 })
  const p = g.rig.find(p => p.id === 'black_orchestra')!
  for (const strength of [4, 6]) {
    g.apply('runner', key(g, a => a.card === p.uid && a.creditCost === 6))
    assert.equal(g.strength(p), strength)
  }
  g.apply('runner', key(g, a => a.mode === 'done'))
  assert.equal(g.runner.credits, 5)
  assert.equal(breaks(g, 'runner').length, 0)
  const v = g.project('runner')
  assert.ok(!v.actions.some(a => a.card === p.uid))
  assert.equal(english(v.unavailable![p.uid][0].terms.cost!), '6₡')
})

test('Dai V and Switchblade must pay the entire stacked break cost from stealth cards', () => {
  for (const [id, ice, price] of [['dai_v', 'cobra', 5], ['switchblade', 'rototurret', 4]] as const) {
    const start = (credit: number) => position(ice,
      [id, { id: 'ghost_runner', counters: { credit } }, { id: 'cloak', counters: { credit: 1 } }], { interrupt: true })
    const poor = start(price - 2).project('runner')
    assert.ok(!poor.actions.some(a => a.id === id && a.breakCount))
    assert.equal(poor.actions.find(a => a.id === id && a.dynamic === 'pump')!.creditCost, 1)

    let g = start(price)
    g.apply('runner', 'stop/payment/always')
    const a = g.project('runner').actions.find(a => a.id === id && a.breakCount)!
    assert.equal(a.creditCost, price)
    if (id === 'switchblade') {
      assert.equal(a.breakQuote!.price, price)
      g.apply('runner', a.key, { breakPlan: { ice: a.breakQuote!.ice, subs: [1] } })
    } else g.apply('runner', a.key)
    g = reopen(g)
    const funding = g.project('runner').funding!
    assert.equal(funding.cost, price)
    assert.ok(funding.sources.every(s => s.kind === 'card' && s.stealth))
    g.apply('runner', key(g, a => a.mode === price - 1))
    assert.equal(g.runner.credits, 10)
    assert.equal(g.rig.find(p => p.id === 'ghost_runner')!.counters.credit, 1)
    assert.deepEqual(breaks(g, 'corp').at(-1)?.indices, id === 'switchblade' ? [1] : [0, 1])
  }
})

test('Blackat counts stealth spent anywhere in the combined cost without taxing its strength boost', () => {
  const g = position('hive', ['blackat', { id: 'ghost_runner', counters: { credit: 2 } }], { interrupt: true })
  const menu = g.project('runner').actions
  assert.equal(menu.find(a => a.id === 'blackat' && a.dynamic === 'pump')!.creditCost, 2)
  g.apply('runner', key(g, a => a.id === 'blackat' && a.breakCount === 1 && a.creditCost === 4))
  for (const stealth of [0, 1]) {
    const h = reopen(g)
    assert.equal(h.project('runner').funding?.cost, 4)
    h.apply('runner', key(h, a => a.mode === stealth))
    const indices = stealth ? [0, 2, 3] : [1]
    for (const i of indices) h.apply('runner', key(h, a => a.subIndex === i))
    assert.deepEqual(breaks(h, 'runner').at(-1)?.indices, indices)
    assert.equal(h.runner.credits, 6 + stealth)
  }
})

test('Endless Hunger can spend the last credits on its trash target and rejects a forged target on reload', () => {
  const start = (credit: number) => position('eli_1_0',
    ['endless_hunger', { id: 'ghost_runner', counters: { credit } }], { interrupt: true, credits: 1 })
  assert.ok(!start(1).project('runner').actions.some(a => a.id === 'endless_hunger'))
  let g = start(3)
  g.apply('runner', 'stop/payment/always')
  g.apply('runner', key(g, a => a.id === 'endless_hunger' && a.creditCost === 3))
  g.apply('runner', key(g, a => a.id === 'ghost_runner'))
  const bad = reopen(g)
  const { payment } = bad.decisionState().selection as { payment: { trashCost: unknown } }
  payment.trashCost = bad.run!.ice
  assert.throws(() => reopen(bad), /Invalid installed card/)
  g = reopen(g)
  g.apply('runner', key(g, a => a.mode === 3))
  assert.equal(g.runner.credits, 1)
  assert.ok(g.runner.discard.some(p => p.id === 'ghost_runner'))
  g = reopen(g)
  g.apply('runner', key(g, a => a.subIndex === 1))
  assert.deepEqual(g.run!.subs.map(s => s.by?.id), [undefined, 'endless_hunger'])
})

// These shortcuts pay for each activation separately, even when the
// individual boost only records a silent event pointing to its payment.
function checkActivations(g: Match, id: string, count: number) {
  const keys: string[][] = []
  for (const side of ['runner', 'corp'] as const) {
    const v = g.project(side)
    const actions = v.events!.filter(e => e.kind === 'run' && (e.boost || e.break))
    assert.equal(actions.length, count)
    const uses = new Set<string>()
    for (const e of actions) {
      assert.equal(e.action?.kind, 'ability')
      assert.equal(e.action.id, id)
      assert.ok(e.action.key)
      uses.add(e.action.key)
      assert.ok(v.logMessages!.some(line => line.action?.key === e.action!.key))
    }
    assert.equal(uses.size, count)
    keys.push([...uses])
  }
  assert.deepEqual(keys[0], keys[1])
}

test('Selecting the only subroutine costs the same as the immediate break, including strength', () => {
  for (const selected of [false, true]) {
    const g = position('palisade', ['gauss'])
    const v = g.project('runner')
    const full = v.actions.find(a => a.dynamic === 'auto-pump-and-break')!
    const quote = v.actions.find(a => a.breakQuote)!.breakQuote!
    assert.deepEqual(quote.eligible, [0])
    assert.equal(quote.boost, 2)
    assert.equal(breakCost(quote, 1).credits, full.creditCost)
    if (selected) {
      assert.throws(() => select(g, [1]), InvalidBreak)
      select(g, [0])
    } else g.apply('runner', full.key)
    assert.equal(g.runner.credits, 7)
    assert.equal(g.project('runner').phase, 'movement')
    assert.deepEqual(breaks(g, 'corp').map(b => [b.indices, b.full]), [[[0], true]])
  }
})

test('Arissana’s Euler quotes only the boost on its install turn, even with no credits left to break', () => {
  for (const manual of [false, true]) {
    const g = position('hafrun', [], { duringRun: 'euler', credits: 3 })
    if (manual) g.apply('runner', key(g, a => a.dynamic === 'pump'))
    const v = g.project('runner')
    const full = v.actions.find(a => a.dynamic === 'auto-pump-and-break')!
    assert.equal(full.creditCost, manual ? 0 : 1)
    assert.equal(full.boostCredits ?? 0, full.creditCost)
    g.apply('runner', full.key)
    assert.equal(g.project('runner').phase, 'movement')
    assert.equal(g.runner.credits, 0)
  }
  const later = position('hafrun', ['euler'])
  assert.equal(later.project('runner').actions.find(a => a.dynamic === 'auto-pump-and-break')?.creditCost, 3)
})

test('Euler repeats its free break on the selected rows, respecting Afshar and preserving the paid batch', () => {
  const g = position('afshar', ['stick_and_poke'], { duringRun: 'euler' })
  const v = g.project('runner')
  assert.ok(v.actions.some(a => a.breakCount === 2 && a.creditCost === 2))
  const offers = v.actions.filter(a => a.breakQuote && a.id === 'euler')
  assert.equal(offers.length, 1)
  assert.deepEqual(breakCost(offers[0].breakQuote!, 2), { credits: 0, clicks: 0 })
  assert.throws(() => select(g, [1, 2]), InvalidBreak)
  select(g, [0, 2])
  assert.equal(g.runner.credits, 8)
  assert.deepEqual(breaks(g, 'runner').map(b => b.indices), [[0], [2]])
})

const virtuals = ['amelia_earhart', 'trickster_taka', 'fencer_fueno']

test('Odore resumes a paid boost into separate free breaks and stops if a virtual resource leaves play', () => {
  const g = position('karuna', ['odore', ...virtuals], { shackleton: true })
  const full = g.project('runner').actions.find(a => a.dynamic === 'auto-pump-and-break')!
  assert.equal(full.creditCost, 3)
  g.apply('runner', full.key)
  spendOverclock(g, 3)
  assert.match(g.project('corp').prompt!, /meat damage/)
  const changed = reopen(g)
  changed.move(changed.rig.find(p => p.id === virtuals[0])!, 'discard')
  for (const game of [reopen(g), changed]) {
    game.apply('corp', key(game, a => a.label === 'No', 'corp'))
    assert.equal(game.project('runner').run!.credits, 2)
    assert.deepEqual(breaks(game, 'runner').map(b => b.indices), game === changed ? [] : [[0], [1]])
  }
  assert.equal(changed.project('runner').actions.find(a => a.dynamic === 'auto-pump-and-break')?.creditCost, 2)
})

test('Utae can repeat its virtual break without spending its once-per-run ability and Penrose checks the install turn', () => {
  const g = position('whitespace', ['utae', ...virtuals])
  const v = g.project('runner')
  const repeat = v.actions.find(a => a.abilityMode === 'virtual')!
  assert.deepEqual(breakCost(repeat.breakQuote!, 2), { credits: 2, clicks: 0 })
  g.apply('runner', key(g, a => a.dynamic === 'auto-pump-and-break'))
  assert.equal(g.runner.credits, 8)
  assert.deepEqual(breaks(g, 'runner').map(b => b.indices), [[0], [1]])
  assert.ok(!g.run!.flags[repeat.card!])

  const h = position('palisade', ['stick_and_poke'], { duringRun: 'penrose' })
  select(h, [0, 1])
  assert.deepEqual(breaks(h, 'runner').map(b => b.indices), [[0], [1]])
  assert.equal(h.runner.credits, 5)
})

test('A boost can overshoot ice, but only a compatible breaker crosses its threshold', () => {
  for (const ice of ['karuna', 'pharos']) {
    const g = position(ice, ['carmen', 'cleaver'])
    g.apply('runner', key(g, a => a.id === 'carmen' && a.dynamic === 'pump'))
    const [boost] = boosts(g, 'corp')
    assert.deepEqual([boost.from, boost.to], [2, 5])
    assert.equal(boost.matched, ice === 'karuna' ? 3 : undefined)
  }
})

test('Partial break spends each boost separately and preserves duplicate targets across Corp reactions', () => {
  const start = () => position('pharos', ['cleaver'], { shackleton: true, credits: 1 })
  const g = start()
  const v = g.project('runner')
  assert.ok(!v.actions.some((a) => a.dynamic === 'auto-pump-and-break'))
  const a = v.actions.find((o) => o.breakQuote)!
  assert.equal(a.breakQuote!.max, 2)
  assert.deepEqual(breakCost(a.breakQuote!, 2), { credits: 5, clicks: 0 })
  for (const invalid of [[], [3], [1, 1], [0, 1, 2]])
    assert.throws(() => select(g, invalid), InvalidBreak)
  assert.throws(() => g.apply('runner', a.key, { breakPlan: { ice: 'other', subs: [0] } }), InvalidBreak)
  assert.deepEqual(g.project('runner'), v)
  select(g, [1, 2])
  let restored = reopen(g)
  for (const [resolved, credits] of [3, 1, 0].entries()) {
    assert.equal(g.project('runner').run!.credits, credits)
    assert.match(g.project('corp').prompt!, /meat damage/)
    assert.deepEqual(boosts(g, 'corp').map(b => b.to), [4, 5].slice(0, resolved))
    assert.deepEqual(breaks(g, 'corp'), [])
    for (const game of [g, restored]) game.apply('corp', key(game, a => a.label === 'No', 'corp'))
    restored = reopen(restored)
  }
  assert.deepEqual(restored.frame(), g.frame())
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  checkActivations(restored, 'cleaver', 3)
  for (const side of ['corp', 'runner'] as const) {
    assert.deepEqual(breaks(g, side), [{
      source: { id: 'cleaver', uid: a.card },
      ice: { id: 'pharos', uid: a.breakQuote!.ice },
      indices: [1, 2], live: 1, full: false,
    }])
  }
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  assert.equal(g.runner.tags, 1)
})

test('Gold Farmer can interrupt a full break. Both seats see only the subroutine Marjanah broke', () => {
  const g = position('gold_farmer', ['marjanah'], { credits: 4 })
  g.apply('runner', key(g, a => a.dynamic === 'auto-pump-and-break'))
  assert.equal(g.runner.credits, 1)
  for (const side of ['corp', 'runner'] as const) {
    assert.deepEqual(breaks(g, side).map(b => [b.indices, b.live, b.full]), [[[0], 1, false]])
  }
})

test('Afshar on HQ allows one printed subroutine and one granted by Stick and Poke', () => {
  const g = position('afshar', ['unity', 'stick_and_poke'])
  assert.throws(() => select(g, [1, 2]), InvalidBreak)
  select(g, [0, 2])
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [true, false, true])
  assert.equal(g.runner.credits, 8)
  for (const match of [g, reopen(g)]) {
    const v = match.project('runner')
    assert.ok(!v.actions.some(a => a.breakQuote))
    const reason = v.unavailable![match.rig[0].uid].find(a => a.kind === 'break')!.reason
    const ice = match.run!.ice!
    assert.deepEqual(cardMention(reason, ice.card), cardName(ice))
  }
})

test('Týr costs a click and grants the Corp a click for every selected subroutine', () => {
  const g = position('tyr', [])
  assert.throws(() => select(g, [0, 1, 2]), InvalidBreak)
  select(g, [0, 2])
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [true, false, true])
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.flags.nextClicks, 2)
  const ice = { id: 'tyr', uid: g.run!.ice!.uid }
  checkActivations(g, 'tyr', 2)
  assert.deepEqual(breaks(g, 'corp'), [
    { source: ice, ice, indices: [0], live: 2, full: false },
    { source: ice, ice, indices: [2], live: 1, full: false },
  ])
})

test('N-Pot keeps its Overclock payment and break linked through both funding and target selection', () => {
  const g = position('n_pot', [], { shackleton: true })
  g.apply('runner', key(g, a => a.kind === 'runner-ability'))
  const funding = reopen(g)
  spendOverclock(funding, 3)
  const paid = funding.frame()
  funding.apply('corp', key(funding, a => a.label === 'No', 'corp'))
  const targeting = reopen(funding)
  targeting.apply('runner', key(targeting, a => a.kind === 'choice'))
  for (const side of ['runner', 'corp'] as const) {
    const v = targeting.project(side)
    const at = paid[side].logCount!
    const result = v.events!.find(e => e.kind === 'run' && e.break)!
    const source = { kind: 'card', id: 'n_pot', uid: targeting.run!.ice!.uid }
    assert.deepEqual(captionCause(v, at), source)
    assert.deepEqual(captionCause(v, result.at), source)
    const action = paid[side].logMessages!.at(-1)!.action
    assert.equal(action?.uid, source.uid)
    assert.deepEqual(result.action, action)
  }
})

test('One Endurance activation enables Poison Vial, which trashes itself when empty', () => {
  const g = position('pharos', [
    { id: 'endurance', counters: { power: 2 } },
    { id: 'poison_vial', counters: { power: 1 } },
  ])
  assert.ok(!g.project('runner').actions.some((a) => a.id === 'poison_vial'))
  assert.throws(() => select(g, [0, 1, 2]), InvalidBreak)
  select(g, [0, 2], 'endurance')
  assert.equal(g.rig[0].counters.power, 0)
  select(g, [1], 'poison_vial')
  assert.equal(g.runner.discard[0]?.id, 'poison_vial')
  assert.equal(g.run!.flags.broken, 3)
  assert.deepEqual(breaks(g, 'runner').map(b => [b.source.id, b.indices, b.live, b.full]), [
    ['endurance', [0, 2], 1, false],
    ['poison_vial', [1], 0, true],
  ])
})

test('Lobisomem must pay the selected credit amount plus one power counter for the whole batch', () => {
  const g = position('pharos', [{ id: 'lobisomem', counters: { power: 1 } }])
  for (let i = 0; i < 2; i++) g.apply('runner', key(g, (a) => a.dynamic === 'pump'))
  const costTwo = key(g, (a) => a.breakQuote?.exact === 2)
  const ice = g.run!.ice!.uid
  assert.throws(() => g.apply('runner', costTwo, { breakPlan: { ice, subs: [2] } }), InvalidBreak)
  g.apply('runner', costTwo, { breakPlan: { ice, subs: [1, 2] } })
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  assert.equal(g.rig[0].counters.power, 0)
  assert.equal(g.runner.credits, 6)
})

test('Boomerang trashes once and still offers to shuffle a copy back after the run', () => {
  const g = position('pharos', ['boomerang'])
  const original = g.rig[0].uid
  select(g, [1, 2])
  assert.equal(g.runner.discard[0]?.id, 'boomerang')
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  g.apply('runner', key(g, (a) => a.label.startsWith('Leave')))
  g.apply('runner', key(g, (a) => a.kind === 'select' && a.id === 'boomerang'))
  assert.equal(g.runner.deck[0]?.id, 'boomerang')
  assert.notEqual(g.runner.deck[0].uid, original)
  assert.deepEqual(breaks(g, 'corp')[0].source, { id: 'boomerang', uid: original })
})

test('Propeller quotes one set of boosts for all chosen rows and records the combined move', () => {
  const g = position('pharos', [{ id: 'propeller', counters: { power: 4 } }], { credits: 2 })
  const v = g.project('runner')
  const pump = v.actions.find(a => a.dynamic === 'pump')!
  assert.equal(playedMove(v, pump.key).kind, 'counter-pump')
  assert.deepEqual(pump.breakQuote?.counterBoost, { type: 'power', count: 3 })
  assert.equal(pump.breakQuote?.max, 2)
  assert.ok(!v.actions.some(a => a.dynamic === 'auto-pump-and-break'))
  assert.throws(() => select(g, [0, 1, 2]), InvalidBreak)
  assert.equal(g.rig[0].counters.power, 4)
  const move = playedMove(v, pump.key, { breakPlan: { ice: g.run!.ice!.uid, subs: [1, 2] } })
  assert.ok(validPlaybackMove(move))
  assert.equal(english(moveMessage(move)), 'Propeller · Pharos · Break #2, #3 · 2₡ · 3 power counters')
  select(g, [1, 2])
  assert.deepEqual(boosts(g, 'runner').map(b => b.to), [2, 4, 6])
  assert.deepEqual(g.run!.subs.map(s => s.broken), [false, true, true])
  assert.equal(g.rig[0].counters.power, 1)
  assert.equal(g.runner.credits, 0)
})

test('Hantu can fully break with a virus counter, or boost manually before paying for the rows', () => {
  const setup = () => position('karuna', [{ id: 'hantu', counters: { virus: 2 } }])
  for (const manual of [false, true]) {
    const g = setup()
    if (manual) g.apply('runner', key(g, a => a.dynamic === 'pump'))
    const v = g.project('runner')
    const full = v.actions.find(a => a.dynamic === 'auto-pump-and-break')!
    assert.equal(full.creditCost, 2)
    assert.deepEqual(full.counterBoost, manual ? undefined : { type: 'virus', count: 1 })
    const pump = v.actions.find(a => a.breakQuote)!
    const selection = { breakPlan: { ice: g.run!.ice!.uid, subs: [0, 1] } }
    assert.deepEqual(playedMove(v, pump.key, selection), playedMove(v, full.key))
    g.apply('runner', full.key)
    assert.equal(g.rig[0].counters.virus, 1)
    assert.equal(g.runner.credits, 8)
    assert.ok(g.run!.subs.every(s => s.broken))
  }
})

test('A short stack of counters cannot borrow strength from a second Propeller', () => {
  const g = position('pharos', [2, 3].map(power => ({ id: 'propeller', counters: { power } })))
  const [short, ready] = g.rig
  const v = g.project('runner')
  const options = v.actions.filter(a => a.card === short.uid)
  assert.equal(options.length, 1)
  assert.equal(options[0].dynamic, 'pump')
  assert.throws(() => g.apply('runner', options[0].key,
    { breakPlan: { ice: g.run!.ice!.uid, subs: [1] } }), InvalidBreak)
  g.apply('runner', key(g, a => a.card === ready.uid && a.dynamic === 'auto-pump-and-break'))
  assert.equal(short.counters.power, 2)
  assert.equal(ready.counters.power, 0)
  assert.equal(g.runner.credits, 7)
  assert.ok(g.run!.subs.every(s => s.broken))
})

test('Counter boosts stay paid across a restored credit reaction', () => {
  const g = position('pharos', [{ id: 'propeller', counters: { power: 4 } }], { shackleton: true })
  select(g, [0, 2])
  assert.equal(g.rig[0].counters.power, 1)
  const restored = reopen(g)
  for (const game of [g, restored]) {
    for (let i = 0; i < 2; i++) {
      spendOverclock(game, 1)
      assert.match(game.project('corp').prompt!, /meat damage/)
      game.apply('corp', key(game, a => a.label === 'No', 'corp'))
    }
    assert.equal(game.rig[0].counters.power, 1)
    assert.deepEqual(game.run!.subs.map(s => s.broken), [true, false, true])
  }
  assert.deepEqual(restored.frame(), g.frame())
  checkActivations(restored, 'propeller', 5)
})

test('Revolver buys strength once, then spends one power per selected sentry row without trashing', () => {
  for (const count of [1, 2]) {
    const g = position('karuna', [{ id: 'revolver', counters: { power: count } }], { credits: 2 })
    const v = g.project('runner')
    const full = v.actions.find(a => a.dynamic === 'auto-pump-and-break')
    const pump = v.actions.find(a => a.breakQuote)!
    assert.equal(pump.breakQuote!.max, count)
    assert.deepEqual(breakCost(pump.breakQuote!, count), { credits: 2, clicks: 0, breakCounter: { type: 'power', count } })
    if (count === 1) {
      assert.equal(full, undefined)
      assert.throws(() => select(g, [0, 1]), InvalidBreak)
      select(g, [1])
      assert.equal(g.run!.subs[0].broken, false)
      const remains = g.project('runner').actions.filter(a => a.id === 'revolver')
      assert.deepEqual(remains.map(a => a.abilityMode), ['trash'])
    } else {
      assert.deepEqual(full!.breakCounter, { type: 'power', count })
      assert.deepEqual(playedMove(v, pump.key, { breakPlan: { ice: g.run!.ice!.uid, subs: [0, 1] } }), playedMove(v, full!.key))
      g.apply('runner', full!.key)
      assert.ok(g.run!.subs.every(s => s.broken))
    }
    assert.equal(g.rig[0].counters.power, 0)
    assert.equal(g.runner.credits, 0)
    assert.equal(g.run!.subs[1].broken, true)
    assert.deepEqual(boosts(g, 'runner').map(b => b.to), [4])
  }
})

test('A saved Revolver boost resumes into counter payments and preserves the separate trash ability', () => {
  const g = position('karuna', [{ id: 'revolver', counters: { power: 3 } }], { shackleton: true })
  g.apply('runner', key(g, a => a.dynamic === 'auto-pump-and-break'))
  spendOverclock(g, 2)
  assert.match(g.project('corp').prompt!, /meat damage/)
  assert.equal(g.rig[0].counters.power, 3)
  const resumed = reopen(g)
  for (const game of [g, resumed]) {
    game.apply('corp', key(game, a => a.label === 'No', 'corp'))
    assert.equal(game.rig[0].counters.power, 1)
    assert.ok(game.run!.subs.every(s => s.broken))
  }
  assert.deepEqual(resumed.frame(), g.frame())
  checkActivations(resumed, 'revolver', 3)
})

test('Endurance pays by activation and never spends a second pair on only two rows', () => {
  for (const subs of [[0, 2], [0, 1, 2]]) {
    const g = position('pharos', [{ id: 'endurance', counters: { power: 4 } }], { credits: 0 })
    const count = subs.length === 2 ? 2 : 4
    const v = g.project('runner')
    const a = v.actions.find(a => a.breakQuote)!
    assert.deepEqual(breakCost(a.breakQuote!, subs.length).breakCounter, { type: 'power', count })
    assert.equal(english(moveMessage(playedMove(v, a.key, { breakPlan: { ice: g.run!.ice!.uid, subs } }))),
      'Endurance · Pharos · Break ' + subs.map(i => '#' + (i + 1)).join(', ') + ' · ' + count + ' power counters')
    select(g, subs)
    assert.equal(g.rig[0].counters.power, 4 - count)
    assert.deepEqual(breaks(g, 'runner').map(b => b.indices), subs.length === 2 ? [[0, 2]] : [[0, 1], [2]])
  }
})

test('Declining extra breaks during a plan spends only the quote and prompts again on the next plan', () => {
  const g = position('endless_eula', ['corroder', 'e3_feedback_implants'], { credits: 20 })
  const before = g.runner.credits
  select(g, [0, 1], 'corroder')
  assert.match(g.project('runner').prompt!, /skips repeats/)
  g.apply('runner', key(g, a => a.answer === false))
  assert.equal(g.run!.subs.filter(s => s.broken).length, 2)
  assert.equal(g.runner.credits, before - 2)
  select(g, [2, 3], 'corroder')
  const saved = reopen(g)
  assert.match(saved.project('runner').prompt!, /skips repeats/)
  saved.apply('runner', key(saved, a => a.answer === false))
  assert.equal(saved.run!.subs.filter(s => s.broken).length, 4)
  assert.equal(saved.runner.credits, before - 4)
})

test('One E3 row pays once, then the next reaction still offers a real No during the original plan', () => {
  const start = position('endless_eula', ['corroder', 'e3_feedback_implants'], { credits: 20 })
  select(start, [0, 1], 'corroder')
  const v = start.project('runner')
  const yes = v.actions.find(a => a.answer)!
  const ice = v.run!.ice!
  const plan = { breakPlan: { ice, subs: [4] } }
  assert.match(english(moveMessage(playedMove(v, yes.key, plan))), /e3 Feedback Implants.*#5.*1₡/i)
  for (const subs of [[], [0], [1, 4], [6]])
    assert.throws(() => start.apply('runner', yes.key, { breakPlan: { ice, subs } }), InvalidBreak)
  assert.throws(() => start.apply('runner', yes.key, { breakPlan: { ice: 'other', subs: [4] } }), InvalidBreak)
  assert.throws(() => start.apply('runner', key(start, a => a.answer === false), plan), InvalidBreak)
  // A saved offer and the old two-command sequence have identical outcomes.
  for (const bundled of [true, false]) {
    let g = reopen(start)
    g.apply('runner', yes.key, bundled ? plan : {})
    if (!bundled) g.apply('runner', key(g, a => a.subIndex === 4))
    g = reopen(g)
    assert.throws(() => g.apply('runner', yes.key, { breakPlan: { ice, subs: [3] } }), /stale/)
    assert.equal(g.runner.credits, 18)
    assert.equal(g.run!.subs[4].by!.id, 'e3_feedback_implants')
    assert.equal(g.run!.subs[1].broken, false)
    g.apply('runner', key(g, a => a.answer === false))
    assert.deepEqual(g.run!.subs.flatMap((s, i) => s.broken ? [i] : []), [0, 1, 4])
    assert.equal(g.runner.credits, 17)
  }
})

test('A repeated E3 trigger requires a matching break by that copy even on restore', () => {
  const g = position('endless_eula', ['corroder', 'e3_feedback_implants'], { credits: 20 })
  select(g, [0, 1], 'corroder')
  for (const i of [3, 4])
    g.apply('runner', key(g, a => a.answer === true), { breakPlan: { ice: g.run!.ice!.uid, subs: [i] } })
  const restored = reopen(g)
  restored.apply('runner', key(restored, a => a.answer === false))
  assert.equal(restored.runner.credits, 16)
  assert.deepEqual(restored.run!.subs.flatMap((s, i) => s.broken ? [i] : []), [0, 1, 3, 4])
  g.run!.subs[3].by = g.run!.subs[0].by
  assert.throws(() => reopen(g), /Invalid trigger progress/)
})

test('Choosing an E3 row cannot bypass credit sources or survive a Shackleton Grid interrupt', () => {
  const g = position('endless_eula', ['corroder', 'e3_feedback_implants'], { shackleton: true })
  select(g, [0], 'corroder')
  spendOverclock(g, 0)
  const yes = key(g, a => a.answer === true)
  g.apply('runner', yes, { breakPlan: { ice: g.run!.ice!.uid, subs: [4] } })
  spendOverclock(g, 1)
  g.apply('corp', key(g, a => a.answer === false, 'corp'))
  const resumed = reopen(g)
  resumed.apply('runner', key(resumed, a => a.subIndex === 2))
  assert.deepEqual(resumed.run!.subs.flatMap((s, i) => s.broken ? [i] : []), [0, 2])
})

test('Paying E3 for the last row completes the encounter plan without charging the breaker twice', () => {
  const g = position('eli_1_0', ['corroder', 'e3_feedback_implants'])
  select(g, [0, 1], 'corroder')
  const before = g.runner.credits
  g.apply('runner', key(g, a => a.answer === true), { breakPlan: { ice: g.run!.ice!.uid, subs: [1] } })
  assert.equal(g.runner.credits, before - 1)
  assert.deepEqual(g.run!.subs.map(s => s.by?.id), ['corroder', 'e3_feedback_implants'])
  assert.equal(g.project('runner').phase, 'movement')
})

test('Afshar’s printed limit applies to E3 while a granted subroutine remains a legal target', () => {
  const g = position('afshar', ['unity', 'stick_and_poke', 'e3_feedback_implants'])
  select(g, [1], 'unity')
  const a = g.project('runner').actions.find(a => a.answer)!
  assert.deepEqual(a.paidSub!.eligible, [0])
  const before = g.runner.credits, ice = g.run!.ice!.uid
  assert.throws(() => g.apply('runner', a.key, { breakPlan: { ice, subs: [2] } }), InvalidBreak)
  g.apply('runner', a.key, { breakPlan: { ice, subs: [0] } })
  assert.equal(g.runner.credits, before - 1)
  assert.deepEqual(g.run!.subs.map(s => s.by?.id), ['e3_feedback_implants', 'unity', undefined])
})
