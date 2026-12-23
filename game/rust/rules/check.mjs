// Compare the two seats after the same ordered choices in both engines.
// From game/ run node --experimental-strip-types rust/rules/check.mjs
import assert from 'node:assert/strict'
import { native } from './driver.mjs'
import { cards, decks } from '../../catalog.ts'
import { difference } from './structured.mjs'
import { Match } from '../../engine.ts'
import { referenceView } from './reference.mjs'
import { puzzles } from '../../puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { selectSetup } from '../../story/setup.ts'

import { coverage, projection, sides } from './projection.mjs'
import { eventStream } from './causes.mjs'
const reach = coverage()
const interactive = process.argv.includes('--all-fields')
const { liveTiming, privateBoard } = await import('../../server/model.ts')
const { controlsComparison } = interactive ? await import('./controls.mjs') : {}
const { historyComparison } = interactive ? await import('./history.mjs') : {}
const differences = new Map()
function expectedView(view) { reach.observe(view); return projection(view, { journal: true }) }

function deck(list) {
  return {
    identity: list.identity,
    copies: Object.entries(list.cards).flatMap(([id, count]) => Array(count).fill(id)),
  }
}

const requests = [], expected = []
function record(format, seed, plan, { corpFixture, runnerFixture, manual = false, control } = {}) {
  const lists = sides.map(s => decks[format + '-' + s])
  // An isolated stack forces particular draws, independent of shuffling.
  if (corpFixture) lists[0] = { ...lists[0], cards: { [corpFixture]: 34 } }
  if (runnerFixture) lists[1] = { ...lists[1], cards: { [runnerFixture]: 34 } }
  const game = new Match(seed, ...lists)
  if (manual) for (const side of sides) game.applyTiming({ side, settings: { manualWindows: true } })
  follow({seed, format, manual, decks: lists.map(deck)}, game, plan, corpFixture, control)
}

function fromPosition(puzzle, plan = [], control) {
  const {corp, runner} = puzzleDecks(puzzle)
  const seed = puzzleSeed(puzzle)
  follow({seed, format: 'puzzle', puzzle, decks: [corp,runner].map(deck)}, new Match(seed, corp, runner, undefined, puzzle), plan, undefined, control)
}

function follow(request, game, plan, corpFixture, control) {
  const {format, seed} = request
  if (process.env.TRACE7_CASE && !seed.includes(process.env.TRACE7_CASE)) return
  const choices = []
  const streams = sides.map(() => eventStream())
  const opening = expected.length
  // Match the two-player table in timeline/reference.rs. The engine
  // quotes possible responses even when the seat's policy forbids them.
  const table = { room: 'reference' }
  if (control?.kind === 'review') {
    request.control = control
    game.applyTiming({ side: 'runner', settings: { reviewPrograms: true, stops: { payment: 'always' } } })
  }
  function observe() {
    const boards = sides.map(s => referenceView(game, s, interactive))
    table.winner = game.winner
    // Match the live server boundary. Engine views still contain the original
    // HQ order and physical copy handles used to resolve central accesses.
    const seats = boards.map((v, i) => privateBoard(v, sides[i]))
    const live = () => seats.map(v => liveTiming(table, v))
    let pair = interactive ? live() : seats
    if (table.nextAction) {
      const { side, action } = table.nextAction
      assert.equal(pair[sides.indexOf(side)].nextAction?.key, action.key)
      assert.equal(pair[sides.indexOf(side)].prepare, undefined)
    }
    if (control?.kind === 'prepare' && choices.length === plan.length) {
      const { side, pick } = control
      const waiting = pair[sides.indexOf(side)]
      assert.notEqual(waiting.decision, side)
      const index = waiting.prepare.actions.findIndex(pick)
      assert.notEqual(index, -1, 'Missing Smart preparation')
      const prepared = waiting.prepare.actions[index].key
      table.pendingTiming = { side, settings: { prepared } }
      request.control = { kind: 'prepare', side, index }
      pair = live()
      assert.equal(pair[sides.indexOf(side)].prepared, prepared)
    }
    const label = [format, seed, corpFixture, request.manual ? 'manual' : null, ...choices]
      .filter(v => v != null).join('/')
    const reference = pair.map((view, seat) => streams[seat](view, label + '/' + sides[seat]))
    expected.push({
      label, views: reference.map(expectedView), first: expected.length === opening,
      history: interactive ? reference : null,
      raw: interactive && process.env.TRACE7_DIFF_FIELD ? pair : null,
    })
    return pair[sides.indexOf(game.actingSeat)]
  }
  for (const step of plan) {
    const { actions, nextActions } = observe()
    const index = actions.findIndex(typeof step === 'function' ? step : a => a.kind === step)
    assert.notEqual(index, -1, `${format}/${seed} missing ${step}`)
    // The private next click submits an ordinary pass. Compare the
    // resulting offer while the other seat has priority to interrupt it.
    if (control?.kind === 'next' && choices.length + 1 === plan.length) {
      const side = game.actingSeat
      assert.equal(actions[index].kind, 'continue')
      const next = nextActions.findIndex(control.pick)
      assert.notEqual(next, -1, 'Missing queued click')
      const action = nextActions[next]
      const quote = game.validateNextClick(side, action.key, {})
      table.nextAction = { side, action, quote, plan: {} }
      request.control = { kind: 'next', side, index: next }
    }
    if (control?.kind === 'retain' && choices.length + 1 === plan.length) {
      request.control = control
      assert.equal(actions[index].keepTurnPass, true)
      game.apply(game.actingSeat, actions[index].key, { keepTurnPass: true })
    } else game.apply(game.actingSeat, actions[index].key)
    choices.push(index)
  }
  observe()
  if (control?.kind === 'respond') {
    // The inactive seat can request a response even with no paid ability.
    // Apply a pending stop to the active seat before opening that window.
    request.control = control
    const owner = game.actingSeat
    assert.notEqual(owner, control.side)
    assert.deepEqual(game.project(control.side, true).responses, [])
    game.applyTiming({ side: owner, settings: { stops: { response: 'always' } } })
    game.apply(control.side, 'respond')
    assert.equal(observe().responding, control.side)
  }
  requests.push(JSON.stringify({ ...request, choices, interactive }))
}

const firstTurn = ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select']
if (interactive) {
  record('starter', 'manual-queue', ['keep', 'keep', 'continue', 'continue', 'continue'], {
    manual: true, control: { kind: 'next', pick: a => a.kind === 'credit' },
  })
}
const installs = new Set(['agenda', 'asset', 'ice', 'upgrade', 'program', 'hardware', 'resource'])
const install = a => a.kind === 'play' && installs.has(cards[a.id]?.type)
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
  // The first encounter on the chosen server changes the subroutine to
  // damage. On a second run the same ice ends the run as printed.
  const runHq = a => a.kind === 'run' && a.server === 'hq'
  const nextTurn = ['end-turn', ...passes, ...passes, ...passes]
  record('starter', 'bankhar', [
    'keep', 'keep', ...passes, ...passes, a => install(a) && a.server === 'hq',
    ...passes, ...gain, ...gain, ...nextTurn,
    install, ...passes, ...gain, ...gain, ...gain, ...nextTurn,
    ...gain, ...gain, ...gain, 'end-turn', 'select', ...passes, ...passes,
    a => a.mode === 'hq', ...passes, runHq, ...passes, ...(manual ? ['continue'] : []),
    'rez', ...passes, 'continue', ...(manual ? ['continue'] : []), ...passes,
    'continue', ...passes, 'choice', ...passes, runHq, ...passes, ...passes,
    'continue', ...(manual ? ['continue'] : []), ...passes,
  ], { corpFixture: 'palisade', runnerFixture: 'tsakhia_bankhar_gantulga', manual })
  // A single public trigger can be answered early in Smart timing. After
  // returning its source to HQ the public activation and remaining modes
  // survive, but the new handle must be private to the Corp.
  for (const corpFixture of ['wall_to_wall', 'phat_gioan_baotixita', 'daily_quest']) {
    const modes = corpFixture === 'wall_to_wall'
      ? ['return', 'gain', 'draw'].map(mode => a => a.mode === mode) : []
    record('starter', 'wall2', [
      'keep', 'keep', ...passes, ...passes, ...campaign, ...gain, ...gain,
      'end-turn', ...passes, ...runnerTurn, ...passes, ...modes, ...passes,
    ], { corpFixture, manual })
  }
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

// An operation stays public across both bids, but only the current bidder
// can commit a price. Compare ties, tag rewards and installed-card choices.
const operationBase = puzzles.find(p => p.id === 'liquid-assets')
const opBid = n => a => a.kind === 'choice' && a.mode === n
for (const [card, ...answers] of [
  ['hatchet_job', opBid(0), opBid(0), a => a.id === 'akamatsu_mem_chip'],
  ['enforcing_loyalty', opBid(1), opBid(1), a => a.id === 'the_class_act'],
  ['snatch_and_grab', opBid(0), opBid(0), a => a.answer === false],
  ['snatch_and_grab', opBid(0), opBid(0), a => a.answer === true],
  ['threat_level_alpha', opBid(0), opBid(0)],
  ['threat_level_alpha', opBid(2), opBid(3)],
  ['nonequivalent_exchange', a => a.answer === true],
  ['nonequivalent_exchange', a => a.answer === false],
  ['best_defense', a => a.id === 'akamatsu_mem_chip'],
  ['retribution', a => a.id === 'akamatsu_mem_chip'],
  ['market_forces'],
  ['witness_tampering', opBid(0)],
]) {
  fromPosition({ ...operationBase, id: 'operation-' + card, servers: [],
    rig: ['akamatsu_mem_chip', 'the_class_act'],
    corp: { ...operationBase.corp, identity: 'the_syndicate_profit_over_principle', credits: 8, hand: [card] },
    runner: { ...operationBase.runner, identity: 'the_catalyst_convention_breaker', credits: 4, tags: 2 } },
    [a => a.id === card, ...answers])
}

// Continue through private picks, not just the first offer. A second
// printed virus, for example, leaves the first copy in the heap until
// the Runner decides whether to collect one or both.
const choose = id => a => a.id === id
for (const [card, ...answers] of [
  ['deja_vu', choose('leech'), choose('botulus')],
  ['deja_vu', choose('botulus'), a => a.mode === 'decline'],
  ['express_delivery', choose('unity')],
  ['reboot_express_delivery', choose('cleaver'), choose('unity')],
  ['special_order', choose('carmen')],
  ['networking', a => a.answer === true],
  ['uninstall', choose('akamatsu_mem_chip')],
  ['career_fair', choose('telework_contract')],
  ['modded', choose('cleaver')],
]) {
  fromPosition({
    id:'event-' + card, title:card, side:'runner', clicks:4,
    target:{kind:'steal',card:'offworld_office',server:'remote1'},
    corp:{identity:'the_syndicate_profit_over_principle', credits:5, hand:['hedge_fund'], deck:['hedge_fund']},
    runner:{identity:'the_catalyst_convention_breaker', credits:8, tags:1,
      hand:[card,'cleaver','unity','telework_contract','daily_casts'],
      discard:['leech','sure_gamble','botulus'], deck:['unity','carmen','cleaver','sure_gamble','jailbreak','unity']},
    servers:[], rig:['akamatsu_mem_chip','mayfly'],
  }, [choose(card), ...answers])
}

// The second install must use the changed site price. An existing outer
// ice can be kept, and only the Corp sees the incoming card before a rez.
for (const [operation, ...steps] of [
  ['shipment_from_mirrormorph', 'tithe', 'hq', 'palisade', 'hq', 'decline', 'decline'],
  ['interns', 'palisade', 'remote1', 'decline'],
  ['reanimation_protocol', 'remote1', 'decline'],
]) {
  fromPosition({
    ...operationBase, id: 'install-' + operation,
    servers: [{id:'remote1', root:[], ice:[{ id:'palisade', rezzed:true }]}],
    corp: { ...operationBase.corp, identity:'the_syndicate_profit_over_principle', credits:15,
      hand:[operation, 'regolith_mining_license', 'tithe', 'palisade'], discard:['palisade'] },
    runner: { ...operationBase.runner, identity:'the_catalyst_convention_breaker' },
  }, [operation, ...steps].map(step => a => a.id === step || a.server === step || a.mode === step))
}

// Existing authored positions begin in the action phase. Compare hidden
// copy identities, solver-only progress and the first legal commands.
for (const id of ['cover-charge', 'change-of-address', 'late-edition', 'third-from-the-top',
  'seed-money', 'stress-fracture', 'after-hours', 'fresh-coat', 'paid-overtime',
  'side-channel', 'critical-mass', 'paid-in-full', 'express-delivery', 'double-exposure', 'incubation']) {
  fromPosition(puzzles.find(p => p.id === id))
}
const opening = puzzles.find(p => p.id === 'cover-charge')
const remoteRun = a => a.kind === 'run' && a.server === 'remote1'
const server = (root, ice = []) => ({id: 'remote1', root, ice})
if (interactive) {
  // Arissana gets priority before the Corp rezzes the approached Tithe.
  // The editor position seeds a two-player room, not a puzzle session.
  fromPosition({ ...opening, id: 'smart-prepare', clicks: 3,
    corp: { identity: 'the_syndicate_profit_over_principle', credits: 10, deck: ['hedge_fund'] },
    runner: { identity: 'arissana_rocha_nahu_street_artist', credits: 5, hand: ['unity'] },
    servers: [server(['superconducting_hub'], [{ id: 'tithe', rezzed: false }])],
  }, [remoteRun], { kind: 'prepare', side: 'corp', pick: a => a.kind === 'rez' && a.id === 'tithe' })
}
// Compare every printed row before the approach, on encounter, and after
// it fires. A mandatory cost may end the run before the break window.
for (const ice of [
  'heimdall_1_0', 'viktor_1_0', 'rototurret', 'neural_katana', 'wall_of_thorns',
  'tollbooth', 'hadrians_wall', 'ice_wall', 'enigma', 'wall_of_static', 'janus_1_0',
  'hourglass', 'eli_1_0', 'bastion', 'quandary', 'rainbow', 'fire_wall', 'pachinko',
  'spiderweb', 'cobra', 'vanilla', 'battlement', 'envelope', 'scatter_field',
]) {
  const advanced = ['ice_wall', 'hadrians_wall', 'fire_wall'].includes(ice)
  const piece = {id: ice, rezzed: true, ...(advanced && {counters: {advancement: 2}})}
  const encounter = { ...opening, id: 'encounter-' + ice, servers: [server([], [piece])],
    runner: { ...opening.runner, credits: 3, hand: Array(4).fill('sure_gamble') } }
  fromPosition(encounter, [remoteRun, 'continue'])
  if (ice === 'tollbooth') {
    fromPosition({...encounter, id: 'unaffordable', runner: {...encounter.runner, credits: 2}},
      [remoteRun])
  }
}

// A trace pauses a firing sequence twice, even when the Corp is broke.
// Compare the public bid, private offer and next row after funding and ties.
const bid = amount => a => a.kind === 'choice' && a.mode === amount
for (const [ice, bids] of [
  ['hunter', [0, 0]], ['hunter', [0, 3]], ['shadow', [1, 0]],
  ['viper', [0, 0, 0, 3]], ['caduceus', [0, 0, 2, 3]],
  ['turnpike', [0, 0]], ['veritas', [1, 0]], ['resistor', [0, 0]],
  ['muckraker', [0, 1, 0, 2, 0, 0]], ['gutenberg', [0, 0]],
  ['executive_functioning', [0, 0]], ['ichi_1_0', [0, 1]],
]) {
  fromPosition({ ...opening, id: 'trace-' + ice,
    servers: [server([], [{id: ice, rezzed: true}])],
    runner: { ...opening.runner, credits: 3, hand: Array(4).fill('sure_gamble') } },
    [remoteRun, 'continue', ...bids.map(bid)])
}

// Even an agenda in the root must allow the Corp to bluff a defensive
// upgrade before approaching rezzed ice. The installed identity stays hidden.
for (const root of ['offworld_office', 'mitra_aman']) {
  fromPosition({ ...opening, id: 'bluff-' + root,
    servers: [server([root], [{id: 'enigma', rezzed: true}])] },
    [remoteRun, 'continue', 'continue'])
}

// Accepting the approach reaction may swap in ice from a private zone.
// Declining goes straight to the old encounter.
for (const answer of [false, true]) {
  const replace = answer ? [a => a.id === 'ice_wall', 'rez'] : []
  fromPosition({ ...opening, id: 'swap-' + answer, corp: { ...opening.corp, credits: 8, hand: ['ice_wall'] },
    servers: [server([{id: 'mitra_aman', rezzed: true}], [{id: 'enigma', rezzed: true}])] },
    [remoteRun, a => a.answer === answer, ...replace, 'continue'])
}

// Visible strength changes and break quotes must use the same modifiers.
// These positions have no hidden root and therefore no pre-approach stop.
for (const breaker of ['cleaver', 'battering_ram', 'echelon']) {
  fromPosition({ ...opening, id: 'boost-' + breaker, rig: [breaker],
    runner: { ...opening.runner, hand: ['sure_gamble'], credits: 12 },
    servers: [server([], [{id: 'hadrians_wall', rezzed: true}])] },
    [remoteRun, a => a.dynamic === 'pump', a => a.dynamic === 'pump'])
}

// Cover exact funding, declining an affordable steal and a points delay
// when the same type of cost-free access normally ends the game.
for (const [id, credits, access] of [
  ['bellona', 5, 'steal'], ['bellona', 5, 'leave'], ['bellona', 4, 'leave'],
  ['project_vacheron', 0, 'steal'],
]) {
  fromPosition({ ...opening, id: 'steal-' + id + '-' + credits + '-' + access,
    servers: [server([id])], runner: { ...opening.runner, credits } },
    [remoteRun, 'continue', 'continue', a => a.access === access])
}
for (const id of ['ghosttongue', 'running_hot']) {
  fromPosition({ ...opening, id: 'cost-' + id, servers: [],
    runner: { ...opening.runner, credits: 6, hand: [id, 'sure_gamble', 'sure_gamble'] } },
    [a => a.id === id, a => a.id === 'sure_gamble'])
}
fromPosition({ ...opening, id: 'remote-abilities', rig: ['light_the_fire'],
  runner: { ...opening.runner, hand: ['sure_gamble', 'sure_gamble'] } },
  [a => a.id === 'light_the_fire', 'continue', 'continue'])
// The click commits before picking a local target. Only the selection
// spends the credits and marks this activation used for the turn.
const exposure = puzzles.find(p => p.id === 'double-exposure')
const toStart = [
  a => a.id === 'the_holo_man', a => a.id === 'offworld_office', 'score', 'end-turn',
  'credit', 'credit', 'credit', 'credit', 'end-turn',
]
// Early answers are optional. A pass alone must still ask at turn start.
for (const pass of [[], ['continue']]) {
  fromPosition(exposure, [
    ...toStart, ...pass, a => a.mode === 'remote2',
    a => a.id === 'the_holo_man', a => a.id === 'project_vacheron',
    a => a.kind === 'advance' && a.id === 'project_vacheron',
    a => a.kind === 'advance' && a.id === 'project_vacheron', 'score',
  ])
  fromPosition(exposure, [...toStart, ...pass, a => a.mode === 'decline'])
}
const drago = puzzles.find(p => p.id === 'paid-in-full')
fromPosition(drago, ['advance', a => a.id === 'drago_ivanov' && a.kind === 'ability'])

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

// Include directed coverage beyond the ordinary campaign runs with
// --extended. TRACE7_CASE restricts a diagnostic to matching seeds.
if (process.argv.includes('--extended')) {
  // The active condition stays on the score card when a private copy
  // enters and leaves storage. A single legal agenda requires no pick.
  for (const single of [true, false]) {
    const scored = single ? ['glenn_station'] : ['glenn_station', 'hostile_takeover']
    fromPosition({ ...opening, id: 'scored-storage-' + scored.length,
      turns: 2, target: { kind: 'points' }, clicks: 1, rig: [], servers: [],
      corp: { identity: 'the_syndicate_profit_over_principle', hand: ['mca_informant', 'mca_informant'],
        scored, deck: ['hedge_fund', 'hedge_fund'], credits: 5 },
      runner: { identity: 'the_catalyst_convention_breaker', hand: ['political_graffiti'], credits: 5 } },
      ['play', 'continue', ...(single ? [] : [choose('glenn_station')]), 'end-turn',
        'ability', choose('mca_informant'), 'ability'])
  }
  // A resolving event becomes a public bank during its server choice.
  // The installed breaker's printed ability order also applies to previews.
  fromPosition({ ...opening, id: 'resolving-stealth', servers: [],
    runner: { ...opening.runner, hand: ['aircheck'], credits: 5 },
    rig: ['cezve', 'mantle', 'penumbral_toolkit', 'penrose'] }, [choose('aircheck')])
  if (interactive) {
    fromPosition({ ...opening, id: 'program-review', servers: [], rig: ['leech'],
      runner: { ...opening.runner, hand: ['cleaver'], credits: 8 } },
      [choose('cleaver')], { kind: 'review' })
    fromPosition({ ...exposure, id: 'kept-pass' }, [...toStart, 'continue'], { kind: 'retain' })
    record('starter', 'response-control', ['keep', 'keep'], { control: { kind: 'respond', side: 'runner' } })
  }
  // Progress changes the objective from HQ to Archives as soon as the
  // Runner completes the breach. Use the same authored opening inventory.
  const mission = 'receipt', seed = 'mission-' + mission
  const lists = sides.map(s => decks['starter-' + s])
  const setup = selectSetup(mission, ...lists, () => assert.fail('Expected a deterministic mission'))
  follow({ seed, format: 'starter', decks: lists.map(deck), mission: [mission, setup] },
    new Match(seed, ...lists, mission),
    [...firstTurn, a => a.kind === 'run' && a.server === 'hq', 'continue', a => a.access === 'leave'])
  // Two installed copies can offer the same replacement. Keep both public
  // handles, select the second and verify that only its hosted pile changes.
  record('starter', 'duplicate-source', [
    'keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select',
    choose('cupellation'), choose('cupellation'), a => a.kind === 'run' && a.server === 'archives', 'continue',
    (a, _, offers) => a.accessSource === 'cupellation' && offers.findLast(candidate => candidate.accessSource === a.accessSource) === a,
  ], { corpFixture: 'hedge_fund', runnerFixture: 'cupellation' })

  // A single legal countermeasure commits before the fatal result. The
  // operation, not the prevention source, must own the remaining damage.
  fromPosition({ ...assets, id: 'prevent-boom', servers: [], rig: ['crash_space'],
    corp: { ...assets.corp, hand: ['boom'] },
    runner: { ...assets.runner, hand: ['jailbreak'], tags: 2 } },
    [choose('boom'), bid(3)])
  fromPosition({ ...assets, id: 'failed-draw', servers: [],
    corp: { ...assets.corp, hand: ['anonymous_tip'], deck: ['hedge_fund'] } },
    [choose('anonymous_tip')])
  fromPosition({ ...assets, id: 'winning-score',
    corp: { ...assets.corp, scored: ['send_a_message', 'send_a_message'] },
    servers: [server([{ id: 'offworld_office', counters: { advancement: 4 } }])] }, ['score'])

  // Compare the first-run restriction before play and the remaining option
  // after committing the event. No legal destination can start a run.
  fromPosition({ ...opening, id: 'prohibited-remote',
    runner: { ...opening.runner, hand: ['bravado'], credits: 7 },
    servers: [server([{ id: 'front_company', rezzed: true }], ['palisade'])] },
    [choose('bravado')])

  // Both players see the bid stakes. Only the bidder sees current offers.
  fromPosition({ ...opening, id: 'psi-bids', corp: { ...opening.corp, credits: 6 },
    servers: [server([{ id: 'letheia_nisei', rezzed: true }])] },
    [remoteRun, 'continue', bid(0), bid(0)])
  // The Runner's choice either settles immediately or queues another
  // decision. Both follow-ups still belong to the same scoring trigger.
  for (const setup of [{ id: 'split-groups' }, { id: 'split-groups-queued', rig: ['leech', 'cleaver'] }]) {
    fromPosition({ ...assets, ...setup,
      servers: [server([{ id: 'reboot_psychomagnetic_pulse', counters: { advancement: 6 } }])] },
      ['score', a => a.splitMask === 1, a => a.splitMask === 1])
  }
  fromPosition({ ...assets, id: 'private-cultivate', servers: [],
    corp: { ...assets.corp, hand: ['cultivate'],
      deck: ['palisade', 'whitespace', 'tithe', 'hedge_fund', 'offworld_office'] } },
    [choose('cultivate'), choose('hedge_fund'), choose('offworld_office'), choose('palisade'), choose('whitespace')])
  fromPosition({ ...assets, id: 'name-archives', servers: [],
    corp: { ...assets.corp, hand: ['reclamation_order'], discard: ['hedge_fund'] } },
    [choose('reclamation_order')])

  // Revealing the facedown discard is public. Only the Runner receives
  // matching optional replacements and a quote for this exact ordering.
  fromPosition({ ...opening, id: 'archives-offers', servers: [], rig: ['archives_interface'],
    corp: { ...opening.corp, discard: [{ id: 'hedge_fund', faceup: false }, 'offworld_office', 'send_a_message'] } },
    [a => a.kind === 'run' && a.server === 'archives', 'continue'])
  fromPosition({ ...opening, id: 'after-success', turns: 2, servers: [] },
    [a => a.kind === 'run' && a.server === 'archives', 'continue', 'credit', 'end-turn'])
  fromPosition({ ...opening, id: 'multiple-accesses', servers: [],
    corp: { ...opening.corp, deck: ['hedge_fund', 'hedge_fund'] },
    runner: { ...opening.runner, hand: ['the_makers_eye'], credits: 10 } },
    [choose('the_makers_eye'), 'continue', a => a.access === 'leave'])

  // A memory shortage requires a real program replacement. A Stealth
  // source can be saved for later even when the pool covers this boost.
  fromPosition({ ...opening, id: 'replace-program', servers: [], rig: ['cleaver', 'carmen', 'unity', 'leech'],
    runner: { ...opening.runner, hand: ['cleaver'], credits: 8 } },
    [choose('cleaver'), choose('leech')])
  fromPosition({ ...opening, id: 'fund-boost', rig: [{ id: 'ghost_runner', counters: { credit: 1 } }, 'cleaver'],
    servers: [server([], [{ id: 'hadrians_wall', rezzed: true }])] },
    [remoteRun, a => a.id === 'cleaver' && a.dynamic === 'pump', bid(0)])
}

assert(requests.length, 'No scripted games matched the requested seed')
const rows = native([], requests).split('\n')
assert.equal(rows.length, expected.length, 'Incorrect number of projected positions')
let failedSeats = 0
let mismatches = 0
let lastPair, streams
for (const [index, { label, views, history, raw, first }] of expected.entries()) {
  const pair = JSON.parse(rows[index])
  if (first) streams = sides.map(() => eventStream(true))
  for (const [seat, name] of sides.entries()) {
    let failed = false
    const actual = streams[seat](pair[seat], label + '/' + name)
    if (interactive) {
      const reference = history[seat]
      const previous = first ? undefined : expected[index - 1].history[seat]
      const prior = first ? undefined : lastPair[seat]
      const report = (key, detail) => {
        if (!differences.has(key)) console.error('First mismatch', key, name, label, detail)
      }
      const fields = [...controlsComparison(reference, actual, report), ...historyComparison(reference, actual, previous, prior, report)]
      failed = fields.length > 0
      for (const key of fields) {
        const n = differences.get(key) ?? 0
        if (process.env.TRACE7_DIFF_FIELD === '*' || process.env.TRACE7_DIFF_FIELD === key)
          console.error(JSON.stringify({ key, name, label, reference:raw[seat][key], native:pair[seat][key] }))
        differences.set(key, n + 1)
      }
    }
    const detail = difference(projection(actual, { journal: true, native: true }), views[seat])
    if (detail) {
      console.error('Different projection for', name, label, detail)
      mismatches++
    }
    if (failed || detail) failedSeats++
  }
  lastPair = pair
}
reach.report('scripts')
if (failedSeats) {
  if (differences.size) console.error('Server field differences by seat', Object.fromEntries(differences))
  if (mismatches) console.error(`${mismatches} seat projections differed`)
  console.error(`Parity failed in ${failedSeats} of ${rows.length * 2} seat comparisons across ${requests.length} games`)
  process.exitCode = 1
} else {
  console.log(`${requests.length} games, ${rows.length * 2} seat projections matched`)
}
