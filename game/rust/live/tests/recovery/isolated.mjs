// Offline TS oracle for tests/server/frozenPositions.test.ts. From game/rust
// run node --experimental-strip-types live/tests/recovery/isolated.mjs.
// For interrupted questions, replaying the current instruction must
// reopen the exact question on an unchanged board. The inline cases in
// synchronous.mjs instead resume after the already committed effects.
// They must settle a checked game fact or yield the correct next menu.
// Triggers and paid abilities use the saved physical subject. Cold runs
// cover their interrupted encounter and all branches to the next action or
// victory. Nested decisions requiring other earlier effects remain separate.
import { transfers } from './transfers.mjs'
import { installs } from './installs.mjs'
import { early } from './early.mjs'
import { later } from './later.mjs'
import { first } from './first.mjs'
import { second } from './second.mjs'
import { distinctOutcomes } from './distinct.mjs'
import { physical } from './physical.mjs'
import { settlements } from './synchronous/settlements.mjs'
import assert from 'node:assert/strict'
import { def, printed } from '../../../../engine/pieces.ts'
import { currentTimingVersion } from '../../../../engine/timing.ts'
import { registry } from '../../../../engine/api.ts'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { applyUninterrupted, decision, inputId, openBoundary, position } from '../../../../tests/recovery/continuation.mjs'
import { cardTypeLabels } from '../../../../engine/cards/shared/typeChoices.ts'
import { selectionKey } from '../../../../engine/decisionIdentity.ts'
import { refreshed, reviewed } from './reviewed.mjs'
import { choiceValue } from '../../../../engine/api.ts'
import { answerQuestion } from '../../../../engine/effects.ts'
import { pointTotal } from '../../../../engine/playerStats.ts'
import { cashouts, continuations as inline, synchronous } from './synchronous.mjs'

const isolated = [
  438, 444, 464, 466, 470, 588, 593, 602, 609, 615, 618, 623,
  632, 637, 641, 643, 646, 653, 661, 687, 691, 702, 709, 715,
  786, 797, 803, 807, 819, 823, 826, 834, 838, 842, 847, 851,
  864, 877, 894, 915, 918, 964, 980, 986, 988, 999, 1000, 1178,
  1185, 1192, 1193, 1198, 1205, 1206, 1214, 1224, 1228, 1236, 1239, 1261,
  1265, 1266, 1282, 1295, 1296, 1326, 1335, 1342, 1349, 1352, 1359, 1362,
  1368, 1371, 1398, 1399, 1404, 1408, 1409, 1418, 1430, 1441, 1507, 1510,
  1511, 1528, 1530, 1533, 1535, 1543, 1552, 1563, 1750, 1755, 1757, 1758,
  1760, 1761, 1767, 1771, 1796,
]
const cold = [
  59, 83, 93, 94, 97, 103, 107, 110, 117, 119, 127, 131,
  135, 142, 147, 149, 153, 165, 770, 771, 777, 1118, 1123, 1124,
  1125, 1136,
]

// The saved subject is a physical piece. Only restore its own printed
// ability or a single trigger. The visibility set also verifies public marks,
// private deck looks and reveals missed by the board balances alone.
const visibility = new Set([636, 640, 690, 783, 836, 845, 885, 1400, 1484, 1751, 1753, 1764, 1765, 1781])
const interruptions = [
  ...visibility,
  381, 414, 610, 821, 827, 879, 936, 941, 1245, 1274, 1283, 1299,
  1300, 1308, 1317, 1322, 1361, 1370, 1377, 1385, 1407, 1426, 1427, 1440,
  1447, 1462, 1496, 1520,
  16, 47, 63, 70, 90, 357, 358, 362, 366, 371, 373, 406,
  453, 468, 591, 611, 613, 620, 644, 649, 652, 657, 660, 663,
  669, 673, 675, 678, 688, 696, 711, 788, 805, 822, 856, 858,
  865, 868, 871, 883, 887, 890, 891, 899, 933, 939, 945, 947,
  962, 990, 1164, 1166, 1169, 1170, 1173, 1175, 1186, 1187, 1203, 1204,
  1230, 1237, 1275, 1289, 1292, 1298, 1320, 1339, 1347, 1354, 1386, 1394,
  1445, 1467, 1499, 1521, 1536, 1555, 1557, 1752, 1754, 1773, 1778, 1782,
]

const sample = name => readFileSync(new URL('../../../../tests/recovery/' + name, import.meta.url))
const fixtures = JSON.parse(brotliDecompressSync(sample('positions.br')))
const cases = JSON.parse(sample('cases.json'))
const legacy = JSON.parse(sample('menuOrder.json'))
const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('base64url')

// Preserve distinct physical copies. No text or signed keys identify choices.
function menu(d) {
  const options = d.options.map(({ kind, id, server, mode, answer, card, access, amount, amountOffer }) =>
    ({ kind, id, server, mode, answer, card, access, amount: amountOffer?.value ?? amount }))
  // Different internal choices can intentionally have the same wire fields.
  // Preserve the decision value in those cases, independently of its label.
  // Pump and break on the same physical copy need the quoted mode
  // and price. Do not use their relative positions to disambiguate.
  const activations = options.filter(o => o.kind === 'ability')
  if (new Set(activations.map(o => o.card)).size < activations.length) {
    for (const [i, { dynamic, creditCost }] of d.options.entries()) {
      Object.assign(options[i], { dynamic, creditCost })
    }
  }
  const seen = new Map()
  for (const [i, option] of options.entries()) {
    if (option.kind !== 'choice') continue
    const shape = JSON.stringify(option)
    if (seen.has(shape)) {
      const prior = seen.get(shape)
      options[prior].value = d.options[prior][choiceValue]
      option.value = d.options[i][choiceValue]
    } else seen.set(shape, i)
  }
  return options
}
const piece = p => {
  const data = ['advancement', 'credit', 'virus', 'agenda', 'power'].map(k => p.counters[k] ?? 0)
  return p.rezzed || data.some(Boolean) || p.host ? [p.id, p.rezzed, ...data, p.host?.id ?? null] : p.id
}
const pile = zone => zone.map(piece)
function material(g) {
  const r = g.run
  const state = {
    active: g.active, turn: g.turn, serial: g.serial, cursor: g.randomIndex, winner: g.winner ?? null,
    badPub: g.corp.badPub, tags: g.runner.tags, core: g.runner.core, rig: pile(g.rig),
    run: r ? [r.server, r.position, r.credits] : null,
    servers: g.servers.map(s => [s.id, pile(s.ice), pile(s.root)]),
  }
  for (const seat of ['runner', 'corp']) {
    const p = g[seat]
    state[seat] = [p.identity.id, p.credits, p.clicks, p.points]
    for (const k of ['deck', 'hand', 'discard', 'scored', 'other']) {
      // The native position keeps removed cards and resolving plays in
      // separate piles. Keep their original order within each pile.
      const cards = pile(k === 'other' ? [
        ...p.other.filter(q => q.marks.removed),
        ...p.other.filter(q => !q.marks.removed),
      ] : p[k])
      state[seat + '.' + k] = k === 'deck' ? hash(cards) : cards
    }
  }
  return state
}

// Check the full unmodified TS digest before reducing the answer to changes
// against a known initial state. Rust checks every unchanged field as well.
function header(index, g) {
  const { expected, ids } = cases[index]
  const { choice, active } = g.decisionState()
  assert.deepEqual([selectionKey(choice), ...active.map(f => f.owner.card ?? '@' + f.owner.mechanic)], ids)
  assert.equal(position(g), expected.before)
  const rows = Object.entries(material(g)).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)
  return { index, owner: ids[0], before: expected.before, material: hash(rows), actor: g.current.side, actions: menu(g.current) }
}

function changes(before, g, next) {
  const delta = Object.fromEntries(Object.entries(material(g)).filter(([k, v]) => JSON.stringify(before[k]) !== JSON.stringify(v)))
  return { delta, ...(next && { next: [next.side, next.phase, next.phase === 'action' ? null : menu(next)] }) }
}

// Within a branch the historical engine can rotate a public handle while
// moving the very same card to a new zone. Anchor each reference to that
// physical object at the checkpoint, including duplicates of one print.
function copies(g, index) {
  const seats = ['runner', 'corp'].flatMap(side => {
    const p = g[side]
    return [p.identity, ...p.deck, ...p.hand, ...p.discard, ...p.scored, ...p.other]
  })
  const all = [...seats, ...g.rig, ...g.servers.flatMap(s => [...s.root, ...s.ice])]
  const inventory = new Map(all.map(p => [p, p.uid]))
  let opening = true
  return step => {
    if (opening && index !== undefined) {
      opening = false
      const facts = physical(index, g, inventory)
      if (facts) step.physical = facts
    }
    const changed = new Map()
    for (const [p, key] of inventory) if (p.uid !== key) changed.set(p.uid, key)
    const original = ref => changed.get(ref) ?? ref
    for (const o of step.next?.[2] ?? []) if (o.card) o.card = original(o.card)
    for (const seat of step.information?.seats ?? []) {
      for (const o of seat.choices) if (o.card) o.card = original(o.card)
      for (const hostile of seat.hosted) {
        hostile[0] = original(hostile[0])
        hostile[2] = original(hostile[2])
      }
    }
    if (step.information) step.information.suppressed = step.information.suppressed.map(original)
    return step
  }
}

// Identical copies lead to identical payment menus. Capture the source
// still awaiting consent, including the second copy after a zero spend.
function selectedPrevention(index, step, game) {
  const encounter = index === 189 && step === 0
  const damage = (index === 258 || index === 308) && step < 2
  if (!encounter && !damage) return
  const { selection, choice } = game.decisionState()
  assert.equal(selectionKey(choice), encounter
    ? 'airbladex_jsrf_ed/prevent-encounter-ability'
    : 'airbladex_jsrf_ed/prevent-net-damage')
  assert.equal(selection.p.id, 'airbladex_jsrf_ed')
  return { subject: [encounter ? 'prevent-encounter' : 'prevent-damage', selection.p.uid] }
}

function branch(index) {
  const sample = fixtures[index]
  const { expected } = cases[index]
  const paths = sample.paths.map((path, b) => {
    const { game } = openBoundary(sample)
    const anchor = copies(game, index)
    const install = selectedInstall(index, game)
    return path.map((token, t) => {
      const before = material(game)
      const offsets = visibility.has(index) && ['corp', 'runner'].map(side =>
        game.transcript.project(side).events?.at(-1)?.at ?? -1)
      const pick = game.menu().findIndex((_, k) => inputId(game, k) === token)
      assert.ok(pick >= 0)
      const selected = install && t === 0 ? game.current.options[pick].card : undefined
      applyUninterrupted(game, game.wireKey(pick))
      // As in the original cold replay helper, the two World Tree memory
      // payments predate the private confirmation of an empty search.
      if (cases[index].ids[0] === '/free-memory' &&
          cases[index].ids.includes('world_tree') && path.length === 1) {
        assert.equal(selectionKey(game.decisionState().choice), 'world_tree/install-card')
        assert.deepEqual(game.project('runner').actions.map(a => a.mode), ['decline'])
        applyUninterrupted(game, game.wireKey(0))
      }
      const receipt = expected.answers[b][t]
      assert.equal(position(game), receipt)
      // Two allocations can leave the same menu and balances. Preserve
      // explicit zero assignments and the physical account at the cursor.
      const split = !game.winner && cases[index].ids[0] === '/funding-source'
        ? game.decisionState().selection : undefined
      const account = source => typeof source === 'string' ? source : source.uid
      const allocation = split?.payment && split.assigned.length ? {
        assigned: split.assigned.map(({ source, used }) => [account(source), used]),
        remaining: split.remaining.map(account),
      } : undefined
      return anchor({ token, receipt, pick,
        ...install?.(t, selected),
        ...changes(before, game, game.winner ? null : game.current),
        ...(allocation && { allocation }),
        ...selectedPrevention(index, t, game),
        ...(offsets && { information: information(game, offsets) }) })
    })
  })
  return { ...header(index, openBoundary(sample).game), paths }
}

// Both campaign copies can have the same title and the same legal
// destinations. Store the pre-install handle even when play rotates it.
function selectedInstall(index, game) {
  if (![33, 39, 1118, 1120].includes(index)) return
  const references = new Map([...game.corp.hand, ...game.corp.discard].map(p => [p, p.uid]))
  return (step, selected) => {
    if ((step === 0 && index !== 1118) || (step === 2 && index === 1120)) {
      const { choice, selection } = game.decisionState()
      assert.equal(choice.choose, 'install-destination')
      const uid = references.get(selection.p) ?? selection.p.uid
      if (step === 0) assert.equal(uid, selected)
      return { subject: ['destination', uid] }
    }
    if (index === 1118 || index === 1120 || index === 39) {
      const installed = game.servers.flatMap(site =>
        site.root.flatMap((copy, slot) =>
          references.has(copy) ? [[site.id, slot, references.get(copy)]] : []))
      assert.equal(installed.length, 1)
      const [rootCopy] = installed
      if (step === 0) assert.equal(rootCopy[2], selected)
      return { rootCopy }
    }
  }
}

// These v0 runs omit expiring boosts at movement. First replay the
// unmodified archive (including its receipts), then take the same signed
// input IDs with current timing. Only the additional pump is permitted.
// Keep the current menu in the oracle so Rust must also offer it.
function currentRun(index, pump, cost) {
  const sample = fixtures[index]
  const record = branch(index)
  let added = 0
  for (const path of record.paths) {
    const { game } = openBoundary(sample)
    assert.equal(game.timingVersion, 0)
    game.timingVersion = currentTimingVersion
    for (const step of path) {
      const before = material(game)
      const offsets = visibility.has(index) && ['corp', 'runner'].map(side =>
        game.transcript.project(side).events?.at(-1)?.at ?? -1)
      const pick = game.menu().findIndex((_, i) => inputId(game, i) === step.token)
      assert.equal(pick, step.pick)
      applyUninterrupted(game, game.wireKey(pick))
      const now = changes(before, game, game.winner ? null : game.current)
      assert.deepEqual(now.delta, step.delta)
      if (now.next?.[1] === 'movement' && now.next[2].length === step.next[2].length + 1) {
        const extra = game.current.options.at(-1)
        assert.equal(extra.id, pump)
        assert.equal(extra.kind, 'ability')
        assert.equal(extra.dynamic, 'pump')
        assert.equal(extra.creditCost, cost)
        step.next[2].push(now.next[2].at(-1))
        added++
      }
      assert.deepEqual(now.next, step.next)
      // Break and pump activations share both the print and physical copy.
      // Require their individual prices and distinguish the exact option.
      if (step.next?.[2] && ['movement', 'encounter-ice'].includes(step.next[1])) {
        for (const [n, option] of game.current.options.entries()) {
          const { dynamic, creditCost } = option
          Object.assign(step.next[2][n], { dynamic, creditCost })
        }
      }
    }
  }
  assert.ok(added > 0)
  return record
}

// Public declarations and visible hosted cards are read independently in
// each seat. The board may keep a host face down while showing its program.
function information(g, offsets) {
  const seats = ['corp', 'runner'].map((side, seat) => {
    const v = g.project(side, false, false)
    const choices = (v.choices ?? []).map(({ source, id, card, server, valueMessage }) =>
      ({ source, id, card, server, valueMessage }))
    const hosted = v.servers.flatMap(s => s.ice.flatMap(p =>
      (p.hosted ?? []).map(q => [p.uid, p.id ?? null, q.uid, q.id ?? null])))
    const updates = (v.events ?? []).filter(e => e.at > offsets[seat])
    const looks = updates.filter(e => e.kind === 'look').flatMap(e => e.ids.map(id => [e.deck, id]))
    const revealed = updates.filter(e => e.kind === 'reveal').flatMap(e => e.ids)
    return { choices, hosted, looks, revealed }
  })
  // A faceup Runner card can lose its abilities to a host or a turn
  // declaration. Consult the same effective definition the engine uses.
  return { seats, suppressed: g.rig.filter(p => printed(p) && def(p) !== registry[p.id]).map(p => p.uid) }
}

// The source leaving play alone cannot prove the intended ice was marked.
function printedMark(index, target, g, value) {
  if (index === 619) {
    const breaker = g.rig.find(p => p.uid === target)
    assert.equal(breaker.marks.turnStrength, 2)
    assert.equal(breaker.marks.strengthTurn, g.serial)
    return { mark: 'turn_strength', target }
  }
  if (index === 626) {
    const ice = g.servers.flatMap(s => s.ice).find(p => p.uid === target)
    assert.equal(ice.marks.extraRez, 2)
    assert.equal(ice.marks.extraRezTurn, g.serial)
    return { mark: 'extra_rez', target }
  }
  if (index === 969) {
    assert.equal(g.run.flags['noUse:' + target], 1)
    return { mark: 'disabled', target }
  }
  if (index === 1168 || index === 1306) {
    const source = g.rig.find(p => p.id === (index === 1168 ? 'diwan' : 'plague'))
    assert.equal(source.marks[(index === 1168 ? 'server:' : 'plague:') + value], 1)
    return { mark: 'designated', target: source.uid, server: value }
  }
  if (index === 811) {
    const [source] = g.delayed
    assert.equal(source.id, 'social_engineering')
    assert.equal(source.marks[target], 1)
    assert.equal(source.marks.untilEndOfTurn, 1)
    return { mark: 'rez_observers', target, source: source.uid }
  }
  if (![656, 1199].includes(index)) return {}
  const p = g.servers.flatMap(s => [...s.root, ...s.ice]).find(card => card.uid === target)
  assert.ok(p)
  if (index === 656) {
    for (const type of ['sentry', 'code gate', 'barrier']) {
      assert.equal(p.marks['subtypeTurn:' + type], g.serial)
    }
    return { mark: 'primary_types', target }
  }
  assert.equal(p.marks.noRezThrough, g.serial)
  return { mark: 'no_rez', target }
}

// A standalone subroutine has no enclosing run generator to remove its
// finished run. Use its reported outcome to compare the completed run
// independently of whether a suspended generator still owns an object.
const stops = [670, 671, 672, 694, 698, 701, 710, 961, 1008, 1013, 1017, 1019, 1568]
// Some paid and optional instructions change only a once-per-turn flag,
// a particular copy's position, or the remaining encounter's instructions.
// A common follow-up menu can hide a different installation, subroutine
// owner or penalty target. Check the selected physical copy independently.
function pendingSubject(index, game, selected) {
  if (![473, 611, 699, 911, 955, 977, 1346, 1358, 1386, 1408, 1462, 1489, 1552].includes(index)) return
  const { choice, selection } = game.decisionState()
  const uid = (selection.t ?? selection.p).uid
  assert.equal(uid, selected)
  switch (choice.choose) {
    case 'install-destination':
    case 'remote':
    case 'site':
    case 'server': return ['destination', uid]
    case 'install-replacement': return ['replacement', uid]
    case 'ice-position': return ['position', uid]
    case 'fire-copied-subroutine': return ['subroutine', uid]
    case 'tags': return ['penalty', uid]
    default: assert.fail('unexpected follow-up for position ' + index)
  }
}

function checkpointFact(index, g, original, priorTarget) {
  if (![654, 804, 1256, 901, 1165, 1172, 1196, 1219, 1243, 1253, 1390, 1397, 1419, 1434].includes(index)) return
  const { p } = original.decisionState().selection
  const r = g.run
  switch (index) {
    case 804: {
      const painted = Object.keys(priorTarget.marks)
        .filter(key => key.startsWith('paint:') && priorTarget.marks[key] === g.serial)
      assert.equal(painted.length, 1)
      return { painted: [[priorTarget.uid, painted[0].slice(6)]] }
    }
    case 1256: {
      const strengths = Object.entries(r.flags)
        .filter(([key]) => key.startsWith('strength:'))
        .map(([key, bonus]) => [key.slice(9), bonus])
      assert.ok(strengths.length > 0)
      return { strengths }
    }
    case 654: return { prohibited: Object.keys(g.flags).filter(key => key.startsWith('blockSubtype:')).map(key => key.slice(13)) }
    case 901: return { defenders: g.servers.map(s => [s.id, s.ice.map(q => q.uid)]) }
    case 1165: return { run_targets: g.servers.filter(s => g.rig.find(q => q.uid === p.uid).marks['target:' + s.id] === g.serial).map(s => s.id) }
    case 1196: {
      const position = g.corp.deck.indexOf(priorTarget)
      assert.ok(position >= 0)
      return { used: g.rig.find(q => q.uid === p.uid).marks.used === g.serial,
        rd_position: [original.decisionState().selection.t.uid, position] }
    }
    case 1172: return { designated: g.servers.filter(s => g.rig.find(q => q.uid === p.uid).marks['server:' + s.id] === g.serial).map(s => s.id) }
    case 1219: return { prevented: !!r.flags.preventEncounter, used: g.rig.find(q => q.uid === p.uid).marks.used === g.serial }
    case 1243: return { recurring: g.runner.identity.counters.credit }
    case 1253: return { handPenalty: g.flags.handSizePenaltyUntilRunnerTurn ?? 0, used: g.rig.find(q => q.uid === p.uid).marks.used === g.serial }
    case 1390: return { prediction: (r.flags['rng:' + p.uid] ?? 0) - 1 }
    case 1397: return { ice: g.servers.find(s => s.id === r.server).ice.map(q => q.uid) }
    case 1419: return {
      borrowed: r.subs.filter(s => s.origin === 'before').length,
      types: Object.keys(r.flags).filter(k => k.startsWith('runType:') && k.endsWith(':' + p.uid)).map(k => k.split(':')[1]),
    }
    case 1434: return { grants: Object.keys(r.gainedSubs ?? {}) }
  }
}

// Equal balances and piles can still conceal different committed instructions.
// Use the archived actor's choice and the facts emitted by the reference rule.
function resolution(index, before, fork, pick) {
  if (![604, 1160, 1181, 1431].includes(index)) return
  const { p } = before.decisionState().selection
  const facts = fork.transcript.project('runner').events.slice(
    before.transcript.project('runner').events.length)
  switch (index) {
    case 604: {
      const replacement = facts.filter(e => e.kind === 'run' && e.replacement)
      const breached = !!fork.flags['breach:hq']
      assert.equal(replacement.length, +!breached)
      return { breached, replacements: replacement.map(e => [e.replacement.server, e.replacement.source.uid]) }
    }
    case 1160: {
      const hits = facts.filter(e => e.kind === 'damage')
      const left = hits.reduce((sum, e) => sum + e.amount, 0)
      const prevented = before.flags['damage:core'] - left
      assert.deepEqual(facts.filter(e => e.kind === 'prevent').map(e => e.uid), prevented ? [p.uid] : [])
      assert.ok(hits.every(e => e.type === 'core'))
      return { prevented, core: left, lethal: !!fork.winner }
    }
    case 1181: {
      const paid = fork.rig.find(q => q.uid === p.uid)
      const servers = fork.servers.filter(s => paid.marks['pay:' + s.id] === 1)
      assert.equal(servers.length, 1)
      return { designated: [p.uid, servers[0].id] }
    }
    case 1431: {
      const type = before.current.options[pick].mode
      const granted = fork.run.gainedSubs[p.uid].length
      assert.equal(granted, before.runner.hand.filter(q => q.card.type === type).length)
      return { type, ice: p.uid, granted }
    }
  }
}

function capture(index) {
  const sample = fixtures[index]
  const { expected, ids } = cases[index]
  const g = decision(sample)
  const before = material(g)
  const totals = {}
  if (ids[1] === '@rez') totals.points = pointTotal(g, g.corp)
  if (refreshed.has(index)) {
    for (const side of ['runner', 'corp']) {
      const value = pointTotal(g, g[side])
      if (value !== before[side][3]) totals[side === 'corp' ? 'points' : 'runnerPoints'] = value
    }
    assert.ok(Object.keys(totals).length)
  }
  // The archived rank addresses an offer in the historical semantic set.
  // Resolve it once here. Rust locates it again by option fields only.
  const sorted = g.menu().slice().sort()
  const key = hash([ids[0], sorted, g.servers.map(s => s.ice.map(p => p.uid))]).slice(0, 22)
  const ranks = legacy[key]?.map(j => sorted[j]) ?? sorted
  const answers = Object.entries(expected.answers).map(([rank, receipt]) => {
    const fork = decision(sample)
    const anchor = copies(fork, index)
    const pick = fork.menu().indexOf(ranks[rank])
    assert.ok(pick >= 0)
    const offsets = (visibility.has(index) || index === 1225 || index === 1409) && ['corp', 'runner'].map(side =>
      fork.transcript.project(side).events?.at(-1)?.at ?? -1)
    const priorTarget = fork.decisionState().selection.t
    const target = fork.current.options[pick].card
    let res
    try {
      res = answerQuestion(fork.current, pick)
    } catch (error) {
      // A lethal answer unwinds the suspended generator immediately.
      if (!fork.winner || typeof error !== 'symbol') throw error
      res = { done: true }
    }
    const next = res.done ? null : res.value
    if (next) fork.current = next
    const outcome = position(fork, next)
    assert.deepEqual(res.done && res.value !== undefined ? { outcome, result: res.value } : outcome, receipt)
    const settlement = changes(before, fork, next)
    const resolved = resolution(index, g, fork, pick)
    if (resolved) settlement.resolution = resolved
    const fact = checkpointFact(index, fork, g, priorTarget)
    if (fact) settlement.fact = fact
    if (next && target) {
      const subject = pendingSubject(index, fork, target)
      if (subject) settlement.subject = subject
    }
    if (stops.includes(index)) {
      assert.equal(ids[1], '@subroutine')
      assert.ok(!next && fork.run)
      const ends = fork.transcript.project('runner').events.filter(e => e.kind === 'run' && e.outcome)
      assert.equal(ends.length, fork.run.ended ? 1 : 0)
      const stop = ends[0]?.outcome
      if (stop) {
        assert.equal(fork.run.flags.reportedStop, 1)
        assert.equal(stop.server, fork.run.server)
        settlement.delta.run = null
      }
      if (!stop && fork.run.flags.redirected) {
        const site = fork.servers.find(s => s.id === fork.run.server)
        settlement.redirect = site.ice[fork.run.position - 1].uid
      }
      settlement.stop = stop ? [stop.server, stop.kind, stop.iceAhead] : null
    }
    // Keep the complete digest above, including obsolete cached totals.
    // Compare actual points on each side of a forfeit or score-area swap.
    for (const [seat, value] of [['corp', totals.points], ['runner', totals.runnerPoints]]) {
      if (value === undefined) continue
      const after = pointTotal(fork, fork[seat])
      if (value !== after || settlement.delta[seat]) {
        settlement.delta[seat] ??= material(fork)[seat]
        settlement.delta[seat][3] = after
      }
    }
    if (ids[1] === '@rez') {
      const forfeited = g.corp.scored.filter(p => fork.corp.other.some(q => p.uid === q.uid))
      if (forfeited.length) settlement.forfeited = forfeited.map(p => p.uid)
    }
    return anchor({ rank: Number(rank), receipt, pick, ...settlement,
      ...printedMark(index, target, fork, g.current.options[pick][choiceValue]),
      ...(offsets && { information: information(fork, offsets) }) })
  })
  return { ...header(index, g), answers, ...totals }
}


function interruption(index) {
  const { ids, expected } = cases[index]
  const source = decision(fixtures[index])
  assert.ok(!source.run)
  assert.equal(source.decisionState().selection.p.id, ids[0].split('/')[0])
  const record = expected.covered ? branch(index) : capture(index)
  // The harness compares complete board consequences of standalone
  // decisions. A return value consumed by a parent needs its own adapter.
  for (const answer of record.answers ?? []) assert.equal(typeof answer.receipt, 'string')
  if (record.answers) assert.ok(record.answers.some(a => a.information || a.next || Object.keys(a.delta).length))
  return compactNames(record)
}

function compactNames(record) {
  if (record.actions.length > 100) {
    // The same naming menu has thousands of buttons. Bind its complete
    // semantic set and index the sampled answers by sorted print ID.
    const names = record.actions.map(({ id }) => id).sort()
    assert.equal(new Set(names).size, names.length)
    for (const action of record.actions) assert.deepEqual(JSON.parse(JSON.stringify(action)), { kind: 'choice', id: action.id })
    for (const a of record.answers ?? record.paths.map(path => path[0])) a.pick = names.indexOf(record.actions[a.pick].id)
    record.actions = { names: hash(names) }
  }
  return record
}

const encounters = [
  141, 160, 162, 163, 166, 175, 178, 179, 182, 188, 200, 209,
  215, 216, 220, 223, 235, 237, 245, 252, 253, 259, 260, 261,
  274, 282, 283, 293, 295, 297, 305, 313, 321, 584, 775, 1149,
  1150, 1722, 1723, 1724, 1725,
]
function encounter(i) {
  const record = branch(i)
  const { game } = openBoundary(fixtures[i])
  const { ice, server, position, credits, subs } = game.run
  record.encounter = { run: [server, position, credits], ice: ice.uid, rows: subs.map(s => [!!s.broken, !!s.fired]) }
  return record
}
// Score triggers resume through the next action. For isolated damage or
// an externally fired subroutine, compare only the instruction itself.
// A result returned to a parent needs its own adapter.
const standalone = [
  22, 26, 29, 37, 38, 40, 41, 44, 50, 71, 75, 79,
  348, 352, 581, 597, 599, 624, 659, 664, 677, 697, 699, 712,
  779, 907, 911, 919, 924, 953, 977, 979, 992, 995, 1003, 1004,
  1006, 1007, 1010, 1012, 1020, 1022, 1023, 1152, 1481, 1491, 1517, 1526,
  1531, 1537, 1565, 1567, 1791,
]
function instruction(index) {
  const { expected, ids } = cases[index]
  if (index === 225) return currentRun(index, 'afterimage', 1)
  if (expected.covered) return branch(index)
  const record = capture(index)
  for (const answer of record.answers) assert.equal(typeof answer.receipt, 'string')
  assert.ok(record.answers.some(a => a.mark || a.fact || a.next || Object.keys(a.delta).length ||
    a.information?.seats.some(s => s.choices.length || s.looks.length || s.revealed.length)))
  if (ids[1] === '@subroutine') record.standalone = { run: material(decision(fixtures[index])).run }
  return record
}

// Only restore a turn or access through its own public engine entry point.
// For runs, retain the source, ice and exact row statuses before answering.
const continuations = [
  31, 48, 51, 52, 54, 55, 64, 67, 72, 78, 80, 86,
  87, 100, 101, 116, 302, 345, 363, 374, 379, 397, 399, 403,
  418, 431, 604, 631, 633, 639, 676, 680, 706, 790, 813, 825,
  828, 852, 855, 863, 895, 900, 948, 954, 970, 976, 1137, 1202,
  1225, 1279, 1291, 1318, 1340, 1727, 1737, 1786,
]
function continuation(index) {
  const record = compactNames(instruction(index))
  const g = decision(fixtures[index])
  if (g.run) {
    const { phase, source, ice, subs } = g.run
    record.route = { run: material(g).run, phase, source: source?.uid, ice: ice?.uid,
      rows: subs.map(r => [!!r.broken, !!r.fired]) }
  }
  return record
}

// The second set starts after an earlier instruction has already changed
// the board. Use the paid source as it stands and queue only the remainder:
// Early Bird gained its click, Bribery paid the chosen price, Spot the Prey
// exposed a card, Genotyping trashed two, and Audacity trashed HQ.
const paid = [
  ...[656, 1009, 1199].map(interruption),
  ...[[810, 1], [812, 0], [1223, 1], [1366, 2], [1524, 1]].map(([index, completed]) =>
    ({ ...interruption(index), completed })
  ),
]

// Older offers sometimes used two named branches for what the current
// native callback represents as a boolean. These are explicit semantic
// translations, including decisions where the positive branch is second.
const booleanBranches = new Map([
  [33, ['publicity', 'tag']], [98, ['publicity', 'shuffle']],
  [122, ['lose-click', 'gain-click']], [136, ['virtual', 'connection']],
  [616, ['gain', 'expose']], [785, ['odd', 'even']], [963, ['credits', 'badPub']],
  [972, ['damage', 'trash']], [1334, ['gain', 'draw']], [1801, ['hardware', 'virtual']],
])
const allTypes = new Set([108, 154, 155, 377, 791, 1372])
const semantic = [
  30, 33, 95, 98, 108, 109, 122, 136, 154, 155, 372, 377, 589, 616,
  662, 785, 791, 794, 802, 806, 811, 849, 897, 963, 1001, 1122, 1128,
  1143, 1181, 1210, 1334, 1372, 1376, 1378, 1388, 1421, 1489, 1542, 1720, 1801,
]
function bindChoices(index) {
  visibility.add(index)
  const row = continuation(index)
  const branches = booleanBranches.get(index)
  function bind(options) {
    if (!options) return
    for (const o of options) {
      if (o.kind !== 'choice') continue
      if (index === 1143 || index === 1181) {
        o.value = o.answer ?? o.mode
        delete o.answer
        delete o.mode
      } else if (o.value === 'yes' || o.value === 'no') o.value = o.value === 'yes'
      else if (branches?.includes(o.value)) o.value = o.value === branches[0]
      else if (index === 806 && o.value === 'remove') o.value = 'remove-tag'
      else if (index === 791) o.value = o.value.toLowerCase()
    }
    // Current rules permit every printed type, even when the inspected
    // zone cannot contain it. Keep all sampled answers and their results.
    if (allTypes.has(index) && options.every(o => Object.hasOwn(cardTypeLabels, o.value))) {
      const original = new Set(options.map(o => o.value))
      assert.equal(original.size, 4)
      for (const value of Object.keys(cardTypeLabels)) {
        if (!original.has(value)) options.push({ kind: 'choice', value })
      }
    }
  }
  bind(row.actions)
  for (const step of row.answers ?? row.paths.flat()) bind(step.next?.[2])
  return row
}

// These original samples did not encode the pool on the state itself.
// Supply the same publication pool as tests/server/frozenPositions.test.ts.
for (let i = 580; i < 1718; i++) {
  if (fixtures[i].match) fixtures[i].match.cardPoolVersion ??= i < 769 ? 2 : i < 1117 ? 3 : 4
}

// These checkpoints stop before Smart would select the only agenda in HQ
// (32) or the only destination for a transferred advancement (406, 939).
function checkpointTiming(record) {
  if (![32, 406, 939].includes(record.index)) return record
  const answers = record.answers ?? record.paths.map(([first]) => first)
  assert.ok(answers.some(({ next }) => next?.[2]?.length === 1 && next[2][0].kind === 'select'))
  // Keep the recorded field order for byte-for-byte fixture checks.
  if (record.index === 406) return { ...record, manual: true }
  const { index, owner, ...rest } = record
  return { index, owner, manual: true, ...rest }
}

const groups = new Set()
const suites = { recovery: installs, transfers, early, later, first, second, s: settlements }
const selected = process.argv.includes('--lane') && process.argv[process.argv.indexOf('--lane') + 1]
if (selected !== false) assert.ok(Object.hasOwn(suites, selected), 'unknown fixture suite')
const inputs = { information, changes, copies, visibility, continuation, instruction, material, hash, menu, fixtures, cases, branch, capture, bindChoices }
const batches = Object.entries(suites)
  .filter(([lane]) => !selected || lane === selected)
  .flatMap(([, generate]) => generate(inputs))
for (const [name, records] of selected ? batches : [
  ...batches,
  ...reviewed({ visibility, continuation, instruction, material, hash, menu, fixtures, cases }),
  // answerQuestion yields raw follow-up selections, including a sole
  // mandatory target which the live Smart policy would select itself.
  ['pending', [972, 1719].map(i => ({ ...bindChoices(i), manual: true }))],
  ['rez-payments', [450, 452, 454, 621, 848, 920, 1332, 1410, 1508, 1780]
    .map(i => ({ ...bindChoices(i), manual: true }))],
  ['triggered', [896, 1002].map(bindChoices)],
  ['semantic', semantic.map(bindChoices)],
  ['decisions', paid],
  ['movement', [96, 126, 128, 129, 137, 157, 164].map(i => currentRun(i, 'cleaver', 2))],
  ['continuations', continuations.map(continuation)],
  ['standalone', standalone.map(instruction)],
  ['stops', stops.map(instruction)],
  ['encounters', encounters.map(encounter)],
  ['isolated', isolated.map(capture)],
  ['plays', cold.map(branch)],
  ['additional', interruptions.map(interruption)],
  ['cashouts', cashouts.map(([index, resume]) =>
    synchronous(fixtures[index], index, cases[index].expected, material, hash, resume)
  )],
  ['synchronous', inline.map(([index, resume]) =>
    synchronous(fixtures[index], index, cases[index].expected, material, hash, resume)
  )]
]) {
  assert(!groups.has(name), 'duplicate fixture group ' + name)
  groups.add(name)
  for (const record of records) distinctOutcomes(record)
  const rows = records.map(r => '  ' + JSON.stringify(checkpointTiming(r)))
  const target = new URL(name + '.json', import.meta.url)
  const output = '[\n' + rows.join(',\n') + '\n]\n'
  if (process.argv.includes('--check')) assert.equal(hash(output), hash(readFileSync(target, 'utf8')), name)
  else writeFileSync(target, output)
}
