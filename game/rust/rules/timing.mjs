// From game/ run node --experimental-strip-types rust/rules/timing.mjs.
// Observe the two real schedulers. Reference decisions are never passed into
// Rust; both sides play the same short commands at their own decision points.
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { stops } from '../../engine/timing.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { native } from './driver.mjs'
import { difference } from './structured.mjs'

const sides = ['corp', 'runner']
const windows = [
  'start-window', 'response', 'end-window', 'initiation', 'approach-ice',
  'encounter-ice', 'movement', 'inward', 'approach-server',
]
assert.deepEqual(new Set(Object.keys(stops)), new Set(windows), 'Update the measured paid windows')

// TS folds an uncontested response directly into the active player's click.
// A response folded after an explicit pass goes through priorityStep instead.
// Record before returning to Match, which mutates the same PriorityWindow.
class Reference extends Match {
  splitActionWindow() {
    const split = super.splitActionWindow()
    if (!split) (this.trace ??= []).push([this.active, 'response', false, 'combine'])
    return split
  }

  priorityStep(state, displaced) {
    const result = super.priorityStep(state, displaced)
    assert.ok(!result || result === 'combine' || !('resolve' in result), 'Unexpected prepared play')
    const verdict = result === 'combine' || result?.movement ? 'combine' : result ? 'stop' : 'pass'
    ;(this.trace ??= []).push([state.side, state.window, !!state.passes, verdict])
    return result
  }

  frame() {
    const trace = this.trace ?? []
    this.trace = []
    const views = sides.map(s => this.project(s, false))
    return JSON.parse(JSON.stringify({ trace, by: this.actingSeat, views }))
  }
}

function setup(id, extras = {}) {
  const { runner, corp, ...table } = extras
  return {
    id, title: 'Priority', side: 'runner', target: { kind: 'points' }, clicks: 3,
    corp: { identity: 'the_syndicate_profit_over_principle', credits: 8,
      deck: ['offworld_office'], discard: ['hedge_fund'], ...corp },
    runner: { identity: 'the_catalyst_convention_breaker', credits: 8, deck: ['unity'], ...runner },
    ...table,
  }
}

const hidden = id => ({ id, rezzed: false })
const breakPosition = setup('break', {
  rig: ['corroder'],
  servers: [{ id: 'rd', ice: [hidden('palisade'), hidden('ice_wall')] },
    { id: 'remote1', root: [hidden('pad_campaign')] }],
})
const positions = [
  // A normal deal crosses start and end on both turns, including a discard.
  undefined,
  setup('empty'),
  setup('inward', {
    servers: [{ id: 'rd', ice: [hidden('palisade'), hidden('ice_wall')] }],
  }),
  setup('encounter', {
    servers: [{ id: 'rd', ice: ['ice_wall'] }],
  }),
  breakPosition,
]
const paid = [
  setup('boost', {
    servers: [{ id: 'rd', root: [{ id: 'corporate_troubleshooter', rezzed: true }], ice: ['ice_wall'] }],
  }),
  setup('turn', {
    side: 'corp', turns: 3, clicks: 1, runner: { tags: 1 }, rig: ['no_free_lunch', 'self_modifying_code'],
    servers: [{ id: 'remote1', root: [hidden('pad_campaign')] }],
  }),
  setup('discarded', {
    side: 'corp', turns: 3, clicks: 1, runner: { tags: 1 }, rig: ['no_free_lunch'],
    servers: [{ id: 'remote1', root: [
      { id: 'vladisibirsk_city_grid', rezzed: true, counters: { advancement: 2 } },
      hidden('offworld_office'),
    ] }],
  }),
  setup('tagged', {
    runner: { tags: 1 }, rig: ['no_free_lunch'],
    servers: [{ id: 'rd', ice: [hidden('palisade'), hidden('ice_wall')] },
      { id: 'remote1', root: [{ id: 'b_1001', rezzed: true }] }],
  }),
]

// Extra Smart choices, including CR 6.9.4b vs 6.9.4c in
// tests/engine/{movementChoice,runnerTiming}.test.ts.
const artist = setup('artist', {
  runner: { identity: 'arissana_rocha_nahu_street_artist', credits: 1, hand: ['rising_tide'] },
  rig: [{ id: 'trickster_taka', counters: { credit: 1 } }, 'the_twinning'],
  servers: [{ id: 'remote1', root: [{ id: 'spin_doctor', rezzed: true }] }],
})
const tags = setup('tags', {
  runner: { tags: 1, hand: Array(5).fill('sure_gamble') },
  rig: ['no_free_lunch'],
  servers: [{ id: 'rd', ice: ['doomscroll'] }, { id: 'remote1', root: [{ id: 'b_1001', rezzed: true }] }],
})

function command(game, frame, position, moves, { exit, interrupt, responseRez, server = 'rd' }) {
  const { by, views } = frame
  const view = views[sides.indexOf(by)]
  const actions = view.actions
  const option = kind => actions.find(a => a.kind === kind)
  const select = (a, kind = a.kind) => [a, { kind, by, id: a.id, server: a.server }]
  if (!position || position.turns) {
    if (responseRez && moves.at(-1)?.kind === 'rez') {
      assert.equal(by, 'runner')
      assert.equal(view.phase, 'response')
      assert.ok(actions.some(a => a.id === responseRez))
      return
    }
    if (responseRez && view.phase === 'response' && by === 'corp') return select(option('rez'))
    if (!responseRez && game.turn > (position ? 5 : 1)) return
    if (option('keep')) return select(option('keep'))
    if (option('continue')) return select(option('continue'))
    if (option('credit')) return select(option('credit'))
    if (option('end-turn')) return select(option('end-turn'))
    const discard = actions.find(a => a.kind === 'select' && a.id &&
      actions.filter(b => b.id === a.id).length === 1)
    assert.ok(discard, 'Need a unique physical discard')
    return select(discard, 'discard')
  }
  if (moves.some(m => m.kind === 'run') && (!game.run || game.run.successful)) return
  if (interrupt && view.window === 'movement' && by === 'corp') {
    const doctor = actions.find(a => a.kind === 'ability' && a.id === 'spin_doctor')
    if (doctor) return select(doctor)
  }
  if (interrupt && view.phase === 'choice' && by === 'corp') {
    const target = actions.find(a => a.kind === 'select' && a.id === 'hedge_fund')
    assert.ok(target, 'Spin Doctor should be able to shuffle the operation')
    return select(target)
  }
  const run = actions.find(a => a.kind === 'run' && a.server === server)
  if (run) return select(run)
  const ice = actions.find(a => a.kind === 'rez' && a.id === 'ice_wall')
  if (ice && position === breakPosition) return select(ice)
  const breaker = actions.find(a => a.kind === 'dynamic-ability' && a.dynamic === 'auto-pump-and-break')
  if (breaker) return select(breaker, 'full-break')
  if (exit && option('jack-out')) return select(option('jack-out'))
  if (option('continue')) return select(option('continue'))
  throw Error(position.id + ': unexpected ' + JSON.stringify(actions.map(a => [a.kind, a.id, a.mode])))
}

const scenarios = []
function record(position, timing, policy, options = {}) {
  const puzzle = position && { ...position, timing }
  const seed = puzzle ? puzzleSeed(puzzle) : 'first'
  const lists = puzzle ? puzzleDecks(puzzle) : { corp: decks['starter-corp'], runner: decks['starter-runner'] }
  const game = new Reference(seed, lists.corp, lists.runner, undefined, puzzle, false, undefined, timing)
  const moves = [], frames = []
  for (;;) {
    assert.ok(moves.length < 64, seed + ': did not settle')
    const frame = game.frame()
    frames.push(frame)
    const pair = command(game, frame, position, moves, options)
    if (!pair) break
    const [action, move] = pair
    moves.push(move)
    game.apply(move.by, action.key)
  }
  const input = {
    seed, format: lists.corp.format, moves, timing, restore: !!options.restore, choices: [], puzzle,
    decks: sides.map(s => ({
      identity: lists[s].identity,
      copies: Object.entries(lists[s].cards).flatMap(([id, n]) => Array(n).fill(id)),
    })),
  }
  scenarios.push({ name: seed + '/' + policy, policy, input, frames })
}

for (const policy of ['smart', 'manual', 'always', 'able', 'pass']) {
  const settings = policy === 'manual' ? { manualWindows: true }
    : policy === 'smart' ? {} : { stops: Object.fromEntries(windows.map(k => [k, policy])) }
  for (const position of positions) record(position, { corp: settings, runner: settings }, policy)
  if (policy === 'smart' || policy === 'able')
    for (const position of paid) record(position, { corp: settings, runner: settings }, policy)
}
for (const side of sides)
  record(breakPosition, { [side]: { manualWindows: true } }, side + '-manual', { restore: true })
record(artist, {}, 'smart', { restore: true })
for (const exit of [true, false]) {
  const label = exit ? 'jack-out' : 'continue'
  const timing = { corp: { stops: { movement: 'always' } } }
  record(artist, timing, 'queued-' + label, { exit, restore: true })
  record(artist, timing, 'interrupt-' + label, { exit, interrupt: true, restore: true })
  // The remote going away cancels a queued intention. The Runner still
  // receives priority but may now auto-pass instead of combining movement.
  record(setup('vanished', { servers: artist.servers }), timing, label,
    { server: 'remote1', exit, interrupt: true, restore: true })
}
record(tags, {}, 'smart', { restore: true })
// A public payout can renew an earlier pass. Rezzing during the split
// window must not revive stale consent to skip the Runner's paid play.
for (const [responseRez, tags] of [['stoneship_chart_room', 0], ['self_modifying_code', 1]]) {
  record(setup('renew-' + responseRez, {
    turns: 4, clicks: 1, rig: [responseRez],
    runner: { tags, hand: ['sure_gamble', 'sure_gamble'] },
    corp: { credits: 2, deck: ['offworld_office', 'hedge_fund'] },
    servers: [
      { id: 'remote1', root: [hidden('pad_campaign')] },
      { id: 'remote2', root: [{ id: 'nico_campaign', rezzed: true, counters: { credit: 6 } }] },
    ],
  }), {}, 'smart', { responseRez, restore: true })
}
record(setup('forger', {
  runner: { tags: 1 }, rig: ['forger'], servers: [{ id: 'rd', ice: [hidden('palisade'), hidden('ice_wall')] }],
}), {}, 'smart')
record(setup('locked', { servers: [{ id: 'rd', ice: ['ice_wall', 'inazuma'] }] }), {}, 'smart')
record(setup('defense', {
  rig: ['corroder'],
  servers: [{ id: 'rd', root: [hidden('mitra_aman')], ice: ['ice_wall', 'ice_wall'] }],
}), {}, 'smart')

// A bluff and a real install must present identical opportunities to Corp.
for (const card of ['cleaver', 'sure_gamble']) record(setup('private', {
  runner: { identity: artist.runner.identity, hand: [card] },
  servers: [{ id: 'rd', ice: [hidden('palisade')] }],
}), {}, card)

// Keep game semantics and captions distinct. Opaque signed keys differ
// between engines; resolve pause links to the exact offer before comparing.
function offer(action) {
  const { kind, id, server, mode, dynamic, clickCost, creditCost, breakCount,
    breakQuote, passOnApproach, earlyAnswer, labelMessage } = action
  const quote = breakQuote && {
    eligible: breakQuote.eligible, max: breakQuote.max, per: breakQuote.per,
    boost: breakQuote.boost, price: breakQuote.price,
  }
  return { kind, id, server, mode, dynamic, clickCost, creditCost, breakCount, quote,
    passOnApproach, earlyAnswer, labelMessage }
}

function seat(view, viewer, actor) {
  const { side, turn, active, decision, phase, window, holding, manualWindows, stops, pause,
    movementChoice, actions, run } = view
  assert.equal(viewer, side)
  assert.equal(actor, decision)
  if (viewer !== actor) {
    assert.equal(actions.length, 0, 'Offers disclosed to the other seat')
    assert.equal(pause, undefined, 'Pause reason disclosed to the other seat')
  }
  if (viewer === 'corp') assert.equal(movementChoice, undefined, 'Corp saw a private movement intention')
  let linked
  if (pause?.key) {
    const candidates = actions.filter(a => a.key === pause.key)
    assert.equal(candidates.length, 1, 'Pause did not identify one offered action')
    linked = offer(candidates[0])
  }
  // A folded response has ordinary clicks as well as paid plays. Ignore
  // unrelated deck actions but retain the click that advances this trace.
  const menu = actions.filter(a => phase === 'action' ?
    ['credit', 'end-turn', 'ability', 'rez', 'score', 'dynamic-ability'].includes(a.kind) :
    window || phase === 'movement')
  // Check what the seats actually learn about an ice and its alternative
  // rez targets, independently of rotating handles and signed action keys.
  const sites = view.servers.map(({ id, ice, root }) => ({
    id, ice: ice.map(p => p.id), root: root.map(p => p.id),
  }))
  return { side, turn, active, decision, phase, window, manualWindows, stops, holding,
    reason: pause?.reason, linked, movementChoice, sites, actions: menu.map(offer),
    run: run && [run.server, run.position, run.phase],
    corp: [view.corp.credits, view.corp.clicks], runner: [view.runner.credits, view.runner.clicks, view.runner.tags],
  }
}

function result(frame) {
  return {
    trace: frame.trace,
    by: frame.by,
    views: frame.views.map((view, i) => seat(view, sides[i], frame.by)),
  }
}

const actual = native(['--timing'], scenarios.map(s => JSON.stringify(s.input))).split('\n').map(line => JSON.parse(line))
assert.equal(actual.length, scenarios.length)
const failures = []
const coverage = new Set()
const policies = new Set()
const paidStops = new Set()
const smart = new Set()
const validated = new Map()
let matched = 0
for (const [i, scenario] of scenarios.entries()) {
  const verified = []
  validated.set(scenario.name, verified)
  for (const [j, frame] of scenario.frames.entries()) {
    const label = scenario.name + ' step ' + j
    const candidate = actual[i][j]
    if (!candidate || candidate.error) {
      failures.push(label + ' ' + (candidate?.error ?? 'missing frame'))
      break
    }
    const expected = result(frame)
    const observed = result(candidate)
    const diff = difference(observed, expected, label)
    if (diff) {
      failures.push(diff)
      if (process.env.TRACE7_DIFF_TIMING === scenario.name)
        console.error(JSON.stringify({ j, observed, expected }))
      break
    }
    for (const [by, window, , outcome] of observed.trace) {
      const tuple = [window, by, outcome].join('/')
      coverage.add(tuple)
      policies.add(scenario.policy + '/' + tuple)
      const prefs = scenario.input.timing[by]
      if (!prefs?.manualWindows && !prefs?.stops?.[window]) smart.add(tuple)
      if (outcome !== 'stop') continue
      const actor = observed.views[sides.indexOf(by)]
      assert.equal(actor.window, window, label)
      assert.ok(actor.actions.find(a => a.kind === 'continue')?.labelMessage, label + ' needs a localized pass')
      if (scenario.policy === 'able' && actor.actions.some(a =>
        a.id && a.dynamic !== 'pump' && ['ability', 'dynamic-ability', 'rez'].includes(a.kind) && a.labelMessage))
        paidStops.add(window + '/' + by)
    }
    verified.push(observed)
    matched++
  }
  if (actual[i].length > scenario.frames.length) failures.push(scenario.name + ' produced excess frames')
}
if (failures.length) {
  console.error(failures.join('\n'))
  throw Error(failures.length + ' divergent timing scripts after ' + matched + ' matching decisions')
}
const expectedTuples = new Set()
for (const window of windows) for (const side of sides) {
  const pair = window + '/' + side
  for (const [policy, outcome] of [['manual', 'stop'], ['always', 'stop'], ['pass', 'pass'], ['able', 'pass']])
    assert.ok(policies.has(policy + '/' + pair + '/' + outcome), 'Missing ' + policy + ' ' + outcome + ' for ' + pair)
  assert.ok(paidStops.has(pair), 'Missing a paid choice in an If able stop for ' + pair)
  const outcomes = ['stop', 'pass']
  if (window === 'response' || window === 'movement' && side === 'runner') outcomes.push('combine')
  for (const outcome of outcomes) {
    const tuple = [window, side, outcome].join('/')
    expectedTuples.add(tuple)
    assert.ok(coverage.has(tuple), 'Missing timing comparison ' + tuple)
    assert.ok(smart.has(tuple), 'Missing Smart comparison ' + tuple)
  }
}
assert.deepEqual(coverage, expectedTuples)

function privateCase(id) {
  const frame = validated.get('puzzle/private/' + id).find(f => f.views[1].window === 'approach-ice')
  assert.equal(frame.by, 'runner')
  assert.equal(frame.views[1].actions.some(a => a.id === artist.runner.identity), id === 'cleaver')
  return frame.views[0]
}
assert.deepEqual(privateCase('cleaver'), privateCase('sure_gamble'), 'Corp learned what was in the grip')

function intention(choice, state) {
  const frame = validated.get('puzzle/artist/interrupt-' + choice)
    .find(f => f.views[1].movementChoice?.state === state)
  assert.deepEqual(frame.views[1].movementChoice, {
    state, choice, ...(state === 'interrupted' && { id: 'spin_doctor' }),
  })
  return frame.views[0]
}
for (const state of ['queued', 'interrupted'])
  assert.deepEqual(intention('jack-out', state), intention('continue', state), 'Corp learned the queued choice')
console.log('Paid timing passed ' + scenarios.length + ' scripts, ' + matched + ' decisions and ' + coverage.size + ' outcomes')
