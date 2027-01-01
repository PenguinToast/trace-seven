// Select from the acting seat's live offers, then play the same decisions
// through authenticated checkpoints. Check both views, including links and controls.
// From game/ run node --experimental-strip-types rust/rules/check.mjs
import assert from 'node:assert/strict'
import { native, walk } from './driver.mjs'
import { cards, decks } from '../../catalog.ts'
import { difference } from './structured.mjs'
import { decodeLiveView } from '../../ui/liveMessages.ts'
import { puzzles } from '../../puzzles/index.ts'
import { selectSetup } from '../../story/setup.ts'

import { coverage, projection, sides } from './projection.mjs'
import { eventStream } from './causes.mjs'
import { checkControls } from './controls.mjs'
const reach = coverage()
const interactive = process.argv.includes('--all-fields')

function deck(list) {
  return {
    identity: list.identity,
    copies: Object.entries(list.cards).flatMap(([id, count]) => Array(count).fill(id)),
  }
}

const scenarios = []
function record(format, seed, plan, { corpFixture, runnerFixture, manual = false, control } = {}) {
  const lists = sides.map(s => decks[format + '-' + s])
  // An isolated stack forces particular draws, independent of shuffling.
  if (corpFixture) lists[0] = { ...lists[0], cards: { [corpFixture]: 34 } }
  if (runnerFixture) lists[1] = { ...lists[1], cards: { [runnerFixture]: 34 } }
  follow({seed, format, manual, decks: lists.map(deck)}, plan, control)
}

function fromPosition(puzzle, plan = [], control) {
  follow({seed: 'puzzle/' + puzzle.id, format: 'puzzle', puzzle}, plan, control)
}

function follow(request, plan, control, outcome) {
  if (process.env.TRACE7_CASE && !request.seed.includes(process.env.TRACE7_CASE)) return
  const input = { ...request, interactive, choices: [] }
  if (control?.kind === 'review') input.control = control
  scenarios.push({ input, plan, control, outcome, frames: [] })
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

// Both execution paths can agree on an illegal third install. Vary only
// the source's lifetime, then check the actual option before comparing views.
for (const manual of [false, true]) {
  for (const [name, site, second, earned] of [
    ['stays', 'new', 'nico_campaign', true],
    ['leaves', 'remote2', 'nico_campaign', false],
    ['returns', 'remote2', 'reboot_team_sponsorship', false],
  ]) {
    const id = 'pending-install-' + name + (manual ? '-manual' : '-smart')
    const puzzle = {
      id, side: 'corp', clicks: 3, target: { kind: 'points' },
      corp: { identity: 'weyland_consortium_built_to_last', credits: 12,
        hand: ['pad_campaign', 'nico_campaign', 'ice_wall'], deck: ['hedge_fund'] },
      runner: { identity: 'chaos_theory_wunderkind', credits: 5, deck: ['diesel'] },
      servers: [
        { id: 'remote1', root: [{ id: 'reboot_license_acquisition', counters: { advancement: 5 } }] },
        { id: 'remote2', root: [{ id: 'reboot_team_sponsorship', rezzed: true }] },
      ],
    }
    const destination = site => a => a.server === site || a.mode === site
    follow({ seed: 'puzzle/' + id, format: 'puzzle', puzzle, manual },
      ['score', choose('reboot_license_acquisition'), choose('pad_campaign'),
        destination(site), choose(second), destination('new')], undefined,
      ([corp, runner]) => {
        const install = a => a.kind === 'select' && a.id === 'ice_wall'
        assert.equal(corp.actions.some(install), earned, id)
        assert.equal(runner.actions.some(install), false, id)
        if (earned) assert.ok(corp.actions.some(a => a.mode === 'decline'), id)
      })
  }
}

// A play lasts for this turn even if its card returns to the grip.
// Hosting and trashing are siblings. The Corp cannot choose their order.
for (const manual of [false, true]) {
  for (const recover of [false, true]) {
    const id = 'turn-access-' + (recover ? 'recover' : 'order') + (manual ? '-manual' : '-smart')
    const puzzle = {
      id, side: 'runner', clicks: 4, target: { kind: 'points' },
      corp: { identity: 'weyland_consortium_built_to_last', credits: 5, hand: ['project_atlas'], deck: ['hedge_fund'] },
      runner: { identity: 'chaos_theory_wunderkind', credits: 10, deck: ['diesel'],
        hand: ['by_any_means', recover ? 'deja_vu' : 'diesel'] },
      rig: recover ? [] : ['film_critic'], servers: [],
    }
    const passes = n => Array(manual ? n : 0).fill('continue')
    const retrieve = recover ? [choose('deja_vu'), choose('by_any_means'), ...passes(2)] : []
    const start = [...passes(2), choose('by_any_means'), ...passes(2), ...retrieve,
      a => a.kind === 'run' && a.server === 'hq', 'continue', ...passes(6)]
    const request = { seed: 'puzzle/' + id, format: 'puzzle', puzzle, manual }
    follow(request, start, undefined,
      ([corp, runner]) => {
        assert.equal(runner.runner.points, 0, id)
        assert.equal(runner.runner.hand.length, recover ? 0 : 1, id)
        if (recover) {
          assert.ok(!runner.run, id)
          assert.equal(corp.corp.hand.length, 0, id)
        } else {
          assert.deepEqual(corp.actions, [], id)
          assert.deepEqual(runner.actions.map(a => a.id).sort(), ['by_any_means', 'film_critic'], id)
        }
      })
    if (recover) continue
    for (const host of [true, false]) {
      const branch = { ...puzzle, id: id + (host ? '-host' : '-decline') }
      follow({ ...request, puzzle: branch, seed: 'puzzle/' + branch.id },
        [...start, choose('film_critic'), a => a.answer === host], undefined,
        ([corp, runner]) => {
          assert.ok(!runner.run, id)
          assert.equal(runner.runner.points, 0, id)
          assert.equal(runner.runner.hand.length, host ? 1 : 0, id)
          assert.equal(corp.corp.hand.length, 0, id)
        })
    }
  }
}

// The payment is already public when only the Runner can pick a target.
for (const manual of [false, true]) {
  const id = 'paid-boost-' + (manual ? 'manual' : 'smart')
  const puzzle = {
    id, side: 'runner', clicks: 4, target: { kind: 'points' },
    corp: { identity: 'weyland_consortium_built_to_last', credits: 5, deck: ['hedge_fund'] },
    runner: { identity: 'chaos_theory_wunderkind', credits: 10, deck: ['diesel'] },
    rig: [{ id: 'takobi', counters: { power: 3 } }, 'gordian_blade', 'mayfly'],
    servers: [{ id: 'hq', ice: [{ id: 'enigma', rezzed: true }] }],
  }
  const passes = n => Array(manual ? n : 0).fill('continue')
  follow({ seed: 'puzzle/' + id, format: 'puzzle', puzzle, manual },
    [...passes(2), a => a.kind === 'run' && a.server === 'hq', ...passes(4), choose('takobi')], undefined,
    ([corp, runner]) => {
      for (const seat of [corp, runner]) {
        assert.equal(seat.rig.find(p => p.id === 'takobi').counters.power, 1, id)
      }
      assert.deepEqual(corp.actions, [], id)
      assert.deepEqual(runner.actions.map(a => a.id), ['gordian_blade'], id)
    })
}

// Both extra breaches are part of one run on Archives. Each steal
// contributes to the same run-end condition, even after the upgrade leaves.
for (const manual of [false, true]) {
  for (const disposition of ['leave', 'trash']) {
    const id = 'extra-breaches-' + disposition + (manual ? '-manual' : '-smart')
    const puzzle = {
      id, side: 'runner', clicks: 4, target: { kind: 'points' },
      corp: { identity: 'weyland_consortium_built_to_last', credits: 5,
        hand: ['hostile_takeover'], deck: ['hostile_takeover', 'hedge_fund'] },
      runner: { identity: 'chaos_theory_wunderkind', credits: 10, hand: ['divide_and_conquer'], deck: ['diesel'] },
      servers: [{ id: 'archives', root: [{ id: 'amaze_amusements', rezzed: true }] }],
    }
    const passes = n => Array(manual ? n : 0).fill('continue')
    const steal = a => a.access === 'steal'
    const discard = manual && disposition === 'trash' ? [a => a.access === 'leave'] : []
    follow({ seed: 'puzzle/' + id, format: 'puzzle', puzzle, manual },
      [...passes(2), choose('divide_and_conquer'), 'continue', ...passes(6),
        a => a.access === disposition, ...discard, steal, steal], undefined,
      pair => {
        for (const seat of pair) {
          assert.equal(seat.runner.points, 2, id)
          assert.equal(seat.runner.tags, 2, id)
          assert.ok(!seat.run, id)
        }
      })
  }
}

// Branching over a menu cannot catch a missing option. State the required
// choices independently, then exercise them through both signed seat views.
if (interactive) for (const manual of [true, false]) {
  const passes = n => Array(manual ? n : 0).fill('continue')
  const hq = a => a.kind === 'run' && a.server === 'hq'
  const position = {
    side: 'runner', clicks: 4, target: { kind: 'points' },
    corp: { identity: 'the_syndicate_profit_over_principle', credits: 10,
      deck: ['hedge_fund', 'palisade'], hand: ['hedge_fund'] },
    runner: { identity: 'the_catalyst_convention_breaker', credits: 1,
      deck: ['sure_gamble', 'cleaver', 'sure_gamble'] },
  }
  const check = (name, extras, plan, outcome) => {
    const id = 'obligation-' + name + (manual ? '-manual' : '-smart')
    const puzzle = { ...position, id, ...extras }
    follow({ seed: 'puzzle/' + id, format: 'puzzle', puzzle, manual }, plan, undefined, outcome)
  }
  for (const [tax, clicks, credits] of [['service_outage', 1, 1], ['enhanced_login_protocol', 2, 0]]) {
    const setup = { active: 'corp', clicks: 1, rig: ['always_be_running'],
      corp: { ...position.corp, hand: [tax, 'hedge_fund'] } }
    const start = [...passes(2), choose(tax), ...passes(2), 'end-turn', ...passes(6)]
    check(tax, setup, start, ([corp, runner]) => {
      assert.deepEqual(corp.actions, [])
      for (const kind of ['credit', 'draw']) assert.ok(runner.actions.some(a => a.kind === kind), tax)
      assert.deepEqual(runner.actions.filter(a => a.kind === 'run').map(a => a.server).sort(),
        ['archives', 'hq', 'rd'])
      assert.equal(runner.runner.clicks, 4)
      assert.equal(runner.runner.credits, 1)
    })
    check(tax + '-later', setup, [...start, 'credit', ...passes(2), hq], pair => {
      for (const seat of pair) {
        assert.equal(seat.runner.clicks, 3 - clicks)
        assert.equal(seat.runner.credits, 2 - credits)
      }
    })
  }
  const empty = { active: 'runner', rig: ['crescentus', 'golden'],
    runner: { ...position.runner, credits: 12, hand: [] },
    servers: [{ id: 'hq', ice: [{ id: 'komainu', rezzed: true }] }] }
  const meet = [...passes(2), hq, ...passes(4)]
  check('no-rows', empty, meet, ([corp, runner]) => {
    assert.equal(runner.phase, 'encounter-ice')
    assert.deepEqual(corp.actions, [])
    assert.ok(runner.actions.some(choose('crescentus')))
    assert.ok(!runner.actions.some(a => a.id === 'golden' && !a.dynamic))
  })
  check('derez', empty, [...meet, choose('crescentus')], pair => {
    for (const seat of pair) {
      assert.equal(seat.runner.credits, 12)
      const ice = seat.servers.find(s => s.id === 'hq').ice[0]
      assert.ok(ice && !ice.rezzed)
    }
  })
}

// Effects with different lifetimes can share a source or an encounter.
// Exercise both seats and the actual choices made on returning to a parent.
if (interactive) for (const manual of [true, false]) {
  const passes = n => Array(manual ? n : 0).fill('continue')
  const verify = (name, setup, plan, outcome) => {
    const id = setup.id ?? 'lifetime-' + name + (manual ? '-manual' : '-smart')
    const puzzle = {
      id, side: 'runner', clicks: 4, turns: 3, target: { kind: 'points', count: 7 },
      ...setup,
      corp: { identity: 'the_syndicate_profit_over_principle', credits: 30,
        deck: ['hedge_fund', 'ice_wall', 'beanstalk_royalties'], ...setup.corp },
      runner: { identity: 'the_catalyst_convention_breaker', credits: 30,
        deck: ['sure_gamble', 'diesel', 'dirty_laundry'], ...setup.runner },
    }
    follow({ seed: 'puzzle/' + id, format: 'puzzle', puzzle, manual }, plan, undefined, outcome)
  }

  // Authored prior facts must have the same future consequences as
  // reaching the decision through ordinary play. Reopen both paths.
  const start = passes(2)
  const runOn = server => a => a.kind === 'run' && a.server === server
  // A swap transfers the pending draw without disclosing the hand slot.
  // Both players can decline their own effect, including at exactly 2 credits.
  const drawSetup = {
    side: 'corp', clicks: 3, rig: ['bug'],
    corp: { credits: 7, deck: ['hedge_fund', 'ice_wall', 'enigma'], discard: ['beanstalk_royalties'] },
    runner: { credits: 2 }, servers: [{ id: 'remote1', root: [{ id: 'raman_rai', rezzed: true }] }],
  }
  for (const exchange of [false, true]) for (const reveal of [false, true]) {
    verify('draw-swap-' + exchange + '-' + reveal, drawSetup, [...start, 'draw',
      exchange ? choose('beanstalk_royalties') : a => a.mode === 'decline',
      a => a.answer === reveal], (pair, frames) => {
      const [waiting, offered] = frames.at(-2)
      assert.deepEqual(waiting.actions, [])
      assert.equal(offered.decision, 'runner')
      assert.equal(offered.actions.find(a => a.answer === true)?.terms.cost.args[0], 2)
      assert.ok(offered.actions.some(a => a.answer === false))
      assert.ok(offered.corp.hand.every(c => !c.id))
      const drawn = exchange ? 'beanstalk_royalties' : 'hedge_fund'
      assert.deepEqual(pair[0].corp.hand.map(c => c.id), [drawn])
      for (const seat of pair) {
        assert.equal(seat.corp.clicks, exchange ? 1 : 2)
        assert.equal(seat.runner.credits, reveal ? 0 : 2)
        const seen = seat.events.filter(e => e.kind === 'reveal' && e.source === 'bug').flatMap(e => e.ids)
        assert.deepEqual(seen, reveal ? [drawn] : [])
      }
    })
  }
  const prior = {
    corp: { identity: 'weyland_consortium_built_to_last', credits: 25,
      hand: ['active_policing', 'riot_suppression', 'hedge_fund'], deck: ['ice_wall', 'hedge_fund'] },
    runner: { identity: 'chaos_theory_wunderkind', credits: 15,
      hand: ['scrubbed', 'diesel', 'sure_gamble'], deck: ['dirty_laundry', 'diesel'] },
    servers: [{ id: 'hq', ice: [{ id: 'enigma', rezzed: true }] }],
  }
  const operations = (trash, steal = false) => ([corp, runner]) => {
    assert.deepEqual(runner.actions, [])
    const offered = id => corp.actions.some(a => a.kind === 'play' && a.id === id)
    assert.equal(offered('active_policing'), trash || steal)
    assert.equal(offered('riot_suppression'), trash)
  }
  const strength = n => pair => {
    for (const seat of pair) {
      assert.equal(seat.phase, 'encounter-ice')
      assert.equal(seat.servers.find(s => s.id === 'hq').ice[0].strength, n)
    }
  }
  for (const earlier of [0, 1]) {
    verify('facts-trash-' + earlier, { ...prior, side: 'corp', flags: { lastTrash: earlier } },
      start, operations(Boolean(earlier)))
    verify('facts-ice-' + earlier, { ...prior, flags: { encounters: earlier } },
      [...start, choose('scrubbed'), ...passes(2), runOn('hq'), ...passes(4)], strength(earlier ? 2 : 0))
  }
  verify('facts-steal', { ...prior, side: 'corp', flags: { lastSteal: 1 } }, start, operations(false, true))
  verify('facts-played-ice', prior, [...start, runOn('hq'), 'continue', ...passes(7),
    choose('scrubbed'), ...passes(2), runOn('hq'), ...passes(4)], strength(2))
  verify('facts-played-trash', { ...prior, servers: [...prior.servers, { id: 'remote1', root: ['pad_campaign'] }] },
    [...start, runOn('remote1'), 'continue', 'continue', ...passes(5), a => a.access === 'trash',
      ...passes(2), ...Array(3).fill(['credit', ...passes(2)]).flat(), 'end-turn', ...passes(6)], operations(true))

  // Yagi-Uda can exchange only the protecting copy. With a single
  // outgoing and incoming card Smart finishes both picks automatically.
  const center = { id: 'awakening_center', rezzed: true, hosted: [{ id: 'eli_1_0', rezzed: false }] }
  const swap = { hand: ['ice_wall'], scored: [{ id: 'project_yagi_uda', counters: { agenda: 1 } }] }
  verify('facts-protecting', { corp: swap, servers: [{ id: 'rd', root: [center], ice: [{ id: 'enigma', rezzed: false }] }] },
    [...start, runOn('rd'), ...passes(1), choose('project_yagi_uda'),
      ...manual ? [choose('enigma'), choose('ice_wall')] : []], ([corp, runner]) => {
      for (const seat of [corp, runner]) {
        const server = seat.servers.find(s => s.id === 'rd')
        assert.equal(server.root.length, 1)
        assert.equal(server.ice.length, 1)
        assert.equal(server.root[0].hosted.length, 1)
        assert.equal(server.root[0].hosted[0].id, seat === corp ? 'eli_1_0' : undefined)
        assert.equal(server.ice[0].id, seat === corp ? 'ice_wall' : undefined)
        assert.equal(seat.corp.scored[0].counters.agenda ?? 0, 0)
      }
      assert.ok(runner.actions.some(a => a.answer === false))
      assert.ok(runner.actions.some(a => a.answer === true))
    })
  const pump = a => a.dynamic === 'pump'
  const full = a => a.dynamic === 'auto-pump-and-break'
  const accept = a => a.answer === true
  const leave = a => a.access === 'leave'
  for (const initial of [0, 4]) {
    const setup = {
      rig: ['gordian_blade'], runner: { hand: ['divide_and_conquer'] },
      corp: { hand: ['archangel'], deck: ['archangel', 'hedge_fund'] },
      servers: [{ id: 'archives', ice: [{ id: 'enigma', rezzed: true }] }],
    }
    const first = [...passes(2), choose('divide_and_conquer'), ...Array(initial).fill(pump),
      ...passes(4), full, ...passes(6), 'continue', accept]
    const second = [...first, full, ...passes(2), leave, accept]
    verify('second-' + initial, setup, second, ([corp, runner]) => {
      assert.deepEqual(corp.actions, [])
      assert.equal(runner.actions.find(full)?.creditCost, 1)
      for (const seat of [corp, runner]) {
        assert.equal(seat.rig[0].strength, 6)
        assert.equal(seat.runner.credits, 20)
      }
    })
    verify('paid-' + initial, setup, [...second, full], pair => {
      for (const seat of pair) assert.equal(seat.runner.credits, 19)
    })
  }
  const grant = [a => a.abilityMode === 'boost', ...(manual ? [choose('ice_wall')] : [])]
  verify('power', {
    side: 'corp', clicks: 3, corp: { hand: ['pad_campaign'] },
    servers: [
      { id: 'hq', ice: [{ id: 'ice_wall', rezzed: true }] },
      { id: 'remote1', root: [{ id: 'it_department', rezzed: true, counters: { power: 5 } }] },
      { id: 'remote2', root: [{ id: 'team_sponsorship', rezzed: true }] },
      { id: 'remote3', root: [{ id: 'offworld_office', counters: { advancement: 4 } }] },
    ],
  }, [...grant, ...grant, ...grant, ...passes(2),
    a => a.id === 'pad_campaign' && a.server === 'remote1', 'score',
    choose('team_sponsorship'), choose('it_department'), a => a.server === 'new',
    a => a.kind === 'rez' && a.id === 'it_department', ...passes(2),
    a => a.kind === 'ability' && a.id === 'it_department' && !a.abilityMode,
  ], pair => {
    for (const seat of pair) assert.equal(seat.servers.find(s => s.id === 'hq').ice[0].strength, 4)
  })

  const access = frames => frames.filter(([, runner]) => runner.phase === 'access')
  const checkBreach = (frames, cards, credits, points) => {
    const seen = access(frames)
    assert.deepEqual(seen.map(([, runner]) => runner.focus.id), cards)
    for (const [corp, runner] of seen) {
      assert.equal(corp.focus, undefined)
      assert.deepEqual(corp.actions, [])
      assert.equal(runner.decision, 'runner')
    }
    for (const seat of frames.at(-1)) {
      assert.ok(!seat.run)
      assert.equal(seat.runner.clicks, 3)
      assert.equal(seat.runner.credits, credits)
      assert.equal(seat.runner.points, points)
    }
    return seen
  }
  const agenda = 'offworld_office'
  const divide = 'divide_and_conquer'
  const steal = a => a.access === 'steal'
  const attack = [...passes(2), choose(divide)]
  const approach = [...passes(4), 'continue', ...passes(2)]

  // A conditional breach is earned during the first access. No HQ card
  // or choice may be exposed until both R&D accesses have finished.
  verify('flint', {
    rig: ['raymond_flint', 'r_d_interface'],
    corp: { hand: ['palisade'], deck: ['clone_retirement', 'ice_wall', 'hedge_fund'] },
  }, [...passes(2), a => a.kind === 'run' && a.server === 'rd',
    ...(manual ? approach : Array(4).fill('continue')), steal, leave, leave], (pair, frames) => {
    const seen = checkBreach(frames, ['clone_retirement', 'ice_wall', 'palisade'], 30, 1)
    assert.deepEqual(seen.map(([, r]) => r.corp.hand.filter(c => c.id).length), [0, 0, 1])
    for (const seat of pair) assert.equal(seat.runner.scored.length, 1)
  })

  // Ending the attack inside its first extra breach also cancels the
  // second. The pending R&D card must never be revealed or scored.
  verify('stop', {
    rig: ['gordian_blade'], runner: { hand: [divide] },
    corp: { hand: ['archangel'], deck: [agenda, 'hedge_fund'],
      scored: [{ id: 'nisei_mk_ii', counters: { agenda: 1 } }] },
  }, [...attack, ...approach, ...(manual ? [] : ['continue']), accept, 'continue',
    choose('nisei_mk_ii')], (pair, frames) => {
    for (const seat of pair) {
      assert.ok(!seat.run)
      assert.equal(seat.runner.points, 0)
      assert.equal(seat.corp.scored[0].counters.agenda, 0)
    }
    assert.ok(frames.every(([, r]) => r.focus?.id !== agenda))
  })

  // The two additional breaches have independent quotas. Only the
  // selected central gets a second access, paid for before either starts.
  for (const site of ['hq', 'rd']) {
    const wheel = 'the_turning_wheel'
    const hq = site === 'hq'
    verify('wheel-' + site, {
      rig: [{ id: wheel, counters: { power: 2 } }], runner: { hand: [divide] },
      corp: { hand: ['hedge_fund', 'hedge_fund'], deck: ['palisade', agenda, 'ice_wall'] },
    }, [...attack, choose(wheel), a => a.mode === site, ...approach,
      leave, leave, hq ? leave : steal], (pair, frames) => {
      const seen = checkBreach(frames, hq
        ? ['hedge_fund', 'hedge_fund', 'palisade']
        : ['hedge_fund', 'palisade', agenda], 27, hq ? 0 : 2)
      assert.deepEqual(seen.map(([, r]) => r.corp.hand.filter(c => c.id).length),
        hq ? [1, 2, 0] : [1, 0, 0])
      for (const seat of [...seen[0], ...pair]) assert.equal(seat.rig[0].counters.power, 0)
    })
  }

  // Shiro breaches R&D before the attack succeeds. Severnius applies to
  // each breach of the chosen server. The Maker's Eye requires success.
  for (const repeat of [true, false]) {
    const source = repeat ? 'severnius_stim_implant' : 'the_makers_eye'
    const grip = repeat ? ['diesel', 'sure_gamble'] : [source]
    // The browser offers these two destinations by message key only.
    const payment = repeat ? [a => a.mode === 2, ...grip.map(choose),
      a => a.labelMessage?.key === 'R&D'] : []
    verify(source, {
      runner: { hand: grip }, rig: repeat ? [source] : [],
      corp: { credits: 0, deck: ['palisade', 'enigma', 'ice_wall'] },
      servers: [{ id: 'rd', ice: [{ id: 'shiro', rezzed: true }] }],
    }, [...passes(2), choose(source), ...payment, ...passes(5), 'continue',
      choose('enigma'), choose('ice_wall'), leave, ...(repeat ? [leave] : []),
      ...passes(2), 'continue', ...passes(2), leave, leave, ...(repeat ? [] : [leave])],
    (pair, frames) => {
      checkBreach(frames, repeat
        ? ['enigma', 'ice_wall', 'enigma', 'ice_wall']
        : ['enigma', 'enigma', 'ice_wall', 'palisade'], repeat ? 30 : 28, 0)
      for (const seat of pair) {
        assert.equal(seat.corp.credits, 0)
        assert.deepEqual(seat.runner.discard.map(c => c.id).sort(), grip.toSorted())
      }
    })
  }

  // The seed puts Archangel first in HQ. An unused Nisei counter keeps
  // the Corp's paid window open in Smart timing. Perfect Recall can name
  // an agenda there, protecting the title even in the later R&D breach.
  for (const copies of [1, 2]) for (const protect of [false, true]) {
    const recall = 'perfect_recall'
    const reveal = protect ? ['continue', choose(recall), choose(agenda), 'continue'] : []
    const agendas = Array(copies).fill(agenda)
    verify('recall', {
      id: 'recall-0', rig: ['gordian_blade', ...(copies === 2 ? ['hq_interface'] : [])],
      runner: { hand: [divide] },
      corp: { hand: ['archangel', agenda], deck: [agenda, 'hedge_fund'],
        scored: [{ id: 'nisei_mk_ii', counters: { agenda: 1 } }] },
      servers: [{ id: 'remote1', root: [{ id: recall, rezzed: true, counters: { power: 1 } }] }],
    }, [...attack, ...approach, ...(manual ? [] : ['continue']), accept, ...reveal, full,
      ...passes(1), 'continue', leave, ...Array(copies).fill(protect ? leave : steal)], (pair, frames) => {
      const seen = checkBreach(frames, ['archangel', ...agendas], 22, protect ? 0 : 2 * copies)
      for (const [, r] of seen.slice(1)) {
        assert.deepEqual(r.actions.map(a => a.access), [protect ? 'leave' : 'steal'])
      }
      if (protect) {
        const [corp, runner] = frames.find(([c]) => c.focus?.id === recall)
        assert.equal(corp.run.phase, 'encounter-ice')
        assert.deepEqual(corp.actions.map(a => a.id).sort(), ['archangel', agenda])
        assert.deepEqual(runner.actions, [])
        assert.deepEqual(runner.corp.hand.flatMap(c => c.id ?? []), ['archangel'])
      }
      for (const seat of pair) {
        assert.equal(seat.corp.credits, 27)
        const root = seat.servers.find(s => s.id === 'remote1').root
        assert.equal(root[0].counters.power, protect ? 0 : 1)
      }
    })
  }
}

assert(scenarios.length, 'No scripted games matched the requested seed')
await walk(scenarios, ({ input, plan, frames, control }, pair, step) => {
  const label = input.seed + '/' + step
  frames.push(pair)
  const side = pair[0].decision
  assert.equal(pair[1].decision, side, label)
  const seat = sides.indexOf(side)
  if (step === plan.length) {
    if (control?.kind === 'prepare') {
      assert.notEqual(side, control.side)
      const menu = pair[sides.indexOf(control.side)].prepare.actions
      const index = menu.findIndex(control.pick)
      assert.notEqual(index, -1, 'Missing Smart preparation')
      input.control = { kind: 'prepare', side: control.side, index }
    }
    return null
  }
  const { actions, nextActions } = pair[seat]
  assert.deepEqual(pair[1 - seat].actions, [], label)
  const pick = plan[step]
  const index = actions.findIndex(typeof pick === 'function' ? pick : a => a.kind === pick)
  assert.notEqual(index, -1, label + ' missing ' + pick)
  if (control?.kind === 'next' && step + 1 === plan.length) {
    assert.equal(actions[index].kind, 'continue')
    const next = nextActions.findIndex(control.pick)
    assert.notEqual(next, -1, 'Missing queued click')
    input.control = { kind: 'next', side, index: next }
  }
  if (control?.kind === 'retain' && step + 1 === plan.length) assert.equal(actions[index].keepTurnPass, true)
  input.choices.push(index)
  return index
})

const requests = [], expected = []
for (const { input, control, outcome, frames } of scenarios) {
  outcome?.(frames.at(-1), frames)
  input.control ??= control
  const request = JSON.stringify(input)
  requests.push(request)
  // The queued, prepared and out-of-turn cases exercise a separate live
  // command on top of the ordinary script. Check its own outcome too.
  const pairings = control && control.kind !== 'review'
    ? native(['--direct'], [request]).split('\n').map(line => JSON.parse(line)) : frames
  const { kind, side, index } = input.control ?? {}
  const last = pairings.at(-1)[sides.indexOf(side)]
  if (kind === 'prepare') assert.equal(last.prepared, last.prepare.actions[index].key)
  if (kind === 'next') {
    assert.ok(control.pick(last.nextAction))
    assert.equal(last.prepare, undefined)
  }
  if (kind === 'respond') {
    assert.deepEqual(frames.at(-1)[sides.indexOf(side)].responses, [])
    assert.equal(last.responding, side)
  }
  for (const [step, pair] of pairings.entries()) {
    const label = input.format + '/' + input.seed + '/' + step
    expected.push({ label, first: step === 0, pair })
  }
}

// Both executions use the same test key, seed and revision. Compare every
// field before decoding, including row identities, signed choices and every
// receipt. An additional check exercises the real browser reader per seat.
const rows = native([], requests).split('\n')
assert.equal(rows.length, expected.length, 'Incorrect number of projected positions')
let streams
for (const [index, { label, first, pair }] of expected.entries()) {
  if (first) streams = sides.map(() => eventStream())
  const restored = JSON.parse(rows[index])
  assert.equal(restored.length, sides.length)
  for (const [seat, side] of sides.entries()) {
    const where = label + '/' + side
    const detail = difference(restored[seat], pair[seat])
    if (detail) throw Error(where + ' changed after restore: ' + detail)
    const view = decodeLiveView(restored[seat])
    assert.equal(view.side, side, where)
    reach.observe(view)
    if (interactive) checkControls(view, where)
    projection(streams[seat](view, where), { journal: true, native: true })
  }
}
reach.report('scripts')
console.log(requests.length, 'games,', rows.length * 2, 'seat views matched through restore')
