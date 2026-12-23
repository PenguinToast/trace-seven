// Inline settlement probes are real positions, but never reached a menu.
// Use the original private-board links and verify every full TS receipt
// before retaining compact, independently reproducible consequences.
import assert from 'node:assert/strict'
import { position } from '../../../../tests/recovery/continuation.mjs'
import { extraFact } from './synchronous/facts.mjs'
import { pointTotal } from '../../../../engine/playerStats.ts'
import { settleActivity } from '../../../../engine/effects.ts'
import { restoreBoard } from '../../../../engine/restore/engineState.ts'
import { PositionLinks } from '../../../../engine/restore/positionLinks.ts'
import { projectFacts } from '../../../../engine/observables.ts'
import { validateProgress } from '../../../../engine/restore/progressSchema.ts'

// Bind each TS continuation to the corresponding native instruction.
// The listed offsets are after the side effects already committed in the
// archived board (e.g. drawing from Wyldside, scoring Hostile Takeover).
const ability = (id, completed, indices) => indices.map(index => [index, { ability: id, completed }])
const after = (event, ...indices) => indices.map(index => [index, { event, completed: 1 }])
export const continuations = [
  ...ability(0, 0, [
    487, 494, 512, 514, 517, 717, 721, 768, 1028, 1030, 1038,
    1087, 1090, 1606, 1622, 1638, 1657, 1671, 1690, 1709,
  ]),
  ...ability(1, 0, [557, 1676, 1682]),
  ...ability(0, 1, [740, 1623]),
  ...[564, 760, 1079, 1092, 1624, 1711].map(index => [index, { play: true, completed: 1 }]),
  ...[571, 1611, 1677].map(index => [index, { event: 'Activated', completed: 0 }]),
  [1052, { event: 'FirstPlayOfTitle', completed: 0 }],
  ...after('Purged', 502),
  ...after('PowerAdded', 525),
  ...after('Scored', 558, 735),
  ...after('TurnStarted', 728, 1027, 1102),
  ...after('Installed', 1569),
  ...after('DiscardEnded', 1574),
  ...after('Played', 1604, 1813),
  ...after('RunnerPoolEmptied', 1609),
  ...after('Accessed', 1617),
  ...after('FirstCentralSuccess', 1626),
  ...after('Emptied', 1662, 1710),
  ...after('TurnEnded', 1814),
].sort(([left], [right]) => left - right)

// The payment already removed the source and reset its counters. Bind
// the original pre-trash amount from the continuation, never the oracle
// balance delta (which may be capped by the opponent's remaining credits).
export const cashouts = [
  [1106, 'advancement'], [1108, 'advancement'],
  [1596, 'credits'], [1598, 'credits'], [1599, 'power'],
  [1684, 'power'], [1696, 'credits'],
].map(([i, counter]) => [i, { counter, completed: 0 }])

// A trigger, payment or prior selection may have left a single primitive
// or a continuation with references into the recorded inventory. Use the
// original TS activity's next instruction, without replaying the cost.
const pending = (...Pending) => ({ committed: { Pending } })
const corp = Corp => ({ Corp })
const order = Orders => corp({ Orders })
// These continuations include disclosures, removals and persistent strength
// changes which do not necessarily alter the material piles in the receipt.
export const disclosures = [
  [495, { committed: 'FinishPlay' }],
  [719, { committed: 'Expose' }],
  [720, { committed: 'Expose' }],
  [1055, { event: 'Played', completed: 2 }],
  [1105, { committed: 'RevealHq' }],
  [1603, { instruction: 'AfterGuess', completed: 0 }],
  [1605, { instruction: { Ability: 0 }, completed: 0 }],
  [1613, { committed: { AfterSubject: { event: 'Activated', target: 't', completed: 1 } } }],
  [1810, { instruction: 'PaidSearch', completed: 0 }],
]
// Encounter payments interrupted after the final debit or self-trash.
// Keep the grantor distinct from the host that receives the pump.
export const paidInteractions = [
  ...[543, 739, 1062, 1608, 1674, 1693, 1698].map(i => [i, { committed: 'PaidInteraction', run: true }]),
  ...[1063, 1081].map(i => [i, { committed: 'PaidPump', run: true }]),
].sort(([a], [b]) => a - b)
// These paid interruptions can change the encounter without changing a pile.
// Restore the outstanding instruction and compare the observed run effect.
export const runEffects = [
  ...[497, 506, 548, 550, 758, 1066, 1068, 1070, 1103].map(i =>
    [i, { ...pending('BypassEncounter'), run: true }]),
  ...[505, 1827].map(i => [i, pending({ Runner: { ExtraAccess: 1 } })]),
  ...[733, 1091].map(i => [i, { committed: 'PaidBreak', run: true }]),
  [1098, { committed: 'PaidInterface', run: true }],
  [1101, { ...pending({ Runner: { Boost: 2 } }), run: true }],
  [1669, { ...pending({ Runner: { Boost: 1 } }), run: true }],
  [1697, { ...pending({ Runner: { AddEncounterSubtype: 'Barrier' } }), run: true }],
  [1704, { ...pending({ Runner: { AddEncounterSubtype: 'CodeGate' } }), run: true }],
].sort(([a], [b]) => a - b)
// A new run is still owed after the last cost or draw has resolved.
// Cross the explicit native priority windows before checking the first
// recorded choice, with the reviewed pass on Red Herrings in #1818.
export const pendingMenus = [
  [491, { ability: 0, completed: 1, launch: true }],
  [496, { ability: 1, completed: 0 }],
  [507, { committed: 'RunCost', launch: true }],
  [516, { ability: 0, completed: 0 }],
  [519, pending('TrashSourceAsCost', { Runner: 'InstallProgramFromHeap' })],
  [724, { ability: 1, completed: 0 }],
  [732, { committed: 'BottomDrawn' }],
  [1069, pending('TrashSelf', corp({ SelectCards: 'SearchMatching' }))],
  [1084, { committed: 'MillCost' }],
  [1589, { committed: 'RunAtSite', launch: true }],
  [1818, { play: true, completed: 1, launch: true, declineRez: { id: 'red_herrings', cost: 1 } }],
  [1821, { committed: 'RunAtSite', launch: true }],
]
export const interruptedSettlements = [
  [485, pending(order('ShuffleOneFromHq'))],
  [490, pending({ Tag: 1 })],
  [498, pending({ Runner: 'JackOut' })],
  [500, pending(corp({ ToHq: 'Recover' }))],
  [529, pending(corp('EndRun'))],
  [535, { ...pending({ Gain: 2 }, { Draw: 1 }), sources: 2 }],
  [536, pending(order({ RevealToStack: { count: 1, shuffle: true } }))],
  [537, { committed: 'AdvanceLocal' }],
  [540, pending({ Tag: 2 })],
  [541, { committed: { Encounter: 't' }, run: true }],
  [542, { instruction: { Ability: 0 }, completed: 0, run: true }],
  [549, pending(order('PreventBreaking'))],
  [554, pending(corp('EndRun'))],
  [576, pending(corp('EndRun'))],
  [741, { committed: 'AttachAfterRez' }],
  [747, { committed: 'AttachAfterRez' }],
  [749, pending({ UnpreventableDamage: ['Meat', 2] }, corp('EndRun'))],
  [751, pending(corp('EndRun'))],
  [757, pending({ Tag: 1 })],
  [762, pending(corp('EndRun'))],
  [766, { committed: 'Credit' }],
  [1025, pending({ Resolve: 'Activated' }, 'LoseAllCredits', 'RemoveAllTags')],
  [1035, { counter: 'virus', completed: 0 }],
  [1048, { committed: 'QuotedAmount' }],
  [1064, { committed: 'InstallBenefit' }],
  [1067, { counter: 'advancement', completed: 0 }],
  [1075, { committed: { Encounter: 't' }, run: true }],
  [1076, pending('DiscardExcessGrip')],
  [1082, pending({ Tag: 1 })],
  [1112, pending(order('ChooseAmount'))],
  [1115, pending(corp('EndRun'))],
  [1116, pending({ OptionalDraw: 1 })],
  [1571, { committed: 'Trace' }],
  [1591, { committed: 'TrashInspected' }],
  [1593, pending(corp('EndRun'))],
  [1618, { committed: 'TrashTarget' }],
  [1620, { committed: 'BreakerSearch' }],
  [1625, pending('MarkUsed', 'DelayUntilTurnEnd', { GainClicks: 1 })],
  [1639, pending({ ShuffleDeck: 'corp' })],
  [1641, pending({ ShuffleDeck: 'corp' })],
  [1642, { counter: 'advancement', completed: 0 }],
  [1656, { committed: 'CashOut' }],
  [1658, pending(corp({ TrashHost: 'runner' }))],
  [1659, pending(corp({ BottomFromArchives: { count: 1, optional: false } }))],
  [1668, { committed: 'InstallSeveral' }],
  [1673, pending(corp('EndRun'))],
  [1687, pending({ Runner: 'InstallProgramFromHeap' })],
  [1695, pending(corp({ Batch: { RecycleAgendas: 3 } }))],
  [1705, pending(corp('EndRun'))],
  [1708, pending(corp({ SelectCards: 'BottomHq' }))],
  [1713, { committed: 'InstallBenefit' }],
  [1812, { committed: 'AttachInstalled' }],
  [1815, { committed: { AfterSubject: { event: 'IceRezzed', target: 'ice', completed: 1 } } }],
  [1823, pending({ Gain: 2 })],
  [1836, pending(corp('EndRun'))],
]

export function synchronous(item, index, expected, material, hash, resume, menu) {
  const { owner, progress, image, facts } = item.settlement
  const links = new PositionLinks()
  links.index(progress)
  const game = restoreBoard(image, projectFacts(facts), item.match, links)
  const state = links.read(progress)
  validateProgress(owner, state)
  const before = material(game)
  const openingTop = resume.passStart && game.corp.deck[0]
  const activeRun = game.run && !game.run.ended
  const observeRun = runEffects.some(([i]) => i === index) || paidInteractions.some(([i]) => i === index)
  const priorRun = observeRun && {
    extra: game.run.extra ?? 0,
    source: state.p?.uid,
    bypassed: game.run.flags.bypass,
    statuses: game.run.subs.map(sub => sub.status),
    boosts: { ...game.run.boosts },
    flags: { ...game.run.flags },
  }
  let turn
  try {
    turn = settleActivity({ owner, state }).next()
  } catch (error) {
    if (!game.winner || typeof error !== 'symbol') throw error
    turn = { done: true }
  }
  if (turn.done) assert.equal(turn.value, undefined)
  const next = turn.done ? null : turn.value
  if (next) game.current = next
  const receipt = position(game, next)
  assert.deepEqual(expected, { settled: receipt })
  const after = material(game)
  // A TS settleActivity checkpoint predates the end-of-step stats refresh.
  // Native score-area mutations refresh points immediately.
  if ([573, 575, 1825].includes(index)) {
    const seat = index === 1825 ? 'corp' : 'runner'
    assert.equal(before[seat][3], after[seat][3])
    assert.notDeepEqual(before[seat + '.scored'], after[seat + '.scored'])
    after[seat][3] = pointTotal(game, game[seat])
  }
  const delta = Object.fromEntries(Object.entries(after).filter(
    ([key, value]) => JSON.stringify(before[key]) !== JSON.stringify(value)
  ))
  let stop
  if (activeRun && game.run?.ended && resume.committed) {
    const outcomes = game.transcript.project('runner').events.filter(e => e.kind === 'run' && e.outcome)
    assert.equal(outcomes.length, 1, String(index))
    stop = outcomes[0].outcome
    assert.equal(stop.server, game.run.server)
  }
  let runFact
  if (observeRun) {
    const { ice, flags, boosts, extra, subs } = game.run
    const source = state.p?.uid
    const changed = subs.flatMap((s, i) => s.status !== priorRun.statuses[i] ? [i] : [])
    if (!priorRun.bypassed && flags.bypass) {
      runFact = { Bypassed: { ice: ice.uid, print: ice.id } }
    } else if (extra > priorRun.extra) {
      runFact = { ExtraAccess: extra - priorRun.extra }
    } else if (changed.length) {
      assert.equal(changed.length, 1)
      const row = changed[0]
      assert.equal(subs[row].status, 'broken')
      assert.equal(subs[row].by.uid, source)
      runFact = { Break: { source, ice: ice.uid, row } }
    } else if (flags.derezzedIce && !priorRun.flags.derezzedIce) {
      assert.equal(state.ice.rezzed, false)
      assert.notEqual(source, priorRun.source)
      runFact = { Returned: { source: priorRun.source, ice: state.ice.uid } }
    } else if ((boosts[ice.uid] ?? 0) < (priorRun.boosts[ice.uid] ?? 0)) {
      runFact = { Weaken: { ice: ice.uid, amount: (priorRun.boosts[ice.uid] ?? 0) - boosts[ice.uid] } }
    } else if (state.type && !state.boost) {
      const key = 'type:' + state.type + ':' + ice.uid
      assert.equal(boosts[key] - (priorRun.boosts[key] ?? 0), 1)
      const seen = Object.keys(priorRun.boosts).filter(k => k.startsWith('type:'))
      assert.ok(seen.length <= 1)
      const previous = seen[0]?.split(':')[1]
      runFact = { Subtype: { source, ice: ice.uid, name: state.type, previous } }
    } else {
      const key = 'strength:' + source
      const amount = state.retained || flags[key] > (priorRun.flags[key] ?? 0)
        ? flags[key] - (priorRun.flags[key] ?? 0)
        : boosts[source] - (priorRun.boosts[source] ?? 0)
      assert.ok(amount > 0)
      runFact = { Boost: { source, amount } }
    }
  }
  let settlement = extraFact(index,state)
  if (index === 495 || index === 1055) {
    assert.equal(state.p.marks.removed, 1)
    assert.equal(state.p.zone, 'other')
    settlement = { Removed: { copy: state.p.uid } }
  }
  if ([719, 720, 1105].includes(index)) {
    const target = state.cards?.[0] ?? state.t
    const event = game.transcript.project('runner').events.at(-1)
    assert.equal(event.kind, 'reveal')
    assert.deepEqual(event.ids, [target.id])
    assert.equal(event.side, index === 1105 ? 'corp' : 'runner')
    if (index !== 1105) assert.equal(target.marks.runnerSeen, 1)
    settlement = { Disclosed: { copy: target.uid, print: target.id, from: event.from } }
  }
  if (index === 1613) {
    const amount = game.run.flags['gripBoost:' + state.t.uid]
    assert.equal(amount, 1)
    settlement = { GripStrength: { copy: state.t.uid, amount } }
  }
  assert.ok(Object.keys(delta).length || next || stop || runFact || settlement)
  const initial = hash(Object.entries(before).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0))
  const actions = next && menu(next)
  if (index === 1619) {
    // Paid moves now require a destination. Preserve both choices from
    // this older checkpoint and reject the obsolete decline option.
    assert.deepEqual(actions.map(a => a.mode), ['rd', 'archives', 'decline'])
    actions.pop()
  }
  if (index === 754) {
    assert.deepEqual(actions.map(a => a.value), [0, 1, 'decline'])
    actions[2].value = false
  }
  if (index === 729 || index === 1033) {
    const values = index === 729 ? ['no', 'trash', 'pay'] : ['draw', 'remove']
    assert.deepEqual(actions.map(a => a.value), values)
    const ids = index === 729
      ? { no: false, trash: 0, pay: 1 }
      : { draw: 'draw', remove: 'remove-tag' }
    for (const a of actions) a.value = ids[a.value]
  }
  if (index === 1048) {
    assert.deepEqual(actions.map(a => a.value), ['damage', 'agenda'])
    for (const a of actions) a.value = a.value === 'damage'
  }
  if (index === 1063) {
    // The boost is committed. The current optional break can stop at zero,
    // alongside all five individual rows from the pre-pool-6 position.
    assert.deepEqual(actions.map(a => a.value), game.run.subs.map((_, i) => 'sub/' + game.run.ice.uid + '/' + i))
    assert.equal(actions.length, 5)
    actions.push({ kind: 'choice', value: 'done' })
  }
  if (index === 1605) {
    // Security Chip's “any number” includes zero under current rules. The
    // original targets remain legal alongside the explicit zero selection.
    assert.ok(actions.length === 2 && actions.every(a => a.kind === 'select'))
    actions.push({ kind: 'choice', mode: 'decline' })
  }
  if (index === 1687) {
    // CR 1.15.2e and 1.16.4b. Installing an eligible card from the heap
    // is mandatory under current rules even on a resumed pre-pool-6 game.
    assert.equal(actions.at(-1).mode, 'decline')
    actions.pop()
    assert.ok(actions.length && actions.every(a => a.kind === 'select'))
  }
  if ([1639, 1641, 1823].includes(index)) {
    // TS isolated settlement stops before the checkpoint for deleting
    // empty remotes. Native settlement performs that checkpoint as well.
    assert.ok(!next && !delta.servers)
    assert.deepEqual(before.servers.slice(3), [['remote1', [], []]])
    delta.servers = before.servers.slice(0, 3)
  }
  if (index === 556) {
    // Hosting the final root also removes the vacated remote at checkpoint.
    assert.equal(state.t.host, state.p)
    assert.deepEqual(delta.servers.slice(3), [['remote1', [], []]])
    delta.servers = delta.servers.slice(0, 3)
  }
  if (index === 742) {
    // Installed hosted ice belongs to the native server root alongside
    // its host. The archive keeps that exact (rezzed, hosted) copy in other.
    assert.equal(state.t.host, state.p)
    assert.equal(state.t.rezzed, true)
    assert.deepEqual(game.corp.other, [state.t])
    const servers = structuredClone(after.servers)
    servers.find(([site]) => site === state.p.server)[2].push(after['corp.other'][0])
    delta.servers = servers
    delta['corp.other'] = []
  }
  if (index === 1828) {
    // Native settlement removes the vacated remote before offering install
    // sites. The TS inline checkpoint had not yet done this cleanup.
    assert.deepEqual(before.servers.slice(3), [['remote1', [], []]])
    assert.deepEqual(after.servers, before.servers)
    assert.deepEqual(actions.map(a => a.server), ['hq', 'rd', 'archives', 'remote1', 'new'])
    actions.splice(3, 1)
    delta.servers = before.servers.slice(0, 3)
  }
  let openingDraw
  if (resume.passStart) {
    assert.deepEqual(game.corp.hand, [openingTop])
    openingDraw = openingTop.uid
    assert.ok(actions.some(a => a.card === openingDraw && a.id === openingTop.id))
  }
  return { index, openingDraw, owner: owner.card ?? '@' + owner.mechanic, resume, receipt, initial, delta, stop, runFact, settlement,
    next: next ? [next.side, next.phase, actions] : undefined,
  }
}
