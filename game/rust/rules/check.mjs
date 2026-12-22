// Compare the two seats after the same ordered choices in both engines.
// From game/ run node --experimental-strip-types rust/rules/check.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { puzzles } from '../../puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'

const sides = ['corp', 'runner']
const fields = [
  'side', 'turn', 'active', 'decision', 'phase', 'window', 'winner', 'winCondition',
  'corp', 'runner', 'servers', 'rig', 'actions', 'focus', 'prompt', 'promptMessage',
  'earlyChoice', 'reaction', 'run', 'runSource', 'accessing', 'centralRuns', 'successfulRun', 'lastSuccessfulRun',
  'manualWindows', 'manualFunding', 'holding', 'stops', 'reviewPrograms', 'programInstall',
  'pickHint', 'pickHintMessage', 'funding', 'naming', 'puzzleCount',
]

// The server attaches signatures, transcripts and history after projection.
// Compare the complete actor offer including localization, except its MAC.
function projection(view) {
  const values = Object.fromEntries(fields.filter(k => view[k] !== undefined).map(k => [k, view[k]]))
  values.actions = values.actions.map(({ key, ...action }) => action)
  return JSON.parse(JSON.stringify(values))
}

function deck(list) {
  return {
    identity: list.identity,
    copies: Object.entries(list.cards).flatMap(([id, count]) => Array(count).fill(id)),
  }
}

const requests = [], expected = []
function record(format, seed, plan, { corpFixture, manual = false } = {}) {
  const lists = sides.map(s => decks[format + '-' + s])
  // An isolated stack forces particular draws, independent of shuffling.
  if (corpFixture) lists[0] = { ...lists[0], cards: { [corpFixture]: 34 } }
  const game = new Match(seed, ...lists)
  if (manual) for (const side of sides) game.applyTiming({ side, settings: { manualWindows: true } })
  follow({seed, format, manual, decks: lists.map(deck)}, game, plan, corpFixture)
}

function fromPosition(puzzle, plan = []) {
  const {corp, runner} = puzzleDecks(puzzle)
  const seed = puzzleSeed(puzzle)
  follow({seed, format: 'puzzle', puzzle}, new Match(seed, corp, runner, undefined, puzzle), plan)
}

function follow(request, game, plan, corpFixture) {
  const {format, seed} = request
  const choices = []
  function observe() {
    const pair = sides.map(s => game.project(s, false))
    const label = [format, seed, corpFixture, request.manual ? 'manual' : null, ...choices]
      .filter(v => v != null).join('/')
    expected.push({ label, views: pair.map(projection) })
    return pair[sides.indexOf(game.actingSeat)].actions
  }
  for (const step of plan) {
    const actions = observe()
    const index = actions.findIndex(typeof step === 'function' ? step : a => a.kind === step)
    assert.notEqual(index, -1, `${format}/${seed} missing ${step}`)
    game.apply(game.actingSeat, actions[index].key)
    choices.push(index)
  }
  observe()
  requests.push(JSON.stringify({ ...request, choices }))
}

const firstTurn = ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select']
const install = a => a.kind === 'play' && a.label.startsWith('Install')
for (const format of ['starter', 'boosted']) {
  for (let index = 0; index < 20; index++) {
    const seed = index ? 'view' + index : 'starter'
    record(format, seed, [...firstTurn, install, 'credit', 'credit', 'credit', 'end-turn'])
  }
}
// A Smart Archives breach with only faceup, inert operations must not
// introduce an ordering prompt.
record('starter', 'arch1', [
  'keep', 'keep', a => a.id === 'hedge_fund', a => a.id === 'hedge_fund',
  a => a.id === 'government_subsidy', 'end-turn', a => a.kind === 'run' && a.server === 'archives', 'continue',
])
// Stealing Send a Message pauses the breach for the Corp. Even one
// eligible piece of ice needs a choice between rezzing and declining.
record('starter', 'free13', [
  'keep', 'keep', a => a.id === 'diviner' && a.server === 'hq',
  'credit', 'credit', 'end-turn', a => a.kind === 'run' && a.server === 'rd',
  'continue', a => a.access === 'steal', a => a.kind === 'select' && a.id === 'diviner',
])
// Smart timing groups the campaign payouts. Manual timing offers both
// copies separately. Resolve the second server first and observe the draw.
for (const manual of [false, true]) {
  const passes = manual ? ['continue', 'continue'] : []
  const campaign = [a => a.kind === 'play' && a.server === 'new', 'rez', ...passes]
  const gain = ['credit', ...passes]
  const order = manual ? [(a, i) => a.trigger === 'turnStart' && i === 1] : []
  const runnerTurn = [...passes, ...passes, ...gain, ...gain, ...gain, ...gain, 'end-turn', ...passes]
  const payout = [...runnerTurn, ...passes, ...order, ...passes]
  const plan = ['keep', 'keep', ...passes, ...passes, ...campaign, ...campaign, ...gain, 'end-turn', ...passes, ...payout]
  if (manual) {
    // Reuse the previous order on turn three. Both payouts change on
    // turn four to include trashing and drawing. Draw again after both.
    const corpTurn = [...gain, ...gain, ...gain, 'end-turn']
    plan.push(...corpTurn, ...passes, ...payout,
      ...corpTurn, 'select', ...passes, ...payout, 'draw', ...passes)
  }
  record('starter', 'nico', plan, { corpFixture: 'nico_campaign', manual })
}
// Approach a facedown installation and access it without rezzing.
record('starter', 'starter', [
  'keep', 'keep', a => a.kind === 'play' && a.id === 'nico_campaign' && a.server === 'new',
  'credit', 'credit', 'end-turn', a => a.kind === 'run' && a.server === 'remote1',
  'continue', 'continue', a => a.access === 'trash',
])
// Both owners can see a resolving operation or event. The search results,
// prompts, and actionable selections are still private to the actor.
record('boosted', 'view9', [
  'keep', 'keep', a => a.id === 'predictive_planogram', a => a.mode === 'gain',
])
record('boosted', 'view3', [
  ...firstTurn, a => a.id === 'wildcat_strike', a => a.mode === 'draw',
])
record('boosted', 'view4', [
  ...firstTurn, a => a.id === 'mutual_favor', a => a.id === 'cleaver',
])
record('starter', 'view1', [
  ...firstTurn, a => a.id === 'jailbreak', a => a.mode === 'hq', 'continue',
])
// The actor can preview a toll before passing. The other seat sees the
// approach window until an answer has actually been committed.
record('starter', 'view1', [
  'mulligan', 'mulligan', a => install(a) && a.server === 'hq',
  'credit', 'credit', 'end-turn', a => a.kind === 'run' && a.server === 'hq',
  'continue', 'rez',
])

// The complete quote, pump price and manual subroutine selection all
// depend on the same installed breaker and encountered ice.
record('starter', 'view18', [
  'keep', 'keep', a => a.id === 'palisade' && a.server === 'hq',
  'credit', 'credit', 'end-turn', a => a.id === 'sure_gamble', a => a.id === 'cleaver',
  a => a.kind === 'run' && a.server === 'hq', 'rez', 'dynamic-ability',
])

for (const mode of ['score', 'damage']) {
  record('starter', 'view1', [
    ...firstTurn, a => a.kind === 'run' && a.server === 'rd', 'continue', a => a.mode === mode,
  ], { corpFixture: 'nightmare_archive' })
}
record('starter', 'view1', [
  'keep', 'keep', a => install(a) && a.server === 'new', 'advance', 'credit', 'end-turn',
  a => a.kind === 'run' && a.server === 'remote1', 'continue', 'continue', a => a.answer === true,
], { corpFixture: 'cerebral_overwriter' })

// Existing authored positions begin in the action phase. Compare hidden
// copy identities, solver-only progress and the first legal commands.
for (const id of ['cover-charge', 'change-of-address', 'late-edition', 'third-from-the-top',
  'seed-money', 'stress-fracture', 'after-hours', 'fresh-coat', 'paid-overtime']) {
  fromPosition(puzzles.find(p => p.id === id))
}
const opening = puzzles.find(p => p.id === 'cover-charge')
for (const size of [1, 3]) {
  fromPosition({ ...opening, id: 'draw-selection-' + size, rig: ['the_class_act'],
    runner: { ...opening.runner, deck: ['sure_gamble', 'carmen', 'jailbreak'].slice(0, size) } },
    ['draw', a => a.deckPosition === 1])
}

// The preferred quantity drains the available credits without wasting tags.
const assets = puzzles.find(p => p.id === 'liquid-assets')
fromPosition({ ...assets, id: 'remove-tags', servers: [],
  corp: { ...assets.corp, hand: ['bigger_picture'] },
  runner: { ...assets.runner, tags: 5, credits: 7 } }, [
  a => a.id === 'bigger_picture', a => a.mode === 'take', a => a.mode === 2 && a.amountOffer?.preferred,
])
// Selecting a variable price leaves the card private in HQ. Paying it
// installs the only matching agenda in a new remote before its reveal.
const chain = puzzles.find(p => p.id === 'chain-of-title')
for (const reveal of [false, true]) {
  fromPosition({ ...chain, id: 'variable-target-' + reveal, servers: [] }, [
    a => a.id === 'ip_enforcement', a => a.mode === 2 && a.amountOffer?.preferred, a => a.answer === reveal,
  ])
}

const output = spawnSync('cargo', [
  'run', '--locked', '--offline', '--quiet', '-p', 'trace7-rules', '--example', 'check_views',
], {
  cwd: new URL('../', import.meta.url), encoding: 'utf8',
  input: requests.join('\n'), maxBuffer: 64 * 1024 * 1024,
})
if (output.status !== 0 && output.stderr) throw Error(output.stderr)
if (output.error) throw output.error
if (output.status !== 0) throw Error(`Cargo failed (${output.status})`)
const rows = output.stdout.trim().split('\n')
assert.equal(rows.length, expected.length, 'Incorrect number of projected positions')
let mismatches = 0
for (const [index, { label, views }] of expected.entries()) {
  const pair = JSON.parse(rows[index])
  for (const [seat, name] of sides.entries()) {
    try {
      assert.deepEqual(projection(pair[seat]), views[seat])
    } catch (error) {
      console.error('Different projection for', name, label)
      console.error(error.message.split('\n').filter(line => /^[+-] /.test(line)).slice(0, 24).join('\n'))
      mismatches++
    }
  }
}
if (mismatches) throw Error(`${mismatches} seat projections differed`)
console.log(`${requests.length} games, ${rows.length * 2} seat projections matched`)
